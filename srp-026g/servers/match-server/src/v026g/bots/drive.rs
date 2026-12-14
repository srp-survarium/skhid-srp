mod apart_step;
mod arrival;
mod carrier_keep;
mod ctx;
mod fight_legs;
mod goal_step;
mod grenade_avoid;
mod jump_keys;
mod key_guards;
mod leg_check;
mod look;
mod motor_keys;
mod pocket_escape;
mod queue;
mod reflex_keys;
mod reflex_tick;
mod route_due;
mod route_search;
mod route_walk;
mod stance;
mod strafe_step;
mod trap_habit;
mod unstick;
mod walk_pace;
mod zone_exit;
mod zone_run;

use std::ops::ControlFlow;

use super::pitch::Pitch;
use super::reflex::{Legs, LegsWhy};
use super::hazards::ZoneSet;
use super::tactics::StepOutPick;
use super::{
    Arc, Bot, Decision, EscapeWhy, Go, Intent, JumpBy, Look, MatchView, NO_WAY_RETRY_MS, NodeId, Pace,
    Pending, PlaceView, PlayKind, Pose, Route, RouteEnd, RouteFilter, RoutePress, Searching, Stuck, Tactics, Tuning,
    Vec3, Walked, apart, body, carrier_strike, contact, crossing, escape, grenade_threat, jump_carry, key, kin, know,
    lane_draw, long_kept, motor, pace, path, plays, reflex, stuck, tactics, threat, trap_react, traps, view_schedule,
};
#[cfg(test)]
use super::{UnstickKind, arc, search, smoke, team, view, why};

/// The own eye is led at most this far past its last decided tick
/// (`CombatTuning::lead_own`): a tick, or two after a skipped one.
pub(super) const LEAD_OWN_MOST_MS: u32 = 100;

/// A body farther than this off its route plans again, metres.
pub(super) const OFF_ROUTE_M: f32 = 3.0;

/// A goal that moved this much is planned to again, metres.
pub(super) const REPLAN_MOVED_M: f32 = 2.0;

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

/// [T2b] The bench's counts of the failed route jumps whose route ended on the landing: the goal on it too (given up as no way), and
/// the goal elsewhere (a route ending short of its goal; T2 gave those goals up before T2b).
#[cfg(test)]
pub mod failed_landing_counts {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    pub fn end_on_landing(goal_on_landing: bool) {
        COUNTS[usize::from(!goal_on_landing)].fetch_add(1, Ordering::Relaxed);
    }

    pub fn counts() -> [u64; 2] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// [N1b] The bench's counts of N1's holds (all matches of the run): the holds begun (the reckoning in its own flight), the ticks
/// held, and the ticks a search went ahead with only the kept controller reading the body in the air (N1 held those before).
#[cfg(test)]
pub mod in_flight_counts {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

    /// A hold begun.
    pub fn hold() {
        COUNTS[0].fetch_add(1, Ordering::Relaxed);
    }

    /// A tick held.
    pub fn held_tick() {
        COUNTS[1].fetch_add(1, Ordering::Relaxed);
    }

    /// A tick searched with only the kept controller airborne.
    pub fn kept_only() {
        COUNTS[2].fetch_add(1, Ordering::Relaxed);
    }

    pub fn counts() -> [u64; 3] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// A world that puts the body this far from its reckoning plans again.
pub(super) const REPLAN_ERROR_M: f32 = 2.0;

/// The reflex's side step is taken only with a clear walk this far that
/// side, metres (no step off a ledge or into a wall).
pub(super) const STRAFE_CLEAR_M: f32 = 1.5;

/// [S6] What the body takes of the grid's links: a carrier's body, which the client gives no sprint (A331), takes a sprint
/// link only by its walking press and no jump link above its standing jump (`motor.carrier_jump_m`).
///
/// [refusal reach] So does a body while a sprint link's refusal lasts ([A386] `Stuck::refused_jump`, `ShutKind::Refused`):
/// the client gives it no sprint now, so the route planned again from the refused take-off keeps off every link that needs
/// one, not the refused landing alone. School's up gap (19.70, 16.08, 64.47): with the sprint reach the plan went on to the
/// plain 1.25 m jump 2 m aside, which needs the sprint as well, and the body stood at it 6-8 s before it walked round.
fn body_reach(bot: &Bot, me: &PlaceView, time: u32) -> mapdata::Reach {
    let refused = bot.stuck.shut_landings(time).any(|shut| shut.kind == super::stuck::ShutKind::Refused);
    let sprint = if me.carrying.is_some() || refused {
        mapdata::SprintReach::Cannot { max_rise: Some(f32::from(bot.motor.feel.carrier_jump_m)) }
    } else {
        mapdata::SprintReach::Can
    };
    // [S6] The falls it survives: its pain pool in the latest world, its fall-damage scale, nothing that may lower the hit.
    let fall = match (bot.features.stock.pools, bot.hits.fall_scale) {
        (Some(pools), Some(fall_scale)) => {
            // [S6] A walk-off's second hurting landing adds its pain unless a drug may give pain back meanwhile
            // (`mapdata::SecondLanding`).
            let second = if super::plays::heal::pain_course_may_run(&bot.features.stock.pantry, time) {
                mapdata::SecondLanding::HardestOnly
            } else {
                mapdata::SecondLanding::Adds
            };
            let body = mapdata::FallBody { pain: pools.pain, fall_scale, jumps: super::jump_arc::jump_ends(), second };
            match bot.hits.fall_save {
                super::FallSave::Nothing => mapdata::FallRoom::Survives(body),
                super::FallSave::Unread | super::FallSave::SecondChance => mapdata::FallRoom::Any,
            }
        }
        _ => mapdata::FallRoom::Any,
    };
    mapdata::Reach { sprint, fall }
}

/// [dead drops kept] The log's line for each of the match's dead drops a search from `feet` keeps shut that A251's lift took
/// out before (`Stuck::dead_drops_kept_from`): once per drop and bot.
fn log_dead_drops_kept(bot: &mut Bot, feet: Vec3, time: u32, from_top: bool) {
    let kept: Vec<stuck::Shut> = bot.stuck.dead_drops_kept_from(time, feet, from_top).collect();
    for shut in kept {
        let at = shut.landing;
        let line = format!(
            "{}dead drop kept shut: the match's dead Drop landing ({:.1}, {:.1}, {:.1}), feet ({:.1}, {:.1}, {:.1}) {:.2} m over it: the from-top lift is for the body's own drops",
            super::nav_log::PREFIX,
            at.x,
            at.y,
            at.z,
            feet.x,
            feet.y,
            feet.z,
            feet.y - at.y
        );
        let key = super::nav_log::key(("dead drop kept", at.x.to_bits(), at.y.to_bits(), at.z.to_bits()));
        bot.logs.nav_log.push_once(super::nav_log::Kind::Route, key, time, line);
    }
}

/// [S6] The log's line for each drop this bot's searches closed as lethal since the last take ([`mapdata::take_falls_closed`]):
/// once per drop and pool.
fn log_falls_closed(bot: &mut Bot, grid: &mapdata::WalkGrid, time: u32) {
    for closed in mapdata::take_falls_closed() {
        let line = super::nav_log::fall_closed_line(grid, &closed);
        bot.logs.nav_log.push_once(super::nav_log::Kind::Route, super::nav_log::fall_closed_key(&closed), time, line);
    }
}

/// [A331] The keys a bot sends while it carries a battery: no SPRINT (a carrier cannot sprint). Others as they are.
fn carrier_keys(keys: u32, carrying: bool) -> u32 {
    if carrying { keys & !key::SPRINT } else { keys }
}

/// Why the client takes no sprint jump now, as far as the bot knows (`base_player::can_sprint` and the stagger, the
/// sprint-jump RE §1.4 and §1.8): the keys it sent in the tick before (aiming, firing or throwing), a reload on, a hit
/// within [`motor::STAGGER_SPRINT_MS`], the reckoned bar in its low state, a battery carried.
fn sprint_block(bot: &Bot, me: &PlaceView, time: u32, stamina_on: bool) -> Option<motor::SprintBlock> {
    let sent = bot.keying.sent_keys;
    if me.carrying.is_some() {
        Some(motor::SprintBlock::Carrying)
    } else if sent & key::AIM != 0 {
        Some(motor::SprintBlock::Aiming)
    } else if sent & (key::FIRE | key::GRENADE) != 0 {
        Some(motor::SprintBlock::Busy)
    } else if bot.reflex.reload_note().is_some_and(|reload| time < reload.until) {
        Some(motor::SprintBlock::Reloading)
    } else if bot.hits.hurt.last_hit_ms.is_some_and(|at| time < at.saturating_add(motor::STAGGER_SPRINT_MS)) {
        Some(motor::SprintBlock::Staggered)
    } else if stamina_on && bot.effort.stamina.low() {
        Some(motor::SprintBlock::Tired)
    } else {
        None
    }
}

/// [sprint link] A play's walk, sneak or crouch is its choice of gait, not the client's: with the route's next jump one only a
/// sprint gets up within the sprint's line-up and the goal on its landing (`sprint_ahead`: `path::Route::sprint_link_within`,
/// [`goal_is_on_landing`]), it gives way to a run, so that the run-up and the jump are the sprint's. Kept, [`tick_sprint_block`]
/// read it as a blocked sprint and the motor refused the link at its take-off every tick (`Walked::JumpRefused`); with the goal
/// on the landing the drive held "no way" and planned the same route again (the lattice bench's level_03 TDM seed 7: a Cut bot
/// sneaking the last metres to its spot on a ledge, 129 refusals in a row, 52 s stood). Elsewhere on a route a refused link's
/// landing is shut and the route planned round it, so the play's pace stands there. Only the play's own pace gives way (the
/// caller asks it with no reflex legs, no trap reaction, no aim, fire or use): the client's own blocks (aiming, firing, a reload,
/// a stagger, the bar, a battery) and the tight walk by an own trap are not the play's and stay.
fn sprint_link_pace(intent: Intent, sprint_ahead: bool) -> Intent {
    if sprint_ahead && slow_pace(&intent) {
        Intent { pace: Pace::Run, crouch: false, ..intent }
    } else {
        intent
    }
}

/// [sprint link] A play's slow pace: a walk, a sneak or a crouch ([`sprint_link_pace`]).
fn slow_pace(intent: &Intent) -> bool {
    matches!(intent.pace, Pace::Walk | Pace::Sneak) || intent.crouch
}

/// [sprint link] The bench's counts of the route-walking ticks at a play's slow pace ([`slow_pace`]) and of those it gave way to
/// a sprint link ([`sprint_link_pace`]), all plays and Cut's (test builds; logging only).
#[cfg(test)]
pub(crate) mod sprint_link_counts {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    /// Slow ticks, of them given way; the same for Cut.
    static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
    pub fn count(intent: &super::Intent, ahead: bool, play: Option<super::plays::PlayKind>) {
        if !super::slow_pace(intent) {
            return;
        }
        let cut = play == Some(super::plays::PlayKind::Cut);
        COUNTS[0].fetch_add(1, Relaxed);
        COUNTS[1].fetch_add(u64::from(ahead), Relaxed);
        COUNTS[2].fetch_add(u64::from(cut), Relaxed);
        COUNTS[3].fetch_add(u64::from(cut && ahead), Relaxed);
    }
    /// Slow ticks, given way; Cut's slow ticks, given way.
    pub fn counts() -> [u64; 4] {
        std::array::from_fn(|k| COUNTS[k].load(Relaxed))
    }
}

/// Sprint-stripping conditions decided on this tick before the motor runs and applied to
/// `decision.keys` after it: feeding them into [`motor::Pose::sprint_block`] prevents the
/// motor from emitting a sprint jump (`key::JUMP | key::SPRINT`) whose `SPRINT` is stripped
/// later in the same tick.
fn tick_sprint_block(
    over_fire: bool,
    using: bool,
    over_keys: u32,
    intent: &Intent,
    tight: bool,
) -> Option<motor::SprintBlock> {
    if over_keys & key::AIM != 0 {
        Some(motor::SprintBlock::Aiming)
    } else if over_keys & key::RELOAD != 0 {
        Some(motor::SprintBlock::Reloading)
    } else if (over_fire && !using)
        || over_keys & (key::GRENADE | key::CROUCH) != 0
        || intent.crouch
        || matches!(intent.pace, Pace::Walk | Pace::Sneak)
        || tight
    {
        Some(motor::SprintBlock::Busy)
    } else {
        None
    }
}

/// Applies the calm-sprint `Gate::Walk` strip unless the motor is lined up for a sprint jump
/// (`Motor::keeps_sprint`), returning whether `key::SPRINT` was actually stripped.
fn apply_calm_sprint_gate(keys: &mut u32, gate: pace::Gate, keeps_sprint: bool) -> bool {
    let walk_gate = matches!(gate, pace::Gate::Walk(_));
    if walk_gate && !keeps_sprint {
        let stripped = *keys & key::SPRINT != 0;
        *keys &= !key::SPRINT;
        stripped
    } else {
        if walk_gate && *keys & key::SPRINT != 0 {
            log::trace!("drive: calm_sprint Walk gate kept SPRINT for lined sprint jump");
        }
        false
    }
}

/// Whether the bot's current position or next `2..=6 m` along its route enters an active
/// `HeldLine` danger zone (pure O(1) arithmetic over active held lines, zero raycasts).
fn crossing_held_line(
    threat: &threat::Picture,
    feet: Vec3,
    route: Option<(&path::Route, path::RouteHeight)>,
) -> bool {
    if threat.held.is_empty() {
        return false;
    }
    if threat.line_at(feet).is_some() {
        return true;
    }
    let Some((route, heights)) = route else {
        return false;
    };
    let walked = route.walked();
    let len = route.length();
    [2.0_f32, 4.0, 6.0].into_iter().any(|d| {
        let s = walked + d;
        s <= len && threat.line_at(route.at(s, heights)).is_some()
    })
}

/// Overrides `calm_sprint`'s `Gate::Walk` -> `Gate::Run` when dashing across a known held-line
/// danger threshold so bots do not slow to an upright walk inside a sniper's pre-aimed lane.
fn held_line_dash_override(gate: pace::Gate, dash_held_line: bool) -> pace::Gate {
    if dash_held_line && matches!(gate, pace::Gate::Walk(_)) {
        pace::Gate::Run
    } else {
        gate
    }
}

/// Applies the result of [`traps::own_trap_route_checked`] to `bot.no_way` (and per-bot
/// `bot.no_ways.unreachable` on non-objective plays when fallback contact clearance fails), returning
/// `(route, own_trap_refused)`.
fn apply_own_trap_checked(
    bot: &mut Bot,
    me: &PlaceView,
    tactics: &Tactics,
    goal: Vec3,
    objective: bool,
    checked: traps::OwnTrapRoute,
    time: u32,
) -> (Option<path::Route>, bool) {
    match checked {
        traps::OwnTrapRoute::Keep(route) => {
            bot.routing.no_way = None;
            (Some(route), false)
        }
        traps::OwnTrapRoute::NoRoute => {
            bot.routing.no_way = Some((goal, time + NO_WAY_RETRY_MS));
            #[cfg(test)]
            {
                bot.bench.bench_no_way_why = path::end_since_mark().map_or("no route", |end| end.short());
            }
            (None, false)
        }
        traps::OwnTrapRoute::Refused { keeps_contact } => {
            let retry_ms = if keeps_contact { traps::REFUSED_HOLD_MS } else { traps::OWN_TRAP_NO_WAY_MS };
            bot.routing.no_way = Some((goal, time + retry_ms));
            #[cfg(test)]
            {
                bot.bench.bench_no_way_why = "own trap";
            }
            let is_objective = objective
                || me.carrying.is_some()
                || bot.playing.assignment.as_ref().is_some_and(|a| {
                    matches!(
                        a.kind,
                        plays::PlayKind::Collect | plays::PlayKind::Raid | plays::PlayKind::Sneak | plays::PlayKind::Station
                    )
                });
            if !keeps_contact
                && !is_objective
                && let Some(from) = tactics.world.grid.locate(me.feet, super::unreachable::STAND_M)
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

/// An enemy the bot's or its team's own senses gave (a cheat's place does not count) this near the body, metres, within
/// [`FIGHT_KNOWN_MS`]: it is in a fight ([`Feel::fight_lift`]). A GUESS to tune on the bench.
const FIGHT_M: f32 = 30.0;
/// ... and this long since, ms.
const FIGHT_KNOWN_MS: u32 = 8_000;

/// Whether the body is in a fight or a rush, for the motor's sprint lift ([`Feel::fight_lift`]): it runs (the play's pace)
/// and an enemy is known near it (fair: the bot's own senses and its team's calls, [`Track::own`]) or it is bound for the
/// enemy base (`Intent::objective`). The intent has no other sign of a rush.
fn urgent(bot: &Bot, intent: &Intent, me: &PlaceView, time: u32) -> bool {
    intent.pace == Pace::Run
        && (intent.objective
            || bot.memory.tracks().iter().any(|track| {
                track
                    .own
                    .is_some_and(|(at, when)| time.wrapping_sub(when) <= FIGHT_KNOWN_MS && at.distance_xz(me.feet) <= FIGHT_M)
            }))
}

/// [measure, #25b] The places of the enemies the bot knows of from its own senses and its team's calls (`Track::own`)
/// within `ms` (the bench's detour path counts; nothing decides by it).
#[cfg(test)]
fn known_enemies(bot: &Bot, time: u32, ms: u32) -> Vec<Vec3> {
    bot.memory
        .tracks()
        .iter()
        .filter_map(|track| track.own.filter(|&(_, when)| time.wrapping_sub(when) <= ms).map(|(at, _)| at))
        .collect()
}

/// A jump pressed while the weapon fired lately is held this long, ms,
/// with the trigger let go: the weapon takes a jump only idle, reloading or
/// chambering a round (`weapon_core::can_jump` 0x2E3A70: states 3, 4 and
/// 6; `jump_predicate` 0x2FBDC0 asks it before the jump key), never while
/// it fires (5), shows or hides (1, 2). Aiming is no state: it does not
/// stop a jump. PROVEN in the code; `docs/notes/player_bots_stuck.md` §6.
pub(super) const JUMP_HOLD_MS: u32 = 300;

/// What followed a jump is traced this long after it at most, ms.
pub(super) const JUMP_WATCH_MS: u32 = 3_000;

/// A play's use look (`Look::Use`) this near the eye wins over the
/// reflex's aim (`decide`): the client's use reaches 2 m from the eye
/// (`base_player::detect_usable_object`, PROVEN), and the half metre more
/// turns the view while the bot walks in.
pub(super) const USE_LOOK_M: f32 = 2.5;

/// What the reflex's wish loses while the legs escape ([`Pace::Escape`]): the sights (the client takes no sprint aimed), the crouch and
/// the side steps always; the key of a grenade, a reload or a weapon switch is its own and stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Strip {
    /// The trigger too, the shot the reflex counted this tick given back, and the view is the way, not the target.
    Everything,
    /// The trigger and the view stay: a fight in the cloud keeps shooting while the legs run.
    KeepFiring,
}

/// The strip of an escape by its reason: out of a blast the legs are all there is; off a zone's floor a fight goes on.
fn escape_legs(why: EscapeWhy) -> Strip {
    match why {
        EscapeWhy::Grenade => Strip::Everything,
        EscapeWhy::Zone => Strip::KeepFiring,
    }
}

impl Strip {
    /// The reflex's wish for the tick with what slows the legs left out.
    fn of(self, over: reflex::Override) -> reflex::Override {
        reflex::Override {
            keys: over.keys & !(key::AIM | key::CROUCH),
            strafe: 0,
            strafe_away: false,
            fire: over.fire && self == Self::KeepFiring,
            ..over
        }
    }
}

/// A bot stepping out of a grenade's blast has arrived this near its floor, metres.
const AVOID_ARRIVE_M: f32 = 0.8;

/// What `grenade_threat::step` asks of the map: a line, and the floor out of a blast
/// ([`Tactics::step_out`], over the floors the body may walk, the landings it gave up and own/blocked traps shut).
struct BlastAround<'a> {
    tactics: &'a Tactics,
    /// The team's eyes through the match's smoke: a grenade lying in a cloud is not seen (`smoke.rs`).
    veil: super::smoke::Veil<'a>,
    stuck: &'a Stuck,
    traps: &'a traps::BotState,
    side: Option<i32>,
    time: u32,
    objective: bool,
}

impl grenade_threat::Surroundings for BlastAround<'_> {
    fn sees(&self, from: Vec3, to: Vec3) -> bool {
        !self.veil.hides(from, to) && super::rays::visible(&self.tactics.world.sight, from, to)
    }

    fn way_out(
        &self,
        me: &PlaceView,
        blast: &grenade_threat::Blast,
        reach_m: f32,
        far_m: f32,
        routed: bool,
    ) -> Option<(Vec3, StepOutPick)> {
        let from = self.tactics.world.grid.locate(me.feet, 1.5)?;
        let hard = traps::filter_state(self.traps, self.stuck.shut_landings(self.time).collect(), Some(from)).with_trap_ends(me.feet, None);
        if routed {
            self.tactics.step_out_routes(
                from,
                blast.rest,
                blast.radius,
                reach_m,
                far_m,
                self.time,
                self.side,
                self.objective,
                &hard,
            )
        } else {
            self.tactics
                .step_out(from, blast.rest, blast.radius, reach_m, self.time, self.side, self.objective, &hard)
                .map(|to| (to, StepOutPick::Nearest))
        }
    }
}

/// A planned route with its corners kept where the capsule fits ([`Route::wall_cleared`]).
fn door_route(route: Route, _tuning: &Tuning, grid: &mapdata::grid::WalkGrid) -> Route {
    route.wall_cleared(grid)
}

/// A route planned from the floor a stranded body drops to ([`path::stranded_floor`]): the body's own place first.
fn stranded_leg(route: Route, feet: Vec3) -> Route {
    path::stranded::count();
    route.from_stand(feet)
}

/// Where a body's route search starts ([`route_start`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum RouteStart {
    /// The body is on this floor, or near enough over or under it that the route's first leg counts it on the route.
    Floor(NodeId),
    /// The route starts on this floor (none: no floor to start from), and the body's own place goes first
    /// ([`stranded_leg`]): its first leg is the drop off what it stands on.
    Stand(Option<NodeId>),
}

impl RouteStart {
    /// The floor the search starts from.
    fn floor(self) -> Option<NodeId> {
        match self {
            Self::Floor(node) => Some(node),
            Self::Stand(node) => node,
        }
    }

