//! The check of a search's route against the team's own traps ([`own_trap_route_checked`]): kept, cut short, replaced by a step out of a
//! disc, or refused.

use mapdata::{Vec3, WalkGrid};

use super::super::Bot;
use super::super::trap_clear::{
    CLEAR_SLACK_M, INSIDE_FLOOR_M, OTHER_FLOOR_M, OWN_TRAP_CONTACT_M, clearance_for, clearance_leaving, clearance_need,
    off_route_m,
};
use super::super::trap_know::TrapField;
use super::tally;
use super::keep_off::{FALLBACK_REACH_M, FIELD_M};
#[cfg(test)]
use super::counts::{keep_off_counts, own_trap_counts};

/// [#2081] The one clearance from the team's own known traps, metres: the searches' shut discs (`TrapTuning::keep_off`'s
/// `hard_m` default), their check of the route they return ([`own_trap_route`]), [`keep_off`]'s check of the route ahead and the
/// fight's side step ([`step_keeps_clear`]) all read it, through the field's own reach ([`TrapField::reach`]), so a route the search
/// gives is never one `keep_off` drops. The contact [`OWN_TRAP_CONTACT_M`] + the walk's tolerance [`WALK_P90_M`]; the motor's
/// guard ([`own_trap_guard`]) holds the rest. (1.14 m, the contact + the tight walk's P90, was tried and dropped: the bench's
/// refusals at 1.47 m, 16 plain matches, showed 2 ways of 18 cases that 1.14 m would have let through, while 1.14 m left the guard
/// less room than the bodies' own errors, 4 placer catches in 16 matches.)
pub const OWN_TRAP_CLEAR_M: f32 = OWN_TRAP_CONTACT_M + WALK_P90_M;

/// [#2081] The feet off the route of the bots walking one, P90, metres: 261,076 samples (farming-camper cell seed 5, tip dab73194;
/// median 0.25, p95 1.25).
pub const WALK_P90_M: f32 = 0.80;

/// [#2081] Whether the polyline `points`, walked from `from`, keeps `reach` from every disc of `discs` on its floor: never nearer
/// than `reach`; when `from` is already nearer (a body inside a disc, as a placer by its fresh trap), never more than a floor of
/// the walk grid (`mapdata::CELL` 0.25 m: the feet's own floor may lie that much nearer) nearer than `from`, and never under
/// [`INSIDE_FLOOR_M`]: it walks out or round, never in (the searches' floors inside a disc are opened only farther than the feet,
/// [`keep_off_open`]). The one rule of the search's check, keep_off and the side step.
pub fn keeps_clear(points: &[Vec3], discs: &[Vec3], from: Vec3, reach: f32) -> bool {
    route_keeps_clear(points, discs, from, None, reach)
}

/// [bot traps] Whether every leg of `points` that [`route_keeps_clear`] refuses (walked from `from` to `goal`, at `reach`) joins a
/// disc's floor to another: one end within [`OTHER_FLOOR_M`] of the trap's height, the other not (a climb or a drop beside it).
/// The search's field shuts a floor by its own height, so such a leg's far end is open to it while the leg is refused here; a
/// leg on the trap's own floor is one the field would have kept off. False when nothing is refused.
fn refused_legs_cross_floors(points: &[Vec3], discs: &[Vec3], from: Vec3, goal: Vec3, reach: f32) -> bool {
    let mut refused = false;
    for disc in discs {
        let need = clearance_leaving(from.distance_xz(*disc), reach).min(clearance_for(goal.distance_xz(*disc), reach));
        let near = |p: Vec3| (p.y - disc.y).abs() < OTHER_FLOOR_M;
        for leg in points.windows(2) {
            if (near(leg[0]) || near(leg[1])) && off_route_m(leg, *disc) < need {
                if near(leg[0]) && near(leg[1]) {
                    return false;
                }
                refused = true;
            }
        }
    }
    refused
}

