//! What a route is asked with and what is done with the answer: the floor it starts from ([`route_start`]), the links the body takes
//! ([`body_reach`]), when a moved goal is planned to again, a failed leg laid again ([`apply_leg_relay`]), an own-trap check's verdict, and the
//! log's line of a goal with no way ([`no_way_line`]).

use super::REPLAN_MOVED_M;
use std::sync::Arc;

use super::ctx::DriveTick;
use super::super::{
    Bot, MatchView, NodeId, PlaceView, Route, RouteFilter, Tactics, Tuning, Vec3, path, plays, stuck, threat, traps,
};
use super::super::unreachable::HoldWhy;

/// Distance a goal must move before replanning an active route, metres: [`REPLAN_MOVED_M`] within 16 m,
/// scaling at 12% of horizontal distance up to 5.0 m for distant moving targets so far chases avoid
/// redundant full-grid searches while tightening back to 2.0 m well before arrival.
pub(super) fn replan_moved_m(dist_m: f32) -> f32 {
    const SCALE_FROM_M: f32 = 16.0;
    const SCALE_FRAC: f32 = 0.12;
    const MAX_M: f32 = 5.0;
    if dist_m > SCALE_FROM_M {
        (dist_m * SCALE_FRAC).clamp(REPLAN_MOVED_M, MAX_M)
    } else {
        REPLAN_MOVED_M
    }
}
/// [N1] A search due while the reckoned body is in the air waits at most this long a flight, ms: a fall's or a sprint jump's
/// flight is under 1.5 s, and a reckoning that keeps saying "in the air" holds no search longer.
pub(super) const IN_FLIGHT_HOLD_MS: u32 = 1_500;

/// [S6] What the body takes of the grid's links: a carrier's body, which the client gives no sprint (A331), takes a sprint
/// link only by its walking press and no jump link above its standing jump (`motor.carrier_jump_m`).
///
/// [refusal reach] So does a body while a sprint link's refusal lasts ([A386] `Stuck::refused_jump`, `ShutKind::Refused`):
/// the client gives it no sprint now, so the route planned again from the refused take-off keeps off every link that needs
/// one, not the refused landing alone. School's up gap (19.70, 16.08, 64.47): with the sprint reach the plan went on to the
/// plain 1.25 m jump 2 m aside, which needs the sprint as well, and the body stood at it 6-8 s before it walked round.
pub(super) fn body_reach(bot: &Bot, me: &PlaceView, time: u32) -> mapdata::Reach {
    let refused = bot.stuck.shut_landings(time).any(|shut| shut.kind == super::super::stuck::ShutKind::Refused);
    let sprint = if !me.carried.sprints() || refused {
        mapdata::SprintReach::Cannot { max_rise: Some(f32::from(bot.motor.feel.carrier_jump_m)) }
    } else {
        mapdata::SprintReach::Can
    };
    // [S6] The falls it survives: its pain pool in the latest world, its fall-damage scale, nothing that may lower the hit. What is not known
    // of a man on his duty counts as a whole man's, whom nothing saves: he drops nowhere on trust.
    let on_his_duty = bot.goes_on_foot();
    let pools = bot.features.stock.pools.or(on_his_duty.then_some(super::super::pools::Pools::FULL));
    let fall_scale = bot.hits.fall_scale.or(on_his_duty.then_some(1.0));
    let fall = match (pools, fall_scale) {
        (Some(pools), Some(fall_scale)) => {
            // [S6] A walk-off's second hurting landing adds its pain unless a drug may give pain back meanwhile
            // (`mapdata::SecondLanding`).
            let second = if super::super::plays::heal::pain_course_may_run(&bot.features.stock.pantry, time) {
                mapdata::SecondLanding::HardestOnly
            } else {
                mapdata::SecondLanding::Adds
            };
            let body = mapdata::FallBody { pain: pools.pain, fall_scale, jumps: super::super::jump_arc::jump_ends(), second };
            match bot.hits.fall_save {
                super::super::FallSave::Nothing => mapdata::FallRoom::Survives(body),
                super::super::FallSave::Unread if on_his_duty => mapdata::FallRoom::Survives(body),
                super::super::FallSave::Unread | super::super::FallSave::SecondChance => mapdata::FallRoom::Any,
            }
        }
        _ => mapdata::FallRoom::Any,
    };
    mapdata::Reach { sprint, fall }
}