    /// Whether the body's own place goes first ([`stranded_leg`]).
    fn stands(self) -> bool {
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
fn route_start(grid: &mapdata::grid::WalkGrid, here: Option<NodeId>, feet: Vec3, below_walk_m: f32) -> RouteStart {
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
const OFF_SPIN_AGE_MS: u32 = 150;
const OFF_SPIN_MOVED_M: f32 = 0.25;
const OFF_SPIN_LIMIT: u8 = 2;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct OffSpin(Option<(Vec3, u8)>);

impl OffSpin {
    pub(super) fn clear(&mut self) {
        self.0 = None;
    }

    fn note_walk(&mut self, feet: Vec3, route_age_ms: u32) {
        if let Some((origin, _)) = self.0
            && (route_age_ms > OFF_SPIN_AGE_MS || origin.distance_xz(feet) > OFF_SPIN_MOVED_M)
        {
            self.0 = None;
        }
    }

    fn record_off(&mut self, feet: Vec3, route_age_ms: u32) -> bool {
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

/// One tick of a living bot (`me` with its base pitch): the reflex's look
/// and trigger, the play's legs and stance, the presses.
/// Where a bot at `feet` with no goal of its own walks out of the zone it
/// is in, if a zone there is on or about to be (`Hazards::allowed`): the
/// end of its nearest way out (`Tactics::escape`), kept
/// [`stuck::ZONE_OUT_KEPT_MS`] so the route to it is not searched every
/// tick.
pub(super) fn zone_way_out(
    bot: &mut Bot,
    tactics: &Tactics,
    feet: Vec3,
    time: u32,
    objective: bool,
    body: &crossing::CrossBody,
) -> Option<Vec3> {
    let from = tactics.world.grid.locate(feet, 1.5)?;
    // A dry island is walked off as a zone's floor is ([`Tactics::on_island`]).
    if tactics.hazards.allowed(from, time) && !tactics.on_island(from) {
        bot.stuck.zone_out = None;
        return None;
    }
    if let Some((to, until)) = bot.stuck.zone_out
        && time < until
    {
        return Some(to);
    }
    let landings = bot.stuck.shut_landings(time).collect();
    // [shut links] From the feet: a trap link the route check takes from there stays open.
    let hard = traps::filter(bot, landings, Some(from)).with_trap_ends(feet, None);
    // [A390] By any way when its pool falls (`crossing::escape_borne`): the landings it gave up open again.
    let (out, line) = crossing::escape_borne(tactics, from, None, time, bot.side, objective, &hard, body, &bot.stuck.spent_landings());
    if let Some((line, note)) = line {
        bot.logs.nav_log.push_as(super::nav_log::Kind::Route, time, line, note);
    }
    let out = out?;
    let to = out.point_at(out.length());
    bot.stuck.zone_out = Some((to, time + stuck::ZONE_OUT_KEPT_MS));
    Some(to)
}

/// The way the walk keys `keys` move a body facing `yaw`, on the ground,
/// [`STRAFE_CLEAR_M`] long (the fight's side step's test): for the stuck
/// watch's keys (`Tactics::zone_free_step`).
pub(super) fn unstick_step(keys: u32, yaw: f32) -> Vec3 {
    let [fx, fz] = kin::forward(yaw);
    let [lx, lz] = kin::forward(yaw + std::f32::consts::FRAC_PI_2);
    let ahead =
        f32::from(u8::from(keys & key::FORWARD != 0)) - f32::from(u8::from(keys & key::BACK != 0));
    let left =
        f32::from(u8::from(keys & key::LEFT != 0)) - f32::from(u8::from(keys & key::RIGHT != 0));
    let (x, z) = (ahead * fx + left * lx, ahead * fz + left * lz);
    let length = x.hypot(z);
    if length < 1e-3 {
        return Vec3::ZERO;
    }
    Vec3::new(
        x / length * STRAFE_CLEAR_M,
        0.0,
        z / length * STRAFE_CLEAR_M,
    )
}

/// The move the fight's side step (`keys`, its `strafe` key woven into the
/// walk's) is tested over, [`STRAFE_CLEAR_M`] long on the ground: with `by_keys`
/// (`Tuning::aim.combat.clear_step_sees_lip`) the move the keys really make
/// ([`unstick_step`]: a weave of a walk forward or back is a diagonal, and
/// its end is not where the pure side step ends); else, or with keys that
/// cancel, the pure side step to the `strafe` side, as it was.
pub(super) fn side_step(keys: u32, strafe: u32, yaw: f32, by_keys: bool) -> Vec3 {
    let moved = unstick_step(keys, yaw);
    if by_keys && moved != Vec3::ZERO {
        return moved;
    }
    let [sx, sz] = kin::forward(yaw + std::f32::consts::FRAC_PI_2);
    let sign = if strafe == key::LEFT { 1.0 } else { -1.0 };
    Vec3::new(sign * sx * STRAFE_CLEAR_M, 0.0, sign * sz * STRAFE_CLEAR_M)
}

/// What the fight's side step comes to this tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// The reflex's side is clear: these keys.
    Own(u32),
    /// Its side is refused at a lip and the other is clear (`clear_step_slides_along`): these keys.
    Slid(u32),
    /// The keys stay as the walk or stand decided: no side step.
    Stand,
}

/// The fight's side step with its ground test `ask(keys, strafe)` (`Tactics::clear_step_for` over the move of
/// `keys`): the reflex's own side `strafe` if clear; refused with `sees_lip` on and the step its own (not
/// `away` from a teammate, which is never turned to the other side: that would step into him), the other
/// side if `slides` and clear, else [`Step::Stand`]. The other side is also asked for the bench's counts
/// (`probe_other`) when `slides` is off; its answer comes back (`None`: not asked).
pub(super) fn choose_step(
    keys: u32,
    strafe: u32,
    away: bool,
    sees_lip: bool,
    slides: bool,
    probe_other: bool,
    ask: impl Fn(u32, u32) -> bool,
) -> (Step, Option<bool>) {
    if ask(keys, strafe) {
        return (Step::Own(keys), None);
    }
    if !sees_lip || away || !(slides || probe_other) {
        return (Step::Stand, None);
    }
    let other = if strafe == key::LEFT {
        key::RIGHT
    } else {
        key::LEFT
    };
    let flipped = (keys & !(key::LEFT | key::RIGHT)) | other;
    let other_clear = ask(flipped, other);
    (
        if slides && other_clear {
            Step::Slid(flipped)
        } else {
            Step::Stand
        },
        Some(other_clear),
    )
}

/// One drive tick: the bot's stamina reckoning follows the keys of its last decision ([`stamina`]); with
/// `think.stamina` the motor is told the bar and a jump the bar cannot pay is not pressed.
#[allow(clippy::too_many_arguments)]
pub(super) fn drive_tick(
    bot: &mut Bot,
    me: &PlaceView,
    view: &MatchView,
    tactics: &Tactics,
    tuning: &Tuning,
    time: u32,
    searching: &mut Searching,
    press: &mut body::PressMatch,
    lanes: &mut lane_draw::TeamLanes,
    threat: &threat::Picture,
) -> Decision {
    // [A364 P10] The bar is spent only in the sprint state: its own reload refuses it (`can_sprint`).
    let reloading = bot.reflex.reload_note().is_some_and(|reload| reload.at <= time && time < reload.until);
    bot.effort.stamina.tick(time, bot.keying.sent_keys, me.carrying.is_some(), reloading);
    bot.motor.bar.gauge = Some(bot.effort.stamina.gauge());
    // [2d] In a carried route jump no other jump is pressed (`jump_carry`).
    bot.motor.route_jump.carrying = bot.jumping.carry.holds(time);
    // [S6] The closed drops of this bot's searches only; also cleared on every exit path.
    let _falls_scope = super::search::FallsClosedScope::enter();
    bot.keying.key_tick = super::key_sources::Tick::default();
    // [held watch] Its reckoning held with a walk key down: the line and count of a hold that ended (decides nothing).
    held_watch(bot, &tactics.world.grid, time);
    #[cfg(test)]
    {
        use super::intent_counts::{MOVING, TICKS, count, set_stale};
        let stale = !bot.intent_is_current();
        if stale {
            count(TICKS);
            if matches!(bot.playing.intent.go, Go::To { .. }) {
                count(MOVING);
            }
        }
        set_stale(stale);
    }
    let mut route_prog = RouteProgressCache::default();
    let mut decision = drive_tick_inner(bot, me, view, tactics, tuning, time, searching, press, lanes, threat, &mut route_prog);
    #[cfg(test)]
    super::intent_counts::set_stale(false);
    // [lane draw] Its walk's claim follows its held lane and ends with the walk; a teammate's under way whose walker is dead
    // died now (`lane_draw::TeamLanes::walking`).
    if tuning.spacing.lane_draw.is_some() {
        let keep_ms = (tuning.number(plays::PlayKind::Roam, "fresh_s") * 1000.0) as u32;
        let team = me.team;
        lanes.walking(bot.place, bot.features.lane.walking(), time, keep_ms, |p| view.team(team).any(|mate| mate.place == p));
        // [pincer] Its route's facts for a teammate's pincer, and its own pincer's phases (`pincer`).
        pincer_tick(bot, me, view, tactics, tuning, lanes, time, &mut route_prog);
    }
    // [keys] The unstick replay's keys skip the stages (`key_sources`).
    bot.keying.key_tick.begun_or(super::key_sources::Stage::Unstick, decision.keys);
    log_falls_closed(bot, &tactics.world.grid, time);
    // The motor turned the view's elevation; the input carries the game's pitch unit (`pitch.rs`).
    decision.turn.1 = Pitch::view(me.pitch, bot.reflex.kick_before()).turn_for(decision.turn.1);
    // [A277] At the clip end of the shot that emptied the weapon: the count's reload and its key, the sprint taken off.
    decision.keys = bot.reflex.keys_sent(time, decision.keys);
    bot.keying.key_tick.after(super::key_sources::Stage::Sent, decision.keys);
    // [2d] A route jump that went out this tick is carried through the client's clip, and the carry has the last word on the
    // walk's keys and the view's yaw, whatever path of the tick made them (`jump_carry`).
    {
        let press = bot
            .jumping.jump_watch
            .filter(|watch| watch.at == time && watch.by == "route")
            .and_then(|watch| watch.route)
            .map(|route| jump_carry::Press::of_route(time, &route, decision.keys, me.speed(), bot.jumping.jump_hold));
        bot.jumping.carry = bot.jumping.carry.next(time, press);
        // [jump start] The reflex's aim turning the carried view off the flown way in the air (decision-neutral): once a press.
        if let Some(off) = bot.jumping.carry.fired_off(time, me.yaw, decision)
            && let Some(watch) = bot.jumping.jump_watch.filter(|watch| watch.by == "route")
        {
            let line = format!(
                "{}jump carry: the reflex's aim turns the view {off:+.2} rad off the flown way in the air at ({:.2}, {:.2}, {:.2}), {} ms after the press",
                super::nav_log::PREFIX,
                me.feet.x,
                me.feet.y,
                me.feet.z,
                time.saturating_sub(watch.at)
            );
            bot.logs.nav_log.push_once(super::nav_log::Kind::Jump, super::nav_log::key(("carry fired", watch.at)), time, line);
        }
        decision = bot.jumping.carry.hold(time, me.yaw, decision);
    }
    bot.keying.key_tick.after(super::key_sources::Stage::Carry, decision.keys);
    // [A325f] The legs' `leg_damage` gate (`kin.leg_damage`; the world's affects, `legs`): the bot does not ask for a move, sprint
    // or jump its legs refuse (two legs held: none until the first ends; one: no sprint, no jump), on every path of the tick (an
    // unstick's keys too). Its own reckoned body takes the same keys.
    // [F42] Both legs broken: the client forces the crouch and a crouched body walks with the crouch key and a move key held
    // (exactness L30, PROVEN: 0x2FBDF0 / 0x2FBE50; 16 of 16 pairs of worlds moved): a move is asked with the crouch key.
    if bot.hits.hurt.leg_damage.at(time) == super::legs::LegGate::Stand && decision.keys & (key::FORWARD | key::BACK | key::LEFT | key::RIGHT) != 0 {
        decision.keys |= key::CROUCH;
        decision = steady_creep(bot, decision, time);
    }
    decision.keys = bot.hits.hurt.leg_damage.at(time).keys(decision.keys);
    bot.keying.key_tick.after(super::key_sources::Stage::Legs, decision.keys);
    creep_watch(bot, me, decision.keys, time);
    // [keys] Where this tick's change of the keys came from: a debug trace that decides nothing (`key_sources`).
    let traced = bot.logs.tracing.then_some(&mut bot.logs.traced);
    bot.keying.key_trail.sent(&bot.keying.key_tick, decision.keys, time, decision.keys & key::FIRE != 0, bot.place, traced);
    bot.keying.sent_keys = decision.keys;
    crouch_climb_watch(bot, me, decision.keys, time);
    decision
}

/// [F42] A creep's keys and turn with the key word held steady ([`super::body::Creep`]): the client's crouch selector flips run <->
/// on site at each change of the key word, and stays with steady keys, so a creep that changes its keys as it steers stops every
/// other change. The move keys' way is taken by the turn instead (left of facing is a quarter turn to the positive side,
/// `kin::to_world`; a tick's turn comes before its keys move the body): FORWARD and the crouch, turned by the keys' angle. In the
/// on-site state with the steady word already sent, one tick lets the move go (the crouch alone: an event that keeps on site), so
/// the next tick's steady word is the event that flips to the run. Not with the sights or the trigger (the look is the fight's),
/// nor a turn over the encoder's [`super::encode::MAX_TURN`].
fn steady_creep(bot: &mut Bot, decision: Decision, time: u32) -> Decision {
    if decision.keys & (key::AIM | key::FIRE) != 0 || bot.reflex.throwing_or_smoking() {
        return decision;
    }
    let held = |bit| f32::from(u8::from(decision.keys & bit != 0));
    let (ahead, left) = (held(key::FORWARD) - held(key::BACK), held(key::LEFT) - held(key::RIGHT));
    if ahead == 0.0 && left == 0.0 {
        return decision;
    }
    let turn = decision.turn.0 + left.atan2(ahead);
    if turn.abs() > super::encode::MAX_TURN {
        return decision;
    }
    let steady = (decision.keys & !(key::FORWARD | key::BACK | key::LEFT | key::RIGHT)) | key::CROUCH | key::FORWARD;
    // The word the client gets is the steady one less what the legs refuse (`bot.sent_keys` is after the gate).
    let parked = bot.reckoning.reckoned_creep == super::body::Creep::OnSite && bot.keying.sent_keys == bot.hits.hurt.leg_damage.at(time).keys(steady);
    let keys = if parked { steady & !key::FORWARD } else { steady };
    steady_creeps::count(parked);
    if parked {
        let line = super::nav_log::creep_unpark_line(time);
        bot.logs.nav_log.push(super::nav_log::Kind::Creep, time, line);
    }
    Decision { keys, turn: (turn, decision.turn.1) }
}

/// [F42] The bots' steady creep ticks and the ticks that let the move go to leave the on-site state, on this server (the match-end
/// line). Decides nothing.
pub(crate) mod steady_creeps {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    static TICKS: AtomicU64 = AtomicU64::new(0);
    static UNPARKS: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn count(unpark: bool) {
        TICKS.fetch_add(1, Relaxed);
        if unpark {
            UNPARKS.fetch_add(1, Relaxed);
        }
    }

    /// (ticks, unparks) since the last call, and zero again.
    pub(crate) fn take() -> (u64, u64) {
        (TICKS.swap(0, Relaxed), UNPARKS.swap(0, Relaxed))
    }
}

/// [F42] The log lines of a creep ([`super::nav_log::creep_begun_line`], [`super::nav_log::creep_ended_line`]): begun on the
/// first tick both legs hold (`LegGate::Stand`) with the crouch key and a move sent (the client's test: forward xor back, or
/// left xor right), ended on the first tick without.
/// Decides nothing.
pub(super) fn creep_watch(bot: &mut Bot, me: &PlaceView, keys: u32, time: u32) {
    // The client's move test (0x2FBE50, 0x2FBE78..0x2FBE89): forward xor back, or left xor right.
    let along = (keys & key::FORWARD != 0) != (keys & key::BACK != 0);
    let side = (keys & key::LEFT != 0) != (keys & key::RIGHT != 0);
    let creeping = bot.hits.hurt.leg_damage.at(time) == super::legs::LegGate::Stand && keys & key::CROUCH != 0 && (along || side);
    match (bot.walking.creep, creeping) {
        (None, true) => {
            bot.walking.creep = Some((me.feet, time));
            bot.logs.nav_log.push(super::nav_log::Kind::Creep, time, super::nav_log::creep_begun_line(me.feet));
        }
        (Some((from, at)), false) => {
            bot.walking.creep = None;
            let line = super::nav_log::creep_ended_line(from, me.feet, time.saturating_sub(at));
            bot.logs.nav_log.push(super::nav_log::Kind::Creep, time, line);
        }
        _ => {}
    }
}

/// [held watch] A hold this many decided ticks long (the reckoning held with a walk key down, `body::BodyTrack::held_run`) gets its
/// log line and the bench's count: 200 ms (owner-20261128 REPORT §8f: "a note when the bot's own reckoning is held for 4 ticks with
/// a walk key down").
pub(super) const HELD_NOTE_TICKS: u32 = 4;

/// [held fail-fast] A hold this many decided ticks long fails its leg at once ([`held_watch`], `Stuck::held_walk`): 400 ms. From the
/// held watch's bench (16 matches, all 8 maps x Batteries/TDM, seed 7, b73f47759): of the holds that ended at 4-5 ticks 84 % moved
/// on by themselves (a corner, a slide that took), at 6-7 ticks 60-67 %, at 8-11 ticks 27 %, at 8+ ticks 28 % (and 79 % of the held
/// time); so 8 ticks is where a hold stops being one the walk gets out of by itself.
pub(super) const HELD_FAIL_TICKS: u32 = 8;

/// [held watch] No decided tick for this long ends a hold (a death, a stall), ms.
const HELD_BREAK_MS: u32 = 500;

/// [held watch] A hold of the bot's walk ([`held_watch`]): its reckoning held by the walk grid with a walk key down, tick after tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Held {
    #[default]
    Free,
    Holding(Hold),
}

/// [held watch] A hold under way, or one ended ([`HeldDone`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hold {
    /// Its first held tick, ms.
    pub since: u32,
    /// The last tick that saw it, ms.
    pub last: u32,
    /// Its held ticks.
    pub ticks: u32,
    /// The reckoned feet on its last held tick.
    pub at: Vec3,
    /// The keys it held.
    pub keys: u32,
    /// The route's leg then: its corner before and the next one (their floors and the next's jump, for the line's link).
    pub leg: Option<(super::path::Waypoint, super::path::Waypoint)>,
    /// The motor's steer target and source branch when the hold ran (decides nothing; for the held line).
    pub steer: Option<(Vec3, &'static str)>,
    /// [held fail-fast] When its leg was failed (`Stuck::held_walk`), the fast try at the spot it was, and the walk steps shut.
    pub failed: Option<(u32, u32, usize)>,
}

/// [held watch] How a hold ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HeldEnd {
    /// The reckoning moved again with the same keys: the body got by (a corner, a slide that took).
    MovedOn,
    /// The keys changed (the bot let go, turned its walk, or the stuck ladder took over).
    KeysChanged,
    /// No decided tick for [`HELD_BREAK_MS`] (a death, a stall).
    Break,
}

/// [held watch] A hold of [`HELD_NOTE_TICKS`]+ ended, for its line and count.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HeldDone {
    pub hold: Hold,
    pub end: HeldEnd,
}

impl Held {
    /// The watch at decided tick `time`: `run` the reckoning's held ticks up to the tick before, `keys` that tick's keys, `leg`
    /// the route's leg, `steer` the motor's last steer target and source. Gives the next state, and a hold of [`HELD_NOTE_TICKS`]+ ticks that ended.
    pub(super) fn next(
        self,
        time: u32,
        run: body::HeldRun,
        keys: u32,
        leg: Option<(super::path::Waypoint, super::path::Waypoint)>,
        steer: Option<(Vec3, &'static str)>,
    ) -> (Held, Option<HeldDone>) {
        let noted = |hold: Hold, end| (hold.ticks >= HELD_NOTE_TICKS).then_some(HeldDone { hold, end });
        let (state, done) = match self {
            Held::Holding(hold) if time > hold.last + HELD_BREAK_MS => (Held::Free, noted(hold, HeldEnd::Break)),
            other => (other, None),
        };
        match (state, run.feet.filter(|_| run.ticks > 0)) {
            (Held::Free, Some(at)) => {
                let since = time.saturating_sub(run.ticks * survarium::v026g::match_msgs::TICK_MS);
                (Held::Holding(Hold { since, last: time, ticks: run.ticks, at, keys, leg, steer, failed: None }), done)
            }
            (Held::Holding(hold), Some(at)) => {
                (Held::Holding(Hold { last: time, ticks: hold.ticks.max(run.ticks), at, steer: steer.or(hold.steer), ..hold }), done)
            }
            (Held::Holding(hold), None) => {
                let end = if keys == hold.keys { HeldEnd::MovedOn } else { HeldEnd::KeysChanged };
                (Held::Free, done.or(noted(hold, end)))
            }
            (Held::Free, None) => (Held::Free, done),
        }
    }
}

/// [held watch] The log line of a hold of [`HELD_NOTE_TICKS`]+ ticks (`nav: held ...`) and the bench's count ([`held_counts`]).
/// Decides nothing.
pub(super) fn held_watch(bot: &mut Bot, grid: &mapdata::WalkGrid, time: u32) {
    let leg = bot.routing.route.as_ref().and_then(|(route, _)| {
        let leg = route.segment();
        Some((*route.points().get(leg)?, *route.points().get(leg + 1)?))
    });
    let (held, done) = bot.walking.held.next(time, bot.reckoning.held_run, bot.keying.sent_keys, leg, bot.motor.last_steer());
    bot.walking.held = held;
    held_fail_fast(bot, grid, time);
    let Some(HeldDone { hold, end }) = done else {
        return;
    };
    #[cfg(test)]
    held_counts::count(&hold, end);
    let ms = hold.ticks * survarium::v026g::match_msgs::TICK_MS;
    let route = hold.leg.map_or_else(
        || ", no route".to_owned(),
        |(from, next)| {
            format!(
                ", the route's next point {} {:.1} m off (leg from {}, {})",
                super::nav_log::at(next.at),
                hold.at.distance_xz(next.at),
                super::nav_log::at(from.at),
                held_leg_text(grid, &from, &next)
            )
        },
    );
    let steer = hold.steer.map_or_else(
        String::new,
        |(target, source)| format!(", steer {source} {}", super::nav_log::at(target)),
    );
    let then = match (end, hold.failed) {
        (_, Some((at, try_k, steps))) => {
            format!("its leg failed fast at {} ms (try {try_k}), {steps} walk step(s) shut one way", at.saturating_sub(hold.since))
        }
        (HeldEnd::MovedOn, None) => "moved on".to_owned(),
        (HeldEnd::KeysChanged, None) => "the keys changed".to_owned(),
        (HeldEnd::Break, None) => "a break".to_owned(),
    };
    let line = format!(
        "{}held {ms} ms ({} ticks) at {}: walk keys {:#x}{route}{steer}; then {then}",
        super::nav_log::PREFIX,
        hold.ticks,
        super::nav_log::at(hold.at),
        hold.keys
    );
    bot.logs.nav_log.push(super::nav_log::Kind::Held, hold.since, line);
}

/// [held watch] The leg a hold was on, for its line: the floors at its ends and how it is taken. A route jump by the press the route
/// stores (`path::Leap`: a gap press from rest `Slow(k)` or at the walk cap, its lead; a sprint gap; a ledge); a single grid link
/// by its kind (an off-mesh one with the grid's press, a sprint climb's `Climb` among them); a walk over several floors as such.
fn held_leg_text(grid: &mapdata::WalkGrid, from: &super::path::Waypoint, next: &super::path::Waypoint) -> String {
    use super::path::{GapPress, Leap, WalkPress};
    let (a, b) = (from.node, next.node);
    match next.jump {
        Some(Leap::Gap(GapPress { lead, walk: WalkPress::Slow(k), .. })) => format!("jump {a}->{b} gap Slow({k}) lead {:.2}", lead.metres()),
        Some(Leap::Gap(GapPress { lead, walk: WalkPress::Cap, .. })) => format!("jump {a}->{b} gap Cap lead {:.2}", lead.metres()),
        Some(Leap::SprintGap(_)) => format!("jump {a}->{b} sprint gap"),
        Some(Leap::Ledge) => format!("jump {a}->{b} ledge"),
        Some(Leap::SprintLedge) => format!("jump {a}->{b} sprint ledge"),
        None => match grid.links(a).find(|&(to, _)| to == b).map(|(_, kind)| kind) {
            Some(kind) if kind.is_off_mesh() => {
                format!("link {a}->{b} {kind:?} press {:?}", grid.off_link(a, b).map(|link| link.press))
            }
            Some(kind) => format!("link {a}->{b} {kind:?}"),
            None => format!("walk leg {a}->{b}"),
        },
    }
}

/// [held fail-fast] A route's end this near up or down, m (and within `tactics::ARRIVE_M` across, the motor's own arrival) is the
/// one the body is at: a hold there is an arrival against a face, not a walk the face stops. The f3 table's dead walk links lie
/// 0.15-0.35 m across but 0.2-0.6 m up or down of the feet, so they are not arrivals. A waypoint before the end is not arrived at
/// this near: the route goes on from it only once the body is past it (`Route::progress`), and a body held 0.39 m short of one
/// with a wall between (REPORT 8d place 6, Vector Laboratory's base_a wall) pushes into the wall.
pub(super) const HELD_ARRIVED_UP_M: f32 = 0.15;

/// [held fail-fast] A walk step out of a floor under the held body heads within this of the way to the leg's next point (cos 45
/// deg): one that pushes into the face, not one along it.
pub(super) const CROSSING_COS: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// [held link] A crossing step's landing lies more than this ahead of the held feet along the way to the leg's next point, m: half
/// the lattice's 0.25 m cell, past the floor under the feet. A step landing on that floor, or behind the feet, was crossed already
/// ([`crossing_steps`]): on the held link's small world (`tests/held_link_walk.rs`) feet held at x 9.607 by the doorway's post were
/// told failed on the step landing at x 9.625 (2 cm ahead) where the step into the post was the next one, and the body's next
/// walk onto that floor made it again.
pub(super) const CROSSING_AHEAD_M: f32 = 0.125;

/// [held fail-fast] A hold of [`HELD_FAIL_TICKS`]+ ticks on a route's walk leg (its next point reached by no jump, no lip's drop under
/// the feet), the body free to walk (no pocket escape's try, legs not held, no carried jump, the motor not letting go at a walk-off)
/// and on no jump's straight line or take-off rest (`Motor::on_jump_line`, `Motor::at_takeoff_rest`: the cast's taps at a take-off
/// move a held body centimetres by design; early `Motor::lining_up` on an earlier walk leg is not exempted), and not at its route's end (`tactics::ARRIVE_M` across, [`HELD_ARRIVED_UP_M`] up or down):
/// the leg is failed at once, where the world's watch took 3 s and more to its first back-off (owner-20261128 REPORT 8f). The walk
/// steps that cross the face ([`crossing_steps`]) are shut to this body one way (`Stuck::held_walk`), the leg's step is told to the
/// match as failed, the keys are let go for a tick and the route dropped: the next search goes round them, the way back stays open,
/// and no floor is kept out (a first version kept a 2 m spot clear round the next point: no way +100 % on its A/B). With no such
/// step under the body nothing is shut and the leg is left to the world's watch. Past `stuck::HELD_FAST_TRIES` at one spot the
/// world's watch and its ladder take it, as before.
fn held_fail_fast(bot: &mut Bot, grid: &mapdata::WalkGrid, time: u32) {
    let Held::Holding(hold) = bot.walking.held else {
        return;
    };
    let Some((from, next)) = hold.leg else {
        return;
    };
    #[cfg(test)]
    if held_counts::FAST_OFF.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    if hold.failed.is_some() || hold.ticks < HELD_FAIL_TICKS {
        return;
    }
    let walk_leg = bot.routing.route.as_ref().is_some_and(|(route, _)| route.points().get(route.segment() + 1).is_some_and(|p| p.jump.is_none()))
        && next.at.y > hold.at.y - mapdata::grid::LIP_DROP_M;
    let at_end = bot.routing.route.as_ref().is_some_and(|(route, _)| route.segment() + 2 == route.points().len());
    let jump_approach = bot.motor.on_jump_line() || bot.motor.at_takeoff_rest();
    let free = bot.control.reacts()
        && !bot.stuck.escape.as_ref().is_some_and(super::escape::Escape::trying)
        && bot.hits.hurt.leg_damage.at(time) != super::legs::LegGate::Stand
        && !bot.motor.letting_go()
        && !bot.jumping.carry.holds(time);
    let arrived = at_end && hold.at.distance_xz(next.at) < tactics::ARRIVE_M && (next.at.y - hold.at.y).abs() < HELD_ARRIVED_UP_M;
    if !walk_leg || jump_approach || !free || arrived {
        return;
    }
    let mut steps = crossing_steps(grid, hold.at, next.at);
    // [held link] The leg's own step first when it is one of them: the walk the planner hands back.
    if let Some(i) = steps.iter().position(|&step| step == (from.node, next.node)) {
        steps[..=i].rotate_right(1);
    }
    if steps.is_empty()
        && hold.at.distance_xz(from.at) <= 1.0
        && (hold.at.y - from.at.y).abs() <= 0.8
        && grid.links(from.node).any(|(to, k)| to == next.node && k == mapdata::LinkKind::Walk)
    {
        steps.push((from.node, next.node));
    }
    if steps.is_empty() {
        return;
    }
    let Some(try_k) = bot.stuck.held_walk(time, hold.at, &steps) else {
        return;
    };
    bot.walking.held = Held::Holding(Hold { failed: Some((time, try_k, steps.len())), ..hold });
    bot.end_route(RouteEnd::NoProgress, time);
    #[cfg(test)]
    held_counts::failed();
}

/// [held fail-fast] The walk steps a body held at `feet` pushes across on its way to `next`: the grid's Walk links out of the floors
/// under its capsule (within the grid body's radius across and [`super::stuck::LANDING_SHUT_UP_M`] up or down of the feet), each
/// heading within [`CROSSING_COS`] of the way to `next` and landing ahead of the feet along it (more than [`CROSSING_AHEAD_M`]);
/// the most aligned with that way first. None when the way has no length.
///
/// [held link] A step that lands behind the feet, or under them, is one the body already crossed: the face does not hold it there.
/// Level_03 day_2's gap on the 0.25 m lattice shift (the throwaway gap walk, 2026-12-07): a body held at (-22.07, 6.31, -2.16) on
/// its leg (-22.1, -2.1) -> (-21.9, -2.1) was told failed on the step (-22.4, -2.1) -> (-22.1, -2.1) behind it (the most aligned);
/// 3.5 s later its back-off and return crossed that step, which made it for the match (`Stuck::walk_passed`,
/// `DeadLinks::made`), and the step that held it was never told.
pub(super) fn crossing_steps(grid: &mapdata::WalkGrid, feet: Vec3, next: Vec3) -> Vec<(NodeId, NodeId)> {
    let (wx, wz) = (next.x - feet.x, next.z - feet.z);
    let wl = wx.hypot(wz);
    if wl < 1e-3 {
        return Vec::new();
    }
    let r = grid.body().radius;
    let mut steps: Vec<(f32, NodeId, NodeId)> = grid
        .floors_in([feet.x - r, feet.z - r, feet.x + r, feet.z + r])
        .filter(|&n| {
            let p = grid.position(n);
            p.distance_xz(feet) <= r && (p.y - feet.y).abs() < super::stuck::LANDING_SHUT_UP_M
        })
        .flat_map(|a| grid.links(a).filter(|&(_, k)| k == mapdata::LinkKind::Walk).map(move |(b, _)| (a, b)))
        .filter_map(|(a, b)| {
            let (p, q) = (grid.position(a), grid.position(b));
            let (dx, dz) = (q.x - p.x, q.z - p.z);
            let dl = dx.hypot(dz);
            let cos = (dx * wx + dz * wz) / (dl * wl);
            let ahead = ((q.x - feet.x) * wx + (q.z - feet.z) * wz) / wl;
            (dl > 1e-3 && cos >= CROSSING_COS && ahead > CROSSING_AHEAD_M).then_some((cos, a, b))
        })
        .collect();
    steps.sort_by(|x, y| y.0.total_cmp(&x.0));
    steps.into_iter().map(|(_, a, b)| (a, b)).collect()
}

/// [held watch] The bench's counts of the holds of [`HELD_NOTE_TICKS`]+ ticks: by length (4-5, 6-7, 8-11, 12-19, 20-39, 40+ ticks)
/// and how they ended (moved on, the keys changed, a break), and their held ticks in all.
#[cfg(test)]
pub(crate) mod held_counts {
    use std::sync::atomic::{AtomicU64, Ordering};