/// [#2081] [`keeps_clear`] for a route to `goal`: its end is held to the same rule as its start, so a goal inside a disc (a guard's
/// spot by the trap it put down there, 1.2-1.4 m off on the bench) is reached, never nearer than a floor short of it nor under
/// [`INSIDE_FLOOR_M`]. A step (no goal) keeps the start's rule alone: it never steps in.
pub fn route_keeps_clear(points: &[Vec3], discs: &[Vec3], from: Vec3, goal: Option<Vec3>, reach: f32) -> bool {
    discs.iter().all(|disc| {
        let need = clearance_need(*disc, Some(from), goal, reach);
        let near = |p: Vec3| (p.y - disc.y).abs() < OTHER_FLOOR_M;
        match points {
            [] => true,
            [one] => !near(*one) || one.distance_xz(*disc) >= need,
            _ => points.windows(2).all(|leg| (!near(leg[0]) && !near(leg[1])) || off_route_m(leg, *disc) >= need),
        }
    })
}

/// The polyline of `route` from its progress at `feet`, `ahead` metres of it (all of it with `f32::MAX`): the point there, the
/// route's own waypoints after it, and the point `ahead` on. Its legs are the route's legs, each at its own floor's height (points
/// sampled along it would join two legs of different floors: a jump above a trap read as a pass on its floor).
pub(super) fn route_points(route: &super::super::path::Route, feet: Vec3, ahead: f32) -> Vec<Vec3> {
    // A copy: the motor's own progress along the route is not touched.
    let mut copy = route.clone();
    let (s, _) = copy.progress(feet);
    let end = (s + ahead).min(route.length());
    let mut points = vec![route.point_at(s)];
    let mut along = 0.0;
    for pair in route.points().windows(2) {
        along += pair[0].at.distance_xz(pair[1].at);
        if along > s && along < end {
            points.push(pair[1].at);
        }
    }
    points.push(route.point_at(end));
    points
}

/// [#2081] How far past the clearance a step out of an own trap's disc goes, metres: a body's drift off its route, median 0.25 m
/// ([`OWN_TRAP_CLEAR_M`]'s walk sample), rounded up to the grid's floors (`mapdata::CELL` 0.25 m) and their slack.
const STEP_OUT_PAST_M: f32 = 0.3;

/// Per-bot backoff duration, ms, after a found route is refused by an own trap without qualifying
/// for fallback acceptance at the guard's contact. Stops 550 ms whole-grid A* replan spins without
/// blacklisting the goal team-wide.
pub const OWN_TRAP_NO_WAY_MS: u32 = 2_500;

/// Outcome of checking a search's route against the team's own traps ([`own_trap_route_checked`]).
pub(in crate::v026g::bots) enum OwnTrapRoute {
    /// The search produced no route to check.
    NoRoute,
    /// A route cleared the own-trap check (kept as-is, cut short, accepted at contact, or replaced by a step out).
    Keep(super::super::path::Route),
    /// A found route was refused by an own trap.
    Refused {
        /// Whether the route still clears the guard's contact ([`FALLBACK_REACH_M`]) on a plain check
        /// (`within.is_none()`), so it can be accepted after [`REFUSED_HOLD_MS`].
        keeps_contact: bool,
    },
}

impl OwnTrapRoute {
    pub(in crate::v026g::bots) fn from_plain(route: Option<super::super::path::Route>) -> Self {
        match route {
            Some(route) => Self::Keep(route),
            None => Self::NoRoute,
        }
    }

    pub(in crate::v026g::bots) fn into_route(self) -> Option<super::super::path::Route> {
        match self {
            Self::Keep(route) => Some(route),
            Self::NoRoute | Self::Refused { .. } => None,
        }
    }
}

/// [#2081] The route a search gave `bot`, if it keeps the clearance from its team's own traps ([`keeps_clear`] over all of it);
/// else none, with a note: the search's way is never one [`keep_off`] would drop at the next think. A body inside a disc whose
/// way is refused steps straight out of it first ([`step_out`]), as a player steps off his own trap, and searches from there.
pub(in crate::v026g::bots) fn own_trap_route(
    bot: &mut Bot,
    feet: Vec3,
    route: Option<super::super::path::Route>,
    now: u32,
    tactics: &super::super::tactics::Tactics,
    objective: bool,
) -> Option<super::super::path::Route> {
    own_trap_route_within(bot, feet, route, now, tactics, objective, None)
}