/// [dead drops kept] The log's line for each of the match's dead drops a search from `feet` keeps shut that A251's lift took
/// out before (`Stuck::dead_drops_kept_from`): once per drop and bot.
pub(super) fn log_dead_drops_kept(bot: &mut Bot, feet: Vec3, time: u32, from_top: bool) {
    let kept: Vec<stuck::Shut> = bot.stuck.dead_drops_kept_from(time, feet, from_top).collect();
    for shut in kept {
        let at = shut.landing;
        let line = format!(
            "{}dead drop kept shut: the match's dead Drop landing ({:.1}, {:.1}, {:.1}), feet ({:.1}, {:.1}, {:.1}) {:.2} m over it: the from-top lift is for the body's own drops",
            super::super::nav_log::PREFIX,
            at.x,
            at.y,
            at.z,
            feet.x,
            feet.y,
            feet.z,
            feet.y - at.y
        );
        let key = super::super::nav_log::key(("dead drop kept", at.x.to_bits(), at.y.to_bits(), at.z.to_bits()));
        bot.logs.nav_log.push_once(super::super::nav_log::Kind::Route, key, time, line);
    }
}

/// [S6] The log's line for each drop this bot's searches closed as lethal since the last take ([`mapdata::take_falls_closed`]):
/// once per drop and pool.
pub(super) fn log_falls_closed(bot: &mut Bot, grid: &mapdata::WalkGrid, time: u32) {
    for closed in mapdata::take_falls_closed() {
        let line = super::super::nav_log::fall_closed_line(grid, &closed);
        bot.logs.nav_log.push_once(super::super::nav_log::Kind::Route, super::super::nav_log::fall_closed_key(&closed), time, line);
    }
}

/// Applies the result of [`traps::own_trap_route_checked`] to the bot's held goal (`NoWayMemory::held`; and per-bot
/// `bot.no_ways.unreachable` on non-objective plays when fallback contact clearance fails), returning
/// `(route, own_trap_refused)`. `objective`: the walk's own word that it is the objective's; the body's part in the mode
/// ([`super::super::objective::ObjectiveMap::walk_is_objective`]) and its play say it too.
pub(super) fn apply_own_trap_checked(
    bot: &mut Bot,
    tick: DriveTick<'_>,
    view: &MatchView,
    goal: Vec3,
    objective: bool,
    checked: traps::OwnTrapRoute,
) -> (Option<path::Route>, bool) {
    let DriveTick { me, tactics, time, .. } = tick;
    match checked {
        traps::OwnTrapRoute::Keep(route) => {
            bot.routing.no_ways.release_hold();
            (Some(route), false)
        }
        traps::OwnTrapRoute::NoRoute => {
            bot.routing.no_ways.hold_failed_search(goal, time);
            (None, false)
        }
        traps::OwnTrapRoute::Refused { keeps_contact } => {
            let retry_ms = if keeps_contact { traps::REFUSED_HOLD_MS } else { traps::OWN_TRAP_NO_WAY_MS };
            bot.routing.no_ways.hold(goal, time, retry_ms, HoldWhy::OwnTrap);
            let is_objective = objective
                || view.objective().walk_is_objective(me)
                || bot.playing.assignment.as_ref().is_some_and(|a| {
                    matches!(
                        a.kind,
                        plays::PlayKind::Collect | plays::PlayKind::Raid | plays::PlayKind::Sneak | plays::PlayKind::Station
                    )
                });
            if !keeps_contact
                && !is_objective
                && let Some(from) = tactics.world.grid.locate(me.feet, super::super::unreachable::STAND_M)
            {
                bot.routing.no_ways.unreachable.note_for(goal, tactics.regions_reached(from), time, traps::OWN_TRAP_NO_WAY_MS);
            }
            log::debug!(
                "drive: place {} own-trap route refused to ({:.1}, {:.1}, {:.1}) (keeps_contact={keeps_contact}, objective={is_objective}): per-bot backoff {retry_ms} ms",
                bot.place,
                goal.x,
                goal.y,
                goal.z
            );
            (None, true)
        }
    }
}

/// A planned route with its corners kept where the capsule fits ([`Route::wall_cleared`]).
pub(super) fn door_route(route: Route, _tuning: &Tuning, grid: &mapdata::grid::WalkGrid) -> Route {
    route.wall_cleared(grid)
}

/// A route planned from the floor a stranded body drops to ([`path::stranded_floor`]): the body's own place first.
pub(super) fn stranded_leg(route: Route, feet: Vec3) -> Route {
    bench!(path::stranded::count());
    route.starting_at_stand(feet)
}