    /// The length classes' first ticks.
    pub const FROM: [u32; 6] = [4, 6, 8, 12, 20, 40];
    /// 6 classes x 3 ends, then the held ticks, then the legs failed fast.
    pub const TICKS: usize = 18;
    pub const FAILED: usize = 19;

    static COUNTS: [AtomicU64; 20] = [const { AtomicU64::new(0) }; 20];

    /// The replays' own switch (`tests/held_spots.rs`): the fail-fast off, to compare the same place without it. No bench sets it.
    pub static FAST_OFF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    pub(in super::super) fn failed() {
        COUNTS[FAILED].fetch_add(1, Ordering::Relaxed);
    }

    pub(in super::super) fn count(hold: &super::Hold, end: super::HeldEnd) {
        let class = FROM.iter().rposition(|&from| hold.ticks >= from).unwrap_or(0);
        let end = match end {
            super::HeldEnd::MovedOn => 0,
            super::HeldEnd::KeysChanged => 1,
            super::HeldEnd::Break => 2,
        };
        COUNTS[class * 3 + end].fetch_add(1, Ordering::Relaxed);
        COUNTS[TICKS].fetch_add(u64::from(hold.ticks), Ordering::Relaxed);
    }

    pub fn counts() -> [u64; 20] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

#[cfg(test)]
mod held_tests;

/// [S7] How far from a crouched climb's take-off a crouched body is taken to be at it, m (flat).
const CROUCH_CLIMB_AT_M: f32 = 1.0;
/// [S7] How long after the crouch at its foot a crouched climb is watched for the body up it, ms.
const CROUCH_CLIMB_WATCH_MS: u32 = 5_000;

/// [S7] The log line of a crouched climb of the route ([`path::Route::crouch_climb_ahead`]; [`super::nav_log::crouch_climb_line`]):
/// watched from the tick the bot holds the crouch key within [`CROUCH_CLIMB_AT_M`] of its take-off, written when a world shows
/// the body up it ([`body::is_up`]) or after [`CROUCH_CLIMB_WATCH_MS`]. Decides nothing.
pub(super) fn crouch_climb_watch(bot: &mut Bot, me: &PlaceView, keys: u32, time: u32) {
    if let Some((take_off, top, at)) = bot.jumping.crouch_climb {
        let up = body::is_up(me.feet, take_off, top);
        if up || time >= at + CROUCH_CLIMB_WATCH_MS {
            let line = super::nav_log::crouch_climb_line(up, take_off, top, time.saturating_sub(at), me.feet);
            bot.logs.nav_log.push(super::nav_log::Kind::CrouchClimb, time, line);
            bot.jumping.crouch_climb = None;
        }
        return;
    }
    if keys & key::CROUCH == 0 {
        return;
    }
    let ahead = bot.routing.route.as_ref().and_then(|(route, _)| route.crouch_climb_ahead(me.feet, CROUCH_CLIMB_AT_M));
    bot.jumping.crouch_climb = ahead.map(|(take_off, top)| (take_off, top, time));
}

/// [press forecast] The motor's body model for a route jump's press (`motor::PressFlyer`): the bot's reckoned body, the grid with
/// the client's walker, and the match's (`body::PressMatch`): the poll's one forecast and the links learned.
struct PressFlyer<'a> {
    body: Option<body::Estimate>,
    world: Option<body::PressWorld<'a>>,
    press: &'a mut body::PressMatch,
}

impl motor::PressFlyer for PressFlyer<'_> {
    fn ready(&self) -> bool {
        self.body.is_some() && self.world.is_some()
    }

    fn has_token(&self) -> bool {
        self.press.token.available()
    }

    fn body(&self) -> Option<body::Estimate> {
        self.body
    }

    fn chain(&mut self, from: &body::Estimate, keys: u32, ticks: u32) -> Option<Vec<body::Estimate>> {
        let world = self.world?;
        self.press.token.take().then(|| body::press_chain(from, keys, ticks, &world))
    }

    fn learned(&self, take_off: mapdata::Vec3, landing: mapdata::Vec3, cap: f32) -> body::LinkLearned {
        self.press.learned.get(take_off, landing, cap)
    }

    fn learn(&mut self, take_off: mapdata::Vec3, landing: mapdata::Vec3, cap: f32, learn: &mut dyn FnMut(&mut body::LinkLearned)) {
        self.press.learned.learn(take_off, landing, cap, learn);
    }

    fn fly(&mut self, from: &body::Estimate, plan: &body::PressPlan) -> Option<body::PressOutcome> {
        let world = self.world?;
        self.press.token.take().then(|| body::press_forecast(from, plan, &world))
    }

    fn tap(&mut self, from: &body::Estimate, keys: u32, held: u32) -> Option<body::Estimate> {
        let world = self.world?;
        self.press.token.take().then(|| body::press_tap(from, keys, held, &world))
    }
}

/// [Go::To arrival] Whether a body still walks for a play's [`Go`], the one rule every reader of it in the drive asks. A goal
/// is reached within its `within_m` across, and only on its floor: the floor a route to it is planned to
/// ([`path::goal_floor`]) no more than [`motor::ARRIVE_BELOW_M`] over the feet, the motor's own end rule (`Motor::arrived`: an end
/// up a ledge is jumped to). The flat test alone ended a walk 0.4-0.9 m across from a goal 1.03-1.08 m up a ledge: the body
/// stood under it with no route asked, the grid's climbs up never tried (the level_04 ledge spots S182, S243, S249, S260, S262).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Arrival {
    /// No goal ([`Go::Stay`]) or the goal reached.
    Rests,
    /// A goal beyond its reach across.
    Walks(Vec3),
    /// A goal within its reach across whose floor is up a ledge over the feet (by `rise`, m): walked to, as one beyond.
    UpTo { at: Vec3, rise: f32 },
    /// [T3] A goal within its reach across whose floor lies more than [`motor::ARRIVE_OVER_M`] under the feet (by `drop`, m: the
    /// top of a drop to it): walked to, as one beyond. The 887 final round's "stops at the top" timeouts rested over it.
    DownTo { at: Vec3, drop: f32 },
}

impl Arrival {
    fn of(go: Go, feet: Vec3, grid: &mapdata::WalkGrid) -> Self {
        let Go::To { at, within_m } = go else {
            return Self::Rests;
        };
        if feet.distance_xz(at) > within_m {
            return Self::Walks(at);
        }
        match path::goal_floor(grid, at).map(|node| grid.position(node).y - feet.y) {
            Some(rise) if rise > motor::ARRIVE_BELOW_M => Self::UpTo { at, rise },
            Some(rise) if -rise > motor::ARRIVE_OVER_M => Self::DownTo { at, drop: -rise },
            _ => Self::Rests,
        }
    }