/// [#2081] [`own_trap_route`] for a route the contact-only fallback search gave (`within` [`FALLBACK_REACH_M`]): held to that reach.
pub(in crate::v026g::bots) fn own_trap_route_within(
    bot: &mut Bot,
    feet: Vec3,
    route: Option<super::super::path::Route>,
    now: u32,
    tactics: &super::super::tactics::Tactics,
    objective: bool,
    within: Option<f32>,
) -> Option<super::super::path::Route> {
    own_trap_route_checked(bot, feet, route, now, tactics, objective, within).into_route()
}

/// Like [`own_trap_route_within`], distinguishing a search that produced no route from a found route
/// refused by an own trap so the caller can apply per-bot refusal backoff without team-wide blacklisting.
pub(in crate::v026g::bots) fn own_trap_route_checked(
    bot: &mut Bot,
    feet: Vec3,
    route: Option<super::super::path::Route>,
    now: u32,
    tactics: &super::super::tactics::Tactics,
    objective: bool,
    within: Option<f32>,
) -> OwnTrapRoute {
    let Some(route) = route else {
        return OwnTrapRoute::NoRoute;
    };
    let field = bot.features.traps.field.clone();
    let reach = within.unwrap_or(field.reach().max(FIELD_M));
    if field.is_empty() || route_keeps_clear(&route_points(&route, feet, f32::MAX), field.discs(), feet, Some(route.end()), reach) {
        bot.features.traps.refusing.retain(|r| !r.is_to(route.end()));
        return OwnTrapRoute::Keep(route);
    }
    #[cfg(test)]
    keep_off_counts::count(keep_off_counts::REFUSED);
    #[cfg(test)]
    {
        let points = route_points(&route, feet, f32::MAX);
        let end = route.point_at(route.length());
        // The disc the rule refuses the route by (the first that fails it), not the nearest across the ground over all.
        let (disc, pass) = field
            .discs()
            .iter()
            .find(|d| !route_keeps_clear(&points, std::slice::from_ref(*d), feet, Some(route.end()), reach))
            .map(|d| (*d, off_route_m(&points, *d)))
            .unwrap_or((feet, f32::MAX));
        // The leg of the checked polyline the rule refuses (an end within `OTHER_FLOOR_M` of the trap's height, nearer than the
        // clearance it needs): its pass, its ends' heights against the trap's, and that clearance.
        let need = clearance_leaving(feet.distance_xz(disc), reach).min(clearance_for(route.end().distance_xz(disc), reach));
        let near = |p: Vec3| (p.y - disc.y).abs() < OTHER_FLOOR_M;
        let leg = points
            .windows(2)
            .find(|w| (near(w[0]) || near(w[1])) && off_route_m(w, disc) < need)
            .map_or("-".to_string(), |w| {
                format!(
                    "refused leg ({:.1}, {:.1}, {:.1})->({:.1}, {:.1}, {:.1}) passes {:.2} m, ends y {:+.2}/{:+.2} from the trap, needs {need:.2} m",
                    w[0].x, w[0].y, w[0].z, w[1].x, w[1].y, w[1].z,
                    off_route_m(w, disc),
                    w[0].y - disc.y,
                    w[1].y - disc.y
                )
            });
        eprintln!(
            "  own trap route refused: t {now} place {} play {:?} start {:.2} m end {:.2} m nearest pass {pass:.2} m length {:.1} at ({:.1}, {:.1}, {:.1}); {leg}",
            bot.place,
            bot.playing.assignment.as_ref().map(|a| a.kind),
            feet.distance_xz(disc),
            end.distance_xz(disc),
            route.length(),
            disc.x,
            disc.y,
            disc.z
        );
    }
    // [bot traps] A route the search gave whose every leg nearer than the clearance joins the trap's floor to another
    // ([`refused_legs_cross_floors`]: the search's field shuts floors by their own height, so it let the far end's floors through
    // and a search again gives the same way), and that keeps the guard's contact ([`FALLBACK_REACH_M`]), is taken at that
    // contact, as the fallback search's way is (marked as the fallback's when it is set, `Bot::set_route`). The bench's tdm-m7-s2 at d2993ba6d: 4 bots refused the one climb
    // out of a low spot (1.21 m from a team trap) 285 times; batt-m7-s2: a drop to a battery 1.34 m from one, 31 times.
    // Since the searches keep off the off-mesh links the field's discs shut (`TrapField::links`), such a leg reaches here only as a
    // walk or climb link, or as a link of a disc whose reach holds the route's start or goal (`TrapLinks::for_ends` leaves those
    // open, the check's clearance being less there).
    let points = route_points(&route, feet, f32::MAX);
    let keeps_contact = route_keeps_clear(&points, field.discs(), feet, Some(route.end()), FALLBACK_REACH_M);
    if within.is_none()
        && refused_legs_cross_floors(&points, field.discs(), feet, route.end(), reach)
        && keeps_contact
    {
        let pass = field.discs().iter().map(|d| off_route_m(&points, *d)).fold(f32::INFINITY, f32::min);
        own_trap_note(
            bot,
            now,
            format!(
                "a route of {:.1} m taken at the guard's contact ({FALLBACK_REACH_M:.2} m): the search gave no way at {reach:.2} m; it passes an own trap {pass:.2} m off",
                route.length()
            ),
        );
        bot.features.traps.taken_at_contact = Some(now);
        bot.features.traps.refusing.retain(|r| !r.is_to(route.end()));
        return OwnTrapRoute::Keep(route);
    }
    let out = step_out(&field, feet, |to| tactics.clear_step_for(feet, to, now, bot.side, objective), &tactics.world.grid);
    // [bot traps] (a) A way ending where no way may ever end, inside an own trap's inside floor ([`goal_in_disc`]): cut short
    // where it is [`CUT_SHORT_M`] from the trap ([`cut_short`]), as near the goal as the rule lets a way end (a carrier puts its
    // battery in from 2 m, `plays/collect.rs`), if the cut way keeps the clearance; else the goal itself is refused, for the plays
    // (`Bot::no_ways`, read by the commander's shut-goal test and the carrier's wait for a way home), so the play picks another
    // stand or way instead of the same goal at every retry. A body inside a disc still steps out first.
    if let Some((disc, at)) = goal_in_disc(field.discs(), route.end()) {
        let end = route.end();
        if let Some(cut) = cut_short(&route, field.discs(), &tactics.world.grid) {
            let cut_points = route_points(&cut, feet, f32::MAX);
            let clear_at_reach = route_keeps_clear(&cut_points, field.discs(), feet, Some(cut.end()), reach);
            let clear_at_contact = !clear_at_reach
                && within.is_none()
                && route_keeps_clear(&cut_points, field.discs(), feet, Some(cut.end()), FALLBACK_REACH_M);
            if clear_at_reach || clear_at_contact {
                let off = cut.end().distance_xz(disc);
                own_trap_decision_note(
                    bot,
                    now,
                    format!(
                        "a goal {at:.2} m from an own trap at ({:.1}, {:.1}, {:.1}): its way cut {:.2} m short, ending {off:.2} m from the trap, {:+.2} m over it{}",
                        disc.x,
                        disc.y,
                        disc.z,
                        route.length() - cut.length(),
                        cut.end().y - disc.y,
                        if clear_at_contact { " (at contact reach)" } else { "" },
                    ),
                );
                if clear_at_contact {
                    bot.features.traps.taken_at_contact = Some(now);
                }
                bot.features.traps.refusing.retain(|r| !r.is_to(end));
                return OwnTrapRoute::Keep(cut);
            }
        }
        own_trap_decision_note(
            bot,
            now,
            format!(
                "a goal {at:.2} m from an own trap at ({:.1}, {:.1}, {:.1}) (inside its floor {INSIDE_FLOOR_M:.2} m): refused as a goal",
                disc.x, disc.y, disc.z
            ),
        );
        bot.routing.no_ways.prove_no_way(end, now);
        bot.features.traps.refusing.retain(|r| !r.is_to(end));
        return match out {
            Some(step) => OwnTrapRoute::Keep(step),
            None => OwnTrapRoute::Refused { keeps_contact: false },
        };
    }
    // [bot traps] (b) The same way refused for [`REFUSED_HOLD_MS`] with no step out (the body is outside every disc, or no step
    // leads out): taken at the guard's contact when it keeps that reach, as the floor crossing above is. Its legs on a trap's floor
    // then pass at least `FALLBACK_REACH_M` - `CLEAR_SLACK_M` = 0.85 m from the trap (`clearance_for` at that reach; a body
    // already nearer keeps its own distance), past the contact 0.67 m ([`OWN_TRAP_CONTACT_M`]) and the foot's trigger 0.6 m
    // ([`TRIGGER_M`]); the motor's guard ([`own_trap_guard`]) holds every tick's keys off the contact as on any fallback route.
    let run = refused_run(&mut bot.features.traps.refusing, route.end(), now);
    let held_ms = now.saturating_sub(run.since);
    if within.is_none()
        && out.is_none()
        && held_ms >= REFUSED_HOLD_MS
        && keeps_contact
    {
        let pass = field.discs().iter().map(|d| off_route_m(&points, *d)).fold(f32::INFINITY, f32::min);
        own_trap_decision_note(
            bot,
            now,
            format!(
                "a way refused for {held_ms} ms taken at the guard's contact ({FALLBACK_REACH_M:.2} m): a route of {:.1} m passing an own trap {pass:.2} m off, no step out",
                route.length()
            ),
        );
        bot.features.traps.taken_at_contact = Some(now);
        bot.features.traps.refusing.retain(|r| !r.is_to(route.end()));
        return OwnTrapRoute::Keep(route);
    }
    own_trap_note(bot, now, format!("a route of {:.1} m refused: it passes an own trap nearer than {reach:.2} m", route.length()));
    if let Some(step) = out {
        own_trap_note(bot, now, "a step out of an own trap's disc instead".to_string());
        return OwnTrapRoute::Keep(step);
    }
    OwnTrapRoute::Refused { keeps_contact: within.is_none() && keeps_contact }
}