/// Where a body's route search starts ([`route_start`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum RouteStart {
    /// The body is on this floor, or near enough over or under it that the route's first leg counts it on the route.
    Floor(NodeId),
    /// The route starts on this floor (none: no floor to start from), and the body's own place goes first
    /// ([`stranded_leg`]): its first leg is the drop off what it stands on.
    Stand(Option<NodeId>),
}

impl RouteStart {
    /// The floor the search starts from.
    pub(super) fn floor(self) -> Option<NodeId> {
        match self {
            Self::Floor(node) => Some(node),
            Self::Stand(node) => node,
        }
    }

    /// Whether the body's own place goes first ([`stranded_leg`]).
    pub(super) fn stands(self) -> bool {
        matches!(self, Self::Stand(_))
    }
}

/// [under its floor] Where the route of a body at `feet` starts, `here` the floor `locate` found for it (up to 1 m over the
/// feet and 2.5 m under them):
/// - on no floor: from the floor it drops to ([`path::stranded_floor`]), its own place first;
/// - over `here` by more than [`path::OFF_ROUTE_HEIGHT_M`] (a prop or a pipe): from `here`, its own place first;
/// - under `here` by more than `below_walk_m` (the motor's `Feel::off_walk_below_m`, default [`path::OFF_WALK_BELOW_M`]:
///   in a hole the grid has no floor in, below the floor beside it): as on no floor, when there is a floor to drop to. A
///   route from `here` has its first leg over the body by more than the motor keeps a body on a walked leg
///   (`Route::progress` with the same `below_walk_m`), so every route would end off at once. Level_07 day 3,
///   (54.6, 24.1, -18.7): a body that fell back from a failed jump up stood 0.91 m under the floor 0.84 m across and
///   3.3 m over the floor of its own column; each route from the floor over it ended off at its first tick, a replan
///   every 0.45 s for 126 s;
/// - else from `here`.
pub(super) fn route_start(grid: &mapdata::grid::WalkGrid, here: Option<NodeId>, feet: Vec3, below_walk_m: f32) -> RouteStart {
    let Some(here) = here else {
        return RouteStart::Stand(path::stranded_floor(grid, feet));
    };
    let up = feet.y - grid.position(here).y;
    if up > path::OFF_ROUTE_HEIGHT_M {
        return RouteStart::Stand(Some(here));
    }
    if -up > below_walk_m
        && let Some(below) = path::stranded_floor(grid, feet)
    {
        return RouteStart::Stand(Some(below));
    }
    RouteStart::Floor(here)
}

/// Immediate `RouteEnd::Off` spin detector: if a route ends `Off` within this age at the same
/// XZ spot (`OFF_SPIN_MOVED_M`) at least `OFF_SPIN_LIMIT` consecutive times, back off planning
/// for one think interval so an unforeseen off-floor stand cannot spin A* at 20 Hz.
pub(super) const OFF_SPIN_AGE_MS: u32 = 150;
const OFF_SPIN_MOVED_M: f32 = 0.25;
const OFF_SPIN_LIMIT: u8 = 2;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct OffSpin(Option<(Vec3, u8)>);

impl OffSpin {
    pub(crate) fn clear(&mut self) {
        self.0 = None;
    }

    pub(super) fn note_walk(&mut self, feet: Vec3, route_age_ms: u32) {
        if let Some((origin, _)) = self.0
            && (route_age_ms > OFF_SPIN_AGE_MS || origin.distance_xz(feet) > OFF_SPIN_MOVED_M)
        {
            self.0 = None;
        }
    }

    pub(super) fn record_off(&mut self, feet: Vec3, route_age_ms: u32) -> bool {
        if route_age_ms > OFF_SPIN_AGE_MS {
            self.0 = None;
            return false;
        }
        let next = match self.0 {
            Some((origin, count)) if origin.distance_xz(feet) <= OFF_SPIN_MOVED_M => {
                (origin, count.saturating_add(1))
            }
            _ => (feet, 1),
        };
        self.0 = Some(next);
        next.1 >= OFF_SPIN_LIMIT
    }
}

/// [shut links] `filter` with the ends the route check judges its trap links by (`RouteFilter::with_trap_ends`): the feet (a
/// stranded body's too) and the goal's floor's point (`traps::own_trap_route_checked` checks the route to its end).
pub(super) fn route_trap_ends(filter: RouteFilter, feet: Vec3, goal: Option<NodeId>, grid: &mapdata::WalkGrid) -> RouteFilter {
    filter.with_trap_ends(feet, goal.map(|goal| grid.position(goal)))
}