    /// The goal still walked to.
    fn goal(self) -> Option<Vec3> {
        match self {
            Self::Rests => None,
            Self::Walks(at) | Self::UpTo { at, .. } | Self::DownTo { at, .. } => Some(at),
        }
    }
}

/// Minimum horizontal arrival radius when tightening `Motor::exact_end` to match an intent with `0 < within_m < arrive_m`,
/// and minimum micro-step radius when `from == to` (`there == true`).
const TIGHT_ARRIVE_MIN_M: f32 = 0.15;

/// Maximum horizontal distance at which a body already on the goal's floor (`from == to`) micro-steps via `Motor::step_to`
/// instead of setting `bot.no_way` and standing idle.
const THERE_STEP_MAX_M: f32 = 1.0;

/// Arrival radius for `Motor::exact_end` given `intent` and route goal `route_at`:
/// - An exact spot (`within_m == 0.0`) keeps `intent.exact_arrive_m.unwrap_or(arrive_m)`.
/// - Any tighter goal (`0 < within_m < arrive_m`) passes `within_m.min(arrive_m).max(TIGHT_ARRIVE_MIN_M)` so
///   `Motor::end_arrival` does not return `Walked::Arrived` while `Arrival::of` still asks to walk.
fn exact_end_radius(intent: &Intent, route_at: Vec3, arrive_m: f32) -> Option<f32> {
    if Gates::exact_spot(intent) == Some(route_at) {
        return Some(intent.exact_arrive_m.unwrap_or(arrive_m));
    }
    match intent.go {
        Go::To { at, within_m } if at == route_at && within_m < arrive_m => {
            Some(within_m.min(arrive_m).max(TIGHT_ARRIVE_MIN_M))
        }
        _ => None,
    }
}

/// Horizontal distance past which a body already on the goal's floor (`from == to`) should micro-step toward `at`
/// instead of setting `bot.no_way` and idling.
fn there_step_radius(intent: &Intent, at: Vec3, arrive_m: f32) -> Option<f32> {
    let Go::To { at: goal_at, within_m } = intent.go else {
        return None;
    };
    if goal_at != at {
        return None;
    }
    let radius = if within_m == 0.0 {
        intent.exact_arrive_m.unwrap_or(arrive_m)
    } else {
        within_m.max(TIGHT_ARRIVE_MIN_M)
    };
    Some(radius)
}

/// [shut links] `filter` with the ends the route check judges its trap links by (`RouteFilter::with_trap_ends`): the feet (a
/// stranded body's too) and the goal's floor's point (`traps::own_trap_route_checked` checks the route to its end).
fn route_trap_ends(filter: RouteFilter, feet: Vec3, goal: Option<NodeId>, grid: &mapdata::WalkGrid) -> RouteFilter {
    filter.with_trap_ends(feet, goal.map(|goal| grid.position(goal)))
}

/// The hard part of a drive search's filter: the team's traps' (`traps::filter`, but for the body's floor `here`), with the feet and
/// the goal's floor its trap links are judged by ([`route_trap_ends`]).
fn drive_hard_filter(
    bot: &Bot,
    landings: Vec<stuck::Shut>,
    here: Option<NodeId>,
    feet: Vec3,
    goal: Option<NodeId>,
    grid: &mapdata::WalkGrid,
) -> RouteFilter {
    route_trap_ends(traps::filter(bot, landings, here), feet, goal, grid)
}

/// Builds the fallback filter for `unshut`: opens drops/dead links (when `unshut_landings` is `Some`) and
/// soft `HeldFast` / `dead_walks` shuts while keeping `GiveUp`-shut walk legs closed for their TTL.
fn unshut_route_filter(
    bot: &Bot,
    time: u32,
    hard: &RouteFilter,
    unshut_landings: Option<Vec<stuck::Shut>>,
    hard_of: impl FnOnce(Vec<stuck::Shut>) -> RouteFilter,
) -> Option<RouteFilter> {
    let give_up_walks = bot.stuck.give_up_shut_walks(time);
    match unshut_landings {
        Some(lifted) => Some(hard_of(lifted).shutting_walks(give_up_walks)),
        None => bot
            .stuck
            .has_reopenable_walks(time)
            .then(|| hard.clone().shutting_walks(give_up_walks)),
    }
}

/// Whether a body whose start floor equals its goal floor (`from == to`) should micro-step straight toward `at` via
/// `Motor::step_to` (still guarded downstream by `guard_keys` / `guard_own_traps`) instead of setting `bot.no_way`.
fn can_there_step(
    intent: &Intent,
    at: Vec3,
    feet: Vec3,
    arrive_m: f32,
    tactics: &Tactics,
    time: u32,
    side: Option<i32>,
) -> Option<f32> {
    let stop_m = there_step_radius(intent, at, arrive_m)?;
    let flat = feet.distance_xz(at);
    if flat <= stop_m || flat > THERE_STEP_MAX_M || (at.y - feet.y).abs() > motor::ARRIVE_BELOW_M {
        return None;
    }
    let grid = &tactics.world.grid;
    let from = grid.locate(feet, 1.5)?;
    let to = path::goal_floor(grid, at)?;
    if from != to {
        return None;
    }
    if !tactics.allowed(from, time, side, intent.objective) || tactics.on_island(from) {
        return None;
    }
    if !tactics.clear_line_for(feet, at, time, side, intent.objective) {
        return None;
    }
    Some(stop_m)
}

/// Whether `goal` sits on the shut landing `landing` (the pathfinder never shuts a goal's own floor, so shutting `landing`
/// alone would replan the identical route every tick).
fn goal_is_on_landing(landing: Vec3, goal: Vec3) -> bool {
    landing.distance_xz(goal) < super::stuck::LANDING_SHUT_M
        && (landing.y - goal.y).abs() < super::stuck::LANDING_SHUT_UP_M
}

/// Per-tick cache for [`path::Route::progress`] on the current `me.feet`: keyed by
/// `(points_ptr, points_len, length_bits, segment)` and populated whenever `progress` leaves `segment`
/// unchanged (or reaches the last segment), so repeated reads within one drive tick skip rescanning segments.
#[derive(Clone, Copy, Default)]
struct RouteProgressCache(Option<(usize, usize, u32, usize, f32, f32)>);

impl RouteProgressCache {
    fn of(&mut self, route: &mut path::Route, feet: Vec3) -> (f32, f32) {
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

/// One step of the tick ([`STAGES`]); it breaks with the tick's decision where the stages after it are not to run.
type Stage = fn(&mut ctx::DriveCtx<'_>) -> ControlFlow<Decision>;

/// The tick's stages, one a file, in the order they run: the order is behaviour.
const STAGES: &[Stage] = &[
    unstick::run,
    reflex_tick::run,
    look::run,
    trap_habit::run,
    fight_legs::run,
    carrier_keep::run,
    grenade_avoid::run,
    zone_run::run,
    arrival::run,
    zone_exit::run,
    pocket_escape::run,
    goal_step::run,
    route_due::run,
    route_search::run,
    walk_pace::run,
    leg_check::run,
    route_walk::run,
    motor_keys::run,
    strafe_step::run,
    apart_step::run,
    queue::run,
    key_guards::run,
    stance::run,
    reflex_keys::run,
    jump_keys::run,
];

#[allow(clippy::too_many_arguments)]
fn drive_tick_inner(
    bot: &mut Bot,
    me: &PlaceView,
    view: &MatchView,
    tactics: &Tactics,
    tuning: &Tuning,
    time: u32,
    searching: &mut Searching,
    press: &mut body::PressMatch,
    lanes: &mut lane_draw::TeamLanes,
    threat: &threat::Picture,
    route_prog: &mut RouteProgressCache,
) -> Decision {
    let mut ctx = ctx::DriveCtx::open(bot, me, view, tactics, tuning, time, searching, press, lanes, threat, route_prog);
    for stage in STAGES {
        if let ControlFlow::Break(decision) = stage(&mut ctx) {
            return decision;
        }
    }
    ctx.decision
}

/// A jump watched for its trace: why, when and from where; for a jump of
/// the route its take-off and landing, which try it was, and the first
/// world's tick that showed the body up it, and the first that showed its
/// feet on the landing (A293: the log's word for a jump down).
#[derive(Clone, Copy, Debug)]
pub(super) struct JumpWatch {
    pub(super) by: &'static str,
    pub(super) at: u32,
    pub(super) from: Vec3,
    pub(super) route: Option<RoutePress>,
    pub(super) up: Option<u32>,
    /// [body physics] The first tick the bot's own reckoned body stood up the route jump on the ground ([`Bot::jump_reckoned`]).
    pub(super) up_reckoned: Option<u32>,
    pub(super) landed: Option<(u32, Landed)>,
    /// [jump start] The reckoned move of the step ending a tick before the press (m/s; player+334h when the jump state starts), once
    /// the bot's reckoned feet at the two ticks before the press are known ([`Bot::jump_reckoned`]): the log's line says it.
    pub(super) start: Option<f32>,
}

/// [fix-lip] How a world showed a route jump down's feet on its landing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Landed {
    /// Within `motor::UP_NEAR_M` of the landing ([`motor::on_landing`]).
    Near,
    /// On the landing's floor this far (m, flat) from it ([`motor::on_landing_floor`]).
    Floor { off_m: f32 },
    /// Seen on the landing by the reckoned body only (O(1) [`motor::on_landing`]).
    Reckoned,
}

impl Bot {
    /// The trace line of what followed the jump watched, if any (`then`, at
    /// `time`, the feet then if known); the watch ends.
    pub(super) fn jump_followed(&mut self, time: u32, feet: Option<Vec3>, then: &str) {
        let Some(watch) = self.jumping.jump_watch.take() else {
            return;
        };
        if let Some(route) = watch.route {
            // [body physics] Up by a world, or by the bot's own reckoned body on the ground: the worlds come seconds apart, and a body
            // that landed up and walked on before the next one was never seen up by a world.
            let up = watch.up.is_some() || watch.up_reckoned.is_some();
            let outcome = super::nav_log::JumpOutcome::of(route.landing.y - route.take_off.y, up, watch.landed.is_some(), then);
            let line = super::nav_log::jump_line(outcome, route.take_off, route.landing, route.tries, time.saturating_sub(watch.at), then);
            // [A386 R83/R94] An aimed press says its aim, so each is seen made or not.
            let line = if route.aim.is_straight() {
                line
            } else {
                format!("{line}, aimed: side {:+.2} m, turn {:+.2} rad", route.aim.side_m(), route.aim.turn_rad())
            };
            // [F3] A jump that missed its landing says the body at its press against the stored window (decides nothing).
            let line = if outcome.missed() { format!("{line}; {}", route.state.text()) } else { line };
            // [body physics] A jump seen up by the reckoning and by no world says so.
            let line = match (outcome, watch.up, watch.up_reckoned) {
                (super::nav_log::JumpOutcome::Up, None, Some(at)) => {
                    format!("{line}; up by the reckoning only, {} ms after the press", at.saturating_sub(watch.at))
                }
                _ => line,
            };
            // [jump start] The speed the jump's kind was read from: the reckoned step ending a tick before the press.
            let line = match watch.start {
                Some(v) => format!("{line}; jump start {v:.2} m/s (the reckoned step ending at {})", watch.at.saturating_sub(survarium::v026g::match_msgs::TICK_MS)),
                None => line,
            };
            // [fix-lip] A jump down seen only on its landing's floor says so.
            let line = match watch.landed {
                Some((_, Landed::Floor { off_m })) => format!("{line}; seen on the landing's floor {off_m:.1} m from it"),
                Some((at, Landed::Reckoned)) => {
                    format!("{line}; down by the reckoning only, {} ms after the press", at.saturating_sub(watch.at))
                }
                _ => line,
            };
            self.logs.nav_log.push(super::nav_log::Kind::Jump, time, line);
        }
        if self.logs.tracing {
            let mut line = serde_json::json!({
                "t": time, "bot": self.place, "jumped": watch.by,
                "after_ms": time.saturating_sub(watch.at), "then": then,
                "moved_m": feet.map(|f| f.distance_xz(watch.from)),
                "rose_m": feet.map(|f| f.y - watch.from.y),
            });
            if let Some(route) = watch.route {
                line["try"] = route.tries.into();
                line["up_ms"] = watch.up.map(|up| up.saturating_sub(watch.at)).into();
                line["up_reckoned_ms"] = watch.up_reckoned.map(|up| up.saturating_sub(watch.at)).into();
            }
            self.logs.traced.push(line);
        }
    }

    /// [body physics] The bot's own reckoned body at `feet` at `time`, on the ground or not: up the route jump watched, if it stands
    /// up it on the ground ([`body::is_up`]). The log's word only.
    pub(super) fn jump_reckoned(&mut self, time: u32, feet: Vec3, on_ground: bool) {
        // [jump start] The reckoned feet of the last ticks, for the press's start speed (decision-neutral).
        self.reckoning.reckoned_recent.rotate_right(1);
        self.reckoning.reckoned_recent[0] = Some((time, feet));
        if let Some(watch) = self.jumping.jump_watch.as_mut()
            && watch.route.is_some()
            && watch.start.is_none()
        {
            let at = |t: u32| self.reckoning.reckoned_recent.iter().flatten().find(|r| r.0 == t).map(|r| r.1);
            let (one, two) = (watch.at.saturating_sub(survarium::v026g::match_msgs::TICK_MS), watch.at.saturating_sub(2 * survarium::v026g::match_msgs::TICK_MS));
            if let (Some(a), Some(b)) = (at(one), at(two)) {
                watch.start = Some(a.distance_xz(b) / super::kin::TICK_S);
            }
        }
        if let Some(watch) = self.jumping.jump_watch.as_mut()
            && let Some(route) = watch.route
            && time > watch.at
            && on_ground
        {
            if watch.up_reckoned.is_none() && body::is_up(feet, route.take_off, route.landing) {
                watch.up_reckoned = Some(time);
            }
            if route.landing.y < route.take_off.y
                && watch.landed.is_none()
                && motor::on_landing(feet, route.landing)
            {
                watch.landed = Some((time, Landed::Reckoned));
            }
        }
    }

    /// A world of `time` showed the body at `feet`: up the route jump
    /// watched, if it is ([`body::is_up`]), and on its landing, if it is
    /// ([`motor::on_landing`], for the log only).
    pub(super) fn jump_seen(&mut self, time: u32, feet: Vec3) {
        if let Some(watch) = self.jumping.jump_watch.as_mut()
            && let Some(route) = watch.route
            && time > watch.at
        {
            if watch.up.is_none() && body::is_up(feet, route.take_off, route.landing) {
                watch.up = Some(time);
            }
            if matches!(watch.landed, None | Some((_, Landed::Reckoned)))
                && motor::on_landing(feet, route.landing)
            {
                watch.landed = Some((time, Landed::Near));
            }
        }
    }
}

/// [take.on_the_move, phase 2 #11, take.press_on_meet] USE pressed on every tick the view ray meets the box of the battery the
/// play names ([`Intent::use_on_meet`]), the key let go on the tick after each press: the client starts a use only on the key's
/// down edge with the ray on the object and no use running (`apply_new_input` 0x2D86E0, the edge 0x2D88B1..0x2D88DF;
/// `detect_usable_object` 0x2D84C0, PROVEN), whatever the movement, so a take walked in at the route's pace presses as it
/// passes through the use's reach, not only at a play step (250-325 ms apart: a body coasting past its stop crossed the reach
/// between two). A press while a take is running starts nothing and ends nothing: a battery's use goes on with no key, no look
/// and no stance test while the start's eye stays within 1.80 m of its point, and letting the key go does not end it
/// (`update_use` 0x2D86A0 asking `victory_item_core` 0x300830, PROVEN; `docs/notes/using_the_world.md`). So the presses go on
/// while the ray meets, and a press the client's own view missed (the bots' view runs ahead of the client's at a press) is
/// followed by another two ticks later instead of a take's 1.2 s wait. The view is this tick's (`me`: the base pitch and the
/// kick, as an elevation): the client's ray starts at the pose's "Item" bone transform (player+44Ch: the bone times the
/// player's +40Ch, written only by 0x2DA4B0; +47Ch along +46Ch), which the frame before computed with the look's pitch and
/// the weapon's kick (`look_pitch` 0x2E0F60), and `apply_new_input` tests the use's down edge (0x2D88B1) having only stored
/// this input's rotation (+32Ch; 0x2D8BB0 between is `process_quick_slots`; the rotation is applied after, 0x2D8AD0), so this
/// tick's turn is not in it and the kick is. Only while the play asks, and never for a carrier; a tick with the key down
/// from the tick before lets it go and casts no ray. The press is kept for the play once it is in the tick's keys
/// ([`keep_use_press`]). Each press is logged with its tick and the ray's distance; the ticks the ray met, the let-go ticks, a
/// tick whose eye had the box within the use ray and whose view passed it by, and a meeting ray while the view is held for a
/// throw ([`Gates::using`]: no press) are counted (`take_counts`).
fn press_on_meet(bot: &mut Bot, me: &PlaceView, eye: Vec3, intent: &Intent, using: bool, tactics: &Tactics, time: u32) -> Option<Vec3> {
    use plays::collect::{RayMeets, take_counts};
    let at = intent.use_on_meet?;
    // A carrier takes no battery (`can_use` 0x300710 refuses it): no test.
    if me.carrying.is_some() {
        return None;
    }
    // Down on the tick before: let go now, so the next press is a down edge; no ray test on such a tick.
    if bot.keying.sent_keys & key::USE != 0 {
        take_counts::count(take_counts::Count::MeetLetGo);
        return None;
    }
    match plays::collect::view_ray_meets_at(&tactics.world.sight, me.feet, eye, me.yaw, me.pitch, at, tactics.use_ray_m) {
        // The view held for a grenade between its press and its launch: no use then (`Gates::using`).
        RayMeets::Meets if !using => {
            take_counts::count(take_counts::Count::MeetTick);
            take_counts::count(take_counts::Count::OnTheMoveRefused);
            log::debug!("player {} (the server's bot) at {} ms: take's press refused: the view is held for a throw", me.place, time);
            None
        }
        RayMeets::Meets => {
            take_counts::count(take_counts::Count::MeetTick);
            bot.keying.press |= key::USE;
            Some(at)
        }
        RayMeets::Missed => {
            take_counts::count(take_counts::Count::OnTheMoveRayMissed);
            None
        }
        RayMeets::Out => None,
    }
}

/// [take.press_on_meet] [`press_on_meet`]'s press at the battery lying at `at`, kept for the play (`Bot::use_pressed`) only
/// once it is in the tick's keys (`keys`): one the escape's strip took back (`resolve_escape_and_traps`) was never sent.
fn keep_use_press(bot: &mut Bot, me: &PlaceView, eye: Vec3, at: Option<Vec3>, keys: u32, time: u32) {
    use plays::collect::{UsePresses, take_counts};
    let Some(at) = at.filter(|_| keys & key::USE != 0) else {
        return;
    };
    bot.playing.use_pressed = Some(UsePresses::pressed(bot.playing.use_pressed, at, time));
    take_counts::count(take_counts::Count::PressOnTheMove);
    log::debug!(
        "player {} (the server's bot) at {} ms: take pressed on the tick its view ray met the battery at ({:.1}, {:.1}, {:.1}), {:.2} m from the eye (press {} of this take)",
        me.place,
        time,
        at.x,
        at.y,
        at.z,
        (at - eye).length(),
        bot.playing.use_pressed.map_or(0, |p| p.count)
    );
}

/// A tick's keys with its jump. A jump pressed now (`by`: the route's, a
/// hop, getting unstuck) is traced and watched; with the trigger down now or
/// within [`JUMP_HOLD_MS`] it is held that long with the trigger let go, the
/// shot of this tick given back ([`Reflex::hold_fire`]), as the weapon takes
/// no jump while it fires.
/// The sprint gate for a play that may run (`pace.rs`): the ring is looked at along the route the bot walks, or along the
/// line to the intent's goal without one.
pub(super) fn pace_gate(bot: &mut Bot, feet: Vec3, intent: &Intent, tuning: &Tuning, time: u32) -> pace::Gate {
    let look_m = tuning.pace.look_s.get() * tuning.kin.sprint;
    let (points, n) = match (bot.routing.route.as_mut(), intent.go) {
        (Some((route, _)), _) => pace::ahead_points(route, feet, look_m),
        (None, Go::To { at, .. }) => pace::line_points(feet, at, look_m),
        (None, Go::Stay) => ([feet; pace::MAX_AHEAD], 0),
    };
    let goal = match (intent.pace, intent.go) {
        (Pace::Arrive, Go::To { at, .. }) => Some(at),
        _ => None,
    };
    bot.effort.pace.decide(&tuning.pace, time, feet, &points[..n], goal, &bot.memory)
}

/// [F3] A jump press is held this many ticks from a crouch: the crouch key let go on the press's tick, the capsule stands a
/// step after (crouch_logic: the target is still 1.1 m at the key's tick), and the jump key is still down then: no crouch
/// state takes a jump (0x2FC230's gate, `docs/notes/crouch_logic.md`).
const CROUCH_JUMP_HOLD_TICKS: u32 = 2;

/// [F3] The client's own refusals of a jump press, counted (exactness S5: of 6,069 lone presses, 1,557 did nothing: in a jump
/// 204, crouched 311, the bar 580, a leg wound 166): presses dropped in the air or the landing of the bot's last jump, and
/// presses from a crouch held on through the crouch's release.
pub mod press_gate {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

    /// A press let through (0), dropped in the air (1), held through a crouch's release (2).
    pub fn note(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub fn counts() -> [u64; 3] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

pub(super) fn jumping(bot: &mut Bot, keys: u32, by: Option<&'static str>, feet: Vec3, time: u32) -> u32 {
    let firing = keys & key::FIRE != 0;
    // [F3] No press in the air or the landing of the bot's last jump (the client's gate wants the body on the ground,
    // `on_ground` 0x7EF90, and the jump state's landing done, 0x337330): the press would do nothing and the motor would count
    // a try that never was. The window is a short jump's state: its clip's 24 frames at 30 a second, 800 ms
    // (`jump_arc::END_FRAME`, `FPS`; `body::JUMP_AIR_MS`). A sprint jump's state is longer (its prepare and its clip's time
    // scale): a press in that tail is not dropped here, and the client refuses it.
    let airborne = bot.jumping.jump_watch.as_ref().is_some_and(|watch| time < watch.at + super::body::JUMP_AIR_MS);
    let by = match by.filter(|_| bot.jumping.jump_hold == 0) {
        Some(_) if airborne => {
            press_gate::note(1);
            None
        }
        by => by,
    };
    // [F3] A press from a crouch (the key held now or on the tick before) lets the crouch go and holds the jump until the
    // capsule stands.
    let crouched = (keys | bot.keying.sent_keys) & key::CROUCH != 0;
    if let Some(by) = by {
        let lately = firing || bot.keying.fired_at.is_some_and(|at| time < at + JUMP_HOLD_MS);
        bot.jumping.jump_hold = if lately {
            (JUMP_HOLD_MS as f32 / (kin::TICK_S * 1000.0)).round() as u32
        } else {
            1
        };
        if crouched {
            bot.jumping.jump_hold = bot.jumping.jump_hold.max(CROUCH_JUMP_HOLD_TICKS);
            bot.jumping.jump_crouch = true;
            press_gate::note(2);
        } else {
            bot.jumping.jump_crouch = false;
            press_gate::note(0);
        }
        bot.jump_followed(time, Some(feet), "jumped again");
        bot.reflex.jumped(by);
        let route = (by == "route").then(|| bot.motor.route_press()).flatten();
        // [owner-5] A sprint gap or rim link pressed without sprint: which gate held the sprint (A386, report R1b).
        if let Some(press) = route
            && let Some(gate) = press.sprint_gate
        {
            let line = super::nav_log::sprint_line(press.take_off, press.landing, press.before, &gate.text());
            bot.logs.nav_log.push(super::nav_log::Kind::Sprint, time, line);
        }
        if bot.logs.tracing {
            let mut line = serde_json::json!({
                "t": time, "bot": bot.place, "jump": by, "pos": feet.to_array(),
                "firing": lately, "aiming": keys & key::AIM != 0,
            });
            if let Some(route) = route {
                line["try"] = route.tries.into();
                line["from"] = route.take_off.to_array().into();
                line["to"] = route.landing.to_array().into();
                line["before_m"] = route.before.into();
                line["facing"] = route.facing.into();
                line["crouch"] = (keys & key::CROUCH != 0).into();
            }
            bot.logs.traced.push(line);
        }
        bot.jumping.jump_watch = Some(JumpWatch {
            by,
            at: time,
            from: feet,
            route,
            up: None,
            up_reckoned: None,
            landed: None,
            start: None,
        });
    }
    if bot.jumping.jump_hold == 0 {
        if firing {
            bot.keying.fired_at = Some(time);
        }
        return keys;
    }
    bot.jumping.jump_hold -= 1;
    if firing {
        bot.reflex.hold_fire(time);
        bot.reflex.gate_jump(time);
    }
    // [F3] A press from a crouch keeps the crouch key up while the jump is held.
    let crouch = if bot.jumping.jump_crouch { key::CROUCH } else { 0 };
    (keys | key::JUMP) & !key::FIRE & !crouch
}

/// [C2 riser] Where a body meets a riser's face, its top's floor is at most this far (flat, m): the capsule's radius (half of
/// `stand_capsule_width` 0.76, PROVEN: `mapdata::Body::radius`) to the face, and the top's floor at its cell's centre at most a
/// cell (`mapdata::CELL`, 0.25) past the face.
const RISER_FACE_M: f32 = 0.38 + mapdata::CELL;
/// [C2 riser] One input's walk: the walk cap 3.5 m/s (PROVEN, `kin`) over a tick (50 ms).
const RISER_TICK_WALK_M: f32 = RISER_WALK_MPS * super::kin::TICK_S;
/// The walk cap, m/s: 3.71 (rev 76, `kin`).
const RISER_WALK_MPS: f32 = mapdata::controller::jump::WALK_CAP_MS;
/// [C2 riser] A walking jump is pressed this near the top (0.805 m): the press moves the body a tick later (the held-back input,
/// `StepInput::Previous`, PROVEN), so it is pressed a tick's walk before the face, where the body is held and jumps up.
const RISER_JUMP_M: f32 = RISER_FACE_M + RISER_TICK_WALK_M;
/// [C2 riser] The sprint is held from this near (0.98 m): its keys reach the step a tick later as a jump's do, and the sprint
/// state's flag one input AHEAD of the walk vector (A364 P10, PROVEN: 99.5 % of 220,994 steps) wants them on the input before
/// the face's step: two ticks' walk before the face.
const RISER_SPRINT_M: f32 = RISER_FACE_M + 2.0 * RISER_TICK_WALK_M;
/// A riser's jump is not pressed again within the jump's own air and landing (the bot's last jump watched): [`jumping`]'s gate
/// drops a press made in it (F3).
const RISER_JUMP_AGAIN_MS: u32 = super::body::JUMP_AIR_MS;
/// [fix-move S284] A sprint held at a riser's face this long, ms, and not up is one the client does not lift: the motor's give-up
/// of the same lift ([`motor::LIFT_WAIT_S`], PROVEN on the exe: every lift came within 0.85 s at the face, none later).
const RISER_LIFT_WAIT_MS: u32 = (motor::LIFT_WAIT_S * 1000.0) as u32;

/// [fix-move S284] A riser the body sprints into at its face (within [`RISER_JUMP_M`] of its top, the top still over the feet,
/// [`path::Route::riser_ahead`]): its top and the tick it was first there ([`riser_gait`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RiserFace {
    top: Vec3,
    since: u32,
}

impl RiserFace {
    /// The face after this tick: kept while the body sprints at the same riser's face, begun where it first does, none otherwise
    /// (away from it, not sprinting into it, or a riser that is gone: climbed, or the route changed).
    fn next(was: Option<Self>, top: Vec3, sprinting_at_face: bool, time: u32) -> Option<Self> {
        match (was, sprinting_at_face) {
            (_, false) => None,
            (Some(face), true) if face.top == top => Some(face),
            (_, true) => Some(Self { top, since: time }),
        }
    }

    /// How long it has sprinted at this face, ms.
    fn held_ms(self, time: u32) -> u32 {
        time.wrapping_sub(self.since)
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
fn apply_leg_relay(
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
                super::nav_log::at(from),
                super::nav_log::at(to),
                if under_body { "the body on it" } else { "ahead" },
                super::nav_log::at(feet)
            );
            bot.logs.nav_log.push(super::nav_log::Kind::Route, time, line);
            false
        }
        Some(new) => {
            bot.routing.last_relaid = Some((from, to, time));
            path::unverified::relaid(under_body);
            let line = format!(
                "nav: route leg {} -> {} unwalked by the client's walk ({}): laid again from its floors in place ({} points), walked on from {}",
                super::nav_log::at(from),
                super::nav_log::at(to),
                if under_body { "the body on it" } else { "ahead" },
                new.points().len(),
                super::nav_log::at(feet)
            );
            bot.logs.nav_log.push(super::nav_log::Kind::Route, time, line);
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

fn riser_gait(
    bot: &mut Bot,
    me: &PlaceView,
    keys: &mut u32,
    time: u32,
    grid: Option<&mapdata::WalkGrid>,
    _tuning: &Tuning,
) -> Option<RiserStep> {
    let riser = bot.routing.route.as_ref().and_then(|(route, _)| route.riser_ahead(me.feet, RISER_SPRINT_M));
    let Some(riser) = riser.filter(|_| *keys & key::FORWARD != 0) else {
        bot.jumping.riser_face = None;
        return None;
    };
    let top = riser.top;
    let leg_free = bot.hits.hurt.leg_damage.at(time) == super::legs::LegGate::Free;
    let block = sprint_block(bot, me, time, true);
    let mut held = *keys & (key::CROUCH | key::AIM | key::FIRE | key::BACK);
    // On a standable floor, clear a crouch key so the body stands and sprints cleanly up the riser instead of
    // stalling crouched at its face; crouch-only floors (`!can_stand`) keep crouching and refuse.
    let can_stand = grid.is_none_or(|g| g.locate(me.feet, 1.5).is_none_or(|node| g.can_stand(node)));
    if block.is_none() && leg_free && held == key::CROUCH && can_stand {
        *keys &= !key::CROUCH;
        held = 0;
    }
    let may_sprint = block.is_none() && leg_free && held == 0;
    bot.jumping.riser_face = RiserFace::next(bot.jumping.riser_face, top, may_sprint && top.distance_xz(me.feet) <= RISER_JUMP_M, time);
    let held_ms = bot.jumping.riser_face.map_or(0, |face| face.held_ms(time));
    if may_sprint && held_ms < RISER_LIFT_WAIT_MS {
        *keys |= key::SPRINT;
        riser_counts::note(0);
        return None;
    }
    let why = match block {
        Some(motor::SprintBlock::Carrying) => "a battery carried".to_string(),
        Some(block) => format!("sprint refused: {block:?}"),
        None if !leg_free => "sprint refused: a leg wound".to_string(),
        None if may_sprint => {
            riser_counts::note(6);
            format!("the sprint held at its face {held_ms} ms, not lifted")
        }
        None => format!("sprint refused: keys {held:#x} held"),
    };
    let may_jump = bot.hits.hurt.may_jump(time) && bot.effort.stamina.may_jump();
    let refused = |no: &str| {
        Some(RiserStep::Refused {
            top,
            line: format!("nav: riser up to {} refused ({why}; {no}): planned again without it", super::nav_log::at(top)),
        })
    };
    let near = match riser.press {
        path::RiserPress::Unflown => top.distance_xz(me.feet) <= RISER_JUMP_M,
        path::RiserPress::Flown(path::Leap::Gap(path::GapPress { lead, walk: path::WalkPress::Cap, .. })) => {
            let (dx, dz) = (top.x - riser.take_off.x, top.z - riser.take_off.z);
            let len = dx.hypot(dz);
            if len < 1e-3 {
                return None;
            }
            let way = [dx / len, dz / len];
            let before = (riser.take_off.x - me.feet.x) * way[0] + (riser.take_off.z - me.feet.z) * way[1];
            let along = me.velocity[0] * way[0] + me.velocity[1] * way[1];
            // [A386] The press the grid flew is the one on its line, at its height, facing its way and at its lead, within the
            // neighbourhood it scored the share over ([`motor::cap_press_off`]), as the gap presses are; a press off it is a flight
            // the grid never tried.
            let side = ((me.feet.x - riser.take_off.x) * way[1] - (me.feet.z - riser.take_off.z) * way[0]).abs();
            let turn = super::kin::wrap(me.yaw - super::kin::yaw_of(way)).abs();
            let due = motor::press_due(before, lead.metres(), along);
            // [F3] Its stored window (F1b) on the lead where it has width ([`motor::cap_press_off`]).
            let window = match riser.press {
                path::RiserPress::Flown(leap) => leap.window(),
                _ => None,
            };
            let pinned = before <= 0.1 && along < 0.5;
            match (due, motor::cap_press_off(before, side, me.feet.y - riser.take_off.y, along, turn, lead.metres(), window)) {
                (true, Some(off)) => {
                    riser_window::off(off);
                    if held_ms >= RISER_LIFT_WAIT_MS || pinned {
                        log::debug!(
                            "player {} at {} ms: riser Flown(Cap) refused at face (held_ms={}, before={:.2}, along={:.2}, off={:?})",
                            me.place,
                            time,
                            held_ms,
                            before,
                            along,
                            off
                        );
                        bot.jumping.riser_face = None;
                        return refused("pinned at face off its flown cap press window");
                    }
                    false
                }
                (_, None) if held_ms >= RISER_LIFT_WAIT_MS && pinned => {
                    log::debug!(
                        "player {} at {} ms: riser Flown(Cap) refused pinned after lift wait (held_ms={}, before={:.2}, along={:.2})",
                        me.place,
                        time,
                        held_ms,
                        before,
                        along
                    );
                    bot.jumping.riser_face = None;
                    return refused("pinned at face after lift wait with no walk-cap speed");
                }
                (due, _) => due,
            }
        }
        path::RiserPress::Flown(_) => {
            riser_counts::note(3);
            return refused("its flown press not one it makes here");
        }
        path::RiserPress::NoPress => {
            riser_counts::note(4);
            return refused("no press flown");
        }
    };
    let again = bot.jumping.jump_watch.as_ref().is_some_and(|watch| time < watch.at + RISER_JUMP_AGAIN_MS);
    if !may_jump {
        riser_counts::note(2);
        refused("no jump now")
    } else if near && !again && bot.jumping.jump_hold == 0 {
        riser_counts::note(1);
        let press = match riser.press {
            path::RiserPress::Flown(path::Leap::Gap(path::GapPress { lead, .. })) => format!("its flown walking press at {:.2} m", lead.metres()),
            _ => "the jump at its face".to_string(),
        };
        Some(RiserStep::Press(format!("nav: riser up to {} pressed by {press} ({why})", super::nav_log::at(top))))
    } else {
        None
    }
}

/// [C2 riser, fix-move] What the riser gait does at a riser it does not sprint into: its walking jump (the log's line), or a
/// refusal (its top, the log's line).
#[derive(Clone, Debug, PartialEq)]
enum RiserStep {
    Press(String),
    Refused { top: Vec3, line: String },
}

/// [fix-move, owner-16 rows 1-3] Why the reflex's quiet look (no target seen) yields this tick ([`reflex::SightsYield`]): the motor
/// lined up for a route jump or on its line ([`motor::Motor::lining_up`], [`motor::Motor::on_jump_line`]); a riser or a sprint climb
/// of the route whose top is within the riser gait's sprint reach ([`RISER_SPRINT_M`]) plus the way the aim needs to come down;
/// a route jump whose take-off is within the motor's line-up ([`motor::SPRINT_LINE_UP_FROM_M`]) plus that way. The way: the held
/// gun's aim transition (`aim_time`: the client's hands refuse the sprint until it is back at exactly 0, `can_sprint` 0x2E3A10,
/// `sprint_gates.rs`) at the walk cap, and a tick's walk for the key that reaches the step a tick later (as [`RISER_SPRINT_M`]'s).
fn sights_yield(bot: &Bot, me: &PlaceView) -> Option<reflex::SightsYield> {
    if bot.motor.lining_up() || bot.motor.on_jump_line() {
        return Some(reflex::SightsYield::Jump);
    }
    let route = &bot.routing.route.as_ref()?.0;
    let lower_m = bot.reflex.held_gun().aim_ms as f32 / 1000.0 * RISER_WALK_MPS + RISER_TICK_WALK_M;
    if route.riser_ahead(me.feet, RISER_SPRINT_M + lower_m).is_some() {
        return Some(reflex::SightsYield::Riser);
    }
    let reach = motor::SPRINT_LINE_UP_FROM_M + lower_m;
    let points = route.points();
    let (mut walked, mut last) = (0.0, me.feet);
    for point in points.iter().skip(route.segment() + 1) {
        // A jump's waypoint is its landing: its take-off is the corner before, `walked` from the feet.
        if point.jump.is_some() {
            return (walked <= reach).then_some(reflex::SightsYield::Jump);
        }
        walked += last.distance_xz(point.at);
        if walked > reach {
            break;
        }
        last = point.at;
    }
    None
}

/// [C2 riser] The bench's counts: ticks a riser was sprinted at, walking jumps pressed at one, ticks at one the body could do
/// neither; [A386] ticks at one whose flown press the body cannot make here (slow, or the sprint jump), ticks at one no flown
/// press gets up; [fix-move] risers refused and planned again without ([`RiserStep::Refused`]); [fix-move S284] ticks at a face whose
/// sprint was held there past [`super::RISER_LIFT_WAIT_MS`] and is given up ([`super::RiserFace`]).
pub mod riser_counts {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];

    pub fn note(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub fn counts() -> [u64; 7] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// [A386] The flown riser presses due but held back as off the window the grid flew them over ([`motor::cap_press_off`]): off the
/// height, the line, the heading, the lead; on this server (the match-end line). Decides nothing.
pub(crate) mod riser_window {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

    pub(super) fn off(why: super::motor::CapPressOff) {
        COUNTS[why as usize].fetch_add(1, Relaxed);
    }

    /// (height, side, turn, lead) since the last call, and zero again.
    pub(crate) fn take() -> [u64; 4] {
        std::array::from_fn(|k| COUNTS[k].swap(0, Relaxed))
    }
}

/// The route's drops this far on (m along it) are the guard's planned falls.
const PLANNED_DROP_M: f32 = 6.0;

/// [drop give-ups] The ticks the lip guard left a body to its route's own walk-off at release (`guard_keys`).
/// [fix-lip] The ticks the lip guard left a route jump's flight after its carry ([`JumpAir`]).
pub mod jump_air_left {
    use std::sync::atomic::{AtomicU64, Ordering};

    static LEFT: AtomicU64 = AtomicU64::new(0);

    pub fn left() {
        LEFT.fetch_add(1, Ordering::Relaxed);
    }

    /// The ticks left so far.
    #[cfg(test)]
    pub fn count() -> u64 {
        LEFT.load(Ordering::Relaxed)
    }
}

pub mod walk_off_guards {
    use std::sync::atomic::{AtomicU64, Ordering};

    static LEFT: AtomicU64 = AtomicU64::new(0);

    pub fn left() {
        LEFT.fetch_add(1, Ordering::Relaxed);
    }

    /// The ticks left so far.
    #[cfg(test)]
    pub fn count() -> u64 {
        LEFT.load(Ordering::Relaxed)
    }
}
/// The guard also looks this far on along the velocity (s) for a lip's floor.
const LIP_LOOK_S: f32 = 0.4;

/// [fix-lip] A route jump's body flown on after its carry is left by the lip guard at most this long (ms): the jump watch's own wait
/// for its landing.
const JUMP_AIR_MAX_MS: u32 = 3_000;

/// [fix-lip] A route jump's flight, for the lip guard: carried ([`Motor::carrying`](motor::Motor)), then flown on until the reckoned
/// body is on the ground again. The carry ends with the jump's clip (24 frames), and a jump down flies on after it: from that tick
/// the guard judged the airborne body and braked it, the brake keys air control against the landing. In the spot suite (887697d4a)
/// 19 of the 29 lip-guard brakes the game's controller could not judge from the ground came in such a flight (the bodies of the
/// route jumps "not down", S408 and S325, were braked 1.2-1.4 m above the landing).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum JumpAir {
    /// No route jump in the air.
    #[default]
    Ground,
    /// A route jump carried this tick (ms).
    Carried { at: u32 },
    /// Flown on after the carry of that time (ms), not yet on the ground.
    After { carried_at: u32 },
}

impl JumpAir {
    /// The flight after a tick at `time`: carried, still in the air after the carry (the reckoned body `on_ground` or not), or down.
    fn next(self, carrying: bool, on_ground: bool, time: u32) -> Self {
        match self {
            _ if carrying => Self::Carried { at: time },
            Self::Carried { at: carried_at } | Self::After { carried_at } if !on_ground && time.saturating_sub(carried_at) < JUMP_AIR_MAX_MS => {
                Self::After { carried_at }
            }
            _ => Self::Ground,
        }
    }
}
/// A tick that changed the keys adds this to the [`LipWatch`] score, and one that did not takes 1 off.
const LIP_HELD_SCORE: u8 = 3;
/// The score at which the guard gives a bot up for [`LIP_OFF_MS`].
const LIP_GIVE_UP: u8 = 30;
const LIP_OFF_MS: u32 = 3_000;
/// [`Feel::lip_guard_full`]: a body with no move key held is still a glide to stop when it is faster than this (m/s).
pub(super) const LIP_GLIDE_MPS: f32 = 0.5;
/// [`Feel::lip_guard_full`]: a bot the guard gave up is watched again when it has moved this far from where it was given up (m).
const LIP_RESUME_M: f32 = 0.5;

#[cfg(test)]
thread_local! {
    /// The bench's reason for the lip guard's last verdict that the keys fall (`Bot::bench_guard_why`): 1 the walk from the reckoned
    /// feet falls, 2 only the same walk a reckoning's error to a side falls ([`Feel::lip_guard_full`]'s sides), plus 2 when the lip
    /// was seen only on the floors about the reckoned feet (3, 4).
    static GUARD_WHY: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
    /// The floors the lip guard's last ask was made for (A269c): 0 a lip's, 1 only an open side's with a deep fall's route cost
    /// (`WalkGrid::near_fall`), 2 only an open side's with no route cost.
    static GUARD_FLOOR: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The lip guard's watch over its own hold on a bot: a guard that keeps changing a bot's keys has stopped its
/// walk, not saved it (a bot braked at a rim it must turn at, again and again). The score rises with each
/// tick the keys are changed and falls with each that they are not; past [`LIP_GIVE_UP`] the guard leaves
/// the bot's keys alone for [`LIP_OFF_MS`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum LipWatch {
    Watching(u8),
    /// Left off until this time (ms).
    Off(u32),
    /// [`Feel::lip_guard_full`]: given up at these feet with these keys held; watched again once the body has moved
    /// [`LIP_RESUME_M`] from them or holds other move keys. Asked for the glide of a stop meanwhile ([`LipMay::Glide`]).
    GaveUp { feet: Vec3, keys: u32 },
}

/// What the guard may do with a bot's keys this tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LipMay {
    /// Change them.
    Keys,
    /// Only the keys of a tick with no move key held, the glide of a stop.
    Glide,
    /// Leave them.
    No,
}

impl Default for LipWatch {
    fn default() -> Self {
        Self::Watching(0)
    }
}

impl LipWatch {
    /// The watch after a tick's verdict at `time`; whether the guard may change the keys this tick.
    fn after(self, guard: LipGuard, time: u32) -> (Self, bool) {
        match self {
            Self::Off(until) if time < until => (self, false),
            Self::Off(_) | Self::GaveUp { .. } => Self::Watching(0).after(guard, time),
            Self::Watching(score) => {
                let score = match guard {
                    LipGuard::Swapped(_) | LipGuard::Braked(_) => score.saturating_add(LIP_HELD_SCORE),
                    LipGuard::Doomed | LipGuard::Safe | LipGuard::Clear => score.saturating_sub(1),
                };
                if score >= LIP_GIVE_UP {
                    (Self::Off(time + LIP_OFF_MS), false)
                } else {
                    (Self::Watching(score), true)
                }
            }
        }
    }

    /// [`Self::after`] with [`Feel::lip_guard_full`]: the bot given up is not left for a timer but for where it is and what it
    /// presses (`feet`, `keys` now), and the guard may still change a tick with no move key.
    fn after_full(self, guard: LipGuard, time: u32, feet: Vec3, keys: u32) -> (Self, LipMay) {
        const MOVE: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;
        let score = match self {
            Self::GaveUp { feet: at, keys: held } => {
                if feet.distance_xz(at) < LIP_RESUME_M && keys & MOVE == held & MOVE {
                    return (self, LipMay::Glide);
                }
                #[cfg(test)]
                motor::counts::lip_gap(6);
                0
            }
            Self::Off(until) if time < until => return (self, LipMay::No),
            Self::Off(_) => 0,
            Self::Watching(score) => score,
        };
        let score = match guard {
            LipGuard::Swapped(_) | LipGuard::Braked(_) => score.saturating_add(LIP_HELD_SCORE),
            LipGuard::Doomed | LipGuard::Safe | LipGuard::Clear => score.saturating_sub(1),
        };
        if score >= LIP_GIVE_UP {
            #[cfg(test)]
            motor::counts::lip_gap(5);
            (Self::GaveUp { feet, keys }, LipMay::Glide)
        } else {
            (Self::Watching(score), LipMay::Keys)
        }
    }
}

/// [gave-up fall] Route distance ahead of `feet` (m) that a given-up guard's fall may come down on and be the route's way
/// (replaces fixed leg count so 0.25 m stairs/ledges and 10 m pulled straights share the same spatial window).
pub(super) const GAVE_UP_WAY_AHEAD_M: f32 = 3.0;

/// [gave-up fall] How far across a leg of the route the fall's end may be and be on it (m): the route's own line test's
/// [`body::RECKONING_M`] and the body's radius about it.
pub(super) const GAVE_UP_WAY_M: f32 = 0.75;

/// [gave-up fall] How far under a stop forecast's end its landing is looked for (m).
const GAVE_UP_GROUND_M: f32 = 10.0;

/// [gave-up fall] Where a stop forecast that ends in the air comes down: the client walker's ground under its end (the forecast stops
/// mid-fall: at Mamayev Kurgan (90.8, 30.6, 121.4), 1.1 m under the feet at 248.85 s, with its ground 2.0 m under them), else its end.
pub(super) fn gave_up_landing(grid: &mapdata::WalkGrid, end: Vec3) -> Vec3 {
    grid.walker_ground_below(end, end.y + 0.1, GAVE_UP_GROUND_M).map_or(end, |y| Vec3::new(end.x, y, end.z))
}

/// [gave-up fall] What a given-up guard does with a walk the full guard would change ([`fall_after_give_up`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum GaveUpFall {
    /// The asked keys' own forecast stays up: the walk is left alone.
    Up,
    /// It falls, but comes down on the route's way ahead: the walk is left alone.
    OnTheWay,
    /// It falls off the route's way: these keys instead (a swap or the brake).
    Changed(LipGuard),
}

/// [gave-up fall] A given-up guard's answer (`LipWatch::GaveUp`) to a walk the full guard would change: the asked keys' own forecast
/// alone, from the body the full guard starts from (the plain guard: no side bodies, no floors about the feet, no glide). Where it
/// falls and its end is not on the route's way (`on_way`: a floor the route walks to within its next legs, not one under them), its
/// brake or the first slower or straighter keys that stay up; else, and where nothing keeps the body up, the walk is left alone:
/// the give-up stops the guard steering a bot it keeps turning at a rim, not stopping a walk off it. Mamayev Kurgan (90.6, 31.6,
/// 120.3), 7e0eb5b0 bot 10: given up at 248.55 s after holding the keys 9 ticks, the motor's forward + sprint went out 7 ticks the
/// guard would have changed on 6 (the reckoning replayed on the recorded worlds and keys), and the body went 2.5 m over the rim, off
/// its route's way (its route went west, the fall east). The team-0 spawn rim of level_01 (81.5, 19.6, 42.4): the crouched walk
/// down it is the route's (the #2918 gate held it there 1.5 s).
#[allow(clippy::too_many_arguments)]
fn fall_after_give_up_of(
    plain: LipGuard,
    grid: &mapdata::WalkGrid,
    kin: &kin::Kinematics,
    me: &PlaceView,
    here: Option<NodeId>,
    turn: f32,
    keys: u32,
    planned: &[Vec3],
    hold: u32,
    kept: Option<body::KeptBody>,
    margin: f32,
    client: Option<(body::Estimate, f32)>,
    cached_path: Option<&[Vec3]>,
    on_way: impl Fn(Vec3) -> bool,
) -> GaveUpFall {
    match plain {
        changed @ (LipGuard::Swapped(_) | LipGuard::Braked(_)) => {
            let owned_path;
            let path = match cached_path {
                Some(path) => path,
                None => {
                    let view = body::Estimate { kept, ..body::Estimate::of_view(me, here) };
                    let (at, level) = client.unwrap_or((view, 1.0));
                    let stop = body::Stop { kin, level, grid, planned, hold, margin };
                    owned_path = body::stop_path(&at, keys, turn, &stop);
                    &owned_path
                }
            };
            match path.last() {
                Some(&end) if on_way(gave_up_landing(grid, end)) => GaveUpFall::OnTheWay,
                _ => GaveUpFall::Changed(changed),
            }
        }
        LipGuard::Clear | LipGuard::Safe | LipGuard::Doomed => GaveUpFall::Up,
    }
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn fall_after_give_up(
    grid: &mapdata::WalkGrid,
    kin: &kin::Kinematics,
    me: &PlaceView,
    turn: f32,
    keys: u32,
    planned: &[Vec3],
    hold: u32,
    kept: Option<body::KeptBody>,
    margin: f32,
    client: Option<(body::Estimate, f32)>,
    on_way: impl Fn(Vec3) -> bool,
) -> GaveUpFall {
    let here = grid.locate(me.feet, 1.5);
    let plain = lip_guard_with_node(grid, kin, me, here, turn, keys, planned, hold, false, kept, margin, client);
    fall_after_give_up_of(plain, grid, kin, me, here, turn, keys, planned, hold, kept, margin, client, None, on_way)
}

/// [lip client] The bot's client reckoned estimate and its speed level, where its reckoning keeps a client body (`Bot::reckoned`):
/// what the lip guard's forecast starts from.
fn client_estimate(bot: &Bot) -> Option<(body::Estimate, f32)> {
    bot.reckoning.reckoned.filter(|(at, _)| at.client.is_some())
}

/// [lip client] The lip guard's forecasts by the body they started from, on this server since the last match end (the match-end line).
pub(crate) mod lip_client {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    static CLIENT: AtomicU64 = AtomicU64::new(0);
    static VIEW: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn count(client: bool) {
        if client { &CLIENT } else { &VIEW }.fetch_add(1, Relaxed);
    }

    /// (from the client's body, from the view) since the last call, and zero again.
    pub(crate) fn take() -> (u64, u64) {
        (CLIENT.swap(0, Relaxed), VIEW.swap(0, Relaxed))
    }
}

/// [A388 step 2b] Everything [`lip_guard_with`] reads that changes within a match, bit for bit: the view's feet, velocity, yaw
/// and keys, the tick's turn and keys, the route's drop landings, the hold and the full guard (`pitch` and `kick` are never read
/// by the stop forecast and are excluded so aiming/recoil does not bust the memo cache; the grid and the tuning are the match's;
/// the forecast reads no time while no jump is under way, and none is in a forecast of keys without the jump). The same ask gets
/// the same answer, so a memo of the last one changes no decision.
/// [M7] The route's drop landings, which it reads too, are compared by [`LipMemo::answer`] against its own kept copy (no copy an ask).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LipAsk {
    feet: [u32; 3],
    velocity: [u32; 2],
    yaw: u32,
    view_keys: u32,
    turn: u32,
    keys: u32,
    hold: u32,
    full: bool,
    /// [A388 step 2b] The reckoning's kept controller the forecast starts from (compared field by field).
    kept: Option<body::KeptBody>,
    /// [fix-lip] The stop forecast's margin ([`body::Stop::margin`]).
    margin: u32,
    /// [lip client] The client reckoned estimate the centre forecast starts from, and its speed level (none: the view's).
    client: Option<(body::Estimate, u32)>,
}

impl LipAsk {
    #[allow(clippy::too_many_arguments)]
    fn of(me: &PlaceView, turn: f32, keys: u32, hold: u32, full: bool, kept: Option<body::KeptBody>, margin: f32, client: Option<(body::Estimate, f32)>) -> Self {
        Self {
            feet: point_bits(me.feet),
            velocity: [me.velocity[0].to_bits(), me.velocity[1].to_bits()],
            yaw: me.yaw.to_bits(),
            view_keys: me.keys,
            turn: turn.to_bits(),
            keys,
            hold,
            full,
            kept,
            margin: margin.to_bits(),
            // [lip client memo] The forecast reads no time while no jump is under way (no clip arc, the client's body not flying, no
            // press due, `air_until` 0), and never reads `pitch` or `kick` (aiming/recoil): zero them in the key.
            client: client.map(|(at, level)| {
                let timeless = !at.in_jump() && at.air_until == 0;
                (body::Estimate { time: if timeless { 0 } else { at.time }, pitch: 0.0, kick: 0.0, ..at }, level.to_bits())
            }),
        }
    }
}

/// Output of [`lip_guard_detail`], carrying the plain-centre fall and side-body facts so
/// `guard_keys_at`'s given-up check can reuse them without re-running `lip_guard_with(..., full: false, ...)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LipOutcome {
    guard: LipGuard,
    /// True when the body was on a plain lip (`plain == true`) and the asked keys' centre forecast failed.
    plain_falls: bool,
    /// True when at least one side body was evaluated (`full && speed > 0.3` with a located side floor).
    has_sides: bool,
}

/// [M2] The lip guard's key sets not played again within one ask (a repeat of the replacement list), every match on this server
/// since the last match end (the match-end line).
pub(super) mod lip_repeats {
    use std::sync::atomic::{AtomicU64, Ordering};

    static SKIPPED: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn skipped() {
        SKIPPED.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn take() -> u64 {
        SKIPPED.swap(0, Ordering::Relaxed)
    }
}

/// A point's bits, x, y, z.
fn point_bits(v: Vec3) -> [u32; 3] {
    [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()]
}

/// [A388 step 2b] A bot's last lip guard forecast and its ask ([`LipAsk`]), and the match's counts: forecasts asked anew, and the
/// same ask's answer used again (the log's match-end line). A body standing or pushing at a lip asks the same each tick.
#[derive(Clone, Debug, Default)]
pub(super) struct LipMemo {
    last: Option<(LipAsk, LipOutcome)>,
    /// [M7] The last ask's route drop landings, bit for bit (part of the ask; the buffer is kept between asks).
    planned: Vec<[u32; 3]>,
    /// The bench's reasons the forecast left (`GUARD_WHY`, `GUARD_FLOOR`), put back with a reused answer.
    #[cfg(test)]
    why: (u8, usize),
    pub(super) asked: u32,
    pub(super) reused: u32,
}

impl LipMemo {
    /// The answer to `ask` with the route's drop landings `planned`: the last one when it was the same ask, else `forecast`'s (kept
    /// for the next).
    fn answer(&mut self, ask: LipAsk, planned: &[Vec3], forecast: impl FnOnce() -> LipOutcome) -> LipOutcome {
        let same_planned = self.planned.len() == planned.len() && self.planned.iter().zip(planned).all(|(a, &b)| *a == point_bits(b));
        if let Some((last, outcome)) = &self.last
            && *last == ask
            && same_planned
        {
            self.reused += 1;
            #[cfg(test)]
            {
                GUARD_WHY.set(self.why.0);
                GUARD_FLOOR.set(self.why.1);
            }
            return *outcome;
        }
        self.asked += 1;
        let outcome = forecast();
        #[cfg(test)]
        {
            self.why = (GUARD_WHY.get(), GUARD_FLOOR.get());
        }
        self.last = Some((ask, outcome));
        if !same_planned {
            self.planned.clear();
            self.planned.extend(planned.iter().map(|&p| point_bits(p)));
        }
        outcome
    }
}

/// What the lip guard made of a tick's keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LipGuard {
    /// Not on a lip's floors, nor about to be: the keys as they are.
    Clear,
    /// The keys stop on the floor.
    Safe,
    /// These keys instead stop on the floor.
    Swapped(u32),
    /// None stops on the floor: these brake hardest.
    Braked(u32),
    /// None stops on the floor, and the body has no speed to brake.
    Doomed,
}

/// The lip guard: the keys `keys` of a tick (the view turns `turn` radians), played forward over the body
/// model to a stop ([`body::stays_up`]). Those that carry the body off a lip's floor, the walk's own
/// diagonal, a side step, the eight-way keys of a walk that aims, give way to the same without the side keys,
/// to none, or to the brake against the velocity, whichever stops on the floor first. `planned`: the landings
/// of the drops the route makes (a fall there is the route's). Every unplanned fall of the bench was off a
/// lip (`WalkGrid::near_lip`), with the keys pushing the body over or its glide carrying it.
#[cfg(test)]
pub(super) fn lip_guard(grid: &mapdata::WalkGrid, kin: &kin::Kinematics, me: &PlaceView, turn: f32, keys: u32, planned: &[Vec3], hold: u32) -> LipGuard {
    lip_guard_with(grid, kin, me, turn, keys, planned, hold, false, None, body::RECKONING_M, None)
}

/// The lip guard with the three gaps closed when `full` ([`Feel::lip_guard_full`]): a body with no move key held that still
/// glides is asked too (its stop is played, the brake against the velocity the way out); the floors [`body::RECKONING_M`]
/// about the reckoned feet count for a lip's floors (the reckoned floor may be off the lip's band while the body is on it); and a
/// walk is held when the same stop from the feet [`body::RECKONING_M`] to either side, where there is a floor, would fall.
/// `kept`: the reckoning's kept controller at the view's feet ([`body::Estimate::kept`]), which the forecast starts from (the client's
/// height on the rim and its crouch: the exe review of #1892); none: a standing body placed at the feet. `margin`: how far on along
/// its way the same stop must not fall either ([`body::Stop::margin`]: the bot's measured [`body::MeasuredError::margin_m`]).
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) fn lip_guard_with(
    grid: &mapdata::WalkGrid,
    kin: &kin::Kinematics,
    me: &PlaceView,
    turn: f32,
    keys: u32,
    planned: &[Vec3],
    hold: u32,
    full: bool,
    kept: Option<body::KeptBody>,
    margin: f32,
    client: Option<(body::Estimate, f32)>,
) -> LipGuard {
    let here = grid.locate(me.feet, 1.5);
    lip_guard_with_node(grid, kin, me, here, turn, keys, planned, hold, full, kept, margin, client)
}

#[allow(clippy::too_many_arguments)]
fn lip_guard_with_node(
    grid: &mapdata::WalkGrid,
    kin: &kin::Kinematics,
    me: &PlaceView,
    node: Option<NodeId>,
    turn: f32,
    keys: u32,
    planned: &[Vec3],
    hold: u32,
    full: bool,
    kept: Option<body::KeptBody>,
    margin: f32,
    client: Option<(body::Estimate, f32)>,
) -> LipGuard {
    lip_guard_detail(grid, kin, me, node, turn, keys, planned, hold, full, kept, margin, client).guard
}

#[allow(clippy::too_many_arguments)]
fn lip_guard_detail(
    grid: &mapdata::WalkGrid,
    kin: &kin::Kinematics,
    me: &PlaceView,
    node: Option<NodeId>,
    turn: f32,
    keys: u32,
    planned: &[Vec3],
    hold: u32,
    full: bool,
    kept: Option<body::KeptBody>,
    margin: f32,
    client: Option<(body::Estimate, f32)>,
) -> LipOutcome {
    const MOVE: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;
    let clear = LipOutcome { guard: LipGuard::Clear, plain_falls: false, has_sides: false };
    let speed = me.velocity[0].hypot(me.velocity[1]);
    // On a lip's floors, or about to be (the glide of a stop is a stride or more).
    let ahead = Vec3::new(me.feet.x + me.velocity[0] * LIP_LOOK_S, me.feet.y, me.feet.z + me.velocity[1] * LIP_LOOK_S);
    let on_lip = |node: Option<NodeId>| node.is_some_and(|node| grid.near_lip(node) || grid.is_lip(node));
    let glide = full && keys & MOVE == 0 && speed > LIP_GLIDE_MPS;
    if (keys & MOVE == 0 && !glide) || hold == 0 {
        return clear;
    }
    let ahead_node = (!on_lip(node)).then(|| grid.locate(ahead, 1.0)).flatten();
    let plain = on_lip(node) || on_lip(ahead_node);
    // The floors about the reckoned feet: the body is up to the reckoning's error from them.
    let about = full
        && !plain
        && [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
            .iter()
            .any(|&(dx, dz)| on_lip(grid.locate(Vec3::new(me.feet.x + dx * body::RECKONING_M, me.feet.y, me.feet.z + dz * body::RECKONING_M), 1.0)));
    if !(plain || about) {
        return clear;
    }
    #[cfg(test)]
    {
        if glide {
            motor::counts::lip_gap(0);
        } else if about {
            motor::counts::lip_gap(2);
        }
        GUARD_FLOOR.set(0);
    }
    // [lip client] The centre forecast starts from the bot's client reckoned body at its own level where it has one (the client's
    // body is the exe's: the exe replays of 2026-11-26), else from the view. The side bodies are the view's, moved a reckoning's
    // error across (a client body cannot be moved so).
    let view = body::Estimate { kept, ..body::Estimate::of_view(me, node) };
    let (at, level) = client.unwrap_or((view, 1.0));
    lip_client::count(client.is_some());
    let stop = body::Stop { kin, level, grid, planned, hold, margin };
    // The same body a reckoning's error to either side, where the floor is (across the way it goes).
    // [M7] Two at most, in an array (no Vec an ask): the same estimates in the same order.
    let sides: [Option<body::Estimate>; 2] = if full && speed > 0.3 {
        let (ux, uz) = (me.velocity[0] / speed, me.velocity[1] / speed);
        [(-uz, ux), (uz, -ux)].map(|(px, pz)| {
            let feet = Vec3::new(me.feet.x + px * body::RECKONING_M, me.feet.y, me.feet.z + pz * body::RECKONING_M);
            let node = grid.locate(feet, 0.5)?;
            Some(body::Estimate { feet, node: Some(node), kept: None, ..view })
        })
    } else {
        [None, None]
    };
    let has_sides = sides[0].is_some() || sides[1].is_some();
    // Hoist step `k = 0` once per body (`StopStep0`): `ClientBody::tick` is 1 input behind so `k = 0`
    // depends only on `(at.keys, at.yaw)` and fails fast across all 6 candidate `tries`.
    let centre0 = body::StopStep0::of(&at, &stop);
    let mut side0: [Option<body::StopStep0>; 2] = [None, None];
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum SideResult {
        Up,
        Fails,
        /// A side body failed on step `k = 0` (independent of candidate keys): no try can pass.
        AlwaysFails,
    }
    let mut sides_up = |k: u32| -> SideResult {
        for idx in 0..2 {
            let Some(ref side) = sides[idx] else { continue };
            let prepared = side0[idx].get_or_insert_with(|| body::StopStep0::of(side, &stop));
            if prepared.failed() {
                return SideResult::AlwaysFails;
            }
            if !prepared.stays_up(k, turn, &stop) {
                return SideResult::Fails;
            }
        }
        SideResult::Up
    };
    // [M2] The asked keys' centre forecast, played once: the sides are played only when it stays up (as `up` does), and the
    // test-only `sides_only` count below reads it rather than playing it again.
    let centre_up = !centre0.failed() && centre0.stays_up(keys, turn, &stop);
    let initial_sides = if centre_up { sides_up(keys) } else { SideResult::Fails };
    let guard = {
        if centre_up && initial_sides == SideResult::Up {
            LipGuard::Safe
        } else {
            #[cfg(test)]
            let sides_only = full && centre_up;
            #[cfg(test)]
            if sides_only {
                motor::counts::lip_gap(4);
            }
            #[cfg(test)]
            GUARD_WHY.set(1 + u8::from(sides_only) + 2 * u8::from(about));
            let brake = (speed > 0.5).then(|| {
                let relative = kin::wrap(kin::yaw_of([-me.velocity[0], -me.velocity[1]]) - (me.yaw + turn));
                (keys & !MOVE) | motor::keys_toward(relative)
            });
            // If centre or a side already failed at `k = 0`, no candidate key set can stay up.
            let found = if centre0.failed() || initial_sides == SideResult::AlwaysFails {
                None
            } else {
                // The same walk slower (no sprint, then crouched), then without the side keys, then none, then the brake.
                let walk = keys & !key::SPRINT;
                let straight = keys & !(key::LEFT | key::RIGHT);
                // [M2] A key set the list gave before is not played again: `up` is a function of the keys alone within one ask, and an
                // earlier one was not up (the search stops at the first that is). The list repeats some (with no side key held,
                // `straight == keys` and `(straight & !SPRINT) | CROUCH == walk | CROUCH`; the brake may be any of them).
                let tries = [Some(walk), Some(walk | key::CROUCH), Some(straight), Some((straight & !key::SPRINT) | key::CROUCH), Some(keys & !MOVE), brake];
                let mut found = None;
                for (i, &k) in tries.iter().enumerate() {
                    let Some(k) = k.filter(|&k| k != keys) else { continue };
                    if tries[..i].contains(&Some(k)) {
                        lip_repeats::skipped();
                        continue;
                    }
                    if !centre0.stays_up(k, turn, &stop) {
                        continue;
                    }
                    match sides_up(k) {
                        SideResult::Up => {
                            found = Some(k);
                            break;
                        }
                        SideResult::Fails => {}
                        SideResult::AlwaysFails => break,
                    }
                }
                found
            };
            match (found, brake) {
                (Some(found), _) => LipGuard::Swapped(found),
                (None, Some(brake)) => LipGuard::Braked(brake),
                (None, None) => LipGuard::Doomed,
            }
        }
    };
    #[cfg(test)]
    if matches!(guard, LipGuard::Swapped(_) | LipGuard::Braked(_)) {
        if glide {
            motor::counts::lip_gap(1);
        } else if about {
            motor::counts::lip_gap(3);
        }
    }
    LipOutcome { guard, plain_falls: plain && !centre_up, has_sides }
}

/// Horizontal distance from the unstick start position past which [`unstick_replay`] exits early, m.
const UNSTICK_CLEAR_M: f32 = 0.6;

/// The unstick replay's tick, if one is under way: its keys for a few ticks, the jump on the first. Exits early once
/// the body moves more than [`UNSTICK_CLEAR_M`] from where unstick started. For [`super::UnstickKind::Floor`] replays,
/// runs `guard_keys` so unstick cannot walk off a ledge (cancelling the replay if the lip guard brakes or swaps keys).
/// [#2081] Its move keys pass the own-trap guard (a jump press left to the route, as everywhere).
#[cfg(test)]
fn unstick_replay(bot: &mut Bot, me: &PlaceView, tactics: &Tactics, tuning: &Tuning, time: u32) -> Option<Decision> {
    let here = tactics.world.grid.locate(me.feet, 1.5);
    let mut route_prog = RouteProgressCache::default();
    unstick_replay_at(bot, me, here, tactics, tuning, time, &mut route_prog)
}

fn unstick_replay_at(
    bot: &mut Bot,
    me: &PlaceView,
    here: Option<NodeId>,
    tactics: &Tactics,
    tuning: &Tuning,
    time: u32,
    route_prog: &mut RouteProgressCache,
) -> Option<Decision> {
    let unstick = bot.freeing.unstick?;
    if unstick.keys == 0 {
        bot.freeing.unstick = None;
        return None;
    }
    let moved = me.feet.distance_xz(unstick.start);
    if moved > UNSTICK_CLEAR_M {
        log::debug!(
            "bot {} unstick_replay exited early after moving {:.2} m ({} ticks left)",
            bot.place,
            moved,
            unstick.ticks
        );
        // [NV1] A hop not yet pressed (still turning or waiting for the ground) and the body off its start: no hop, and its
        // turn stopped.
        if let super::UnstickPress::Facing { yaw, .. } = unstick.press {
            bot.motor.stop_turn();
            bot.logs.nav_log.push(
                super::nav_log::Kind::Jump,
                time,
                format!(
                    "{}unstick: hop along {:.0} deg dropped with no key: the body {moved:.2} m off its start at ({:.2}, {:.2}, {:.2})",
                    super::nav_log::PREFIX,
                    yaw.to_degrees(),
                    me.feet.x,
                    me.feet.y,
                    me.feet.z
                ),
            );
        }
        bot.freeing.unstick = None;
        return None;
    }
    // [NV1] A hop along a turned way: the view turns to it first, with no key, at the bots' own turn limits; its keys go out on
    // the first tick it faces the way with the body on the ground (as the lip guard tells it), its hold counted from there. A
    // body off the ground (the catch's world showed it on the spot; it has walked off since: the bench's two hops that "fell"
    // of 2026-12-05 were pressed 6 ticks into such a fall) waits. A turn or a wait not done within its ticks presses nothing.
    if let super::UnstickPress::Facing { yaw, turn_ticks } = unstick.press
        && (kin::wrap(yaw - me.yaw).abs() > super::stuck::HOP_FACE_RAD
            || bot.reckoning.footing != motor::Footing::Ground
            || bot.reckoning.reckoned_kept.is_some_and(|kept| kept.airborne()))
    {
        if turn_ticks == 0 {
            bot.motor.stop_turn();
            bot.logs.nav_log.push(
                super::nav_log::Kind::Jump,
                time,
                format!(
                    "{}unstick: hop along {:.0} deg given up with no key: {} at ({:.2}, {:.2}, {:.2})",
                    super::nav_log::PREFIX,
                    yaw.to_degrees(),
                    if kin::wrap(yaw - me.yaw).abs() > super::stuck::HOP_FACE_RAD { "not faced in its ticks" } else { "off the ground" },
                    me.feet.x,
                    me.feet.y,
                    me.feet.z
                ),
            );
            bot.freeing.unstick = None;
            return None;
        }
        bot.freeing.unstick = Some(super::Unstick { press: super::UnstickPress::Facing { yaw, turn_ticks: turn_ticks - 1 }, ..unstick });
        let pose = motor::Pose { feet: me.feet, yaw: me.yaw, pitch: me.pitch, ..Default::default() };
        bot.motor.view.turn_time = None;
        bot.motor.view.track = None;
        let turn = bot.motor.turn_to(&pose, yaw);
        bot.reflex.skipped_tick(time);
        let keys = jumping(bot, 0, None, me.feet, time);
        return Some(Decision { keys, turn });
    }
    // [NV1] The hop goes out this tick: the spot's hop is made (a world off the spot after it tells it freed the body).
    if let super::UnstickPress::Facing { yaw, turn_ticks } = unstick.press {
        bot.stuck.hopped(time, unstick.start);
        bot.logs.nav_log.push(
            super::nav_log::Kind::Jump,
            time,
            format!(
                "{}unstick: hop pressed along {:.0} deg ({} turn ticks left) at ({:.2}, {:.2}, {:.2})",
                super::nav_log::PREFIX,
                yaw.to_degrees(),
                turn_ticks,
                me.feet.x,
                me.feet.y,
                me.feet.z
            ),
        );
    }
    bot.freeing.unstick = (unstick.ticks > 1).then_some(super::Unstick {
        keys: unstick.keys & !key::JUMP,
        ticks: unstick.ticks - 1,
        start: unstick.start,
        kind: unstick.kind,
        press: super::UnstickPress::Now,
    });
    // [S5] Along a thin top (last tick's mode) only the escape keys that step along its line, by their way in the world (the
    // keys are the view's); on or onto one with no line to judge by, no move key at all: a step off the line is off the top.
    const MOVES: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT;
    let kept = match bot.motor.steering.precise {
        super::precise::Precise::Steer { line, .. } => line.keys_along(unstick.keys, me.yaw),
        super::precise::Precise::Guard => unstick.keys & !MOVES,
        super::precise::Precise::Off => unstick.keys,
    };
    if kept != unstick.keys {
        super::precise::counts::add(super::precise::counts::Slot::Escape);
    }
    let keys = kept;
    bot.motor.view.turn_time = None;
    bot.motor.view.track = None;
    let mut decision = Decision { keys, ..bot.motor.rest() };
    if unstick.kind == super::UnstickKind::Floor && decision.keys & key::JUMP == 0 {
        let before = decision.keys;
        guard_keys_at(bot, &mut decision, me, here, tactics, tuning, time, route_prog);
        if decision.keys != before {
            log::debug!(
                "bot {} unstick_replay cancelled by lip_guard ({:#x} -> {:#x}) at ({:.2}, {:.2}, {:.2})",
                bot.place,
                before,
                decision.keys,
                me.feet.x,
                me.feet.y,
                me.feet.z
            );
            bot.freeing.unstick = None;
        }
    }
    let by = (decision.keys & key::JUMP != 0 && !bot.motor.route_jump.carrying).then_some("unstick");
    bot.reflex.skipped_tick(time);
    let keys = if decision.keys & key::JUMP != 0 {
        decision.keys
    } else {
        let lip_ok = lip_ok_of(me, here, tactics, tuning, decision.turn.0, route_prog);
        traps::guard_own_traps_at(bot, decision.keys, decision.turn.0, me, here, tuning, &tactics.world.grid, lip_ok, time).unwrap_or(decision.keys)
    };
    let keys = jumping(bot, keys, by, me.feet, time);
    Some(Decision { keys, ..decision })
}

/// [#2081] Whether keys stay up by the lip guard's own test ([`lip_guard_with`], with the inputs [`guard_keys`] gives it): for the
/// own-trap guard's replacement keys. Always with the lip guard off (`Feel::lip_guard_ticks` 0).
/// Computed lazily so ticks where the own-trap guard is clear (~99.9%) skip `route.progress` and `Vec<Vec3>` allocation.
fn lip_ok_of<'a>(
    me: &'a PlaceView,
    here: Option<NodeId>,
    tactics: &'a Tactics,
    tuning: &'a Tuning,
    turn: f32,
    route_prog: &'a mut RouteProgressCache,
) -> impl FnMut(&mut Bot, u32) -> bool + use<'a> {
    let mut planned: Option<Vec<Vec3>> = None;
    move |bot: &mut Bot, keys: u32| {
        let hold = bot.motor.feel.lip_guard_ticks;
        if hold == 0 {
            return true;
        }
        let planned = planned.get_or_insert_with(|| {
            bot.routing.route.as_mut().map_or_else(Vec::new, |(route, _)| {
                let (walked, _) = route_prog.of(route, me.feet);
                route.drop_landings(walked, PLANNED_DROP_M)
            })
        });
        let full = true;
        let kept = bot.reckoning.reckoned_kept;
        let client = client_estimate(bot);
        let margin = bot.reckoning.reckon_error.margin_m(me.speed());
        matches!(
            lip_guard_with_node(&tactics.world.grid, &tuning.kin, me, here, turn, keys, planned, hold, full, kept, margin, client),
            LipGuard::Clear | LipGuard::Safe
        )
    }
}

/// [fix-lip] A take-off this near the feet (across) is the route's own for the guard's take-off note.
const TAKE_OFF_NOTE_M: f32 = 2.0;

/// [fix-lip] The take-off of a jump or drop link of the route's leg the body is on or the next, within [`TAKE_OFF_NOTE_M`] across
/// of `feet`: the link's word and its take-off (the nearest).
fn take_off_near(route: &super::path::Route, feet: Vec3) -> Option<(&'static str, Vec3)> {
    use super::path::Leap;
    let points = route.points();
    let drops = route.drop_landings(route.walked(), route.length());
    (route.segment() + 1..points.len())
        .take(2)
        .filter_map(|k| {
            let word = match points[k].jump {
                Some(Leap::Ledge) => "ledge",
                Some(Leap::SprintLedge) => "sprint-ledge",
                Some(Leap::Gap(_)) => "gap",
                Some(Leap::SprintGap(_)) => "sprint-gap",
                None if drops.contains(&points[k].at) => "drop",
                None => return None,
            };
            let take_off = points[k - 1].at;
            (take_off.distance_xz(feet) <= TAKE_OFF_NOTE_M).then_some((word, take_off))
        })
        .min_by(|a, b| a.1.distance_xz(feet).total_cmp(&b.1.distance_xz(feet)))
}

/// [keys] A swap of the lip guard is held at least this many ticks (200 ms): a crouch it swaps in, and the walk keys it gave for the
/// motor's same keys. The guard's forecast holds a tick's keys `lip_guard_ticks` (2) and asks again each tick, so a swap went back
/// to the motor's keys the next tick they stopped on the floor again: the crouch key for one input, the walk set back and forth.
/// In the owner's 14 local matches the bots held the crouch one input 3,197 times (585 on the tick of a "swapped to +CROUCH" note;
/// the note writes one line a kind a bot in 2 s), the owner never (his shortest holds 400 ms, p10); his walk sets are held 300 ms
/// (median), the bots' 150 ms. The key-source trace of one bench match (level_06 batteries, seed 1, `key_sources`): 107 of 110
/// one-tick crouches were the guard's, and the guard owned a walk set in 1,177 of 5,252 changes and in 265 of 667 chatters.
/// Each held tick is still asked of the guard with the held keys.
pub(super) const LIP_HOLD_TICKS: u32 = 4;

/// [keys] What the lip guard's last swap holds ([`LIP_HOLD_TICKS`]).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct LipHold {
    /// The crouch it swapped in, held to this time, ms.
    crouch_until: Option<u32>,
    /// Its swap of the walk: the motor's walk keys and sprint it was asked, those it gave, held to this time, ms.
    walk: Option<LipWalk>,
    /// This tick's keys before the holds: what a swap this tick was asked of the motor.
    unheld: u32,
}