/// [bot traps] A way the route check keeps refusing: its end, its first refusal and its last ([`BotState::refusing`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RefusedWay {
    pub end: Vec3,
    pub since: u32,
    pub last: u32,
}

impl RefusedWay {
    /// Whether this run is of the way to `end`: its end within a replan's move (`drive::REPLAN_MOVED_M`) and on its floor.
    pub(super) fn is_to(&self, end: Vec3) -> bool {
        self.end.distance_xz(end) <= super::super::drive::REPLAN_MOVED_M && (self.end.y - end.y).abs() < OTHER_FLOOR_M
    }
}

/// [bot traps] A run of refusals not refused again for this long is over, milliseconds: six searches at the no-way retry
/// (`search::NO_WAY_RETRY_MS`). Each goal keeps its own run: the bench's v117 batt-m7-s8 fix arm had a bot's two goals' ways
/// refused in turns, 50 ms apart, every 0.55 s.
const REFUSED_GONE_MS: u32 = 3_000;

/// [bot traps] The most runs of refusals a bot keeps (the oldest goes first).
const REFUSED_RUNS: usize = 4;

/// [bot traps] The run of refusals of the way to `end` at `now` in `runs` (a new one when none is), the stale ones gone.
fn refused_run(runs: &mut Vec<RefusedWay>, end: Vec3, now: u32) -> RefusedWay {
    runs.retain(|r| now.saturating_sub(r.last) < REFUSED_GONE_MS);
    if let Some(r) = runs.iter_mut().find(|r| r.is_to(end)) {
        r.last = now;
        return *r;
    }
    if runs.len() >= REFUSED_RUNS {
        runs.remove(0);
    }
    let run = RefusedWay { end, since: now, last: now };
    runs.push(run);
    run
}