/// The hard part of a drive search's filter: the team's traps' (`traps::filter`, but for the body's floor `here`), with the feet and
/// the goal's floor its trap links are judged by ([`route_trap_ends`]).
pub(super) fn drive_hard_filter(
    bot: &Bot,
    landings: Vec<stuck::Shut>,
    here: Option<NodeId>,
    feet: Vec3,
    goal: Option<NodeId>,
    grid: &mapdata::WalkGrid,
) -> RouteFilter {
    route_trap_ends(traps::filter(bot, landings, here), feet, goal, grid)
        .shutting_doors(bot.walking.shut_doors.clone())
        .paying_doors(bot.walking.door_tolls.clone())
}

/// Builds the fallback filter for `unshut`: opens drops/dead links (when `unshut_landings` is `Some`), the links that are too much for
/// the body (unless it `keeps_off` them to the last), and soft `HeldFast` / `dead_walks` shuts while keeping `GiveUp`-shut walk legs closed
/// for their TTL.
pub(super) fn unshut_route_filter(
    bot: &Bot,
    time: u32,
    hard: &RouteFilter,
    keeps_off: Option<Arc<mapdata::regions::ShutWalks>>,
    unshut_landings: Option<Vec<stuck::Shut>>,
    hard_of: impl FnOnce(Vec<stuck::Shut>) -> RouteFilter,
) -> Option<RouteFilter> {
    let give_up_walks = bot.stuck.give_up_shut_walks(time);
    let unshut = match unshut_landings {
        Some(lifted) => Some(hard_of(lifted).shutting_walks(give_up_walks)),
        None => (bot.stuck.has_reopenable_walks(time) || hard.shuts_strenuous_links() && keeps_off.is_none())
            .then(|| hard.clone().shutting_walks(give_up_walks)),
    };
    unshut.map(|unshut| unshut.shutting_strenuous_links(keeps_off))
}

/// Per-tick cache for [`path::Route::progress`] on the current `me.feet`: keyed by
/// `(points_ptr, points_len, length_bits, segment)` and populated whenever `progress` leaves `segment`
/// unchanged (or reaches the last segment), so repeated reads within one drive tick skip rescanning segments.
#[derive(Clone, Copy, Default)]
pub(super) struct RouteProgressCache(Option<(usize, usize, u32, usize, f32, f32)>);

impl RouteProgressCache {
    pub(super) fn of(&mut self, route: &mut path::Route, feet: Vec3) -> (f32, f32) {
        let pts_ptr = route.points().as_ptr() as usize;
        let n_pts = route.points().len();
        let len_bits = route.length().to_bits();
        let prev = route.segment();
        if let Some((ptr, pts, len, seg, walked, off)) = self.0
            && ptr == pts_ptr
            && pts == n_pts
            && len == len_bits
            && seg == prev
        {
            return (walked, off);
        }
        let (walked, off) = route.progress(feet);
        let seg = route.segment();
        let at_end = n_pts < 2 || seg == n_pts - 2;
        if seg == prev || at_end {
            self.0 = Some((pts_ptr, n_pts, len_bits, seg, walked, off));
        }
        (walked, off)
    }
}