#[derive(Clone, Copy, Debug)]
struct LipWalk {
    asked: u32,
    gave: u32,
    until: u32,
}

/// The walk keys and the sprint: what a held swap of the walk keeps.
const LIP_WALK_KEYS: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;

impl LipHold {
    /// The swap the guard made this tick (to `to`, at `time`), held from the next tick.
    fn swapped(&mut self, to: u32, time: u32) {
        let asked = self.unheld;
        let until = time + (LIP_HOLD_TICKS - 1) * super::anomalies::TICK_MS;
        if to & key::CROUCH != 0 && asked & key::CROUCH == 0 {
            self.crouch_until = Some(until);
        }
        // A swap to no walk key (a stop) or a `LipGuard::Braked` reverse thrust is not held: holding either
        // re-triggers `glide`/`Braked` loops on the next ticks, burns `LipWatch` into `GaveUp`, and causes
        // unplanned falls. The motor's walk is asked again at once.
        let (asked, gave) = (asked & LIP_WALK_KEYS, to & LIP_WALK_KEYS);
        if gave != asked && gave & !key::SPRINT != 0 {
            self.walk = Some(LipWalk { asked, gave, until });
        }
    }

    /// This tick's keys with the swaps still held: the crouch to its end, the walk while the motor asks the same keys. Not on a jump's
    /// line-up, a press, a carried jump or a forecast press's flight (they let the crouch go and walk their own way).
    fn hold(&mut self, keys: u32, time: u32, jumping: bool) -> u32 {
        if jumping {
            *self = Self { unheld: keys, ..Self::default() };
            return keys;
        }
        self.unheld = keys;
        let mut keys = keys;
        match self.walk {
            Some(walk) if time <= walk.until && keys & LIP_WALK_KEYS == walk.asked => keys = (keys & !LIP_WALK_KEYS) | walk.gave,
            Some(_) => self.walk = None,
            None => {}
        }
        match self.crouch_until {
            Some(until) if time <= until => keys = (keys | key::CROUCH) & !key::SPRINT,
            Some(_) => self.crouch_until = None,
            None => {}
        }
        keys
    }
}