/// [bot traps] How long the route check refuses one way, with no step out, before it takes the way at the guard's contact when
/// the way keeps that ([`FALLBACK_REACH_M`]), milliseconds: three searches at the no-way retry (`search::NO_WAY_RETRY_MS`, 500 ms).
/// The bench's v117 batt-m7-s8 (a7e1f5ba6): a bot 2.99 m from the trap it had just put down, its every way out passing it 1.35 m
/// off (the clearance 1.42 m), refused 100 times and stood 50 s.
pub const REFUSED_HOLD_MS: u32 = 1_500;

/// Whether `at` lies within `radius_m` (flat, on the same floor) of any standing own trap in `discs`.
pub fn near_own_trap(discs: &[Vec3], at: Vec3, radius_m: f32) -> bool {
    discs
        .iter()
        .any(|d| (d.y - at.y).abs() < OTHER_FLOOR_M && d.distance_xz(at) < radius_m)
}

/// [bot traps] The own trap on `end`'s floor that a way to `end` can never end clear of: `end` nearer to it than [`INSIDE_FLOOR_M`],
/// the least [`clearance_for`] asks of a goal at any reach from the guard's contact ([`FALLBACK_REACH_M`]) to the clearance. Its
/// distance with it. The bench's v117 batt-m7-s7 (a7e1f5ba6): a carrier's way home ending 0.61 m from a team trap, inside its
/// contact ([`OWN_TRAP_CONTACT_M`]), refused 150 times over 76 s.
pub(super) fn goal_in_disc(discs: &[Vec3], end: Vec3) -> Option<(Vec3, f32)> {
    discs
        .iter()
        .filter(|d| (d.y - end.y).abs() < OTHER_FLOOR_M)
        .map(|d| (*d, d.distance_xz(end)))
        .filter(|&(_, at)| at < INSIDE_FLOOR_M)
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// [bot traps] Where a way to a goal inside an own trap's inside floor is cut, metres from the trap: the inside floor
/// [`INSIDE_FLOOR_M`] and the clearance test's slack ([`CLEAR_SLACK_M`]), so the cut end itself passes [`clearance_for`].
pub const CUT_SHORT_M: f32 = INSIDE_FLOOR_M + CLEAR_SLACK_M;

/// [bot traps] The most a way is cut short of its goal ([`cut_short`]), metres: a carrier puts its battery in from within its
/// reach and 0.5 m (2.0 m, `plays/collect.rs` `reach_m`), so a cut end no farther than this from the goal still lets it.
const CUT_MAX_M: f32 = 1.5;

/// [bot traps] The step along a way [`cut_short`] walks back from its end, metres.
pub(super) const CUT_STEP_M: f32 = 0.05;

/// [bot traps] `route` cut at its last point within [`CUT_MAX_M`] of its end that is [`CUT_SHORT_M`] or more from every own
/// trap of `discs` on that point's floor and where it may end ([`super::path::Route::cut_at`]: one of its waypoints, or a point
/// of a flat leg on a floor of its height); none when there is none. The bench's v117 batt-m7-s7 fix arm: the way home's last
/// leg a drop of 1.73 m onto the trap's floor, where a cut inside the leg ended in the air.
fn cut_short(route: &super::super::path::Route, discs: &[Vec3], grid: &WalkGrid) -> Option<super::super::path::Route> {
    let length = route.length();
    let clear = |p: Vec3| discs.iter().all(|d| (d.y - p.y).abs() >= OTHER_FLOOR_M || d.distance_xz(p) >= CUT_SHORT_M);
    let mut along = Vec::with_capacity(route.points().len());
    let mut s = 0.0;
    for (k, point) in route.points().iter().enumerate() {
        if k > 0 {
            s += route.points()[k - 1].at.distance_xz(point.at);
        }
        along.push(s);
    }
    let samples = (1..=(CUT_MAX_M / CUT_STEP_M) as usize).map(|k| length - k as f32 * CUT_STEP_M);
    let mut at: Vec<f32> = samples.chain(along.into_iter().filter(|&a| a < length && a >= length - CUT_MAX_M)).filter(|&s| s > 0.0).collect();
    at.sort_by(|a, b| b.total_cmp(a));
    at.into_iter().filter(|&s| clear(route.point_at(s))).find_map(|s| {
        let p = route.point_at(s);
        let node = grid.locate(p, 1.5).filter(|&n| (grid.position(n).y - p.y).abs() < super::super::path::CUT_FLAT_M);
        route.cut_at(s, node)
    })
}

/// The ways a step out of a disc tries, degrees off straight away from the trap, in order.
const STEP_OUT_TURNS_DEG: [f32; 5] = [0.0, 30.0, -30.0, 60.0, -60.0];

/// [#2081] From inside the disc of the own trap of `field` nearest `feet`, a straight step out to `OWN_TRAP_CLEAR_M` +
/// [`STEP_OUT_PAST_M`] from it: straight away, else 30 or 60 degrees off that ([`STEP_OUT_TURNS_DEG`]), the first whose end is a
/// floor of the feet's level, whose ground is clear for a step (`clear`) and which keeps the clearance from every disc. A two-point
/// route; none outside every disc or with no way out.
pub(super) fn step_out(field: &TrapField, feet: Vec3, clear: impl Fn(Vec3) -> bool, grid: &WalkGrid) -> Option<super::super::path::Route> {
    use super::super::path::{Route, Waypoint};
    let reach = field.reach().max(FIELD_M);
    let disc = field
        .discs()
        .iter()
        .filter(|d| d.distance_xz(feet) < reach && (d.y - feet.y).abs() < OTHER_FLOOR_M)
        .min_by(|a, b| a.distance_xz(feet).total_cmp(&b.distance_xz(feet)))?;
    let away = (feet.z - disc.z).atan2(feet.x - disc.x);
    let min_step = super::super::tactics::ARRIVE_M + 0.15;
    let out_r = (reach + STEP_OUT_PAST_M).max(disc.distance_xz(feet) + min_step);
    let from = grid.locate(feet, 1.5)?;
    let point = |at: Vec3, node| Waypoint { at, node, jump: None, low: false };
    STEP_OUT_TURNS_DEG.iter().find_map(|turn| {
        let a = away + turn.to_radians();
        let want = Vec3::new(disc.x + a.cos() * out_r, feet.y, disc.z + a.sin() * out_r);
        let to = grid.locate(want, 0.6)?;
        let end = grid.position(to);
        ((end.y - feet.y).abs() < 1.0
            && end.distance_xz(feet) > super::super::tactics::ARRIVE_M + 0.05
            && clear(end)
            && keeps_clear(&[feet, end], field.discs(), feet, reach))
            .then(|| Route::new(vec![point(feet, from), point(end, to)]))
    })
}

/// [#2081] A note of a refusal or a re-route for an own trap, at most one a second a bot (a side step is asked every tick); the
/// bench counts every one.
pub(in crate::v026g::bots) fn own_trap_note(bot: &mut Bot, now: u32, what: String) {
    #[cfg(test)]
    own_trap_counts::count(&what);
    if bot.features.traps.own_trap_noted.is_some_and(|t| now < t.saturating_add(1_000)) {
        return;
    }
    bot.features.traps.own_trap_noted = Some(now);
    bot.features.traps.notes.push((now, format!("{}own trap: {what}", tally::PREFIX)));
}

/// [bot traps] [`own_trap_note`] for a decision the trace must always show (a goal refused in a disc, a held refusal taken at the
/// contact): never held back by the note a second; it starts that second's hold for the others.
fn own_trap_decision_note(bot: &mut Bot, now: u32, what: String) {
    bot.features.traps.own_trap_noted = None;
    own_trap_note(bot, now, what);
}