/// [C2 riser] The client's walking body is held by a face from 0.76 m up (its complex move test), a sprinting one climbs it
/// (the simple capsule test, 0x7D33D), and the jump's gate has no held-item test (0x2FC230): a route's Walk link up a riser of
/// 0.76-0.80 m (`WalkGait::SprintOrJump`, #1716) is sprinted into when the body may sprint (`sprint_block` none, no leg wound,
/// no crouch, the walk forward), else jumped at its face when it may jump; with neither, nothing is pressed and it is counted
/// (the route's way up is shut for it: a reroute is the next step). Returns the jump's origin when one is to be pressed.
///
/// [A386] The jump is the one the grid flew for the riser (A385 rule (d), [`path::RiserPress`]): a walking press is pressed on the
/// tick whose jump step starts nearest its lead ([`motor::press_due`]), facing the riser's way within [`motor::JUMP_FACING`];
/// a press this body cannot make here (a slow one from a stand, or the sprint jump of a body that may not sprint), or none
/// that lands, is not pressed and is counted. A grid without flown risers keeps the jump at the face ([`RISER_JUMP_M`]).
/// [S6] With the jump, the log's line: the press (at the face, or the flown walking press and its lead: a sprint climb's comes
/// from its walking press, `path::RiserPress::of_climb`) and why the riser is not sprinted into.
///
/// [fix-move, owner-16 row 2] With no sprint and no press this body makes here (none flown, a flown press it cannot make, or no
/// jump now), the riser is refused ([`RiserStep::Refused`]), with the refusal's reasons for the log: the walking body is held at
/// the face for good (the client's step-up, `step_forward_impl` 0x7D33D; the exe at the Vector Laboratory spawn exit held a walk
/// and an aimed walk 40 ticks, owner-16 report 1c), so standing there pressing forward gets nowhere.
///
/// [fix-move S284] A sprint held at the riser's face for [`RISER_LIFT_WAIT_MS`] with the top still over the feet is one the client
/// does not lift ([`RiserFace`]): from then on the riser is played as for a body that may not sprint (its press, or its refusal and
/// a new plan), with the hold as the log's reason. Before, the body pushed at a sprint until the stuck watch backed it off (S284:
/// keys 0x201 for 3.5 s, 0.38 m from a top 1.17 m up; the exe held it there too).
/// Window within which a second in-place `relaid_leg` on the same leg is treated as a repeat loop and refused, ms.
const RELAY_REPEAT_MS: u32 = 5_000;
/// Flat distance tolerance for matching a repeated `relaid_leg` endpoint, metres.
const RELAY_REPEAT_M: f32 = 2.0;

/// Apply an in-place [`path::Route::relaid_leg`] result, refusing repeated relays on the same leg within
/// [`RELAY_REPEAT_MS`] (both ends within [`RELAY_REPEAT_M`] flat) so `FailsAhead`/`FailsUnderBody` cuts or ends
/// the route and replans cleanly without locking out Walk links in `walk_shuts`.
pub(super) fn apply_leg_relay(
    bot: &mut Bot,
    feet: Vec3,
    from: Vec3,
    to: Vec3,
    under_body: bool,
    laid: Option<path::Route>,
    time: u32,
) -> bool {
    let repeat = bot.routing.last_relaid.is_some_and(|(prev_from, prev_to, prev_at)| {
        time.saturating_sub(prev_at) <= RELAY_REPEAT_MS
            && from.distance_xz(prev_from) <= RELAY_REPEAT_M
            && to.distance_xz(prev_to) <= RELAY_REPEAT_M
    });
    match laid {
        Some(_) if repeat => {
            bot.routing.last_relaid = Some((from, to, time));
            path::unverified::relay_none();
            let line = format!(
                "nav: route leg {} -> {} repeat relay refused ({}) at {}",
                super::super::nav_log::at(from),
                super::super::nav_log::at(to),
                if under_body { "the body on it" } else { "ahead" },
                super::super::nav_log::at(feet)
            );
            bot.logs.nav_log.push(super::super::nav_log::Kind::Route, time, line);
            false
        }
        Some(new) => {
            bot.routing.last_relaid = Some((from, to, time));
            path::unverified::relaid(under_body);
            let line = format!(
                "nav: route leg {} -> {} unwalked by the client's walk ({}): laid again from its floors in place ({} points), walked on from {}",
                super::super::nav_log::at(from),
                super::super::nav_log::at(to),
                if under_body { "the body on it" } else { "ahead" },
                new.points().len(),
                super::super::nav_log::at(feet)
            );
            bot.logs.nav_log.push(super::super::nav_log::Kind::Route, time, line);
            if let Some((route, _)) = bot.routing.route.as_mut() {
                *route = new;
            }
            true
        }
        None => {
            path::unverified::relay_none();
            false
        }
    }
}