/// [keys] The lip guard's swaps held to their end ([`LipHold`]), before the guard asks this tick's keys.
fn lip_held(bot: &mut Bot, decision: &mut Decision, time: u32) {
    let jumping = bot.motor.lining_up() || bot.motor.jumped().is_some() || bot.motor.route_jump.carrying || bot.motor.press_flight();
    decision.keys = bot.lips.lip_hold.hold(decision.keys, time, jumping);
    bot.keying.key_tick.after(super::key_sources::Stage::LipGuard, decision.keys);
}

/// [keys] The floor's kind under `here` for the motor ([`motor::Floor`]): an edge on a lip's floor, next to a lip or a fall, or off the grid.
fn floor_kind_of(grid: &mapdata::WalkGrid, here: Option<NodeId>) -> motor::Floor {
    match here {
        Some(node) if !(grid.is_lip(node) || grid.near_lip(node) || grid.near_fall(node)) => motor::Floor::Open,
        _ => motor::Floor::Edge,
    }
}

/// Whether K1 `costed_corridor`'s `room` still routes through all exposed covered regions of `plain`
/// (and covers every waypoint and exposed-span region of `plain`): when true, the coarse region search
/// found no way round the lane, so running the fine-grid whole-route search is futile.
#[allow(clippy::too_many_arguments)]
fn corridor_keeps_plain_exposure(
    grid: &mapdata::WalkGrid,
    regions: &mapdata::regions::Regions,
    plain: &path::Route,
    heights: path::RouteHeight,
    seen: &threat::Exposure,
    covered: &threat::Covered,
    free: &[u32],
    room: &[bool],
) -> bool {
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

/// [body physics S4b] A line-up's back or side keys are judged by the lip guard while the feet are within this of the take-off's
/// height, m ([`guard_keys`]): on the take-off's floor, not up on the landing.
const LINE_UP_LEVEL_M: f32 = 0.35;

/// [`lip_guard_with`] on the tick's decision.
#[cfg(test)]
fn guard_keys(bot: &mut Bot, decision: &mut Decision, me: &PlaceView, tactics: &Tactics, tuning: &Tuning, time: u32) {
    let here = tactics.world.grid.locate(me.feet, 1.5);
    let mut route_prog = RouteProgressCache::default();
    guard_keys_at(bot, decision, me, here, tactics, tuning, time, &mut route_prog);
}

#[allow(clippy::too_many_arguments)]
fn guard_keys_at(
    bot: &mut Bot,
    decision: &mut Decision,
    me: &PlaceView,
    here: Option<NodeId>,
    tactics: &Tactics,
    tuning: &Tuning,
    time: u32,
    route_prog: &mut RouteProgressCache,
) {
    #[cfg(test)]
    {
        bot.bench.bench_guard = 0;
    }
    // Off (the default): nothing is looked at.
    if bot.motor.feel.lip_guard_ticks == 0 {
        return;
    }
    // [fix-lip] The route jump's flight: on the ground is the reckoned body neither in an arc or a fall nor its kept controller off
    // the ground.
    let on_ground = bot.reckoning.footing == motor::Footing::Ground && !bot.reckoning.reckoned_kept.is_some_and(|kept| kept.airborne());
    let was = bot.jumping.jump_air;
    bot.jumping.jump_air = bot.jumping.jump_air.next(bot.motor.route_jump.carrying, on_ground, time);
    // A jump (the route's, a hop) goes off the floor on purpose; [A1b] so does a body let go at a walk-off's release. [press forecast]
    // A body the press forecast stops (no press from this walk-in: it coasts up to `motor::let_go_travel_m` on) is judged as any.
    // [press forecast] A forecast press in its flight is left too (`Motor::press_flight`): the forecast flew it to its landing.
    // [body physics S4b] A line-up is left only while it walks straight ahead (forward, no back or side key): a line-up whose view
    // the fight holds on an enemy walks to its point with back and side keys, off the take-off's sides (the S4a gates' batt-m8-s2
    // bot 7: 0x8a / 0x89 / 0x85 with AIM and FIRE, off the gap take-off at (-2.8, 34.9, 29.9) twice), and is judged as any walk.
    // Only at the take-off's level (within [`LINE_UP_LEVEL_M`] of the route's take-off near the feet): a body up on the landing,
    // still lining up, is left as before (tdm-m3-s1: braked to back and left there, it walked off the top it had landed on).
    let straight = decision.keys & (key::BACK | key::LEFT | key::RIGHT) == 0;
    let at_take_off = bot
        .routing.route
        .as_ref()
        .and_then(|(route, _)| take_off_near(route, me.feet))
        .is_some_and(|(_, take_off)| (me.feet.y - take_off.y).abs() <= LINE_UP_LEVEL_M);
    if decision.keys & key::JUMP != 0
        || (bot.motor.lining_up() && !bot.motor.press_stops() && (straight || !at_take_off))
        || bot.motor.press_tapping()
        || bot.motor.letting_go()
        || bot.motor.press_flight()
    {
        let rule = if decision.keys & key::JUMP != 0 {
            "jump pressed"
        } else if bot.motor.press_flight() {
            "the forecast's press in its flight"
        } else if bot.motor.press_tapping() {
            "the forecast's placement tap"
        } else if bot.motor.lining_up() {
            "lining up"
        } else {
            "walk-off let go"
        };
        take_off_note(bot, me, here, tactics, tuning, decision, time, "left", rule, None);
        #[cfg(test)]
        {
            bot.bench.bench_guard = 5;
        }
        return;
    }
    // [fix-lip] A route jump carried through its clip (`jump_carry`, `Feel::carry_jumps`): the carry has the last word on the tick's
    // keys (forward and the sprint as pressed, `JumpCarry::hold`, applied after this guard in `drive_tick`), so a brake or a swap here
    // changed no key the client got. It only wrote a "braked" line (the spot suite counted it as the start's error) and fed the
    // give-up watch (`LipWatch`) a held tick for each tick of the flight, which could leave the guard given up after the landing.
    if bot.motor.route_jump.carrying {
        take_off_note(bot, me, here, tactics, tuning, decision, time, "left", "carried jump", None);
        #[cfg(test)]
        {
            bot.bench.bench_guard = 5;
        }
        return;
    }
    // [fix-lip] Flown on after the carry, not yet on the ground: the guard leaves it as it left the carry (`JumpAir`). The first such
    // tick of a flight writes a line.
    if let JumpAir::After { .. } = bot.jumping.jump_air {
        jump_air_left::left();
        if matches!(was, JumpAir::Carried { .. }) {
            let speed = me.velocity[0].hypot(me.velocity[1]);
            bot.logs.nav_log.push(
                super::nav_log::Kind::Guard,
                time,
                format!(
                    "{}lip guard left in a route jump's flight after its carry at ({:.2}, {:.2}, {:.2}), speed {speed:.2} m/s, until on the ground",
                    super::nav_log::PREFIX,
                    me.feet.x,
                    me.feet.y,
                    me.feet.z
                ),
            );
        }
        take_off_note(bot, me, here, tactics, tuning, decision, time, "left", "a route jump's flight after its carry", None);
        #[cfg(test)]
        {
            bot.bench.bench_guard = 5;
        }
        return;
    }
    // [drop give-ups] The route's own drop, from the stop forecast's reach before its take-off to its landing: the body goes over
    // this lip by the drop's own script (walked on along its line, let go: the walk the builder proved lands on the drop's landing,
    // `drop_check` / `drop_lands`), which the forecast of a stop does not play. The stop's fall at the lip was judged unplanned
    // where it came down off [`body::PLANNED_LANDING_M`] of the landing, and the guard braked the route's own drop: the route lost it
    // and planned again (7 of 20 drops given up, fix-builder's diagnostic match of 2026-11-19, level_02; on its edge strip a drop
    // 0.71 m across braked 30 ticks). Only on the route's line (within [`body::RECKONING_M`] of it).
    // The reach is the stop forecast's own travel: it holds the keys `lip_guard_ticks`, lets go over the blend and plays 2 ticks more
    // (`body::stays_up`), at the level 1.0 of `lip_guard_with`'s `Stop`, so never faster than the body moves now or the client's cap
    // on those keys (`max_speed` 0x2DC010, `mapdata::controller::speed::cap`), and looks `RECKONING_M` further. A body at rest on the
    // level_02 strip's bar 0.71 m before the match's own gap drop (11.20, 19.40, 37.72) has no speed yet, and its forecast walks
    // over that lip: a reach of the speed now (0.30 m) braked it 4 ticks.
    let gait = if kin::Kinematics::sprint_state(decision.keys) {
        mapdata::controller::speed::Gait::Sprint
    } else {
        use mapdata::controller::speed::{Gait, Heading, Stance};
        Gait::Move { stance: Stance::Stand, heading: Heading::Forward, aiming: false }
    };
    let top = me.velocity[0].hypot(me.velocity[1]).max(mapdata::controller::speed::cap(gait, 1.0));
    let reach = top * kin::TICK_S * (tuning.kin.blend_ticks + bot.motor.feel.lip_guard_ticks + 2) as f32 + body::RECKONING_M;
    // And only the route's way there: the guard's own stop forecast of these keys (`lip_guard_with`'s main body) stays on the route's
    // line ([`body::RECKONING_M`]) until it is down a lip's height. Keys that carry the body off the line first (a side step toward a
    // side rim, a swerve) are not the drop's walk, and the guard judges them as any other.
    let kept = bot.reckoning.reckoned_kept;
    let client = client_estimate(bot);
    let hold = bot.motor.feel.lip_guard_ticks;
    let (planned, own_drop, own_drop_path) = bot.routing.route.as_mut().map_or_else(
        || (Vec::new(), OwnDrop::NoRoute, None),
        |(route, _)| {
            let (walked, off) = route_prog.of(route, me.feet);
            let planned = route.drop_landings(walked, PLANNED_DROP_M);
            // [fix-lip] A body already over the edge of the route's own walk-off (its take-off behind, within reach, and no ground of the
            // client's walker within a step under the feet: the walk-off came, `body::kept_off_ground`'s test) is down the drop: a brake
            // there is the air control against it.
            let grid = &tactics.world.grid;
            let over_own_edge = || {
                route.walk_off_behind(walked, reach)
                    && grid.has_client_walker()
                    && grid.walker_ground_below(me.feet, me.feet.y + 0.1, 0.1 + grid.body().step).is_none()
            };
            // Over it, the line is no test: the body's drift off it in its first air steps grows with its speed (the suite's S101 0.31 m
            // and 0.64 m, S306 0.41 m, S377 1.02 m), and a brake in the air is only the air control against the drop.
            let over = off > body::RECKONING_M && over_own_edge();
            let line_m = if over { f32::INFINITY } else { body::RECKONING_M };
            let (own, path) = if off > line_m {
                (OwnDrop::OffLine(off), None)
            } else if !route.walk_off_within(walked, reach) {
                (OwnDrop::NotInReach(reach), None)
            } else {
                // [lip client] From the client's body where the bot reckons one, as the guard below.
                let (at, level) = client.unwrap_or((body::Estimate { kept, ..body::Estimate::of_view(me, here) }, 1.0));
                let stop = body::Stop { kin: &tuning.kin, level, grid, planned: &planned, hold, margin: body::RECKONING_M };
                let path = body::stop_path(&at, decision.keys, decision.turn.0, &stop);
                if route.walk_off_path_on_line(walked, reach, &path, line_m) {
                    (OwnDrop::Own, None)
                } else {
                    (OwnDrop::ForecastOffLine, Some(path))
                }
            };
            (planned, own, path)
        },
    );
    let own_walk_off = own_drop == OwnDrop::Own;
    if own_walk_off {
        take_off_note(bot, me, here, tactics, tuning, decision, time, "left", "the route's own walk-off", None);
        walk_off_guards::left();
        #[cfg(test)]
        {
            bot.bench.bench_guard = 5;
        }
        return;
    }
    let full = true;
    // [fix-lip] The stop forecast's margin: the reckoning's error the bot measured at its last worlds, at most `RECKONING_M`.
    // Widen slightly on floors adjacent to a fixed lethal damage zone so drift cannot step off a rim into instant death.
    const LETHAL_LIP_MARGIN_EXTRA_M: f32 = 0.15;
    let mut margin = bot.reckoning.reckon_error.margin_m(me.speed());
    if here.is_some_and(|node| tactics.near_lethal_zone(node)) {
        margin = (margin + LETHAL_LIP_MARGIN_EXTRA_M).max(body::RECKONING_M);
    }
    let hold = bot.motor.feel.lip_guard_ticks;
    let kept = bot.reckoning.reckoned_kept;
    const MOVE: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;
    // [gave-up fall] Still given up on a moving tick where `full = false` and `full = true` agree on whether the asked keys fall
    // (`speed <= 0.3` has no side bodies; `speed > 0.5` always has a brake so `full = true` cannot turn a fall into `Doomed`):
    // `after_full` stays in `GaveUp` (`LipMay::Glide`) regardless of `guard`, so skip the 21-forecast `full = true` pass and ask
    // `fall_after_give_up`'s plain (`full = false`) forecast directly (memoized in `bot.lip_memo`).
    let speed = me.velocity[0].hypot(me.velocity[1]);
    let gave_up_move = full
        && decision.keys & MOVE != 0
        && (speed <= 0.3 || speed > 0.5)
        && matches!(
            bot.lips.lip_watch,
            LipWatch::GaveUp { feet: at, keys: held }
                if me.feet.distance_xz(at) < LIP_RESUME_M && decision.keys & MOVE == held & MOVE
        );
    let on_way = |end: Vec3| {
        let hit = bot.routing.route.as_ref().is_some_and(|(route, _)| {
            route.ends_on_way(route.segment(), me.feet, end, GAVE_UP_WAY_AHEAD_M, GAVE_UP_WAY_M, mapdata::grid::LIP_DROP_M)
        });
        if hit {
            log::trace!(
                "gave-up fall let through on route way (within {GAVE_UP_WAY_AHEAD_M:.1} m): bot {} feet ({:.2},{:.2},{:.2}) end ({:.2},{:.2},{:.2})",
                me.place, me.feet.x, me.feet.y, me.feet.z, end.x, end.y, end.z
            );
        }
        hit
    };
    let finish_gave_up = |fall: GaveUpFall| -> (LipGuard, bool) {
        #[cfg(test)]
        match fall {
            GaveUpFall::Changed(_) => motor::counts::lip_gap(8),
            GaveUpFall::OnTheWay => motor::counts::lip_gap(9),
            GaveUpFall::Up => {}
        }
        match fall {
            GaveUpFall::Changed(changed) => (changed, true),
            GaveUpFall::OnTheWay | GaveUpFall::Up => (LipGuard::Clear, false),
        }
    };
    // [gave-up fall] The keys of a given-up guard changed because their own forecast falls (`fall_after_give_up`), for the note.
    let (guard, gave_up_fall) = if gave_up_move {
        let ask = LipAsk::of(me, decision.turn.0, decision.keys, hold, false, kept, margin, client);
        let plain = bot
            .lips.lip_memo
            .answer(ask, &planned, || {
                lip_guard_detail(&tactics.world.grid, &tuning.kin, me, here, decision.turn.0, decision.keys, &planned, hold, false, kept, margin, client)
            })
            .guard;
        let fall = fall_after_give_up_of(
            plain,
            &tactics.world.grid,
            &tuning.kin,
            me,
            here,
            decision.turn.0,
            decision.keys,
            &planned,
            hold,
            kept,
            margin,
            client,
            own_drop_path.as_deref(),
            on_way,
        );
        finish_gave_up(fall)
    } else {
        let outcome = if matches!(bot.lips.lip_watch, LipWatch::Off(until) if time < until) {
            LipOutcome { guard: LipGuard::Clear, plain_falls: false, has_sides: false }
        } else {
            let ask = LipAsk::of(me, decision.turn.0, decision.keys, hold, full, kept, margin, client);
            bot.lips.lip_memo.answer(ask, &planned, || {
                lip_guard_detail(&tactics.world.grid, &tuning.kin, me, here, decision.turn.0, decision.keys, &planned, hold, full, kept, margin, client)
            })
        };
        let guard = outcome.guard;
        if full {
            let (watch, may) = bot.lips.lip_watch.after_full(guard, time, me.feet, decision.keys);
            bot.lips.lip_watch = watch;
            match may {
                LipMay::Keys => (guard, false),
                // Given up on a stationary (`held & MOVE == 0`) self-induced brake loop: stop applying `glide`
                // brakes forever, while still braking genuine glides when `GaveUp` was entered while moving.
                LipMay::Glide
                    if decision.keys & MOVE == 0
                        && matches!(bot.lips.lip_watch, LipWatch::GaveUp { keys: held, .. } if held & MOVE == 0) =>
                {
                    (LipGuard::Clear, false)
                }
                // Given up: only the glide of a tick with no move key is still asked.
                LipMay::Glide if decision.keys & MOVE == 0 && matches!(guard, LipGuard::Swapped(_) | LipGuard::Braked(_)) => {
                    #[cfg(test)]
                    motor::counts::lip_gap(7);
                    (guard, false)
                }
                // [gave-up fall] Given up, the guard no longer steers the walk, but it still stops one whose own forecast falls.
                // Reuse `outcome.plain_falls`, `outcome.has_sides`, and `own_drop_path` so we only re-run `full = false` when needed.
                LipMay::Glide if matches!(guard, LipGuard::Swapped(_) | LipGuard::Braked(_)) => {
                    let fall = if !outcome.plain_falls {
                        GaveUpFall::Up
                    } else if !outcome.has_sides {
                        fall_after_give_up_of(
                            guard,
                            &tactics.world.grid,
                            &tuning.kin,
                            me,
                            here,
                            decision.turn.0,
                            decision.keys,
                            &planned,
                            hold,
                            kept,
                            margin,
                            client,
                            own_drop_path.as_deref(),
                            on_way,
                        )
                    } else {
                        let grid = &tactics.world.grid;
                        let owned_path;
                        let path = match own_drop_path.as_deref() {
                            Some(path) => path,
                            None => {
                                let view = body::Estimate { kept, ..body::Estimate::of_view(me, here) };
                                let (at, level) = client.unwrap_or((view, 1.0));
                                let stop = body::Stop { kin: &tuning.kin, level, grid, planned: &planned, hold, margin };
                                owned_path = body::stop_path(&at, decision.keys, decision.turn.0, &stop);
                                &owned_path
                            }
                        };
                        if speed > 0.5 && path.last().is_some_and(|&end| on_way(gave_up_landing(grid, end))) {
                            GaveUpFall::OnTheWay
                        } else {
                            let plain = lip_guard_with_node(grid, &tuning.kin, me, here, decision.turn.0, decision.keys, &planned, hold, false, kept, margin, client);
                            fall_after_give_up_of(
                                plain,
                                grid,
                                &tuning.kin,
                                me,
                                here,
                                decision.turn.0,
                                decision.keys,
                                &planned,
                                hold,
                                kept,
                                margin,
                                client,
                                Some(path),
                                on_way,
                            )
                        }
                    };
                    finish_gave_up(fall)
                }
                LipMay::Glide | LipMay::No => (LipGuard::Clear, false),
            }
        } else {
            let (watch, may) = bot.lips.lip_watch.after(guard, time);
            bot.lips.lip_watch = watch;
            (if may { guard } else { LipGuard::Clear }, false)
        }
    };
    // [S5] Along a thin top the walk is on its line: no keys swapped sideways, and no brake off the rest bar (a stop there slides
    // the body off, F2).
    let guard = match (bot.motor.steering.precise.line(), guard) {
        (Some(_), LipGuard::Swapped(_)) => {
            super::precise::counts::add(super::precise::counts::Slot::LipSwap);
            LipGuard::Clear
        }
        (Some((line, _)), LipGuard::Braked(_)) if !line.may_stop(me.feet) => {
            super::precise::counts::add(super::precise::counts::Slot::LipBrake);
            LipGuard::Clear
        }
        (_, guard) => guard,
    };
    // [A388] A change of the keys at an edge, with both bodies' word on it, for the log (decision-neutral; a line a kind per bot per
    // `nav_log::EVERY_MS`, `nav_log::MAX_PER_KIND` a match).
    let changed = match guard {
        LipGuard::Swapped(to) if gave_up_fall => Some(("swapped (given up, the keys fall)", Some(to))),
        LipGuard::Braked(to) if gave_up_fall => Some(("braked (given up, the keys fall)", Some(to))),
        LipGuard::Swapped(to) => Some(("swapped", Some(to))),
        LipGuard::Braked(to) => Some(("braked", Some(to))),
        LipGuard::Doomed => Some(("doomed", None)),
        LipGuard::Clear | LipGuard::Safe => None,
    };
    if let Some((verdict, to)) = changed {
        // The kept controller the guard's forecast was given (`bot.reckoned_kept`): the note said "no kept controller" on every
        // line (591 braked and 783 swapped lines of the live log) because it was handed none.
        let edge = super::nav_log::EdgeWord::at(&tactics.world.grid, me.feet, bot.reckoning.reckoned_kept.as_ref().map(|kept| kept.airborne()));
        let speed = me.velocity[0].hypot(me.velocity[1]);
        // [fix-lip] With the stop forecast's margin it was judged with.
        let line = format!("{}, margin {margin:.2} m", super::nav_log::guard_line(verdict, me.feet, decision.keys, to, speed, edge));
        bot.logs.nav_log.push(super::nav_log::Kind::Guard, time, line);
    }
    #[cfg(test)]
    {
        bot.bench.bench_guard_at = (me.velocity, me.feet);
        bot.bench.bench_guard = match guard {
            LipGuard::Clear => 0,
            LipGuard::Safe => 1,
            LipGuard::Swapped(_) => 2,
            LipGuard::Braked(_) | LipGuard::Doomed => 3,
        };
        bot.bench.bench_guard_why = if matches!(guard, LipGuard::Swapped(_) | LipGuard::Braked(_) | LipGuard::Doomed) { GUARD_WHY.get() } else { 0 };
        if matches!(guard, LipGuard::Swapped(_) | LipGuard::Braked(_)) && bot.bench.bench_guard_dbg < 6 && std::env::var_os("SRP_GUARD_DEBUG").is_some() {
            bot.bench.bench_guard_dbg += 1;
            let route = bot.routing.route.as_ref().map(|(r, goal)| (r.length(), r.points().len(), goal.to_array()));
            eprintln!("GUARDDBG t={time} place={} guard={guard:?} keys={:#x} feet={:?} v={:?} planned={planned:?} route={route:?} intent={:?}", bot.place, decision.keys, me.feet.to_array(), me.velocity, bot.playing.intent.go);
        }
        match guard {
            LipGuard::Swapped(_) => motor::counts::lip_guard(true),
            LipGuard::Braked(_) | LipGuard::Doomed => motor::counts::lip_guard(false),
            _ => {}
        }
        // A269c: what made the keys the guard changed, on what floors.
        if matches!(guard, LipGuard::Swapped(_) | LipGuard::Braked(_)) {
            const MOVE: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;
            let from = match (bot.bench.bench_keys_from, bot.bench.bench_walk) {
                (1, _) => motor::counts::GuardFrom::SideStep,
                (2, _) => motor::counts::GuardFrom::Apart,
                _ if decision.keys & MOVE == 0 => motor::counts::GuardFrom::Glide,
                (_, 2) => motor::counts::GuardFrom::RouteAimed,
                (_, 1) if bot.bench.bench_lane == apart::LaneUse::Applied => motor::counts::GuardFrom::RouteLane,
                (_, 1) => motor::counts::GuardFrom::Route,
                _ => motor::counts::GuardFrom::Keys,
            };
            motor::counts::guard_from(from, GUARD_FLOOR.get());
        }
    }
    // [keys] The swap is held its ticks (`LipHold`).
    if let LipGuard::Swapped(to) = guard {
        bot.lips.lip_hold.swapped(to, time);
    }
    if let LipGuard::Swapped(to) | LipGuard::Braked(to) = guard {
        let verdict = if matches!(guard, LipGuard::Braked(_)) { "braked" } else { "swapped" };
        let rule = format!("the stop forecast falls, margin {margin:.2} m; the route's own drop: {}", own_drop.word());
        take_off_note(bot, me, here, tactics, tuning, decision, time, verdict, &rule, Some(to));
        decision.keys = to;
    }
}

/// [fix-lip] Why the guard did or did not leave the body to the route's own walk-off (#2273's three tests, in their order), for the
/// take-off note.
#[derive(Clone, Copy, Debug, PartialEq)]
enum OwnDrop {
    NoRoute,
    /// The feet this far (m) off the route's line, more than [`body::RECKONING_M`].
    OffLine(f32),
    /// No walk-off of the route within the stop forecast's reach (m) nor on the body's leg.
    NotInReach(f32),
    /// The stop forecast of the tick's keys leaves the route's line before it is a lip's height down.
    ForecastOffLine,
    /// Left to the drop.
    Own,
}

impl OwnDrop {
    fn word(self) -> String {
        match self {
            Self::NoRoute => "no route".to_owned(),
            Self::OffLine(m) => format!("off its line {m:.2} m"),
            Self::NotInReach(m) => format!("none within {m:.2} m"),
            Self::ForecastOffLine => "the forecast leaves its line".to_owned(),
            Self::Own => "yes".to_owned(),
        }
    }
}

/// [fix-lip] The guard's word near a take-off of the route's own jump or drop links ([`take_off_near`]), for the log
/// ([`super::nav_log::take_off_line`]; [`super::nav_log::Kind::TakeOff`] for a brake or a swap, [`super::nav_log::Kind::TakeOffLeft`]
/// for an exemption): `verdict` and `rule`, and the stop forecast of the tick's keys
/// (made only when the line is due: at most one a bot per [`super::nav_log::EVERY_MS`], [`super::nav_log::MAX_PER_KIND`] a match;
/// played with no planned landing, so it shows where the keys would take the body). `to`: the keys the guard put instead.
/// Decision-neutral.
#[allow(clippy::too_many_arguments)]
fn take_off_note(bot: &mut Bot, me: &PlaceView, here: Option<NodeId>, tactics: &Tactics, tuning: &Tuning, decision: &Decision, time: u32, verdict: &str, rule: &str, to: Option<u32>) {
    use super::nav_log::Kind;
    let Some((link, take_off, records)) =
        bot.routing.route.as_ref().and_then(|(route, _)| take_off_near(route, me.feet).map(|(link, take_off)| (link, take_off, route.record_counts())))
    else {
        return;
    };
    let kind = if to.is_some() { Kind::TakeOff } else { Kind::TakeOffLeft };
    if !bot.logs.nav_log.due(kind, time) {
        bot.logs.nav_log.push(kind, time, String::new());
        return;
    }
    let grid = &tactics.world.grid;
    let at = body::Estimate { kept: bot.reckoning.reckoned_kept, ..body::Estimate::of_view(me, here) };
    let stop = body::Stop { kin: &tuning.kin, level: 1.0, grid, planned: &[], hold: bot.motor.feel.lip_guard_ticks, margin: body::RECKONING_M };
    let end = body::stop_path(&at, decision.keys, decision.turn.0, &stop).last().copied();
    let air = bot.reckoning.footing == motor::Footing::Air;
    let line = super::nav_log::take_off_line(verdict, rule, me.feet, link, take_off, end, bot.motor.route_jump.carrying, air, decision.keys, to.unwrap_or(decision.keys), records);
    bot.logs.nav_log.push(kind, time, line);
}

/// A walk's keys with the side step `strafe` woven in: a walk straight to
/// or from where it looks (forward or back alone) goes the diagonal to that
/// side, so the walk goes on while the body weaves; a walk already to a side
/// is left as it is (it strafes already), and so is no walk.
pub(super) fn weave(keys: u32, strafe: u32) -> Option<u32> {
    let along = keys & (key::FORWARD | key::BACK);
    let side = keys & (key::LEFT | key::RIGHT);
    (along != 0 && side == 0 && strafe != 0).then_some(keys | strafe)
}

/// Whether a tick's look is urgent and bypasses [`view_schedule::View`] (`ViewRule::Schedule`): a use, a shot,
/// aimed sights, a seen target, or an active/pinned frag or smoke throw (so the schedule never wipes throw aim).
fn is_look_urgent(using: bool, over: &reflex::Override, has_target: bool, view_held: bool, look: Look) -> bool {
    using
        || over.fire
        || over.keys & key::AIM != 0
        || has_target
        || view_held
        || over.legs.is_some_and(|l| matches!(l.why, LegsWhy::Throwing | LegsWhy::ThrowStep | LegsWhy::ThrowingSmoke))
        || matches!(look, Look::Use(_))
}

/// Output of [`resolve_escape_and_traps`]: resolved aim plus reflex/motor side effects to apply.
#[derive(Clone, Copy, Debug, PartialEq)]
struct EscapeResolved {
    aim: Option<(f32, f32)>,
    clear_track: bool,
    hold_fire: bool,
    clear_aim: bool,
}

/// Applies [`Pace::Escape`] stripping or non-escaping `trap` / `trap_react` looks, presses and crouch.
#[allow(clippy::too_many_arguments)]
fn resolve_escape_and_traps(
    pace: Pace,
    over: &mut reflex::Override,
    press: &mut u32,
    crouch: &mut bool,
    aim: Option<(f32, f32)>,
    view_held: bool,
    trap_key: u32,
    trap_crouch: Option<bool>,
    trap_look: Option<(f32, f32)>,
    react_keys: u32,
    react_look: Option<(f32, f32)>,
) -> EscapeResolved {
    match pace {
        Pace::Escape(why) => {
            let strip = escape_legs(why);
            let hold_fire = over.fire && strip == Strip::Everything;
            let had_aim = over.keys & key::AIM != 0;
            *over = strip.of(*over);
            let clear_aim = had_aim && over.keys & key::AIM == 0;
            if strip == Strip::Everything {
                *press &= !(key::AIM | key::FIRE | key::USE);
                let (aim, clear_track) = if view_held { (aim, false) } else { (None, true) };
                EscapeResolved { aim, clear_track, hold_fire, clear_aim }
            } else {
                EscapeResolved { aim, clear_track: false, hold_fire, clear_aim }
            }
        }
        _ => {
            let aim = trap_look.or(aim);
            *press |= trap_key;
            let aim = react_look.or(aim);
            *press |= react_keys;
            if let Some(trap_crouch) = trap_crouch {
                *crouch = trap_crouch;
            }
            EscapeResolved { aim, clear_track: false, hold_fire: false, clear_aim: false }
        }
    }
}

/// What the flags of a play's [`Intent`] allow this tick, each as one rule in one place: `drive_tick` reads
/// the answers, so a play's override of a default (fire while carrying, stand in a zone, walk by keys,
/// arrive at an exact spot) is one field on `Intent` and one rule here.
pub(super) struct Gates;

impl Gates {
    /// Whether the reflex may fire. A carrier never does (a new fire press drops the battery), unless the
    /// play let go of it (`Intent::let_go`): the view shows it carried up to 2 s late.
    pub(super) fn may_fire(intent: &Intent, carrying: bool) -> bool {
        intent.fire && (!carrying || intent.let_go)
    }

    /// Whether a bot with `goal` (None: nothing to walk to) looks for the way out of a zone it stands in:
    /// only with no goal, and not when standing there is the play's own choice (`Intent::zone_ok`).
    pub(super) fn wants_zone_way_out(intent: &Intent, goal: Option<Vec3>) -> bool {
        goal.is_none() && !intent.zone_ok
    }

    /// Whether a body on a floor a zone hurts on now (`hurt`) escapes (`HazardTuning::run_out`, `Pace::Escape(EscapeWhy::Zone)`):
    /// whenever it is not already escaping (a grenade escape takes priority) and the reflex's legs are free (or only standing),
    /// overriding crouch and sneak so a crouched or sneaking body still sprints out of a hurting zone.
    pub(super) fn runs_out(pace: Pace, hurt: bool, legs_free: bool) -> bool {
        hurt && legs_free && !matches!(pace, Pace::Escape(_))
    }

    /// Whether a play deliberately standing or crouching to use in a hurting zone (`Intent::zone_ok`)
    /// preserves its stance and walk pace instead of letting [`Self::runs_out`] stand it up to sprint.
    /// Upright transit (`Go::To` without `crouch`) and all non-`zone_ok` intents still run out.
    pub(super) fn keeps_zone_take_stance(intent: &Intent) -> bool {
        intent.zone_ok
            && (matches!(intent.go, Go::Stay)
                || (intent.crouch && matches!(intent.look, Look::Use(_))))
    }

    /// Whether the walk is by keys with no route (`Intent::straight`): not when a zone's way out is the goal.
    pub(super) fn straight(straight: bool, zone_out: bool) -> bool {
        straight && !zone_out
    }

    /// Whether the play's use is within reach and takes the view: the use is of something within
    /// `USE_LOOK_M` of the eye, and not while the reflex holds the view for a grenade between its press and
    /// its launch (the use waits that second and a half: the grenade leaves along the view then, and a use
    /// look at a battery by the thrower's feet sent it there, 0.8 m from him, in a smoke).
    pub(super) fn using(intent: &Intent, eye: Vec3, view_held: bool) -> bool {
        !view_held && matches!(intent.look, Look::Use(p) if (p - eye).length() <= USE_LOOK_M)
    }

    /// The play's own exact spot (a goal within 0), whose route is not arrived at from over its end.
    pub(super) fn exact_spot(intent: &Intent) -> Option<Vec3> {
        match intent.go {
            Go::To { at, within_m: 0.0 } => Some(at),
            _ => None,
        }
    }

    /// Whether the reflex's fight stand ([`LegsWhy::Stand`], `stand_strafe`) gives way to the play's own walk: objective work, as
    /// `goals::keep_apart` counts it (a use look, a straight step to a take's stand, a press, the way into their base), and the
    /// whole walk of a play that goes to pick something up (`play`: a take, a raid of their pile, a resupply), whose walk in
    /// looks along its path until the last step, and of an intercept, whose walk cuts a carrier or a thief off (standing, the
    /// interceptor fought from where it was and the battery he dropped lay farther than another). The bot still aims and fires
    /// on its way.
    pub(super) fn stand_yields(legs: &Legs, intent: &Intent, play: Option<PlayKind>) -> bool {
        matches!(legs.why, LegsWhy::Stand)
            && (intent.objective
                || intent.straight
                || intent.press != 0
                || matches!(intent.look, Look::Use(_))
                || matches!(play, Some(PlayKind::Collect | PlayKind::Raid | PlayKind::Resupply | PlayKind::Intercept)))
    }

    /// Whether the route stays while the legs stand with no goal: standing to throw a smoke, with
    /// `smoke.throw_keeps_route` (the walk goes on along the route its crossing was planned for), and holding for a
    /// cloud short of the crossing (`smoke.wait_for_cloud`: the walk goes on through it).
    pub(super) fn keeps_route(legs: Option<Legs>) -> bool {
        legs.is_some_and(|legs| matches!(legs.why, LegsWhy::ThrowingSmoke | LegsWhy::WaitingForCloud | LegsWhy::PincerHold))
    }
}


/// [pincer] Its pincer over: it goes in (alone if its teammate is not), its teammate told, a hold let go, and why on the log.
fn end_pincer(bot: &mut Bot, lanes: &mut lane_draw::TeamLanes, time: u32, line: &str) {
    bot.features.lane.pincer_phase(super::pincer::Phase::In);
    lanes.share(bot.place, super::pincer::Shared::Gone);
    bot.reflex.release_pincer(time);
    let _ = bot.reflex.take_pincer_end();
    bot.logs.nav_log.push(super::nav_log::Kind::Lane, time, line.to_owned());
}

/// [pincer] After the tick: its walk's facts for a teammate's pincer (its route's metres left, whether it has a target); a
/// teammate's pairing joined (its own lane is its way); and its own pincer: on each new route its stage (the route's last point out
/// of its goal's sight, `pincer::stage_on`); on the way the breaks (its teammate gone, a hit, a fight nearer than its stage, the
/// round's end, the flank's lane dropped); at the stage the hold, or with its teammate staged both go in; holding, let go when its
/// teammate lets both go or is gone or the round is nearly over, or the hold ends itself (a hit, a fight, an enemy seen, the cap).
/// Every step on the log, and a walk that ended under way with its reason.
#[allow(clippy::too_many_arguments)]
fn pincer_tick(
    bot: &mut Bot,
    me: &PlaceView,
    view: &MatchView,
    tactics: &Tactics,
    tuning: &Tuning,
    lanes: &mut lane_draw::TeamLanes,
    time: u32,
    route_prog: &mut RouteProgressCache,
) {
    use super::pincer::{self, Phase, Pincer, Shared};
    let grid = &tactics.world.grid;
    let fighting = bot.reflex.target().is_some();
    if lanes.claimed(bot.place) {
        let ahead = bot.routing.route.as_mut().map(|(route, _)| {
            let (walked, _) = route_prog.of(route, me.feet);
            lane_draw::Ahead { to_end_m: (route.length() - walked).max(0.0) }
        });
        lanes.publish(bot.place, ahead, fighting);
    }
    // Its walk ended with its pincer under way: why, for its teammate's read (its claim went with the walk: gone).
    if let Some((p, why)) = bot.features.lane.take_ended() {
        let play = bot.playing.assignment.as_ref().map(|a| (a.kind, a.reason));
        let line = format!("{} [{why:?}]", pincer::lines::walk_ended(p.mate, play));
        bot.logs.nav_log.push(super::nav_log::Kind::Lane, time, line);
    }
    // A teammate's flank paired with its walk: its own lane is its way in.
    if bot.features.lane.pincer().is_none()
        && let Some(goal) = bot.features.lane.held_goal()
        && let Some(q) = lanes.paired(bot.place).filter(|q| q.state == Shared::Walking)
    {
        let joined = Pincer { mate: q.mate, goal, phase: Phase::ToStage { found: None }, flank: false, since: time };
        bot.features.lane.start_pincer(joined);
        bot.logs.nav_log.push(super::nav_log::Kind::Lane, time, pincer::lines::joined(q.mate, goal));
    }
    let Some(p) = bot.features.lane.pincer() else {
        return;
    };
    let mate = lanes.mate_state(bot.place);
    let cap_ms = lanes.hold_cap_ms(bot.place);
    let away = tuning.spacing.lane_draw.map_or(15.0, |set| set.away_m.get());
    match p.phase {
        Phase::ToStage { found } => {
            if mate == Shared::Gone {
                end_pincer(bot, lanes, time, &pincer::lines::alone(p.mate, "its teammate gone before the stages"));
                return;
            }
            // Danger or the round's end on the way breaks it: hit since it began, a fight in its path (a target nearer than its
            // stage, or its goal before its stage is found; one at or past the stage is what the pincer is for), the round's last cap.
            let ahead_m = (me.feet - p.stage().unwrap_or(p.goal)).length();
            let near_fight = bot.reflex.target().and_then(|t| view.place(t)).is_some_and(|t| (me.feet - t.feet).length() < ahead_m);
            let broke = if bot.reflex.hit_since(p.since) {
                Some("hit")
            } else if near_fight {
                Some("a fight nearer than its stage")
            } else if view.time_left_s * 1000.0 <= cap_ms as f32 {
                Some("the round's end")
            } else if p.flank && bot.features.lane.walking() != Some(true) {
                Some("its flank lane dropped")
            } else {
                None
            };
            if let Some(why) = broke {
                end_pincer(bot, lanes, time, &pincer::lines::broke(p.mate, why));
                return;
            }
            // Its stage on a new route to its goal: the route's last point out of the goal's sight.
            let mut stage = p.stage();
            if let Some((route, planned)) = bot.routing.route.as_ref()
                && planned.distance_xz(p.goal) <= away
                && found.is_none_or(|(m, _)| (m - route.length()).abs() >= 0.01)
            {
                let len = route.length();
                let points: Vec<Vec3> = route.points().iter().map(|w| w.at).collect();
                // Off a held shooter's cover too (the lane draw's exposure, `threat::Covered`).
                let covered = |p: Vec3| bot.dangers.threat.exposed_at(grid, p);
                let on = pincer::stage_on(&points, |a, b| tactics.sees(a, b), covered);
                bot.logs.nav_log.push(super::nav_log::Kind::Lane, time, pincer::lines::stage(p.mate, on, len));
                if on.is_none() {
                    end_pincer(bot, lanes, time, &pincer::lines::alone(p.mate, "no stage: its route in the goal's sight or a held shooter's cover"));
                    return;
                }
                stage = on.map(|(at, _)| at);
                bot.features.lane.pincer_phase(Phase::ToStage { found: Some((len, stage)) });
            }
            if let Some(stage) = stage
                && me.feet.distance_xz(stage) <= pincer::STAGED_M
            {
                if mate == Shared::Staged {
                    // The second there: both go in now.
                    bot.features.lane.pincer_phase(Phase::In);
                    lanes.share(bot.place, Shared::Go);
                    bot.logs.nav_log.push(super::nav_log::Kind::Lane, time, pincer::lines::both(p.mate, stage));
                } else {
                    bot.features.lane.pincer_phase(Phase::Staged { since: time });
                    lanes.share(bot.place, Shared::Staged);
                    let look = p.goal + Vec3::new(0.0, pincer::EYE_M, 0.0);
                    bot.reflex.hold_for_pincer(stage, look, time, cap_ms);
                    bot.logs.nav_log.push(super::nav_log::Kind::Lane, time, pincer::lines::staged(stage));
                }
            }
        }
        Phase::Staged { .. } => {
            // Its stage under a held shooter's cover since it staged: it lets go.
            if bot.dangers.threat.exposed_at(grid, me.feet) {
                bot.reflex.release_pincer(time);
                let _ = bot.reflex.take_pincer_end();
                end_pincer(bot, lanes, time, &pincer::lines::exposed(p.mate, me.feet));
            } else if let Some((why, held)) = bot.reflex.take_pincer_end() {
                end_pincer(bot, lanes, time, &pincer::lines::ended(p.mate, why, held));
            } else if matches!(mate, Shared::Go | Shared::Gone) || view.time_left_s * 1000.0 <= cap_ms as f32 {
                bot.reflex.release_pincer(time);
                let (why, held) = bot.reflex.take_pincer_end().unwrap_or((super::reflex::PincerEnd::Released, 0));
                let line = format!("{} (b{} {:?})", pincer::lines::ended(p.mate, why, held), p.mate, mate);
                end_pincer(bot, lanes, time, &line);
            }
        }
        Phase::In => {}
    }
}

/// [owner-5] What a drive's search for a route tried again before it found no way (`drive_tick`).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct NoWayRetries {
    /// Searched again through its stuck spots (the filter's soft part).
    pub(super) stuck_spots: bool,
    /// Searched again with the drops it shut opened (`unstick.drop_shut_last_resort`).
    pub(super) drop_shuts: bool,
    /// That last search found no way either.
    pub(super) unshut_proof: bool,
    /// [S6] What the body took of the grid's links in its searches.
    pub(super) reach: mapdata::Reach,
}

/// [owner-5] The log's line for a search that found no way from the floor `ends.0` to the goal `at` (its floor `ends.1`):
/// an end on no floor, else how the last search ended (`path::last_end`), the retries made, and whether the filter refuses
/// either end's floor now (a zone's, or a spawn's side). Made from what the drive already holds: no search, no decision.
pub(super) fn no_way_line(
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
            verdict.push_str(&format!("; its {what} near a floor held_floors took at {}", super::nav_log::at(q)));
        }
    }
    let key = super::nav_log::key(("route", (at.x * 2.0) as i32, (at.z * 2.0) as i32, (at.y * 2.0) as i32, verdict.clone()));
    bot.logs.nav_log.push_once(super::nav_log::Kind::Route, key, time, super::nav_log::route_line(from, at, &verdict));
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod carrier_tests;