/// Whether K1 `costed_corridor`'s `room` still routes through all exposed covered regions of `plain`
/// (and covers every waypoint and exposed-span region of `plain`): when true, the coarse region search
/// found no way round the lane, so running the fine-grid whole-route search is futile.
pub(super) fn corridor_keeps_plain_exposure(
    lanes: &threat::LaneMap<'_>,
    plain: &path::Route,
    heights: path::RouteHeight,
    seen: &threat::Exposure,
    room: &[bool],
) -> bool {
    let threat::LaneMap { grid, regions, covered, free } = *lanes;
    let in_lane = |r: u32| covered.region(r) && !free.contains(&r);
    let in_room = |r: u32| room.get(r as usize).copied().unwrap_or(false);
    let mut saw_covered = false;
    for w in plain.points() {
        let r = regions.of(w.node);
        if !in_room(r) {
            return false;
        }
        if in_lane(r) {
            saw_covered = true;
        }
    }
    for &(s0, s1) in &seen.spans {
        let mut s = s0;
        loop {
            if let Some(node) = grid.locate(plain.at(s, heights), 1.5) {
                let r = regions.of(node);
                if !in_room(r) {
                    return false;
                }
                if in_lane(r) {
                    saw_covered = true;
                }
            }
            if s >= s1 {
                break;
            }
            s = (s + 2.0).min(s1);
        }
    }
    saw_covered
}

/// [owner-5] What a drive's search for a route tried again before it found no way (`drive_tick`).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct NoWayRetries {
    /// Searched again through its stuck spots (the filter's soft part).
    pub(crate) stuck_spots: bool,
    /// Searched again with the drops it shut opened (`unstick.drop_shut_last_resort`).
    pub(crate) drop_shuts: bool,
    /// That last search found no way either.
    pub(crate) unshut_proof: bool,
    /// It goes on foot, and searched for no other way.
    pub(crate) on_foot: bool,
    /// [S6] What the body took of the grid's links in its searches.
    pub(crate) reach: mapdata::Reach,
}

/// [owner-5] The log's line for a search that found no way from the floor `ends.0` to the goal `at` (its floor `ends.1`):
/// an end on no floor, else how the last search ended (`path::last_end`), the retries made, and whether the filter refuses
/// either end's floor now (a zone's, or a spawn's side). Made from what the drive already holds: no search, no decision.
pub(crate) fn no_way_line(
    bot: &mut Bot,
    tactics: &Tactics,
    ends: (Option<NodeId>, Option<NodeId>),
    at: Vec3,
    end: Option<path::SearchEnd>,
    retried: NoWayRetries,
    (time, side, objective): (u32, Option<i32>, bool),
) {
    let grid = &tactics.world.grid;
    let verdict = match ends {
        (None, _) => "its start on no floor".to_string(),
        (Some(_), None) => "its goal on no floor near it".to_string(),
        (Some(from), Some(to)) => {
            let mut v = end.map_or("no search ended".to_string(), |e| e.word().to_string());
            if !tactics.allowed(to, time, side, objective) {
                v.push_str("; the goal's floor refused now (a zone or the spawn's side)");
            }
            if !tactics.allowed(from, time, side, objective) {
                v.push_str("; the start's floor refused now");
            }
            if retried.stuck_spots {
                v.push_str("; searched again through its stuck spots");
            }
            if retried.on_foot {
                v.push_str("; it goes on foot: every jump, climb and drop shut");
            }
            // [S6] A body with no sprint: its searches took no sprint link without a walking press.
            if let mapdata::SprintReach::Cannot { max_rise } = retried.reach.sprint {
                v.push_str("; planned with no sprint (a carrier): sprint links by their walking press only");
                if let Some(rise) = max_rise {
                    v.push_str(&format!(", no jump above {rise:.3} m"));
                }
            }
            // [S6] A body whose falls are known: its searches closed the drops that kill it.
            if let mapdata::FallRoom::Survives(body) = retried.reach.fall {
                v.push_str(&format!("; drops whose fall empties its pain pool ({:.2}) closed", body.pain));
            }
            if retried.drop_shuts {
                v.push_str(if retried.unshut_proof { "; none with its shut drops open either" } else { "; its shut drops open searched" });
            }
            v
        }
    };
    let from = ends.0.map(|n| grid.position(n));
    // [A389] A goal or start near a floor `held_floors` took (no standing body stays there): the way may be one the rule cut.
    let mut verdict = verdict;
    for (what, p) in [("goal", Some(at)), ("start", from)] {
        if let Some(q) = p.and_then(|p| grid.held_taken_near(p, 1.0, 1.5)) {
            verdict.push_str(&format!("; its {what} near a floor held_floors took at {}", super::super::nav_log::at(q)));
        }
    }
    let key = super::super::nav_log::key(("route", (at.x * 2.0) as i32, (at.z * 2.0) as i32, (at.y * 2.0) as i32, verdict.clone()));
    bot.logs.nav_log.push_once(super::super::nav_log::Kind::Route, key, time, super::super::nav_log::route_line(from, at, &verdict));
}
