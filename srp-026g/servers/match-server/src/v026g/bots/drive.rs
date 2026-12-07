use super::pitch::Pitch;
use super::reflex::{Legs, LegsWhy};
use super::hazards::ZoneSet;
use super::tactics::StepOutPick;
use super::*;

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
    let fall = match (bot.features.stock.pools, bot.fall_scale) {
        (Some(pools), Some(fall_scale)) => {
            // [S6] A walk-off's second hurting landing adds its pain unless a drug may give pain back meanwhile
            // (`mapdata::SecondLanding`).
            let second = if super::plays::heal::pain_course_may_run(&bot.features.stock.pantry, time) {
                mapdata::SecondLanding::HardestOnly
            } else {
                mapdata::SecondLanding::Adds
            };
            let body = mapdata::FallBody { pain: pools.pain, fall_scale, jumps: super::jump_arc::jump_ends(), second };
            match bot.fall_save {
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
        bot.nav_log.push_once(super::nav_log::Kind::Route, key, time, line);
    }
}

/// [S6] The log's line for each drop this bot's searches closed as lethal since the last take ([`mapdata::take_falls_closed`]):
/// once per drop and pool.
fn log_falls_closed(bot: &mut Bot, grid: &mapdata::WalkGrid, time: u32) {
    for closed in mapdata::take_falls_closed() {
        let line = super::nav_log::fall_closed_line(grid, &closed);
        bot.nav_log.push_once(super::nav_log::Kind::Route, super::nav_log::fall_closed_key(&closed), time, line);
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
    let sent = bot.sent_keys;
    if me.carrying.is_some() {
        Some(motor::SprintBlock::Carrying)
    } else if sent & key::AIM != 0 {
        Some(motor::SprintBlock::Aiming)
    } else if sent & (key::FIRE | key::GRENADE) != 0 {
        Some(motor::SprintBlock::Busy)
    } else if bot.reflex.reload_note().is_some_and(|reload| time < reload.until) {
        Some(motor::SprintBlock::Reloading)
    } else if bot.hurt.last_hit_ms.is_some_and(|at| time < at.saturating_add(motor::STAGGER_SPRINT_MS)) {
        Some(motor::SprintBlock::Staggered)
    } else if stamina_on && bot.stamina.low() {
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
/// `bot.unreachable` on non-objective plays when fallback contact clearance fails), returning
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
            bot.no_way = None;
            (Some(route), false)
        }
        traps::OwnTrapRoute::NoRoute => {
            bot.no_way = Some((goal, time + NO_WAY_RETRY_MS));
            #[cfg(test)]
            {
                bot.bench_no_way_why = path::end_since_mark().map_or("no route", |end| end.short());
            }
            (None, false)
        }
        traps::OwnTrapRoute::Refused { keeps_contact } => {
            let retry_ms = if keeps_contact { traps::REFUSED_HOLD_MS } else { traps::OWN_TRAP_NO_WAY_MS };
            bot.no_way = Some((goal, time + retry_ms));
            #[cfg(test)]
            {
                bot.bench_no_way_why = "own trap";
            }
            let is_objective = objective
                || me.carrying.is_some()
                || bot.assignment.as_ref().is_some_and(|a| {
                    matches!(
                        a.kind,
                        plays::PlayKind::Collect | plays::PlayKind::Raid | plays::PlayKind::Sneak | plays::PlayKind::Station
                    )
                });
            if !keeps_contact
                && !is_objective
                && let Some(from) = tactics.world.grid.locate(me.feet, super::unreachable::STAND_M)
            {
                bot.unreachable.note_for(goal, tactics.regions_reached(from), time, traps::OWN_TRAP_NO_WAY_MS);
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
        let hard = traps::filter_state(self.traps, self.stuck.shut_landings(self.time).collect(), Some(from));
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
    let hard = traps::filter(bot, landings, Some(from));
    // [A390] By any way when its pool falls (`crossing::escape_borne`): the landings it gave up open again.
    let (out, line) = crossing::escape_borne(tactics, from, None, time, bot.side, objective, &hard, body, &bot.stuck.spent_landings());
    if let Some(line) = line {
        bot.nav_log.push(super::nav_log::Kind::Route, time, line);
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
    bot.stamina.tick(time, bot.sent_keys, me.carrying.is_some(), reloading);
    bot.motor.gauge = Some(bot.stamina.gauge());
    // [2d] In a carried route jump no other jump is pressed (`jump_carry`).
    bot.motor.carrying = bot.carry.holds(time);
    // [S6] The closed drops of this bot's searches only; also cleared on every exit path.
    let _falls_scope = super::search::FallsClosedScope::enter();
    bot.key_tick = super::key_sources::Tick::default();
    // [held watch] Its reckoning held with a walk key down: the line and count of a hold that ended (decides nothing).
    held_watch(bot, &tactics.world.grid, time);
    #[cfg(test)]
    {
        use super::intent_counts::{MOVING, TICKS, count, set_stale};
        let stale = !bot.intent_is_current();
        if stale {
            count(TICKS);
            if matches!(bot.intent.go, Go::To { .. }) {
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
    bot.key_tick.begun_or(super::key_sources::Stage::Unstick, decision.keys);
    log_falls_closed(bot, &tactics.world.grid, time);
    // The motor turned the view's elevation; the input carries the game's pitch unit (`pitch.rs`).
    decision.turn.1 = Pitch::view(me.pitch, bot.reflex.kick_before()).turn_for(decision.turn.1);
    // [A277] At the clip end of the shot that emptied the weapon: the count's reload and its key, the sprint taken off.
    decision.keys = bot.reflex.keys_sent(time, decision.keys);
    bot.key_tick.after(super::key_sources::Stage::Sent, decision.keys);
    // [2d] A route jump that went out this tick is carried through the client's clip, and the carry has the last word on the
    // walk's keys and the view's yaw, whatever path of the tick made them (`jump_carry`).
    {
        let press = bot
            .jump_watch
            .filter(|watch| watch.at == time && watch.by == "route")
            .and_then(|watch| watch.route)
            .map(|route| jump_carry::Press::of_route(time, &route, decision.keys, me.speed(), bot.jump_hold));
        bot.carry = bot.carry.next(time, press);
        // [jump start] The reflex's aim turning the carried view off the flown way in the air (decision-neutral): once a press.
        if let Some(off) = bot.carry.fired_off(time, me.yaw, decision)
            && let Some(watch) = bot.jump_watch.filter(|watch| watch.by == "route")
        {
            let line = format!(
                "{}jump carry: the reflex's aim turns the view {off:+.2} rad off the flown way in the air at ({:.2}, {:.2}, {:.2}), {} ms after the press",
                super::nav_log::PREFIX,
                me.feet.x,
                me.feet.y,
                me.feet.z,
                time.saturating_sub(watch.at)
            );
            bot.nav_log.push_once(super::nav_log::Kind::Jump, super::nav_log::key(("carry fired", watch.at)), time, line);
        }
        decision = bot.carry.hold(time, me.yaw, decision);
    }
    bot.key_tick.after(super::key_sources::Stage::Carry, decision.keys);
    // [A325f] The legs' `leg_damage` gate (`kin.leg_damage`; the world's affects, `legs`): the bot does not ask for a move, sprint
    // or jump its legs refuse (two legs held: none until the first ends; one: no sprint, no jump), on every path of the tick (an
    // unstick's keys too). Its own reckoned body takes the same keys.
    // [F42] Both legs broken: the client forces the crouch and a crouched body walks with the crouch key and a move key held
    // (exactness L30, PROVEN: 0x2FBDF0 / 0x2FBE50; 16 of 16 pairs of worlds moved): a move is asked with the crouch key.
    if bot.hurt.leg_damage.at(time) == super::legs::LegGate::Stand && decision.keys & (key::FORWARD | key::BACK | key::LEFT | key::RIGHT) != 0 {
        decision.keys |= key::CROUCH;
        decision = steady_creep(bot, decision, time);
    }
    decision.keys = bot.hurt.leg_damage.at(time).keys(decision.keys);
    bot.key_tick.after(super::key_sources::Stage::Legs, decision.keys);
    creep_watch(bot, me, decision.keys, time);
    // [keys] Where this tick's change of the keys came from: a debug trace that decides nothing (`key_sources`).
    let traced = bot.tracing.then_some(&mut bot.traced);
    bot.key_trail.sent(&bot.key_tick, decision.keys, time, decision.keys & key::FIRE != 0, bot.place, traced);
    bot.sent_keys = decision.keys;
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
    let parked = bot.reckoned_creep == super::body::Creep::OnSite && bot.sent_keys == bot.hurt.leg_damage.at(time).keys(steady);
    let keys = if parked { steady & !key::FORWARD } else { steady };
    steady_creeps::count(parked);
    if parked {
        let line = super::nav_log::creep_unpark_line(time);
        bot.nav_log.push(super::nav_log::Kind::Creep, time, line);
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
    let creeping = bot.hurt.leg_damage.at(time) == super::legs::LegGate::Stand && keys & key::CROUCH != 0 && (along || side);
    match (bot.creep, creeping) {
        (None, true) => {
            bot.creep = Some((me.feet, time));
            bot.nav_log.push(super::nav_log::Kind::Creep, time, super::nav_log::creep_begun_line(me.feet));
        }
        (Some((from, at)), false) => {
            bot.creep = None;
            let line = super::nav_log::creep_ended_line(from, me.feet, time.saturating_sub(at));
            bot.nav_log.push(super::nav_log::Kind::Creep, time, line);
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
    let leg = bot.route.as_ref().and_then(|(route, _)| {
        let leg = route.segment();
        Some((*route.points().get(leg)?, *route.points().get(leg + 1)?))
    });
    let (held, done) = bot.held.next(time, bot.held_run, bot.sent_keys, leg, bot.motor.last_steer());
    bot.held = held;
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
    bot.nav_log.push(super::nav_log::Kind::Held, hold.since, line);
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

/// [held fail-fast] A route's end this near up or down, m (and within `motor::ARRIVE_M` across, the motor's own arrival) is the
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
/// move a held body centimetres by design; early `Motor::lining_up` on an earlier walk leg is not exempted), and not at its route's end (`motor::ARRIVE_M` across, [`HELD_ARRIVED_UP_M`] up or down):
/// the leg is failed at once, where the world's watch took 3 s and more to its first back-off (owner-20261128 REPORT 8f). The walk
/// steps that cross the face ([`crossing_steps`]) are shut to this body one way (`Stuck::held_walk`), the leg's step is told to the
/// match as failed, the keys are let go for a tick and the route dropped: the next search goes round them, the way back stays open,
/// and no floor is kept out (a first version kept a 2 m spot clear round the next point: no way +100 % on its A/B). With no such
/// step under the body nothing is shut and the leg is left to the world's watch. Past `stuck::HELD_FAST_TRIES` at one spot the
/// world's watch and its ladder take it, as before.
fn held_fail_fast(bot: &mut Bot, grid: &mapdata::WalkGrid, time: u32) {
    let Held::Holding(hold) = bot.held else {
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
    let walk_leg = bot.route.as_ref().is_some_and(|(route, _)| route.points().get(route.segment() + 1).is_some_and(|p| p.jump.is_none()))
        && next.at.y > hold.at.y - mapdata::grid::LIP_DROP_M;
    let at_end = bot.route.as_ref().is_some_and(|(route, _)| route.segment() + 2 == route.points().len());
    let jump_approach = bot.motor.on_jump_line() || bot.motor.at_takeoff_rest();
    let free = bot.control.reacts()
        && !bot.stuck.escape.as_ref().is_some_and(super::escape::Escape::trying)
        && bot.hurt.leg_damage.at(time) != super::legs::LegGate::Stand
        && !bot.motor.letting_go()
        && !bot.carry.holds(time);
    let arrived = at_end && hold.at.distance_xz(next.at) < motor::ARRIVE_M && (next.at.y - hold.at.y).abs() < HELD_ARRIVED_UP_M;
    if !walk_leg || jump_approach || !free || arrived {
        return;
    }
    let mut steps = crossing_steps(grid, hold.at, next.at);
    // [held link] The leg's own step first when it is one of them: the walk the planner hands back, so the one the match is told.
    if let Some(i) = steps.iter().position(|&step| step == (from.node, next.node)) {
        steps[..=i].rotate_right(1);
    }
    let from_crossing = !steps.is_empty();
    if !from_crossing
        && hold.at.distance_xz(from.at) <= 1.0
        && (hold.at.y - from.at.y).abs() <= 0.8
        && grid.links(from.node).any(|(to, k)| to == next.node && k == mapdata::LinkKind::Walk)
    {
        steps.push((from.node, next.node));
    }
    if steps.is_empty() {
        return;
    }
    // [held link] Every crossing step is told to the match, as every one is shut to this body (`Stuck::held_walk`).
    let told: Vec<super::dead_links::FailedLink> = if from_crossing {
        steps
            .iter()
            .map(|&(a, b)| super::dead_links::FailedLink { kind: super::dead_links::FailedKind::Walk, take_off: grid.position(a), landing: grid.position(b) })
            .collect()
    } else {
        Vec::new()
    };
    let Some(try_k) = bot.stuck.held_walk(time, hold.at, &steps, &told) else {
        return;
    };
    bot.held = Held::Holding(Hold { failed: Some((time, try_k, steps.len())), ..hold });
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
mod held_tests {
    use super::*;

    /// A ground at 0 (x 0-10) and a step 0.3 m up beside it (x 10-20): walk links up and down across x 10.
    fn step_grid() -> mapdata::WalkGrid {
        use crate::v026g::bots::body::tests::floor;
        let mut tris = floor(0.0, 0.0, 10.0, 10.0, 0.0).to_vec();
        tris.extend(floor(10.0, 0.0, 20.0, 10.0, 0.3));
        mapdata::WalkGrid::build(&tris, [0.0, 0.0, 20.0, 10.0], 0.25, mapdata::Body::client())
    }

    /// [held fail-fast] A body held at the step's foot on its way up: the steps it pushes across are walk links out of the floors
    /// under its capsule heading up the step (within 45 degrees), the most aligned first; none heads back down, none comes from a
    /// floor out of its reach; a way of no length has none.
    #[test]
    fn the_steps_a_held_body_crosses_head_its_way() {
        let grid = step_grid();
        let feet = Vec3::new(9.875, 0.0, 5.125);
        let next = Vec3::new(10.375, 0.3, 5.125);
        let steps = crossing_steps(&grid, feet, next);
        assert!(!steps.is_empty(), "the walk links up the step");
        let r = grid.body().radius;
        for &(a, b) in &steps {
            let (p, q) = (grid.position(a), grid.position(b));
            assert!(p.distance_xz(feet) <= r, "from a floor under the capsule: {p:?}");
            assert!(q.x > p.x, "up the step's way: {p:?} -> {q:?}");
            let cos = (q.x - p.x) / p.distance_xz(q);
            assert!(cos >= CROSSING_COS - 1e-4, "within 45 degrees: {p:?} -> {q:?}");
        }
        let first = steps[0];
        let (p, q) = (grid.position(first.0), grid.position(first.1));
        assert!((q.z - p.z).abs() < 1e-3, "the most aligned first: straight across");
        assert!(crossing_steps(&grid, feet, feet).is_empty(), "no way, no step");
        // [held link] None lands under the feet or behind them: the steps the body crossed to get there.
        assert!(steps.iter().all(|&(_, b)| grid.position(b).x > feet.x + CROSSING_AHEAD_M), "{steps:?}");
        let past = Vec3::new(9.95, 0.0, 5.125);
        assert!(crossing_steps(&grid, past, next).iter().all(|&(_, b)| grid.position(b).x > past.x), "a body past a floor's centre");
        // The same body heading back west crosses none of them.
        let back = crossing_steps(&grid, feet, Vec3::new(8.0, 0.0, 5.125));
        assert!(back.iter().all(|&(a, b)| grid.position(b).x < grid.position(a).x));
    }

    /// [held fail-fast] A world after the body crossed a step shut to it (from its start floor's height to its end floor's) opens the
    /// step and tells it made; a way that stayed on the start floor, or went past it elsewhere, opens nothing.
    #[test]
    fn a_world_past_a_shut_step_opens_it() {
        let grid = step_grid();
        let feet = Vec3::new(9.875, 0.0, 5.125);
        let steps = crossing_steps(&grid, feet, Vec3::new(10.375, 0.3, 5.125));
        let (a, b) = steps[0];
        let told = super::super::dead_links::FailedLink {
            kind: super::super::dead_links::FailedKind::Walk,
            take_off: grid.position(a),
            landing: grid.position(b),
        };
        let mut stuck = super::super::stuck::Stuck::default();
        stuck.held_walk(1_000, feet, &[(a, b)], &[told]);
        assert_eq!(stuck.walk_passed(&grid, u32::MAX, Vec3::new(8.0, 0.0, 5.125), Vec3::new(9.5, 0.0, 5.125)), 0, "still below");
        assert_eq!(stuck.walk_passed(&grid, u32::MAX, Vec3::new(8.0, 0.0, 1.0), Vec3::new(12.0, 0.3, 1.0)), 0, "up elsewhere");
        let (p, q) = (grid.position(a), grid.position(b));
        // [held link] From a world before the shut (1,000 ms): the walk up to the hold, not a way past the shut step.
        assert_eq!(stuck.walk_passed(&grid, 900, p - Vec3::new(1.0, 0.0, 0.0), q + Vec3::new(1.0, 0.0, 0.0)), 0, "seen before the shut");
        assert_eq!(stuck.walk_passed(&grid, 1_000, p - Vec3::new(1.0, 0.0, 0.0), q + Vec3::new(1.0, 0.0, 0.0)), 1, "across it");
        assert!(stuck.shut_walks(1_500).is_none(), "its shut lifted");
        assert_eq!(stuck.tell_made_links().len(), 1);
    }

    fn run(ticks: u32, at: Vec3) -> body::HeldRun {
        body::HeldRun { ticks, feet: (ticks > 0).then_some(at) }
    }

    /// [held watch] The line names the leg's link: a route jump by its stored press, a single grid link by its kind, a walk over
    /// several floors as such.
    #[test]
    fn the_held_line_names_the_legs_link() {
        use super::super::path::{GapPress, Leap, PressAim, WalkPress, Waypoint};
        use crate::v026g::bots::body::tests::floor;
        let triangles: Vec<mapdata::Triangle> = floor(0.0, 0.0, 4.0, 4.0, 0.0).to_vec();
        let grid = mapdata::WalkGrid::build(&triangles, [0.0, 0.0, 4.0, 4.0], 0.25, mapdata::Body::default());
        let a = grid.locate(Vec3::new(1.0, 0.0, 1.0), 0.5).unwrap();
        let (b, kind) = grid.links(a).next().unwrap();
        let far = grid.locate(Vec3::new(3.0, 0.0, 3.0), 0.5).unwrap();
        let p = |node, jump| Waypoint { at: grid.position(node), node, jump, low: false };
        let slow = Leap::Gap(GapPress { lead: mapdata::PressLead::from_metres(0.3), walk: WalkPress::Slow(2), share: mapdata::Share::UNFLOWN, aim: PressAim::STRAIGHT, way: None });
        assert_eq!(held_leg_text(&grid, &p(a, None), &p(b, Some(slow))), format!("jump {a}->{b} gap Slow(2) lead 0.30"));
        assert_eq!(held_leg_text(&grid, &p(a, None), &p(b, None)), format!("link {a}->{b} {kind:?}"));
        assert_eq!(held_leg_text(&grid, &p(a, None), &p(far, None)), format!("walk leg {a}->{far}"));
    }

    /// [held watch] A hold of 4+ ticks is noted when it ends: moved on with the same keys, the keys changed, or a break; one of
    /// 3 ticks is not; its first tick and its length are the reckoning's.
    #[test]
    fn a_hold_is_noted_when_it_ends() {
        let at = Vec3::new(-65.9, 19.7, -0.2);
        let corner = |at: Vec3| super::super::path::Waypoint { at, node: 0, jump: None, low: false };
        let leg = Some((corner(Vec3::new(-64.0, 19.7, 1.0)), corner(Vec3::new(-66.0, 19.4, -0.5))));
        let (fw, side) = (key::FORWARD, key::FORWARD | key::LEFT);
        let steer = Some((Vec3::new(-65.5, 19.5, -0.4), "aim_clear_step_cap"));
        let mut held = Held::Free;
        for (k, t) in (1_000..).step_by(50).take(6).enumerate() {
            let done;
            (held, done) = held.next(t, run(k as u32 + 1, at), fw, leg, steer);
            assert!(done.is_none());
        }
        let Held::Holding(hold) = held else { panic!("holding") };
        assert_eq!((hold.since, hold.ticks, hold.keys, hold.leg, hold.steer), (950, 6, fw, leg, steer));
        let (mut held, mut done) = held.next(1_300, run(0, at), fw, leg, steer);
        assert_eq!(held, Held::Free);
        assert_eq!(done.map(|d| (d.end, d.hold.ticks, d.hold.steer)), Some((HeldEnd::MovedOn, 6, steer)));
        // Three ticks: no note.
        for (k, t) in (2_000..).step_by(50).take(3).enumerate() {
            (held, _) = held.next(t, run(k as u32 + 1, at), fw, leg, None);
        }
        (_, done) = held.next(2_150, run(0, at), side, leg, None);
        assert!(done.is_none(), "under the note's ticks");
        // Keys changed.
        held = Held::Free;
        for (k, t) in (3_000..).step_by(50).take(5).enumerate() {
            (held, _) = held.next(t, run(k as u32 + 1, at), fw, leg, None);
        }
        (_, done) = held.next(3_250, run(0, at), side, leg, None);
        assert_eq!(done.map(|d| d.end), Some(HeldEnd::KeysChanged));
        // A break (no decided tick for over HELD_BREAK_MS), then a new hold begins.
        held = Held::Free;
        for (k, t) in (4_000..).step_by(50).take(4).enumerate() {
            (held, _) = held.next(t, run(k as u32 + 1, at), fw, leg, None);
        }
        (held, done) = held.next(4_150 + HELD_BREAK_MS + 50, run(1, at), fw, None, None);
        assert_eq!(done.map(|d| d.end), Some(HeldEnd::Break));
        assert!(matches!(held, Held::Holding(Hold { ticks: 1, leg: None, .. })));
    }

    /// [held fail-fast] A bot stuck on an earlier Walk leg while `Motor::lining_up` has already turned on for an upcoming
    /// jump must still trigger `held_fail_fast`; once actually on the jump's straight line (`on_jump_line`) or holding at a
    /// take-off rest (`at_takeoff_rest`), `held_fail_fast` still skips.
    #[test]
    fn held_fail_fast_fires_during_early_lining_up_but_skips_on_jump_line_or_takeoff_rest() {
        let grid = step_grid();
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let feet = Vec3::new(9.875, 0.0, 5.125);
        let a = grid.locate(feet, 0.5).unwrap();
        let b = grid.locate(Vec3::new(10.375, 0.3, 5.125), 0.5).unwrap();
        let c = grid.locate(Vec3::new(13.0, 0.3, 5.125), 0.5).unwrap();
        let wp = |node, jump| super::super::path::Waypoint { at: grid.position(node), node, jump, low: false };
        let route = super::super::path::Route::new(vec![
            wp(a, None),
            wp(b, None),
            wp(c, Some(super::super::path::Leap::Ledge)),
        ]);
        let make_bot = || {
            let mut bot = Bot::new(1, 0, 0, None, &tuning);
            bot.route = Some((route.clone(), route.end()));
            bot.held = Held::Holding(Hold {
                since: 1_000,
                last: 1_400,
                ticks: HELD_FAIL_TICKS,
                at: feet,
                keys: key::FORWARD,
                leg: Some((wp(a, None), wp(b, None))),
                steer: None,
                failed: None,
            });
            bot
        };

        // Early `lining_up()` on a Walk leg (NOT `on_jump_line`, NOT `at_takeoff_rest`): MUST fire.
        let mut bot = make_bot();
        bot.motor.test_line_up();
        assert!(bot.motor.lining_up() && !bot.motor.on_jump_line() && !bot.motor.at_takeoff_rest());
        held_fail_fast(&mut bot, &grid, 1_400);
        assert!(bot.route.is_none(), "held_fail_fast must drop the route when only lining_up() is set");
        assert!(matches!(bot.held, Held::Holding(Hold { failed: Some(_), .. })));
        assert!(bot.stuck.shut_walks(1_400).is_some(), "crossing walk steps must be shut");

        // On the jump's straight line (`on_jump_line()`): MUST skip.
        let mut bot = make_bot();
        bot.motor.test_line_up();
        bot.motor.test_on_jump_line();
        assert!(bot.motor.on_jump_line());
        held_fail_fast(&mut bot, &grid, 1_400);
        assert!(bot.route.is_some(), "held_fail_fast must skip when on_jump_line()");
        assert!(matches!(bot.held, Held::Holding(Hold { failed: None, .. })));

        // Holding at a take-off rest (`at_takeoff_rest()`): MUST skip.
        let mut bot = make_bot();
        bot.motor.test_line_up();
        bot.motor.test_at_takeoff_rest();
        assert!(bot.motor.at_takeoff_rest());
        held_fail_fast(&mut bot, &grid, 1_400);
        assert!(bot.route.is_some(), "held_fail_fast must skip when at_takeoff_rest()");
        assert!(matches!(bot.held, Held::Holding(Hold { failed: None, .. })));
    }
}

/// [S7] How far from a crouched climb's take-off a crouched body is taken to be at it, m (flat).
const CROUCH_CLIMB_AT_M: f32 = 1.0;
/// [S7] How long after the crouch at its foot a crouched climb is watched for the body up it, ms.
const CROUCH_CLIMB_WATCH_MS: u32 = 5_000;

/// [S7] The log line of a crouched climb of the route ([`path::Route::crouch_climb_ahead`]; [`super::nav_log::crouch_climb_line`]):
/// watched from the tick the bot holds the crouch key within [`CROUCH_CLIMB_AT_M`] of its take-off, written when a world shows
/// the body up it ([`motor::is_up`]) or after [`CROUCH_CLIMB_WATCH_MS`]. Decides nothing.
pub(super) fn crouch_climb_watch(bot: &mut Bot, me: &PlaceView, keys: u32, time: u32) {
    if let Some((take_off, top, at)) = bot.crouch_climb {
        let up = motor::is_up(me.feet, take_off, top);
        if up || time >= at + CROUCH_CLIMB_WATCH_MS {
            let line = super::nav_log::crouch_climb_line(up, take_off, top, time.saturating_sub(at), me.feet);
            bot.nav_log.push(super::nav_log::Kind::CrouchClimb, time, line);
            bot.crouch_climb = None;
        }
        return;
    }
    if keys & key::CROUCH == 0 {
        return;
    }
    let ahead = bot.route.as_ref().and_then(|(route, _)| route.crouch_climb_ahead(me.feet, CROUCH_CLIMB_AT_M));
    bot.crouch_climb = ahead.map(|(take_off, top)| (take_off, top, time));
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
    // [recoil] The weapon's update first, as the client's; the view is the
    // base pitch and the kick the last tick left (the reflex takes back
    // this tick's rise itself, `Override::pull`).
    let kick = bot.reflex.weapon_tick(me, time);
    bot.reflex.gate_mirror(true);
    // Only this tick's walk to the play's own exact spot sets it (below).
    bot.motor.exact_end = None;
    // The view's pitch is the game's unit; the geometry below reckons in elevations (`pitch.rs`).
    let me = &PlaceView {
        pitch: Pitch::view(me.pitch, kick).elevation(),
        capsule_crouched: me.capsule_crouched || bot.hurt.leg_damage.at(time) == super::legs::LegGate::Stand,
        ..me.clone()
    };
    // [stale intent] An intent made for a play before the one it has now goes nowhere: no search, no walk for the old goal
    // (its look, fire and keys are kept) until a think puts the new play's in place.
    let intent = if bot.intent_is_current() { bot.intent } else { Intent { go: Go::Stay, ..bot.intent } };
    #[cfg(test)]
    {
        bot.bench_walk = 0;
        if bot.bench_est.len() == 10 {
            bot.bench_est.pop_front();
        }
        bot.bench_est.push_back((me.known_at, me.feet));
    }
    // Cache the floor under `me.feet` once for this tick (`me` is immutable throughout `drive_tick_inner`).
    let here = tactics.world.grid.locate(me.feet, 1.5);
    let mut pose = Pose {
        feet: me.feet,
        yaw: me.yaw,
        pitch: me.pitch,
        speed: me.speed(),
        velocity: me.velocity,
        no_jump: !bot.hurt.may_jump(time) || !bot.stamina.may_jump(),
        sprint_block: sprint_block(bot, me, time, true),
        urgent: false,
        gait: motor::Gait::Walk,
        // [keys] The floor under the feet, for the motor's key hold (`Motor::pick_keys`): open only where the grid knows it is away
        // from a lip and a fall; a body off the grid is taken at an edge.
        floor: floor_kind_of(&tactics.world.grid, here),
        held_short_m: bot.held_short_m,
        walk_cap: bot.walk_cap,
        footing: bot.footing,
        known_at: me.known_at,
        seen_at: me.seen_at,
    };
    // [body physics] The reckoned body up the route jump watched (the log's word only).
    bot.jump_reckoned(me.known_at, me.feet, bot.footing == motor::Footing::Ground);
    if bot
        .jump_watch
        .as_ref()
        .is_some_and(|watch| time >= watch.at + JUMP_WATCH_MS)
    {
        bot.jump_followed(time, Some(me.feet), "went on");
    }
    // Getting unstuck overrides the rest: the keys for a few ticks, the
    // jump on the first. Cancel any unpressed frag/smoke throw so the bot
    // does not turn back into the stuck obstacle once unstick finishes.
    if let Some(decision) = unstick_replay_at(bot, me, here, tactics, tuning, time, route_prog) {
        bot.reflex.cancel_unpressed_throw("unstick");
        return decision;
    }
    // [S5] The mode is this tick's walk's: none until the walk sets it.
    bot.motor.precise = super::precise::Precise::Off;
    // The reflex sees and aims from the eye where this tick's move puts it: the shot leaves from there.
    let ahead = time.saturating_sub(me.known_at).min(LEAD_OWN_MOST_MS) as f32 / 1000.0;
    let led_me = PlaceView {
        feet: me.feet + Vec3::new(me.velocity[0] * ahead, 0.0, me.velocity[1] * ahead),
        known_at: time,
        ..me.clone()
    };
    let aiming_me = &led_me;
    bot.memory
        .set_sight_window(know::SightWindow::of(&tuning.sense, &tuning.cheats));
    // [aimpoint] What of its target shows, before the reflex aims.
    bot.reflex.look_through(
        aiming_me,
        view,
        &tactics.world,
        &mut bot.memory,
        &tuning.sense,
        &tuning.smoke,
        time,
    );
    // A carrier never fires: in the game a new fire press drops the battery
    // (the input handler 0x2D8E73..0x2D8EC8, PROVEN), whatever its play.
    // `carrying` comes with the worlds (up to 2 s after a take); the take
    // itself uses and Bring holds fire meanwhile. A play that let go of it
    // (`Intent::let_go`) may fire while the view still shows it carried.
    let may_fire = Gates::may_fire(&intent, me.carrying.is_some());
    bot.reflex.outer_gates(time, !may_fire, bot.jump_hold > 0);
    // [heal] The consumable is a habit of the reflex, as the reload is: the
    // key goes out at once whatever the play, which is neither taken nor
    // displaced (`plays::heal::wish`, `HealTuning::interrupt`).
    bot.reflex.set_heal(super::plays::heal::wish(
        bot.features.stock.pools,
        me.health,
        view.world_time,
        bot.hurt.last_hit_ms,
        me.carrying.is_some(),
        &bot.features.stock.pantry,
        &tuning.heal,
        time,
    ));
    #[cfg(test)]
    super::smoke::tally::set_role(bot.role.map_or(0, |role| role as usize));
    bot.reflex.set_client_sway(bot.client_sway);
    bot.reflex.set_sights_yield(sights_yield(bot, me));
    let over = bot.reflex.tick(
        aiming_me,
        view,
        &bot.memory,
        time,
        // No shot while a jump is held (`JUMP_HOLD_MS`).
        may_fire && bot.jump_hold == 0,
        &tuning.aim,
        bot.skill,
        &mut bot.rng,
    );
    // Who has the body: a script's keeps the reflex's legs (and, if told, its aim and trigger) from it (`control.rs`).
    // (What the reflex wished for the legs is recorded as it wished it, for a client test to read.)
    #[cfg(any(test, feature = "client-test"))]
    let wished_legs = over.legs;
    let mut over = bot.control.filter(over);
    if let Some(lapse) = bot.reflex.take_lapse() {
        bot.sight_counts.add(lapse);
    }
    bot.motor.turn_time = over.turn_time_s;
    bot.motor.skill = bot.skill;
    let eye = aiming_me.eye();
    let aim_at = |p: Vec3| {
        let (dx, dz) = (p.x - eye.x, p.z - eye.z);
        (kin::yaw_of([dx, dz]), (p.y - eye.y).atan2(dx.hypot(dz)))
    };
    // A glance at a heard shot gives way to a play that uses something or
    // carries (`Override::glance`), and with `glance_run_yields` to one
    // that runs somewhere (a turned view slows the legs).
    // Cache `Arrival::of(intent.go, me.feet, grid)` keyed by `intent.go` so the two later reads
    // skip recomputation whenever `intent.go` did not change.
    let mut cached_go = intent.go;
    let mut cached_arrival = Arrival::of(intent.go, me.feet, &tactics.world.grid);
    let walks = cached_arrival.goal().is_some();
    let glance_yields = over.glance && (matches!(intent.look, Look::Use(_)) || me.carrying.is_some());
    // [A227] The look along a hit marker's direction: taken with the legs going or standing, or given way.
    #[cfg(test)]
    if over.glance && bot.reflex.marker(time).is_some() {
        use super::reflex::hit_marks::{Mark, add};
        add(me.team, if glance_yields { Mark::LookYielded } else if walks { Mark::LookWalking } else { Mark::LookStanding });
    }
    // A use within its reach (a take of a battery, a put-in, a steal): the
    // play's view wins over the reflex's aim, and the reflex neither takes
    // the legs nor fires meanwhile. The client's use is one ray along the
    // view (`base_player::detect_usable_object`, PROVEN), so a bot that
    // kept its view on an enemy pressed use at him: in the whole-match
    // soaks the battery where the teams meet lay there all match in 6 runs
    // of 16 (its takers had a target 91 % of their time by it).
    let using = Gates::using(&intent, eye, bot.reflex.view_held());
    // [take.on_the_move, F7] The use's ray starts from the frame before (`press_on_meet`): the eye before this tick's move,
    // not `aiming_me`'s, led to where the move puts it (`lead_own`): at a walk's 3.5 m/s that is 0.175 m nearer, and a press
    // there at the reach's edge left the client's ray 1.83 m from the box.
    let pressed_on_meet = press_on_meet(bot, me, me.eye(), &intent, using, tactics, time);
    bot.motor.track = over.track.filter(|_| !glance_yields && !using);
    let aim = over
        .look_at
        .filter(|_| !glance_yields && !using)
        .map(|p| {
            let (yaw, pitch) = aim_at(p);
            (yaw + over.error.0, pitch + over.error.1)
        })
        .or(match intent.look {
            Look::At(p) => Some(aim_at(p + Vec3::new(0.0, 1.0, 0.0))),
            // [take.on_the_move, F7] A take's press on the move looks at its battery by the lead of this tick's eye.
            Look::Use(p) if intent.use_on_meet == Some(p) => Some(aim_at(plays::collect::meet_aim(eye, p))),
            Look::Use(p) => Some(aim_at(p)),
            _ => None,
        });
    // [A416, human-steering part D] The view schedule: a walking body's look that is no threat, no active throw and no use
    // is a glance of the humans' length, then the course (`view_schedule.rs`); a threat (a target seen, its own shot, the
    // aim key held), a pinned/active frag or smoke throw, or a use takes it at once, and a body not walking anywhere keeps any look.
    let look_urgent = is_look_urgent(using, &over, bot.reflex.target().is_some(), bot.reflex.view_held(), intent.look);
    let before = bot.view;
    let ask = view_schedule::Ask {
        look: aim.is_some(),
        urgent: look_urgent,
        walking: walks,
    };
    let (looked, take) = before.step(ask, time);
    bot.view = looked;
    match (before, looked, take) {
        (_, view_schedule::View::Glance { .. }, view_schedule::Take::Look) if !matches!(before, view_schedule::View::Glance { .. }) => {
            view_schedule::counts::add(view_schedule::counts::BEGUN);
        }
        (view_schedule::View::Glance { .. }, view_schedule::View::Course { .. }, _) if ask.look => {
            view_schedule::counts::add(view_schedule::counts::CUT);
        }
        (_, _, view_schedule::Take::Course) if ask.look => view_schedule::counts::add(view_schedule::counts::HELD),
        _ => {}
    }
    let mut aim = match take {
        view_schedule::Take::Look => aim,
        view_schedule::Take::Course => {
            bot.motor.track = None;
            None
        }
    };
    // [traps] The bear-trap habit: when nothing calls the bot away (no
    // target, no shot, no use), the view goes down at the floor point and the
    // trap's key is pressed one tick and let go the next. A tick it does
    // nothing leaves everything as it was.
    let calm = over.look_at.is_none()
        && !over.fire
        && over.legs.is_none()
        && !using
        && bot.reflex.target().is_none();
    let reacts = bot.control.reacts();
    // [traps.look_over_heard] The trap look's own calm: a glance or a heard-only aim gives way to it (`traps::trap_calm`).
    let (trap_calm, over_heard) = traps::trap_calm(
        traps::CalmFacts {
            over: &over,
            target: bot.reflex.target().is_some(),
            threat: bot.reflex.gates().bits & super::reflex::gate::THREAT != 0,
            using,
            // Read only while the habit looks or presses: idle, the trap look takes nothing.
            enemy_near: bot.features.traps.habit.state() != traps::State::Idle
                && traps::enemy_near_at(bot, me.feet, time, view.clock, &tuning.traps),
            feet: me.feet,
            now: time,
        },
        &tuning.traps,
    );
    let trap = if reacts {
        traps::drive(bot, me, time, trap_calm, intent.crouch, &tuning.traps, Some(tactics.trap_mesh()), over_heard)
    } else {
        None
    };
    // [trap_react] A noticed trap, shot: the view at its centre, the aim
    // held and the fire key pressed a tick per shot, the legs still.
    let react = if reacts { trap_react::drive(bot, me, view, time, calm, &tuning.traps.react) } else { None };
    // [sprint link] The legs are the trap reaction's, not the play's (`sprint_link_pace`).
    let trap_reacting = react.is_some();
    // The legs: the reflex's when it takes them (a push, breaking sight,
    // a re-peek, the weapon's range, in after a grenade), else the play's.
    let mut intent = intent;
    if let Some(react) = react {
        intent.go = match react.go {
            Some(at) => {
                intent.pace = Pace::Walk;
                intent.straight = false;
                intent.objective = false;
                Go::To { at, within_m: 0.3 }
            }
            None => Go::Stay,
        };
        intent.crouch |= react.crouch;
    }
    // [traps, A292 S4a] Just after its trap's press the legs stay until the next think re-plans round it (`traps.after_press`);
    // [halt look] a walking placer halts for its look and press, its route kept (`traps.halt_look`).
    let trap_legs = trap.map_or(traps::TrapLegs::Walk, |trap| trap.legs);
    if trap_legs.stay() {
        intent.go = Go::Stay;
    }
    #[cfg(test)]
    {
        bot.bench_legs = over.legs.is_some() && !using;
    }
    #[cfg(any(test, feature = "client-test"))]
    {
        bot.bench_legs_why = wished_legs.filter(|_| !using).map(|legs| legs.why);
    }
    // The bench's stand-in camper and a script keep to their spots; [A292 S4a] so does a placer just after its trap's press (the
    // reflex's own legs, a side step or a peek, would walk it onto the trap: they took 11 of 158 traps' placers in a bench).
    let held = bot.control.holds_legs() || trap_legs.stay();
    // [smoke] Standing to throw a smoke keeps the route it was planned for (`smoke.throw_keeps_route`); [halt look] so does a
    // placer halted for its look: it walks on along it after the press.
    // [#24] The fight's stand gives way to the play's walk for the objective (a take's walk and use, a press, the way into their base).
    let play = bot.assignment.as_ref().map(|a| a.kind);
    let legs = over.legs.filter(|legs| !using && !held && !Gates::stand_yields(legs, &intent, play));
    let keeps_route = Gates::keeps_route(legs) || trap_legs == traps::TrapLegs::Halt;
    // [sprint link] The legs are the reflex's, not the play's (`sprint_link_pace`).
    let reflex_legs = legs.is_some();
    if let Some(legs) = legs {
        intent.go = Go::To {
            at: legs.at,
            within_m: legs.within_m,
        };
        intent.crouch = legs.crouch;
        intent.pace = if legs.run { Pace::Run } else { Pace::Walk };
        intent.objective = false;
        intent.straight = false;
    }
    // [patch 143] An enemy carrier it sees within his strike's reach (`carrier_strike.rs`): out of it, whatever the play
    // wants; the reflex still aims and fires at him. A grenade's blast (below) comes first. The battery in his hands is
    // what it sees of him.
    if reacts && !held {
        let carriers = bot.memory.all_seen(time, view.clock).into_iter().filter_map(|track| {
            let him = view.place(track.who())?;
            (him.team != me.team && him.carrying.is_some()).then_some((track.who(), track.at()))
        });
        let reach = carrier_strike::reach_m(carrier_strike::melee_distance_m(), tactics.world.grid.body().radius);
        let keep = carrier_strike::keep_off(me.feet, carriers, reach);
        if let Some((_, to)) = keep {
            bot.carrier_keep.ticks += 1;
            bot.carrier_keep.began += u32::from(!bot.carrier_keeping);
            if tactics.fine_goal(to, time, bot.side) {
                if bot.reflex.cancel_unpressed_throw("carrier_strike") {
                    aim = None;
                    over.look_at = None;
                    bot.motor.track = None;
                    bot.motor.turn_time = None;
                }
                intent.go = Go::To {
                    at: to,
                    within_m: AVOID_ARRIVE_M,
                };
                intent.crouch = false;
                intent.pace = Pace::Run;
                intent.objective = false;
                intent.straight = false;
            } else {
                bot.carrier_keep.no_way += 1;
            }
        }
        bot.carrier_keeping = keep.is_some();
    } else {
        bot.carrier_keeping = false;
    }
    // [grenade_avoid] A grenade it knows of that lands or lies within its
    // reach: out of the blast first, whatever the play wants (the reflex
    // still aims and fires); `grenade_threat.rs`. The state is read while a
    // grenade is listed or it is not unaware of the last one.
    if reacts
        && (!view.grenades.is_empty()
            || !matches!(bot.features.avoid.state, grenade_threat::GrenadeThreat::Unaware { .. }))
    {
        let around = BlastAround {
            tactics,
            veil: view.smoke.veil(view.clock, &tuning.smoke),
            stuck: &bot.stuck,
            traps: &bot.features.traps,
            side: bot.side,
            time,
            objective: intent.objective,
        };
        let tick = grenade_threat::Tick {
            now: time,
            me,
            grenades: &view.grenades,
            bodies: &view.places,
        };
        let action = bot.features.avoid.tick(tick, &tuning.avoid, &mut bot.rng, &around);
        // One trace line for each decision of the avoidance (noticed, set out, no way out, refused).
        if let Some(decision) = bot.features.avoid.decided.take()
            && bot.tracing
        {
            let mut line = decision.trace();
            line["t"] = time.into();
            line["bot"] = bot.place.into();
            bot.traced.push(line);
        }
        if let grenade_threat::Action::Go(to) = action {
            if bot.reflex.cancel_unpressed_throw("grenade_threat") {
                aim = None;
                over.look_at = None;
                bot.motor.track = None;
                bot.motor.turn_time = None;
            }
            intent.go = Go::To {
                at: to,
                within_m: AVOID_ARRIVE_M,
            };
            intent.crouch = false;
            intent.pace = Pace::Run;
            intent.objective = false;
            intent.straight = false;
        }
    }
    // [zones] On a floor a zone hurts on now, the legs escape (`HazardTuning::run_out`, `Pace::Escape(EscapeWhy::Zone)`): the walk out is at the legs' top speed, the
    // sprint on any route, and the fight goes on (`escape_legs`). The zones kill by a pool that runs out in 4-5 s; a player runs out of a toxic cloud.
    let zone_legs_free = over.legs.is_none_or(|l| matches!(l.why, LegsWhy::Stand));
    if reacts {
        let hurt = here.is_some_and(|node| {
            tactics.hazards.on_at(node, time) || tactics.hazards.hits_feet(&tactics.world.grid, node, me.feet, time)
        });
        if !Gates::keeps_zone_take_stance(&intent) && Gates::runs_out(intent.pace, hurt, zone_legs_free) {
            intent.pace = Pace::Escape(EscapeWhy::Zone);
            intent.crouch = false;
            #[cfg(test)]
            super::hazards::damage_zone_fixes::asked_by(bot.team, || super::hazards::damage_zone_fixes::count(super::hazards::damage_zone_fixes::Ev::RunOut));
        }
    }
    // [Pace::Escape] Out of somewhere first: what of the reflex's wish slows the legs is let go, by the reason (`escape_legs`),
    // and trap/trap_react looks, presses (`AIM`/`FIRE`/`USE`/quick-slot) and crouch are skipped so sprint is never lost.
    let view_held = bot.reflex.view_held();
    let trap_look_aim = trap.and_then(|t| t.look).map(|look| match look {
        traps::LookAt::Point(point) => aim_at(point),
        traps::LookAt::Angles { yaw, pitch } => (yaw, pitch),
    });
    let react_look_aim = react.and_then(|r| r.look).map(aim_at);
    let resolved = resolve_escape_and_traps(
        intent.pace,
        &mut over,
        &mut bot.press,
        &mut intent.crouch,
        aim,
        view_held,
        trap.map_or(0, |t| t.key),
        trap.and_then(|t| t.crouch),
        trap_look_aim,
        react.map_or(0, |r| r.keys),
        react_look_aim,
    );
    if resolved.hold_fire {
        bot.reflex.hold_fire(time);
    }
    if resolved.clear_aim {
        bot.reflex.clear_aim();
    }
    if resolved.clear_track {
        bot.motor.track = None;
    } else if matches!(intent.pace, Pace::Escape(EscapeWhy::Grenade)) && view_held && resolved.aim.is_some() {
        log::debug!("bot {} keeping pinned throw aim during EscapeWhy::Grenade", bot.place);
    }
    let aim = resolved.aim;
    // A rest point on a lip is moved inward: the walk ends with the centre on the floor. [OB2 pit entry] Not an exact spot a
    // play walks on to (`Intent::exact_arrive_m`: collect's fetch of a zone take's entry, whose take starts there): moved, the
    // walk would end where the play's test of its spot never holds.
    if reacts
        && intent.exact_arrive_m.is_none()
        && let Go::To { at, within_m } = intent.go
        && let Some(shifted) = path::off_lip(&tactics.world.grid, at)
    {
        path::rests::count();
        intent.go = Go::To { at: shifted, within_m };
    }
    // A body at rest on a lip, wherever its rest came from, steps inward once (`rest`).
    {
        if intent.go != cached_go {
            cached_go = intent.go;
            cached_arrival = Arrival::of(intent.go, me.feet, &tactics.world.grid);
        }
        let resting = over.legs.is_none()
            && over.look_at.is_none()
            && cached_arrival == Arrival::Rests;
        if let Some(to) = bot.rest.tick(time, resting, me.speed(), me.feet, &tactics.world.grid, true)
            && reacts
        {
            intent.go = Go::To { at: to, within_m: super::rest::STEP_ARRIVE_M };
            intent.straight = false;
        }
    }
    #[cfg(test)]
    {
        bot.bench_go = Some(intent.go);
    }
    if intent.go != cached_go {
        cached_arrival = Arrival::of(intent.go, me.feet, &tactics.world.grid);
    }
    let arrival = cached_arrival;
    if let Arrival::UpTo { at, rise } = arrival {
        let line = super::nav_log::arrival_up_line(at, rise, me.feet);
        bot.nav_log.push_once(super::nav_log::Kind::Arrival, super::nav_log::key(("arrival up", at.x.to_bits(), at.y.to_bits(), at.z.to_bits())), time, line);
    }
    if let Arrival::DownTo { at, drop } = arrival {
        let line = super::nav_log::arrival_down_line(at, drop, me.feet);
        bot.nav_log.push_once(super::nav_log::Kind::Arrival, super::nav_log::key(("arrival down", at.x.to_bits(), at.y.to_bits(), at.z.to_bits())), time, line);
    }
    let goal = arrival.goal();
    // [K1] In a held shooter's lane on its way somewhere, a bot that was to
    // walk runs: it crosses fast and keeps its task (the owner, 2026-10-26:
    // "bots should still continue accomplish their tasks"). Not in a fight
    // (the reflex's legs), not crouched.
    if reacts
        && goal.is_some()
        && over.legs.is_none()
        && intent.pace == Pace::Walk
        && !intent.crouch
        && !bot.sprint_threat.is_empty()
        && bot.sprint_threat.exposed_at(&tactics.world.grid, me.feet)
    {
        intent.pace = Pace::Run;
    }
    // [zones] With no goal to walk (holding a spot, standing at its goal,
    // aiming still), out of a zone that is on or about to be first,
    // whatever the play: its way out is walked as the goal, the reflex
    // aiming and firing meanwhile. A goal walked to has its own way out
    // (`escaping` below). The Cologne anomaly bench, runs 4 and 6b: a bot
    // with no goal stood 5.9 s of each on span, and 27 s in a zone always on.
    let zone_set = here.map_or(ZoneSet::default(), |node| tactics.hazards.set_of(node));
    bot.stuck.zone_on(zone_set);
    let zone_out = if reacts && Gates::wants_zone_way_out(&intent, goal) {
        let body = crossing::CrossBody::of(tuning, view, me, bot.features.stock.pools, &bot.features.crossing.armour);
        zone_way_out(bot, tactics, me.feet, time, intent.objective, &body)
    } else {
        None
    };
    if zone_out.is_some()
        && Gates::runs_out(intent.pace, true, zone_legs_free)
    {
        intent.pace = Pace::Escape(EscapeWhy::Zone);
        intent.crouch = false;
        let had_aim = over.keys & key::AIM != 0;
        over = escape_legs(EscapeWhy::Zone).of(over);
        if had_aim && over.keys & key::AIM == 0 {
            bot.reflex.clear_aim();
        }
        // Clear any trap/react press or look injected earlier when standing in a zone about to turn on.
        if let Some(trap) = trap {
            bot.press &= !trap.key;
        }
        if let Some(react) = react {
            bot.press &= !react.keys;
        }
        #[cfg(test)]
        super::hazards::damage_zone_fixes::asked_by(bot.team, || super::hazards::damage_zone_fixes::count(super::hazards::damage_zone_fixes::Ev::RunOut));
    }
    intent.straight = Gates::straight(intent.straight, zone_out.is_some());
    let goal = goal.or(zone_out);
    #[cfg(test)]
    {
        bot.bench_why = 0;
        for (on, bit) in [
            (bot.bench_legs, why::LEGS),
            (zone_out.is_some(), why::ZONE_OUT),
            (intent.zone_ok, why::ZONE_OK),
            (intent.straight, why::STRAIGHT),
        ] {
            if on {
                bot.bench_why |= bit;
            }
        }
    }
    // [pockets] On a pocket's floor with its goal out of the pocket (no
    // link of the grid leads out of one), its ways out are tried, each a
    // route with a jump onto the rim (`escape.rs`); the try's landing is its
    // goal meanwhile. Cologne CG-3: a bot stood in pit A aiming all match.
    let goal = if intent.straight || !reacts {
        goal
    } else {
        let grid = &tactics.world.grid;
        #[cfg(any(test, feature = "jump-test"))]
        let had_route = bot.route.is_some();
        let escaping_before = bot.stuck.escape.is_some();
        let reach = body_reach(bot, me, time);
        let out = escape::tick(
            &mut bot.stuck.escape,
            &mut bot.route,
            grid,
            &tactics.escapes,
            bot.place,
            me.team,
            me.feet,
            goal.unwrap_or(me.feet),
            time,
            bot.hurt.may_jump(time),
            bot.footing == super::motor::Footing::Ground,
            reach,
        );
        // [S6] A carrier's escape begun: the exits its walk reaches, for the log.
        if let (false, false, Some(state)) = (escaping_before, reach.sprints(), bot.stuck.escape.as_ref()) {
            let line = super::nav_log::carrier_escape_line(me.feet, state.exits_count());
            bot.nav_log.push(super::nav_log::Kind::Route, time, line);
        }
        #[cfg(any(test, feature = "jump-test"))]
        if had_route && bot.route.is_none() {
            bot.route_ended(RouteEnd::EscapeStep, time);
        }
        if bot.tracing {
            for event in &out.events {
                bot.traced.push(escape::trace(time, bot.place, grid, event));
            }
        }
        #[cfg(test)]
        if out.goal.is_some() {
            bot.bench_why |= why::POCKET;
        }
        out.goal.or(goal)
    };
    // Standing to aim (no way to walk): the reflex's side step may move it;
    // walking a route while it aims, the step weaves the walk
    // ([`weave`], `strafe_walking`).
    let mut aiming_still = false;
    let mut walking_aimed = false;
    let mut decision = match goal {
        // A step or two in a line the play vouches for: by keys, no route.
        Some(at) if intent.straight => {
            bot.end_route(RouteEnd::Straight, time);
            bot.motor.step_to(&pose, at, aim)
        }
        Some(asked) => {
            let at = asked;
            // Its goal moved while it walks a crossing's zone (a route leg's
            // next point, a play's new goal): the crossing is walked on till
            // it is off the zone's floors, then it plans to the new goal. An
            // escape from inside took the nearest way out instead: on
            // Mamayev Kurgan's batteries one led down a 4 m drop into a zone
            // of 0.25 a second (`crossing.rs`).
            let at = match bot.features.crossing.goal {
                Some(crossed)
                    if crossed.distance_xz(at) > REPLAN_MOVED_M
                        && bot.route.is_some()
                        && here.is_some_and(|node| tactics.hazards.only_fixed_at(node)) =>
                {
                    crossed
                }
                _ => at,
            };
            #[cfg(test)]
            if at != asked {
                bot.bench_why |= why::WALK_ON;
            }
            // [pull unknown] A route cut back before a leg that failed ahead (`Bot::leg_cut`): planned again now, walked meanwhile.
            let replan_m = replan_moved_m(me.feet.distance_xz(at));
            let replan = bot.leg_cut.is_some()
                || bot
                    .route
                    .as_ref()
                    .is_none_or(|(_, planned)| planned.distance_xz(at) > replan_m);
            if replan
                && let Some(stop_m) = can_there_step(&intent, at, me.feet, bot.motor.feel.arrive_m, tactics, time, bot.side)
            {
                log::trace!(
                    "player {} at {} ms: same-floor micro-step to {:?} ({:.2} m > {:.2} m)",
                    me.place,
                    time,
                    at.to_array(),
                    me.feet.distance_xz(at),
                    stop_m
                );
                bot.end_route(RouteEnd::Straight, time);
                bot.no_way = None;
                bot.motor.step_to(&pose, at, aim)
            } else {
            // [zones] A zone ahead on its route that is on when it gets
            // there (one that came on, or it is late): planned again.
            // On a crossing to this goal (`crossing.rs`): its zones' floors
            // are walked.
            let mut crossing = bot
                .features.crossing.goal
                .is_some_and(|goal| goal.distance_xz(at) <= REPLAN_MOVED_M);
            // One that would now leave too little health: stopped, and the
            // escape walks it out (`crossing::still_borne`).
            let mut aborted = false;
            if crossing
                && !replan
                && time >= bot.stuck.zone_checked + stuck::ZONE_CHECK_MS
                && let Some((route, _)) = bot.route.as_mut()
            {
                let (walked, _) = route_prog.of(route, me.feet);
                let mut body = crossing::CrossBody::of(tuning, view, me, bot.features.stock.pools, &bot.features.crossing.armour);
                if intent.zone_ok {
                    body = body.with_battery_hurt(super::hazards::HurtTest::of(&tuning.hazard, tactics.world.grid.body().radius));
                }
                if !crossing::still_borne(tactics, route, walked, &body) {
                    // The log's line: the rest's price against the body (decision-neutral).
                    let rest = crossing::hurt_for(tactics, route, walked, route.length(), &body);
                    let line = crossing::priced_line("crossing given up", "its rest leaves too little", rest, &body, route.length() - walked);
                    bot.nav_log.push(super::nav_log::Kind::Route, time, line);
                    crossing::count(crossing::Count::Aborted);
                    bot.features.crossing.goal = None;
                    bot.end_route(RouteEnd::CrossingAborted, time);
                    crossing = false;
                    aborted = true;
                }
            }
            let replan = replan || aborted;
            let shut = !replan && time >= bot.stuck.zone_checked + stuck::ZONE_CHECK_MS && {
                bot.stuck.zone_checked = time;
                bot.route.as_mut().is_some_and(|(route, _)| {
                    tactics.route_shut_ahead(route, me.feet, time, crossing, bot.zone_walk.map(|walk| walk.route))
                })
            };
            if shut {
                // [A395a] The log's line for a walk out whose held route went on across the zone (`route_shut_ahead`).
                if bot.zone_walk.is_some_and(|walk| walk.route == super::tactics::WalkRoute::Held)
                    && let Some(exit) = tactics.zone_exit(me.feet, time)
                {
                    let line = super::nav_log::walk_route_shut_line(me.feet, exit.reach());
                    bot.nav_log.push(super::nav_log::Kind::WalkOut, time, line);
                }
                bot.end_route(RouteEnd::ZoneShut, time);
            }
            let replan = replan || shut;
            // [K1 A3] The team's cover changed since its route was planned
            // (a lane held or cast after it set off): planned again when more
            // than `threat::EXPOSED_M` of its way ahead is in the lanes now.
            // Looked at once a change.
            // `planned_with` moves only when a search runs (the K1 block
            // below), so a replan starved by the poll's budget is asked again
            // the next tick; a way found clear is not looked at again until
            // the cover changes.
            let changed = |was: &Option<Arc<threat::Covered>>| was.as_ref().is_none_or(|was| !Arc::ptr_eq(was, &bot.threat));
            // The bench's judgment of an A3 replan: its next route against the
            // way ahead it replaced (a new way or the same, less exposed, out
            // of the lanes), once the new route is in place.
            #[cfg(test)]
            if let Some(asked) = bot.features.threat.asked {
                let grid = &tactics.world.grid;
                let (covered, heights) = (&bot.threat, bot.motor.heights());
                if bot.route_born != asked.born
                    && let Some((route, _)) = bot.route.as_mut()
                {
                    let (walked, _) = route_prog.of(route, me.feet);
                    let now_m = threat::exposure_from(route, walked, heights, |p| covered.exposed_at(grid, p), &[me.feet, at]).metres;
                    let left_m = route.length() - walked;
                    threat::judged(asked, now_m, left_m);
                    bot.features.threat.asked = None;
                } else if time >= asked.time + threat::JUDGE_MS {
                    threat::count(threat::Count::ReplanNoRoute);
                    bot.features.threat.asked = None;
                }
            }
            #[cfg(test)]
            let mut ahead = None;
            // [A342c] A new cue asks for one look, A3's switch off.
            let cue_due = std::mem::take(&mut bot.features.threat.cue_due) && tuning.threat.replan_on_cue;
            let threat_ahead = !replan
                && cue_due
                && !bot.threat.is_empty()
                && changed(&bot.features.threat.planned_with)
                && changed(&bot.features.threat.clear_with)
                && {
                    let grid = &tactics.world.grid;
                    let (covered, heights) = (&bot.threat, bot.motor.heights());
                    let exposed = bot.route.as_mut().is_some_and(|(route, _)| {
                        let (walked, _) = route_prog.of(route, me.feet);
                        let m = threat::exposure_from(route, walked, heights, |p| covered.exposed_at(grid, p), &[me.feet, at]).metres;
                        #[cfg(test)]
                        {
                            ahead = Some((m, route.length() - walked));
                        }
                        m > threat::EXPOSED_M
                    });
                    if !exposed {
                        threat::count(threat::Count::ReplanClear);
                        bot.features.threat.clear_with = Some(bot.threat.clone());
                    }
                    exposed
                };
            #[cfg(test)]
            if replan || threat_ahead {
                bot.bench_replan = if threat_ahead {
                    "threat_ahead"
                } else if shut {
                    "zone_shut"
                } else if aborted {
                    "crossing_aborted"
                } else if bot.route.is_none() {
                    "no_route"
                } else {
                    "goal_moved"
                };
            }
            let replan = replan || threat_ahead;
            // [N1] A search from mid-air plans from the floor the body is over, or from none ("its start on no floor"), and its
            // "no way" is proof for the plays: the 887 final round's no-way knock-ons after a fall or a drift (S095, S338 searched
            // in the air). While the reckoned body is in its own flight and a search is due, none is started, for at most
            // IN_FLIGHT_HOLD_MS a flight, with a line once a flight.
            // [N1b] The flight is the reckoning's own (`bot.footing`: a jump arc or a gravity fall under way), not the kept
            // controller's "left the ground" alone: in the spot suite on d0a561773, 215 of N1's 312 holds had the stand-in body
            // on the ground (no flight, the feet's height unchanged), 69.7 of the 94.8 s held, and the bench counted every held
            // tick of a bot with no route as stood. A search due with only the kept controller airborne goes ahead, with a line.
            let flying = bot.footing == motor::Footing::Air;
            if !flying {
                bot.in_flight_since = None;
            }
            let in_flight = replan
                && flying
                && match bot.in_flight_since {
                    Some(since) => time.wrapping_sub(since) < IN_FLIGHT_HOLD_MS,
                    None => {
                        bot.in_flight_since = Some(time);
                        #[cfg(test)]
                        in_flight_counts::hold();
                        bot.nav_log.push(super::nav_log::Kind::Fall, time, super::nav_log::in_flight_line(me.feet, at, IN_FLIGHT_HOLD_MS));
                        true
                    }
                };
            if replan && !flying && bot.reckoned_kept.as_ref().is_some_and(body::KeptBody::airborne) {
                #[cfg(test)]
                in_flight_counts::kept_only();
                bot.nav_log.push_once(
                    super::nav_log::Kind::InAir,
                    u64::from(time / IN_FLIGHT_HOLD_MS),
                    time,
                    super::nav_log::kept_only_air_line(me.feet, at),
                );
            }
            // A goal with no way lately: not searched again every tick.
            let no_way = bot.no_way.is_some_and(|(goal, until)| {
                time < until
                    && goal.distance_xz(at) <= REPLAN_MOVED_M
                    && (goal.y - at.y).abs() <= super::plays::goals::NO_WAY_UP_M
            });
            // The answer of its search that went on over several polls, if
            // it is for this goal (it walks the way so far meanwhile).
            let found = bot
                .features.crossing.found
                .take()
                .filter(|f| f.goal.distance_xz(at) <= REPLAN_MOVED_M);
            // Its own search under way: for this goal, else no longer
            // wanted.
            let waiting = match searching.own_under_way(bot.team, bot.place) {
                Some(goal) => {
                    let still = goal.distance_xz(at) <= REPLAN_MOVED_M;
                    if !still {
                        bot.dropped.dropped(time, goal, at);
                        searching.drop_own(bot.team);
                    }
                    still
                }
                None => false,
            };
            // Given up in its pocket, its goal outside it: no search (the grid
            // has no way, and the next goal is no different): the bot stays, the
            // escape's tries are spent (`escape.rs`, `stuck::SelfKill` at the end).
            let shut_in = bot
                .stuck
                .escape
                .as_ref()
                .is_some_and(|escape| escape.trapped().gave_up)
                && {
                    let grid = &tactics.world.grid;
                    let from = here.and_then(|n| grid.pocket_of(n));
                    from.is_some()
                        && from != path::goal_floor(grid, at).and_then(|g| grid.pocket_of(g))
                };
            // The bench's count of the given-up episodes: the tick a bot becomes shut in.
            #[cfg(test)]
            {
                if shut_in && !bot.bench_shut_in {
                    search::asks::count(search::asks::Ask::Episodes);
                }
                bot.bench_shut_in = shut_in;
            }
            // Why it has no route, if it has none after this.
            let mut no_route = path::NoRoute::Searched;
            // [lane draw] A search kept to a drawn lane's room that ended over the lane's cap (the band on L1's cost, or more jumps
            // than L1's leap links): not walked; L1 for the walk, planned at the next tick.
            let found = match (found, tuning.spacing.lane_draw) {
                (Some(crossing::Found { goal, route: Some(way), crossed, was_unshut }), Some(set)) => {
                    let jumps = lane_draw::route_leaps(&way, &tactics.world.grid);
                    match bot.features.lane.over_cap(goal, way.length(), jumps, set.away_m.get()) {
                        Some(cap) => {
                            bot.nav_log.push(super::nav_log::Kind::Lane, time, lane_draw::over_cap_line(goal, way.length(), jumps, cap));
                            bot.features.lane.drop_lane();
                            bot.end_route(RouteEnd::Replanned, time);
                            None
                        }
                        None => Some(crossing::Found { goal, route: Some(way), crossed, was_unshut }),
                    }
                }
                (found, _) => found,
            };
            // Standing on no floor, or over the nearest floor by more than `OFF_ROUTE_HEIGHT_M`
            // (a prop or pipe 1.5-2.5 m above the floor `locate` found): prepend `me.feet` so the
            // drop leg off the edge stays on the route.
            let needs_stand = here.is_none_or(|n| me.feet.y - tactics.world.grid.position(n).y > path::OFF_ROUTE_HEIGHT_M);
            if let Some(crossing::Found { goal, route, crossed, was_unshut }) = found {
                // [#2081] The way keeps the clearance from the team's own traps, or there is none; a fallback search's way is held
                // to its own reach (`traps::FALLBACK_REACH_M`).
                let fallback = bot.features.traps.fallback_pending.take().is_some_and(|g| g.distance_xz(goal) <= REPLAN_MOVED_M);
                let within = fallback.then_some(traps::FALLBACK_REACH_M);
                let checked = traps::own_trap_route_checked(bot, me.feet, route, time, tactics, intent.objective, within);
                let (route, own_trap_refused) = apply_own_trap_checked(bot, me, tactics, goal, intent.objective, checked, time);
                bot.features.crossing.goal = crossed.then_some(goal);
                // Both ends were on floors, from one it may walk on: proven, unless the body's own shut drops are what
                // shut the way (`Stuck::no_way_is_proof`) and the search did not finish on the unshut filter (`was_unshut`).
                if route.is_none() && !own_trap_refused && (bot.stuck.no_way_is_proof(time) || was_unshut) {
                    bot.no_way_to.retain(|&(old, until)| {
                        time < until && old.distance_xz(goal) > REPLAN_MOVED_M
                    });
                    bot.no_way_to.push((goal, time + NO_WAY_KEEP_MS));
                }
                #[cfg(test)]
                {
                    bot.bench_route = match (crossed, bot.bench_found_ring) {
                        (true, true) => why::RING,
                        (true, false) => why::CROSS,
                        _ => why::PLAIN,
                    };
                }
                let route = route.map(|route| if needs_stand { stranded_leg(route, me.feet) } else { route });
                bot.set_route(route.map(|route| (door_route(route, tuning, &tactics.world.grid), goal)), time);
                if fallback {
                    traps::mark_fallback(bot, time);
                }
            } else if replan && (no_way || shut_in) {
                #[cfg(test)]
                if shut_in {
                    search::asks::count(search::asks::Ask::Skipped);
                }
                bot.end_route(RouteEnd::NoWay, time);
                no_route = if shut_in {
                    path::NoRoute::ShutIn
                } else {
                    path::NoRoute::NoWay
                };
            } else if replan && in_flight {
                // [N1] In the air (a fall, a drift's drop, a jump): no search from there; the route it has meanwhile.
                #[cfg(test)]
                in_flight_counts::held_tick();
                no_route = path::NoRoute::Searching;
            } else if waiting || (replan && !searching.may_start(bot.team)) {
                #[cfg(test)]
                if !waiting {
                    search::queue::add(bot.team, search::queue::STARVED, 1);
                    searching.starved(bot.team);
                    bot.bench_starved_polls += 1;
                }
                // Its search goes on, or none left to this poll: the old
                // route meanwhile.
                no_route = if waiting {
                    path::NoRoute::Searching
                } else {
                    path::NoRoute::Starved
                };
            } else if let Some(mut grant) = replan.then(|| searching.grant(bot.team, bot.place)).flatten() {
                // A search granted (`Searching`, the one owner of the drive's
                // budget): the floors it may spend, booked when it drops.
                #[cfg(test)]
                {
                    search::queue::add(bot.team, search::queue::GRANTED, 1);
                    if bot.bench_starved_polls > 0 {
                        search::queue::add(bot.team, search::queue::WAITED_POLLS, u64::from(bot.bench_starved_polls));
                        search::queue::add(bot.team, search::queue::WAITED, 1);
                        bot.bench_starved_polls = 0;
                    }
                }
                // The bench's tag of this search (and of its resumed part).
                #[cfg(test)]
                let _tag = {
                    let job = bot.assignment.as_ref().is_some_and(|a| matches!(a.target, plays::TargetRef::ThreatSpot(_)));
                    let tag = if threat_ahead {
                        path::tag::REPLAN
                    } else if job {
                        path::tag::JOB
                    } else {
                        path::tag::OTHER
                    };
                    bot.features.threat.search_tag = tag;
                    path::tag::Scope::new(tag)
                };
                // A search starts: its route is planned against the cover of
                // now (A3 asks again only when the cover changes after this).
                if threat_ahead {
                    threat::count(threat::Count::ReplanAsked);
                    #[cfg(test)]
                    if let Some((exposed_m, left_m)) = ahead {
                        bot.features.threat.asked = Some(threat::Asked { exposed_m, left_m, born: bot.route_born, time });
                    }
                }
                bot.features.threat.planned_with = Some(bot.threat.clone());
                let grid = &tactics.world.grid;
                #[cfg(test)]
                {
                    let in_pocket = here.is_some_and(|node| grid.in_pocket(node));
                    search::asks::searched(&mut bot.bench_asked, time, in_pocket);
                }
                let side = bot.side;
                let objective = intent.objective;
                // Round the spots it got stuck at, if there is a way; else
                // through them (a second search only when there are any).
                // The landings of jumps it gave up: shut to all its searches
                // (a fact about this body, not a preference like the spots).
                log_dead_drops_kept(bot, me.feet, time, true);
                let landings: Vec<stuck::Shut> =
                    bot.stuck.shut_landings_from(time, me.feet, true).collect();
                // [unstick.drop_shut_last_resort] A275: the landings less the drops it shut, for a search that finds no way
                // with them (below); only while it holds a drop shut.
                let unshut_landings = bot.stuck.last_resort(&landings);
                let hard_with = |landings, trap_filter: fn(&Bot, Vec<stuck::Shut>, Option<NodeId>) -> RouteFilter| {
                    let hard = trap_filter(bot, landings, here);
                    // [S6] A carrier's body ([`body_reach`]).
                    hard.with_reach(body_reach(bot, me, time))
                };
                let hard_of = |landings| hard_with(landings, traps::filter);
                // [held fail-fast] The walk steps it was held at and the match's dead walks, shut one way; the last resort lifts
                // soft/dead walk steps with the dead links' landings, while keeping `GiveUp`-shut walk steps closed during their TTL.
                let walks = bot.stuck.shut_walks(time);
                let mut hard = hard_of(landings)
                    .shutting_walks(walks)
                    .biasing_failing(bot.stuck.failing_landings());
                let unshut = unshut_route_filter(bot, time, &hard, unshut_landings, hard_of);
                let filter = traps::soften(
                    bot,
                    hard.clone().avoiding(bot.stuck.avoided_for(time, at).collect()),
                    here,
                );
                let avoiding = filter.has_soft();
                // On no floor (the top of an object, 2.5 m or more above the floors): plans from the floor it
                // drops to (`ThinkTuning::stranded_start`), its first leg the drop off the edge.
                let on_floor = here;
                let stranded = on_floor.is_none();
                let start_floor = on_floor.or_else(|| stranded.then(|| path::stranded_floor(grid, me.feet)).flatten());
                let ends = start_floor.zip(path::goal_floor(grid, at));
                // Already on the goal's floor (the nearest to a goal on none):
                // as near as it gets, nothing to search. A stranded body is not on it yet.
                let there = !needs_stand && ends.is_some_and(|(from, to)| from == to);
                // On a floor it may not walk on (in a fire it stepped
                // into, a zone about to come on): out first, the way that
                // leads on to the goal when it is out in time
                // (`Tactics::escape`); the goal is planned from there. Even
                // on the goal's floor: no standing in a fire.
                // Not off a floor of the zones its crossing walks.
                // [hazard.leave_islands] Off a dry island too: no route leads off it but over the zones' ring
                // (`Tactics::on_island`); a crossing walks on over it.
                let escaping = ends.is_some_and(|(from, _)| {
                    let island = tactics.on_island(from);
                    let refused = !tactics.allowed(from, time, side, objective);
                    #[cfg(test)]
                    if island && !refused && !crossing {
                        super::tactics::islands::count(super::tactics::islands::PLANS);
                    }
                    (refused || island) && !(crossing && (island || tactics.hazards.only_fixed_at(from)))
                });
                let (floors, overdraft) = (&mut grant.floors, &mut grant.overdraft);
                // [lane draw] The walk's lane (`lane_draw`): drawn on the regions for a new walk, or held for the walk; L2's
                // room is where the floors' search keeps to (one search either way), the plain search's when there is none. A
                // replan for danger (a held shooter's lane ahead, a zone shut ahead, a crossing given up) is the plain search.
                // Not Roam's walks (its own human-route draw) nor a carrier's (a race home).
                // [Fable D fix 1] Only on the intent of the play given last (`Bot::intent_is_current`): never a lane, a hold or a pairing
                // for the play before's goal.
                let lane_set = tuning.spacing.lane_draw.filter(|_| {
                    me.carrying.is_none()
                        && bot.assignment.as_ref().is_none_or(|a| a.kind != plays::PlayKind::Roam)
                        && bot.intent_is_current()
                });
                // [pincer] A replan for danger ends its pincer: it goes in alone, the plain search (`pincer`).
                if (aborted || shut || threat_ahead)
                    && let Some(p) = bot.features.lane.pincer().filter(|p| p.phase != super::pincer::Phase::In)
                {
                    end_pincer(bot, lanes, time, &super::pincer::lines::alone(p.mate, "a replan for danger"));
                }
                let lane_plan = lane_set.map(|_| bot.features.lane.replan(at, aborted || shut || threat_ahead));
                let lane_room = match (lane_set.as_ref(), lane_plan, ends) {
                    (Some(set), Some(plan), Some(ends)) if !escaping && !there && !needs_stand => {
                        let start = grid.position(ends.0);
                        let open = |r: u32| tactics.region_allowed_from(r, time, side, objective, start) && filter.region_open(r);
                        let play = bot.assignment.as_ref().map(|a| a.kind);
                        let objective = bot.assignment.as_ref().map(|a| {
                            lanes
                                .swing_of(bot.place)
                                .filter(|obj| match obj {
                                    super::pincer::Objective::Strike(_) => {
                                        matches!(a.kind, plays::PlayKind::Trade | plays::PlayKind::Flank)
                                    }
                                    super::pincer::Objective::Push(_) => matches!(
                                        a.kind,
                                        plays::PlayKind::Raid | plays::PlayKind::Collect | plays::PlayKind::CoverHuman
                                    ),
                                    _ => false,
                                })
                                .unwrap_or_else(|| super::pincer::Objective::of(a.target, at))
                        });
                        let walk = lane_draw::Walk { ends, goal: at, time, open: &open, play, objective };
                        match plan {
                            lane_draw::Replan::Draw => lane_draw::draw(bot, me, view, tactics, tuning, set, walk, lanes),
                            lane_draw::Replan::Held(Some(shut)) => {
                                let room = lane_draw::held_room(tactics, &shut, set.band.get(), &walk);
                                match &room {
                                    Some(room) => bot.features.lane.capped(room.cap),
                                    None => bot.features.lane.drop_lane(),
                                }
                                room
                            }
                            lane_draw::Replan::Held(None) => None,
                        }
                    }
                    _ => None,
                };
                let plain_filter = lane_room.is_some().then(|| filter.clone());
                let mut filter = match &lane_room {
                    Some(room) => filter.keeping_to(room.regions.clone(), tactics.region_lookup()),
                    None => filter,
                };
                // Left under way past this poll's floors: whether round the
                // spots, and the search.
                let mut left = None;
                let mut route = if escaping {
                    // [A390] By any way when its pool falls (`crossing::escape_borne`): the landings it gave up open again.
                    let body = crossing::CrossBody::of(tuning, view, me, bot.features.stock.pools, &bot.features.crossing.armour);
                    let spent = bot.stuck.spent_landings();
                    let (route, line) = ends.map_or((None, None), |(from, _)| {
                        crossing::escape_borne(tactics, from, Some(at), time, side, objective, &hard, &body, &spent)
                    });
                    if let Some(line) = line {
                        bot.nav_log.push(super::nav_log::Kind::Route, time, line);
                    }
                    // [bot traps] No way out from a floor it may not stand on: no goal is reached from there, the drive's proof of its
                    // no-way (`unreachable::after_drive`).
                    if route.is_none() && ends.is_some() {
                        path::mark_no_exit();
                    }
                    // [zones] Out of the same zones toward the same goal
                    // twice lately: the way there keeps going into them;
                    // the goal is given up for the play to choose again.
                    if let Some((from, _)) = ends
                        && route.is_some()
                        && zone_out.is_none()
                        && !tactics.hazards.set_of(from).is_none()
                        && bot
                            .stuck
                            .zone_escape(time, tactics.hazards.set_of(from), at)
                    {
                        bot.no_way_to.retain(|&(goal, until)| {
                            time < until && goal.distance_xz(at) > REPLAN_MOVED_M
                        });
                        bot.no_way_to.push((at, time + NO_WAY_KEEP_MS));
                    }
                    route
                } else if there {
                    None
                } else if let Some((from, to)) = ends {
                    match tactics.start_route(from, to, time, side, objective, &filter, floors) {
                        Ok(None) if avoiding => {
                            match tactics.start_route(
                                from,
                                to,
                                time,
                                side,
                                objective,
                                &hard,
                                floors,
                            ) {
                                Ok(route) => route,
                                Err(planning) => {
                                    left = Some((false, planning));
                                    None
                                }
                            }
                        }
                        // Round them only where that is not much longer
                        // (`stuck::worth_round`), else through them.
                        Ok(Some(round))
                            if avoiding
                                && stuck::may_be_long(
                                    round.length(),
                                    grid.position(from),
                                    grid.position(to),
                                ) =>
                        {
                            let through = tactics.start_route(
                                from,
                                to,
                                time,
                                side,
                                objective,
                                &hard,
                                floors,
                            );
                            match through {
                                Ok(Some(through))
                                    if !stuck::worth_round(round.length(), through.length()) =>
                                {
                                    Some(through)
                                }
                                _ => Some(round),
                            }
                        }
                        Ok(route) => route,
                        Err(planning) => {
                            left = Some((avoiding, planning));
                            None
                        }
                    }
                } else {
                    None
                };
                // [lane draw] No way in L2's room (a region link the body's reach refuses), or its route over the cap (the band
                // on L1's cost, or more jumps than L1's leap links): the plain search, and L1 for the walk.
                let over_cap = lane_room
                    .as_ref()
                    .zip(route.as_ref())
                    .filter(|(room, way)| room.cap.over(way.length(), lane_draw::route_leaps(way, &tactics.world.grid)));
                if let Some((room, way)) = over_cap {
                    let line = lane_draw::over_cap_line(at, way.length(), lane_draw::route_leaps(way, &tactics.world.grid), room.cap);
                    bot.nav_log.push(super::nav_log::Kind::Lane, time, line);
                }
                let mut lane_dropped = false;
                if let (Some(plain), Some((from, to))) = (plain_filter, ends)
                    && (route.is_none() || over_cap.is_some())
                    && left.is_none()
                {
                    bot.features.lane.drop_lane();
                    lane_dropped = true;
                    filter = plain;
                    match tactics.start_route(from, to, time, side, objective, &filter, floors) {
                        Ok(found) => route = found,
                        Err(planning) => left = Some((true, planning)),
                    }
                }
                // [unstick.drop_shut_last_resort] A275: no way with the drops it shut, so they are its only way: it takes one
                // again (a shut is a preference, as the stuck spots are), and no way without them either is proof for the
                // plays. Off: it stands until the shut ends, the search no proof (Chemical Plant's walkway beams, 45 s).
                let mut unshut_proof = false;
                let mut unshut_ran = false;
                let mut left_was_unshut = false;
                // [traps.keep_off] #2081: no second search with narrower trap discs: its way passed an own trap nearer than the
                // clearance keep_off holds the route to, which dropped it at the next think while the body walked it, onto the
                // trap (the bench's own catches). A way is kept only at the one clearance (`traps::own_trap_route`).
                #[cfg(test)]
                if ends.is_some() && !escaping && !there {
                    traps::keep_off_counts::count(traps::keep_off_counts::SEARCHES);
                }
                if route.is_none()
                    && left.is_none()
                    && !escaping
                    && !there
                    && let (Some(unshut), Some((from, to))) = (unshut.as_ref(), ends)
                {
                    unshut_ran = true;
                    let found = tactics.start_route(from, to, time, side, objective, unshut, floors);
                    #[cfg(test)]
                    stuck::drop_shuts::count(match found {
                        Ok(Some(_)) => stuck::drop_shuts::UNSHUT_FOUND,
                        Ok(None) => stuck::drop_shuts::UNSHUT_NONE,
                        Err(_) => stuck::drop_shuts::UNSHUT_LEFT,
                    });
                    match found {
                        Ok(Some(way)) => route = Some(way),
                        Ok(None) => unshut_proof = true,
                        // Past this poll's floors (a way off its top to a far goal): it goes on at the next polls, without
                        // the drops it shut (`Bots::go_on_searching`), as any long search does.
                        Err(planning) => {
                            hard = unshut.clone();
                            left = Some((false, planning));
                            left_was_unshut = true;
                        }
                    }
                }
                // [#2081] No way with the team's own traps' floors shut to the clearance: once more with them shut only to the
                // guard's contact (`traps::FALLBACK_REACH_M`); its route is marked so the route check and keep_off hold it there, and
                // a search left under way carries the mark to its answer (the bench's batt s4: a carrier 2.24 m from its own trap, the
                // only way out of where it stood within 1.47 m of it, stood 140 s). The motor's guard keeps the body off the trap.
                let mut fallback = false;
                if route.is_none()
                    && left.is_none()
                    && !escaping
                    && !there
                    && !bot.features.traps.field.is_empty()
                    && let Some((from, to)) = ends
                {
                    let narrow = traps::fallback_field(bot, grid);
                    let landings: Vec<stuck::Shut> = bot.stuck.shut_landings_from(time, me.feet, true).collect();
                    let fb = traps::filter_within(bot, &narrow, landings, here)
                        .with_reach(body_reach(bot, me, time))
                        .shutting_walks(bot.stuck.shut_walks(time))
                        .biasing_failing(bot.stuck.failing_landings());
                    match tactics.start_route(from, to, time, side, objective, &fb, floors) {
                        Ok(Some(way)) => {
                            route = Some(way);
                            fallback = true;
                        }
                        Ok(None) => {}
                        Err(planning) => {
                            hard = fb;
                            left = Some((false, planning));
                            bot.features.traps.fallback_pending = Some(at);
                        }
                    }
                }
                let fallback_within = |bot: &Bot| {
                    (fallback || bot.features.traps.fallback_pending.is_some_and(|g| g.distance_xz(at) <= REPLAN_MOVED_M)).then_some(traps::FALLBACK_REACH_M)
                };
                // A held shooter's lane (K1, `threat.rs`): a route that runs
                // through it for long gets a local detour round the lane
                // (searched from 13 m before it to 13 m after it, spliced in)
                // where that is not much longer; else the plain route is kept
                // and walked fast (`threat.sprint` below). A route that
                // crosses no lane is the plain route and costs no search; one
                // past this poll's floors is not looked at.
                let mut detour = None;
                if !escaping
                    && !there
                    && left.is_none()
                    && bot.control.reacts()
                    && !bot.threat.is_empty()
                    && let Some(plain) = route.as_ref()
                {
                    let seen = threat::exposure(plain, bot.motor.heights(), |p| bot.threat.exposed_at(grid, p), &[me.feet, at]);
                    threat::checked(&seen);
                    if seen.metres > threat::EXPOSED_M
                        && let Some((n0, n1)) = ends
                        && n0 != n1
                    {
                        // [K1 A2] The way weighed round his lanes on the whole
                        // route (the regions' search, a covered region's walk
                        // costing `lane_cost` more), the floors searched in that
                        // room only: kept when not much longer than the plain
                        // route and less exposed.
                        let regions = tactics.regions();
                        let free = threat::free_regions(&bot.threat, tactics, n0, n1);
                        let start = grid.position(n0);
                        let room = threat::costed_corridor(
                            grid,
                            regions,
                            regions.of(n0),
                            regions.of(n1),
                            &bot.threat,
                            &free,
                            tuning.threat.lane_cost,
                            |r| tactics.region_allowed_from(r, time, side, objective, start),
                        );
                        if let Some(room) = room {
                            if corridor_keeps_plain_exposure(
                                grid,
                                regions,
                                plain,
                                bot.motor.heights(),
                                &seen,
                                &bot.threat,
                                &free,
                                &room,
                            ) {
                                log::trace!(
                                    "k1 whole_route skipped: corridor keeps plain route's exposed regions (bot {})",
                                    bot.place
                                );
                                threat::searched(threat::Searched::TooLong);
                                threat::spent(0, seen.metres, seen.metres);
                            } else {
                            // The plain route's soft rules (the stuck spots, the
                            // traps it noticed), kept to the room; the fine search
                            // weighs the lanes and the soft rules as costs.
                            let soft = traps::soften(
                                bot,
                                hard.clone().avoiding(bot.stuck.avoided_for(time, at).collect()),
                                Some(n0),
                            )
                            .keeping_to(Arc::new(room), tactics.region_lookup());
                            let avoid = soft.weighing_threat(bot.threat.clone(), start, grid.position(n1), tuning.threat.lane_cost);
                            // Its own floors (`whole_route_floors`), not what the
                            // poll's other searches left: with the remainder it ran
                            // out in 29 of 30 searches at about 1,900 floors (p1-bench,
                            // 2026-10-29). Booked to the poll all the same (the grant's
                            // floors, then past them: `Overdraft`), so the searches after
                            // it in this poll wait.
                            let cap = tuning.threat.whole_route_floors as usize;
                            let mut mine = cap;
                            #[cfg(test)]
                            let _k1 = path::tag::Scope::new(path::tag::K1);
                            let way = tactics.start_route(n0, n1, time, side, objective, &avoid, &mut mine);
                            overdraft.spend(floors, cap - mine);
                            let mut kept_m = seen.metres;
                            match way {
                                Ok(Some(round)) if stuck::worth_round(round.length(), plain.length()) => {
                                    let less = threat::exposure(&round, bot.motor.heights(), |p| bot.threat.exposed_at(grid, p), &[me.feet, at]);
                                    if less.metres < seen.metres {
                                        threat::searched(threat::Searched::Round);
                                        #[cfg(test)]
                                        {
                                            use threat::detour_path_tally as dp;
                                            let known = known_enemies(bot, time, dp::KNOWN_MS);
                                            let h = bot.motor.heights();
                                            let (pm, rm) = (plain.length(), round.length());
                                            let near = (dp::near_m(plain, h, 0.0, pm, &known), dp::near_m(&round, h, 0.0, rm, &known));
                                            dp::record(bot.team, pm, rm, near.0, near.1);
                                        }
                                        threat::rounded(bot.place, time, round.length() - plain.length());
                                        kept_m = less.metres;
                                        detour = Some(round);
                                    } else {
                                        // No less exposed than the way through: counted with the long ones.
                                        threat::searched(threat::Searched::TooLong);
                                    }
                                }
                                Ok(Some(_)) => threat::searched(threat::Searched::TooLong),
                                Ok(None) => threat::searched(threat::Searched::NoWay),
                                Err(_) => threat::searched(threat::Searched::Budget),
                            }
                            threat::spent(cap - mine, seen.metres, kept_m);
                            }
                        } else {
                            threat::searched(threat::Searched::NoWay);
                        }
                    }
                }
                if detour.is_some() {
                    route = detour;
                }
                // No way, or a long one past zones on all match: a crossing's
                // search (`crossing.rs`).
                let mut crossed = false;
                let mut second = None;
                // [zone price] The body its crossings are weighed for: the battery's class's spend (`CrossBody::of`).
                // Strictly for `Collect` battery crossings (`intent.zone_ok`), attach intensity-weighted pricing so
                // motor routing and cost evaluation agree with `collect::routed_crossing_on`.
                let mut cross_body = crossing::CrossBody::of(tuning, view, me, bot.features.stock.pools, &bot.features.crossing.armour);
                if intent.zone_ok {
                    cross_body = cross_body.with_battery_hurt(super::hazards::HurtTest::of(&tuning.hazard, tactics.world.grid.body().radius));
                }
                // [no-way crossing] Asked for a no-way its shut landings may make (`crossing::wanted_past_shuts`).
                let mut past_shuts = false;
                if left.is_none()
                    && !escaping
                    && !there
                    && !(route.is_some() && long_kept(bot.features.crossing.long_kept, at, time))
                    && let Some((from, to)) = ends
                    && (crossing::wanted(
                        tactics,
                        route.as_ref(),
                        from,
                        to,
                        side,
                        objective,
                        &cross_body,
                    ) || {
                        let held_off = crossing::past_shuts_held_off(&bot.features.crossing, time);
                        past_shuts = crossing::wanted_past_shuts(tactics, route.as_ref(), from, to, time, side, objective, &hard, held_off);
                        past_shuts
                    })
                {
                    #[cfg(test)]
                    if past_shuts {
                        crossing::past_shuts::count(crossing::past_shuts::ASKED);
                    }
                    // [bot traps] The plain search's end stays the proof of a no-way: a crossing found and refused is not it.
                    let plain_ends = path::ends_kept();
                    match crossing::start(
                        tactics, from, to, time, side, objective, &cross_body, &hard, floors,
                    )
                    {
                        Ok(crossing_route) => {
                            #[cfg(test)]
                            if past_shuts && crossing_route.is_some() {
                                crossing::past_shuts::count(crossing::past_shuts::FOUND);
                            }
                            let (kept, line);
                            (route, crossed, kept, line) = crossing::choose(
                                tactics,
                                from,
                                route,
                                crossing_route,
                                &cross_body,
                                time,
                                side,
                                objective,
                                &hard,
                            );
                            if kept {
                                bot.features.crossing.long_kept = Some((at, time + crossing::LONG_RETRY_MS));
                            }
                            if let Some(line) = line {
                                bot.nav_log.push(super::nav_log::Kind::Route, time, line);
                            }
                            if past_shuts && route.is_none() {
                                crossing::past_shuts_took_nothing(&mut bot.features.crossing, time);
                            }
                            if past_shuts && let Some(taken) = route.as_ref() {
                                let held = hard.landings().len();
                                let line = crossing::past_shuts_taken(
                                    &mut bot.features.crossing,
                                    taken,
                                    at,
                                    cross_body.health(),
                                    me.feet,
                                    held,
                                    time,
                                );
                                bot.nav_log.push(super::nav_log::Kind::Route, time, line);
                            }
                        }
                        Err(planning) => {
                            let plain = route.take();
                            second = Some((
                                planning,
                                crossing::Second {
                                    plain,
                                    body: cross_body.clone(),
                                    past_shuts,
                                    plain_ends,
                                },
                            ));
                        }
                    }
                    plain_ends.put_back();
                }
                if let (Some((planning, second)), Some(ends)) = (second, ends) {
                    // It goes on at the next polls; the plain route (a long
                    // one) meanwhile, else the old one.
                    if let Some(plain) = traps::own_trap_route(bot, me.feet, second.plain.clone(), time, tactics, objective) {
                        #[cfg(test)]
                        {
                            bot.bench_route = why::PLAIN;
                        }
                        let plain = if needs_stand { stranded_leg(plain, me.feet) } else { plain };
                        bot.set_route(Some((door_route(plain, tuning, &tactics.world.grid), at)), time);
                        bot.features.crossing.goal = None;
                    }
                    no_route = path::NoRoute::Searching;
                    grant.leave_under_way(Pending {
                        place: bot.place,
                        goal: at,
                        time,
                        side,
                        objective,
                        ends,
                        filter: hard.clone(),
                        hazards: tactics.hazards.version(),
                        planning,
                        body: cross_body.clone(),
                        second: Some(second),
                        unshut: None,
                        was_unshut: unshut_proof,
                        falls_closed: Vec::new(),
                    });
                } else if let (Some((round, planning)), Some(ends)) = (left, ends) {
                    // It goes on at the next polls (`Bots::go_on_searching`).
                    // Meanwhile the way so far, as Detour's partial paths:
                    // toward the goal, not standing (else the old route).
                    let filter = if round { filter } else { hard };
                    let within = fallback_within(bot);
                    if let Some(partial) =
                        traps::own_trap_route_within(bot, me.feet, tactics.partial_route(&planning, ends, time, side, objective, &filter), time, tactics, objective, within)
                    {
                        #[cfg(test)]
                        {
                            bot.bench_route = why::PLAIN;
                        }
                        let partial = if needs_stand { stranded_leg(partial, me.feet) } else { partial };
                        bot.set_route(Some((door_route(partial, tuning, &tactics.world.grid), at)), time);
                        if within.is_some() {
                            traps::mark_fallback(bot, time);
                        }
                        #[cfg(test)]
                        {
                            bot.bench_on_partial = true;
                        }
                    }
                    let pending_unshut = if unshut_ran || (lane_room.is_some() && !lane_dropped) {
                        None
                    } else {
                        unshut
                    };
                    no_route = path::NoRoute::Searching;
                    grant.leave_under_way(Pending {
                        place: bot.place,
                        goal: at,
                        time,
                        side,
                        objective,
                        ends,
                        filter,
                        hazards: tactics.hazards.version(),
                        planning,
                        body: cross_body.clone(),
                        second: None,
                        unshut: pending_unshut,
                        was_unshut: left_was_unshut || unshut_proof,
                        falls_closed: Vec::new(),
                    });
                } else {
                    // [#2081] The way keeps the clearance from the team's own traps, or there is none (not a way out of a zone); the
                    // fallback's way its own reach.
                    let within = fallback_within(bot);
                    let checked = if escaping {
                        traps::OwnTrapRoute::from_plain(route)
                    } else {
                        traps::own_trap_route_checked(bot, me.feet, route, time, tactics, objective, within)
                    };
                    let (route, own_trap_refused) = apply_own_trap_checked(bot, me, tactics, at, objective, checked, time);
                    #[cfg(test)]
                    if let Some((from, to)) = ends
                        && !escaping
                        && !there
                    {
                        path::request_gap(
                            route.is_some(),
                            path::Gap::of(grid.position(to).y - grid.position(from).y),
                        );
                    }
                    // [owner-5] A search that found no way: why, for the log (one line per bot, goal and verdict in a match).
                    if route.is_none() && !escaping && !there {
                        let retried = NoWayRetries {
                            stuck_spots: avoiding,
                            drop_shuts: unshut.is_some(),
                            unshut_proof,
                            reach: hard.reach(),
                        };
                        no_way_line(bot, tactics, (start_floor, ends.map(|(_, to)| to)), at, path::last_end(), retried, (time, side, objective));
                    }
                    // A goal on no floor near it (`path::goal_floor`), from a start floor,
                    // has no way either: no search reaches it.
                    let off_floor = start_floor.is_some() && ends.is_none();
                    #[cfg(test)]
                    if off_floor && route.is_none() && bot.stuck.no_way_is_proof(time) {
                        path::off_floor_goals::count();
                    }
                    // Both ends on floors, from one it may walk on, and no way:
                    // proven, for the plays (also with the drops it shut opened again: `unshut_proof`,
                    // or `off_floor` where `goal_floor == None` cannot be caused by shut walks).
                    if route.is_none()
                        && !own_trap_refused
                        && (ends.is_some() || off_floor)
                        && !escaping
                        && !there
                        && (bot.stuck.no_way_is_proof(time) || unshut_proof || off_floor)
                    {
                        bot.no_way_to.retain(|&(goal, until)| {
                            time < until && goal.distance_xz(at) > REPLAN_MOVED_M
                        });
                        bot.no_way_to.push((at, time + NO_WAY_KEEP_MS));
                    }
                    #[cfg(test)]
                    {
                        bot.bench_route = if escaping {
                            why::ESCAPE
                        } else if crossed && crossing::last_ring() {
                            why::RING
                        } else if crossed {
                            why::CROSS
                        } else {
                            why::PLAIN
                        };
                    }
                    let route = route.map(|route| if needs_stand { stranded_leg(route, me.feet) } else { route });
                    bot.set_route(route.map(|route| (door_route(route, tuning, &tactics.world.grid), at)), time);
                    if fallback && bot.route.is_some() {
                        traps::mark_fallback(bot, time);
                    }
                    bot.features.crossing.goal = crossed.then_some(at);
                }
            }
            // The bench's: a drive tick walked on a search's way so far.
            #[cfg(test)]
            if bot.bench_on_partial && bot.route.is_some() {
                search::queue::add(bot.team, search::queue::PARTIAL_TICKS, 1);
                bot.bench_partial_at = Some(time);
            }
            #[cfg(test)]
            {
                bot.bench_why |= if bot.route.is_some() {
                    bot.bench_route
                } else {
                    why::NONE
                };
            }
            // [sprint link] The route's next jump one only a sprint gets up, within the sprint's line-up, with the goal on its landing:
            // the play's slow pace or crouch gives way to it (`sprint_link_pace`).
            // The play's own pace only: not the reflex's legs nor the trap reaction's, nor while it aims, fires or uses. Read
            // only and uncounted: the motor advances the route's segment itself, after its own settings (`Route::progress`).
            if slow_pace(&intent)
                && !reflex_legs
                && !trap_reacting
                && !over.fire
                && !using
                && over.keys & key::AIM == 0
                && let Some((route, goal)) = bot.route.as_ref()
            {
                let (s, _) = route.progress_peek(me.feet);
                let ahead = route.sprint_link_within(s, motor::SPRINT_LINE_UP_FROM_M).is_some_and(|landing| goal_is_on_landing(landing, *goal));
                #[cfg(test)]
                sprint_link_counts::count(&intent, ahead, bot.assignment.as_ref().map(|a| a.kind));
                intent = sprint_link_pace(intent, ahead);
            }
            // The legs are final: a fight or a rush for the sprint lift (`Feel::fight_lift`),
            // and this tick's sprint-stripping keys/stance synced into `pose.sprint_block` before the motor runs.
            pose.urgent = urgent(bot, &intent, me, time);
            pose.gait = match intent.pace {
                Pace::Run => motor::Gait::Run,
                Pace::Escape(_) => motor::Gait::Escape,
                Pace::Cruise | Pace::Arrive => motor::Gait::Cruise,
                Pace::Walk | Pace::Sneak => motor::Gait::Walk,
            };
            let tight_route = traps::walks_tight(bot, me.feet);
            if pose.sprint_block.is_none()
                && let Some(block) = tick_sprint_block(over.fire, using, over.keys, &intent, tight_route)
            {
                pose.sprint_block = Some(block);
                log::trace!(
                    "drive: place {} synced same-tick sprint_block={block:?} (fire={} using={} over_keys={:#x} crouch={} pace={:?} tight={})",
                    bot.place,
                    over.fire,
                    using,
                    over.keys,
                    intent.crouch,
                    intent.pace,
                    tight_route
                );
            }
            // [no-way crossing] A crossing past its shut landings: its end (its route done or another), the health then.
            let route_goal = bot.route.as_ref().map(|&(_, at)| at);
            if let Some(line) = crossing::past_shuts_ended(&mut bot.features.crossing, route_goal, me.health, me.feet, time) {
                bot.nav_log.push(super::nav_log::Kind::Route, time, line);
            }
            // [pull unknown] The legs the route kept straight with no walk test: tested before the body walks them (the one it is
            // on and the next), from the poll's walk budget. One failing ahead cuts the route back to its foot: the body walks on
            // along the verified legs while a plan from it is made (`Bot::leg_cut`: a search due at once, the cut route kept
            // meanwhile). One failing under the body ends the route; the body plans again from where it is, and stands meanwhile
            // (no step on toward the leg's lip).
            let leg_check = bot.route.as_mut().map(|(route, _)| route.verify_ahead(&mut |a, b| tactics.world.grid.pull_walk_verdict(a, b)));
            // [pull unknown] A failing leg laid again in place from the search's own floors of it (`Route::relaid_leg`): the route
            // goes on, no search. Only when it cannot be (no floors kept, no way between them) — or when it repeats a recent relay
            // on the same leg — the handling below.
            let relaid = match leg_check {
                Some(path::LegCheck::FailsAhead { leg, from, to, .. }) | Some(path::LegCheck::FailsUnderBody { leg, from, to }) => {
                    let under_body = matches!(leg_check, Some(path::LegCheck::FailsUnderBody { .. }));
                    let grid = &tactics.world.grid;
                    let laid = bot.route.as_ref().and_then(|(route, _)| route.relaid_leg(leg, grid, me.feet, &|a, b| grid.pull_walk_verdict(a, b)));
                    apply_leg_relay(bot, me.feet, from, to, under_body, laid, time)
                }
                _ => false,
            };
            match leg_check.filter(|_| !relaid) {
                Some(path::LegCheck::FailsAhead { from, to, start, .. }) => {
                    if let Some((route, _)) = bot.route.as_mut() {
                        route.cut_before(start);
                    }
                    bot.leg_cut = Some(time);
                    let line = format!(
                        "nav: route leg {} -> {} unwalked by the client's walk (ahead): route cut back to its foot, walked on while it plans again from {}",
                        super::nav_log::at(from),
                        super::nav_log::at(to),
                        super::nav_log::at(me.feet)
                    );
                    bot.nav_log.push(super::nav_log::Kind::Route, time, line);
                }
                Some(path::LegCheck::FailsUnderBody { from, to, .. }) => {
                    let line = format!(
                        "nav: route leg {} -> {} unwalked by the client's walk (the body on it): planned again from {}",
                        super::nav_log::at(from),
                        super::nav_log::at(to),
                        super::nav_log::at(me.feet)
                    );
                    bot.nav_log.push(super::nav_log::Kind::Route, time, line);
                    bot.end_route(RouteEnd::LegUnwalked, time);
                }
                Some(path::LegCheck::Clear) | None => {}
            }
            match bot.route.as_mut() {
                Some((route, route_at)) => {
                    // `route_at` is the goal's `at`, copied unchanged where
                    // the route was planned, so the two compare exactly (a
                    // replan that snapped it to a floor would turn this off).
                    // Syncs exact spots (`within_m == 0`) and tighter goals (`within_m < arrive_m`) so
                    // `Motor::end_arrival` agrees with `Arrival::of`.
                    bot.motor.exact_end = exact_end_radius(&intent, *route_at, bot.motor.feel.arrive_m);
                    let side = bot.side;
                    let objective = intent.objective;
                    // A body on a zone's floors walks its way out over them: the lines it tests may cross the refused
                    // floors of their first stretch, within the way out and no further (`Feel::zone_lines`); else no
                    // point of the route out is one it walks to, and `unclear_aim` stood it there. One test of "on
                    // refused floors" for the walk: `Hazards::allowed`, the refusal `clear_line_for` goes by. With the
                    // capsule's marking (A395a) the walk out of a zone starts only on the floors the client's zone lists a
                    // standing body on; on the margin's band the body leaves the band, its lines over no hurt floor.
                    let leaving = tactics.zone_exit(me.feet, time);
                    match (bot.zone_walk, leaving) {
                        (None, Some(exit)) => {
                            bot.zone_walk = Some(super::ZoneWalk { since: time, route: super::tactics::WalkRoute::Held, hurt_ticks: 0 });
                            let next = route.points().get(route.segment() + 1).map(|w| w.at);
                            let reach = exit.reach();
                            match exit {
                                super::tactics::ZoneExit::Out { .. } => {
                                    // [owner-5 A395a] The walk-out's own line: the start floor dry or being hit (the
                                    // client's contact test), the route's goal and next waypoint.
                                    let hit = here.map(|node| {
                                        let feet = tactics.hazards.hits_feet(&tactics.world.grid, node, me.feet, time);
                                        // [A395a] The capsule at the feet touches a zone on a floor the band marks clear
                                        // (half a cell off its centre): the walk out is the feet's.
                                        if feet && tactics.hazards.band_exit(node, time) {
                                            let line = super::nav_log::feet_touch_line(me.feet);
                                            bot.nav_log.push(super::nav_log::Kind::WalkOut, time, line);
                                        }
                                        feet
                                    });
                                    let line = super::nav_log::walkout_line(me.feet, hit, *route_at, next, reach);
                                    bot.nav_log.push(super::nav_log::Kind::WalkOut, time, line);
                                    bot.zone_note = Some(format!(
                                        "walks out over the floors of a zone from {:?}: lines tested over them up to {reach:.1} m",
                                        me.feet.to_array()
                                    ));
                                }
                                super::tactics::ZoneExit::Band { .. } => {
                                    let line = super::nav_log::band_exit_line(me.feet, *route_at, next, reach);
                                    bot.nav_log.push(super::nav_log::Kind::WalkOut, time, line);
                                    bot.zone_note = Some(format!(
                                        "leaves the band of a zone from {:?}: lines tested over its floors up to {reach:.1} m",
                                        me.feet.to_array()
                                    ));
                                }
                            }
                        }
                        (Some(super::ZoneWalk { since, hurt_ticks, .. }), None) => {
                            bot.zone_walk = None;
                            bot.zone_note = Some(format!(
                                "is off the zone floors at {:?} after {} ms, {hurt_ticks} ticks on floors a zone hurts",
                                me.feet.to_array(),
                                time.wrapping_sub(since)
                            ));
                        }
                        _ => {}
                    }
                    // [A395a] The walk's ticks on floors a zone on hurts (the client's contact test); the first one logged.
                    if let Some(walk) = bot.zone_walk.as_mut()
                        && here.is_some_and(|node| {
                            tactics.hazards.hits_feet(&tactics.world.grid, node, me.feet, time)
                        })
                    {
                        walk.hurt_ticks += 1;
                        if walk.hurt_ticks == 1 {
                            let line = super::nav_log::walk_hurt_line(me.feet, time.wrapping_sub(walk.since), walk.route);
                            bot.nav_log.push(super::nav_log::Kind::WalkOut, time, line);
                        }
                    }
                    let clear = |p: Vec3| match leaving {
                        Some(exit) => tactics.clear_line_leaving(me.feet, p, time, side, objective, exit),
                        None => tactics.clear_line_for(me.feet, p, time, side, objective),
                    };
                    // On a lip's floors the walk keeps to the route's line: a line to a point further on cuts the
                    // corner it turns at over the rim.
                    let grid = &tactics.world.grid;
                    let cap = bot.motor.feel.lip_look_ahead_m.get();
                    let floor = (cap > 0.0).then_some(here).flatten();
                    bot.motor.ahead_cap = (cap > 0.0 && floor.is_some_and(|node| grid.near_lip(node) || grid.is_lip(node))).then_some(cap);
                    // [S5, feel.precise_tops] On or onto a held thin top (the grid's line tops): the walk steers on its line and
                    // nothing steps sideways (`precise.rs`).
                    bot.motor.precise = match route.points().get(route.segment() + 1) {
                        Some(next) => {
                            let line_of = |node: NodeId| grid.line_top(node).and_then(super::precise::Line::of);
                            let here_line = here.and_then(line_of);
                            let bounds = super::precise::Bounds { step: grid.body().step, run: bot.motor.feel.look_ahead_m };
                            super::precise::Precise::of(here_line, me.feet, line_of(next.node), next.at, bot.motor.precise_kept, bounds)
                        }
                        None => super::precise::Precise::Off,
                    };
                    bot.motor.precise_kept = bot.motor.precise.kept(bot.motor.precise_kept);
                    match bot.motor.precise {
                        super::precise::Precise::Steer { line, .. } => {
                            super::precise::counts::add(super::precise::counts::Slot::Steer);
                            if line.height_at(me.feet) - me.feet.y >= super::precise::BELOW_TOP_M {
                                super::precise::counts::add(super::precise::counts::Slot::BelowTop);
                            }
                        }
                        super::precise::Precise::Guard => super::precise::counts::add(super::precise::counts::Slot::Guard),
                        super::precise::Precise::Off => {}
                    }
                    #[cfg(test)]
                    {
                        bot.bench_walk = if aim.is_some() { 2 } else { 1 };
                    }
                    let walks_the_route = aim.is_none();
                    // [press forecast] The body model the motor asks when to press a route jump (`Feel::press_forecast`).
                    // On a pocket escape's final try (`left == 1`), bypass the forecast for a pocket-only blind-jump last resort.
                    let pocket_last_resort = bot
                        .stuck
                        .escape
                        .as_ref()
                        .is_some_and(super::escape::Escape::last_resort);
                    let mut flyer = PressFlyer {
                        body: bot.reckoned.map(|(at, _)| at),
                        world: bot
                            .reckoned
                            .filter(|_| !pocket_last_resort && tactics.world.grid.has_client_walker())
                            .map(|(_, level)| body::PressWorld {
                                kin: &tuning.kin,
                                level,
                                grid: &tactics.world.grid,
                            }),
                        press,
                    };
                    let (decision, walked) = match aim {
                        Some(aim) => {
                            walking_aimed = true;
                            bot.motor.walk_aiming_with(route, &pose, OFF_ROUTE_M, clear, aim, Some(&mut flyer))
                        }
                        None => bot.motor.walk_with(route, &pose, OFF_ROUTE_M, clear, None, Some(&mut flyer)),
                    };
                    #[cfg(test)]
                    {
                        bot.bench_lane = bot.motor.lane_use;
                    }
                    // [T1] A try its line-up hold spent (one line a try).
                    if let Some(line) = bot.motor.take_line_hold_line() {
                        bot.nav_log.push(super::nav_log::Kind::Press, time, line);
                    }
                    // [item 10] A held sprint's walk that ended: where the held steps left the body (decision-neutral).
                    if let Some(line) = bot.motor.take_held_line() {
                        bot.nav_log.push(super::nav_log::Kind::Jump, time, line);
                    }
                    // [fix-lip] A hop kept off the route's drop.
                    if let Some(line) = bot.motor.take_hop_line() {
                        bot.nav_log.push(super::nav_log::Kind::Jump, time, line);
                    }
                    // [press forecast] A forecast press made, or a try it spent, with its reason (decision-neutral).
                    if let Some(line) = bot.motor.take_cast_line() {
                        bot.nav_log.push(super::nav_log::Kind::Press, time, line);
                    }
                    // [due hold] A flown gap press due by its lead that another term held, and where it was pressed (logging only).
                    if let Some(line) = bot.motor.take_due_line() {
                        bot.nav_log.push(super::nav_log::Kind::Press, time, line);
                    }
                    // [T3] A route end under the feet, not arrived at: walked on (once a route end).
                    if let Some((end, over)) = bot.motor.take_over_end() {
                        let line = super::nav_log::over_end_line(end, over, me.feet);
                        bot.nav_log.push_once(super::nav_log::Kind::Arrival, super::nav_log::key(("over end", end.x.to_bits(), end.y.to_bits(), end.z.to_bits())), time, line);
                    }
                    // [walk lane] On a Walk link walked on its side line (once a link).
                    if let Some((from, to, lane)) = route.lane_walk_on() {
                        let line = super::nav_log::lane_walk_line(from, to, lane, me.feet);
                        bot.nav_log.push_once(super::nav_log::Kind::Route, super::nav_log::key(("lane walk", from.x.to_bits(), from.z.to_bits(), to.x.to_bits(), to.z.to_bits())), time, line);
                    }
                    // Pressing against something while walking the route: counted, nothing is decided from it.
                    let counted = bot.contact.tick(time, walks_the_route && walked == Walked::OnTheWay, decision.keys, me.speed());
                    contact::contacts::count(counted, me.feet);
                    if walked == Walked::OnTheWay {
                        bot.off_spin.note_walk(me.feet, time.saturating_sub(bot.route_set_ms));
                    } else {
                        // Fallen off it: the spot it fell from (`Stuck::fell`).
                        if let Walked::Off(off) = walked
                            && off.is_infinite()
                            && let Some(from) = route.fell_from(pose.feet)
                        {
                            bot.stuck.fell(time, from);
                        }
                        // A jump it could not make: its take-off, likewise
                        // (not an escape's: a pocket's rim is no way).
                        if let Walked::JumpFailed(take_off) = walked
                            && !bot
                                .stuck
                                .escape
                                .as_ref()
                                .is_some_and(escape::Escape::trying)
                        {
                            // The jump's landing, from the route: shut to its
                            // searches (`Stuck::failed_jump`).
                            let landing = route
                                .points()
                                .iter()
                                .enumerate()
                                .find(|&(k, point)| {
                                    k >= 1
                                        && point.jump.is_some()
                                        && route.points()[k - 1].at.distance_xz(take_off) < 0.3
                                })
                                .map(|(_, point)| point.at);
                            bot.stuck.failed_jump(time, take_off, landing);
                            if let Some(landing) = landing {
                                let failed = super::dead_links::FailedLink {
                                    kind: super::dead_links::FailedKind::Jump,
                                    take_off,
                                    landing,
                                };
                                let siblings = super::dead_links::ledge_siblings(&tactics.world.grid, &failed);
                                bot.stuck.shut_jump_siblings(time, &siblings);
                            }
                            // [unreached take-off] Given up from a floor that is not the take-off's, nor one the client's walk takes
                            // onto it (`stuck::Footing`): the walk onto it failed too, for this body.
                            if super::stuck::take_off_unreached(&tactics.world.grid, me.feet, take_off) {
                                bot.stuck.unreached_take_off(time, take_off);
                                let line = super::nav_log::unreached_take_off_line(take_off, me.feet, super::stuck::JUMP_SHUT_MS);
                                bot.nav_log.push(super::nav_log::Kind::Jump, time, line);
                            }
                            // [T2] The route's goal on the failed jump's landing: the search never shuts a goal's own floor (only
                            // the floors it enters from), so it planned the same route over the same gap every tick and the kept
                            // tries failed it at once, keys 0 to the end (the 887 final round's level_04 ledges S169, S260, S262,
                            // S086, S093, S037: silent from "try 3 spent" to 60 s). Given up as no way for this body while the
                            // landing is shut, and for the plays as any proven no way, so a play chooses again.
                            // [T2b] The goal itself (`at`), not the route's end: a route that ends short of its goal (a search's
                            // partial way, a stranded start's leg) can end on the landing while the goal is far, and the search to
                            // that goal does shut the landing. B-batt-m7-s3's bot 15 gave up goals 15-50 m off its landing this way
                            // (four times, 105-174 s), and its plays ended on "no way to its goal".
                            let goal_on_landing = landing.is_some_and(|landing| goal_is_on_landing(landing, at));
                            #[cfg(test)]
                            if landing.is_some_and(|landing| {
                                let end = route.end();
                                landing.distance_xz(end) < super::stuck::LANDING_SHUT_M && (landing.y - end.y).abs() < super::stuck::LANDING_SHUT_UP_M
                            }) {
                                failed_landing_counts::end_on_landing(goal_on_landing);
                            }
                            let line = super::nav_log::failed_jump_line(take_off, landing, me.feet, super::stuck::JUMP_SHUT_MS, goal_on_landing);
                            let link = landing.unwrap_or(take_off);
                            let key = super::nav_log::key(("failed jump", take_off.x.to_bits(), take_off.z.to_bits(), link.x.to_bits(), link.z.to_bits(), time / super::stuck::JUMP_SHUT_MS));
                            bot.nav_log.push_once(super::nav_log::Kind::Jump, key, time, line);
                            if goal_on_landing {
                                bot.no_way = Some((at, time + super::stuck::JUMP_SHUT_MS));
                                #[cfg(test)]
                                {
                                    bot.bench_no_way_why = "jump failed";
                                }
                                bot.no_way_to.retain(|&(old, until)| time < until && old.distance_xz(at) > REPLAN_MOVED_M);
                                bot.no_way_to.push((at, time + NO_WAY_KEEP_MS));
                                let verdict = format!(
                                    "its route's jump from {} failed {} tries with the goal on its landing (a goal's floor is never shut): given up for {:.0} s",
                                    super::nav_log::at(take_off),
                                    motor::JUMP_TRIES,
                                    super::stuck::JUMP_SHUT_MS as f32 / 1000.0
                                );
                                let line = super::nav_log::route_line(Some(me.feet), at, &verdict);
                                bot.nav_log.push_once(super::nav_log::Kind::Route, super::nav_log::key(("goal on failed landing", key)), time, line);
                            }
                        }
                        // [A386] A sprint link the client refuses now, with no walking press: its landing is shut to this body's
                        // searches until its next think (`Stuck::refused_jump`), so the route is planned without it while the
                        // refusal lasts; nothing is failed.
                        if let Walked::JumpRefused(take_off) = walked
                            && let Some(landing) = route
                                .points()
                                .iter()
                                .enumerate()
                                .find(|&(k, point)| k >= 1 && point.jump.is_some() && route.points()[k - 1].at.distance_xz(take_off) < 0.3)
                                .map(|(_, point)| point.at)
                        {
                            let hold_ms = tuning.think.think_ms.1;
                            bot.stuck.refused_jump(time, landing, hold_ms);
                            if goal_is_on_landing(landing, at) {
                                bot.no_way = Some((at, time + hold_ms));
                                #[cfg(test)]
                                {
                                    bot.bench_no_way_why = "jump refused";
                                }
                                log::debug!(
                                    "player {} at {} ms: JumpRefused with goal {:?} on landing {:?}: holding no_way for {} ms",
                                    me.place,
                                    time,
                                    at.to_array(),
                                    landing.to_array(),
                                    hold_ms
                                );
                            }
                        }
                        if matches!(walked, Walked::Off(_))
                            && bot.off_spin.record_off(me.feet, time.saturating_sub(bot.route_set_ms))
                        {
                            let hold_ms = tuning.think.think_ms.1;
                            bot.no_way = Some((at, time + hold_ms));
                            #[cfg(test)]
                            {
                                bot.bench_no_way_why = "off spin";
                            }
                            log::debug!(
                                "player {} at {} ms: repeated immediate RouteEnd::Off at {:?} for goal {:?}: holding no_way for {} ms",
                                me.place,
                                time,
                                me.feet.to_array(),
                                at.to_array(),
                                hold_ms
                            );
                        }
                        bot.end_route(
                            match walked {
                                Walked::Arrived => RouteEnd::Arrived,
                                Walked::Off(_) => RouteEnd::Off,
                                Walked::JumpRefused(_) => RouteEnd::JumpRefused,
                                _ => RouteEnd::JumpFailed,
                            },
                            time,
                        );
                        path::no_route(bot.team, path::NoRoute::Ended);
                    }
                    // [press forecast] A world ended a press's hold showing the body up on the landing where the reckoning had it
                    // down (`Motor::take_held_up`): the route is planned again from the body, as for a world `REPLAN_ERROR_M` off.
                    if let Some(up) = bot.motor.take_held_up()
                        && walked == Walked::OnTheWay
                    {
                        bot.nav_log.push(
                            super::nav_log::Kind::Press,
                            time,
                            format!("press forecast: a world showed the held body up on the landing at ({:.2}, {:.2}, {:.2}): plans again", up.x, up.y, up.z),
                        );
                        bot.end_route(RouteEnd::ReckoningError, time);
                    }
                    decision
                }
                None => {
                    path::no_route(bot.team, no_route);
                    match aim {
                        Some(aim) => {
                            aiming_still = true;
                            bot.motor.aim_still(&pose, aim)
                        }
                        None => bot.motor.stand(&pose, &mut bot.rng),
                    }
                }
            }
            }
        }
        None => {
            if !keeps_route {
                bot.end_route(RouteEnd::NoGoal, time);
            }
            match aim {
                Some(aim) => {
                    aiming_still = true;
                    bot.motor.aim_still(&pose, aim)
                }
                None => bot.motor.stand(&pose, &mut bot.rng),
            }
        }
    };
    // [A1b] A walk-off at release that ended: drain outside `Some((route, _))` so completion lines off-route are never dropped.
    if let Some(line) = bot.motor.take_walk_off_line() {
        bot.nav_log.push(super::nav_log::Kind::WalkOff, time, line);
    }
    #[cfg(test)]
    {
        bot.bench_motor_keys = decision.keys;
    }
    // [keys] The tick's keys as the motor made them (`key_sources`).
    bot.key_tick.begin(if bot.motor.picked() { super::key_sources::Stage::MotorPick } else { super::key_sources::Stage::MotorOther }, decision.keys);
    // [F5] With the motor's steering of the tick, for the key-chatter records (decides nothing).
    bot.key_tick.steered(bot.motor.steer());
    // A lift at its face asks sprint and forward held: where those keys go (`lifts::keys`).
    let lift_face = bot.motor.lift_at_face();
    let lift_wants = key::SPRINT | key::FORWARD;
    let lift_asked = decision.keys & lift_wants == lift_wants;
    // The side step, where the ground that side is clear for a stride:
    // standing, or weaving a walk to or from the target.
    #[cfg(test)]
    {
        bot.bench_stepped = 0;
        bot.bench_keys_from = 0;
    }
    // [#2081] On a fallback route by a team trap the body walks tight: no side step, no weave (`traps::walks_tight`).
    let tight = traps::walks_tight(bot, me.feet);
    #[cfg(test)]
    if tight {
        traps::own_trap_counts::bump(traps::own_trap_counts::TIGHT_TICKS);
    }
    let stepped = if tight {
        None
    } else if aiming_still {
        Some(decision.keys | over.strafe)
    } else if walking_aimed {
        weave(decision.keys, over.strafe)
    } else {
        None
    };
    let jump_line = bot.motor.on_jump_line();
    if jump_line && over.strafe != 0 && stepped.is_some() {
        motor::straight_jumps::add(motor::straight_jumps::Slot::WeaveAdded);
    }
    // [S5] On or onto a thin top no side key either: a step sideways is off it.
    if stepped.is_some() && bot.motor.precise.holds_line() {
        super::precise::counts::add(super::precise::counts::Slot::SideStep);
    }
    let stepped = stepped.filter(|_| !bot.motor.precise.holds_line());
    if let Some(keys) = stepped.filter(|_| over.strafe != 0 && !using) {
        let (side, objective) = (bot.side, intent.objective);
        // [#2081] No side step onto an own or noticed enemy trap (`traps::step_keeps_clear`).
        let own = bot.features.traps.field.clone();
        let noticed = bot.features.traps.react.field().clone();
        let refused_own = std::cell::Cell::new(false);
        let ask = |keys: u32, strafe: u32| {
            let to = me.feet + side_step(keys, strafe, me.yaw, tactics.clear_step_sees_lip);
            let ground = tactics.clear_step_seeing(me.feet, to, time, side, objective, false);
            let own_clear = traps::step_keeps_clear(&own, me.feet, to);
            let noticed_clear = traps::step_keeps_clear(&noticed, me.feet, to);
            if ground && !own_clear {
                refused_own.set(true);
            }
            ground && own_clear && noticed_clear
        };
        let (step, other_clear) = choose_step(
            keys,
            over.strafe,
            over.strafe_away,
            tactics.clear_step_sees_lip,
            false,
            cfg!(test),
            ask,
        );
        #[cfg(test)]
        {
            let clear = matches!(step, Step::Own(_));
            motor::counts::side_step(clear);
            bot.bench_stepped = match (clear, aiming_still) {
                (true, true) => 1,
                (true, false) => 2,
                (false, _) => 3,
            };
            if let Some(other_clear) = other_clear {
                let grid = &tactics.world.grid;
                let in_band = grid
                    .locate(me.feet, 1.0)
                    .is_some_and(|node| grid.near_lip(node));
                motor::counts::slide_asked(other_clear, !aiming_still, in_band);
            }
            if matches!(step, Step::Slid(_)) {
                motor::counts::slid();
            }
        }
        #[cfg(not(test))]
        let _ = other_clear;
        if refused_own.get() {
            traps::own_trap_note(bot, time, format!("a side step refused: it ends nearer an own trap than {:.2} m", own.reach().max(traps::FIELD_M)));
        }
        if let Step::Own(keys) | Step::Slid(keys) = step {
            decision.keys = keys;
            #[cfg(test)]
            {
                bot.bench_keys_from = 1;
            }
        }
    }
    bot.key_tick.after(super::key_sources::Stage::SideStep, decision.keys);
    // [spacing.apart] A teammate inside the body (no collision between teammates): a step away from him, over the ground the fight's own test finds clear. Not while the reflex
    // strafes or fires, nor while a use is held, nor with a side key already down.
    #[cfg(test)]
    {
        bot.bench_apart = 0;
    }
    // Whether the side step was taken this tick (the queue's abreast order waits only where the two do not part sideways).
    let mut stepped = false;
    {
        let away = apart::key_away(me, view, tuning.spacing.apart_m.get());
        if away.key != 0 {
            let held_off = tight
                || intent.hold != 0
                || over.strafe != 0
                || over.fire
                || using
                || bot.reflex.throwing_or_smoking()
                || decision.keys & (key::LEFT | key::RIGHT) != 0;
            if jump_line && !held_off {
                motor::straight_jumps::add(motor::straight_jumps::Slot::ApartAdded);
            }
            if !held_off && bot.motor.precise.holds_line() {
                super::precise::counts::add(super::precise::counts::Slot::Apart);
            }
            let held_off = held_off || bot.motor.precise.holds_line();
            let keys = decision.keys | away.key;
            let to = me.feet + side_step(keys, away.key, me.yaw, tactics.clear_step_sees_lip);
            // [#2081] No step apart onto an own or noticed enemy trap (`traps::step_keeps_clear`).
            let own = bot.features.traps.field.clone();
            let noticed = bot.features.traps.react.field().clone();
            let ground = !held_off && tactics.clear_step_seeing(me.feet, to, time, bot.side, intent.objective, false);
            let own_clear = traps::step_keeps_clear(&own, me.feet, to);
            let noticed_clear = traps::step_keeps_clear(&noticed, me.feet, to);
            if ground && !own_clear {
                traps::own_trap_note(bot, time, format!("a step apart refused: it ends nearer an own trap than {:.2} m", own.reach().max(traps::FIELD_M)));
            }
            let clear = ground && own_clear && noticed_clear;
            if clear {
                decision.keys = keys;
            }
            // The other side, when this one is refused: in the bench for the count of the refused steps whose other side was clear.
            #[cfg(test)]
            let other_clear = !held_off && !clear && {
                let other = away.other_key();
                let other_to = me.feet + side_step(decision.keys | other, other, me.yaw, tactics.clear_step_sees_lip);
                tactics.clear_step_seeing(me.feet, other_to, time, bot.side, intent.objective, false)
                    && traps::step_keeps_clear(&own, me.feet, other_to)
                    && traps::step_keeps_clear(&noticed, me.feet, other_to)
            };
            stepped = clear;
            #[cfg(test)]
            if stepped {
                bot.bench_keys_from = 2;
            }
            #[cfg(test)]
            {
                // A refused step (2) whose other side is clear is 5: the bot is against a wall on the side away from him, not in a corridor.
                bot.bench_apart = if held_off { 3 } else if clear { 1 } else if other_clear { 5 } else { 2 };
            }
        }
    }
    bot.key_tick.after(super::key_sources::Stage::Apart, decision.keys);
    // [spacing.queue] A212: a teammate just ahead on the bot's way is not walked into (`apart::queue`, Reynolds' queuing): the sprint is dropped inside `gap_m`, forward too
    // inside `stop_m`. Not on a jump of the route (a sprint jump needs its run-up), not while the fight holds the keys, not in an escape. It only lets keys go: the lip guard
    // below still has the last word.
    #[cfg(test)]
    {
        bot.bench_queue = apart::QueueUse::Idle;
    }
    {
        let queue = tuning.spacing.queue;
        let (next_hold, give) = apart::queue_step(
            bot.queue_hold,
            me,
            view,
            apart::QueueParams {
                gap_m: queue.gap_m.get(),
                stop_m: queue.stop_m.get(),
                cone_deg: queue.cone_deg.get(),
                stepped,
                intended_keys: decision.keys,
                now: time,
            },
        );
        if give != apart::Give::None {
            let used = if bot.motor.lining_up() || bot.motor.jumped().is_some() {
                bot.queue_hold = apart::QueueHold::Free;
                apart::QueueUse::RefusedJump
            } else if intent.hold != 0 || over.strafe != 0 || over.fire || using {
                bot.queue_hold = apart::QueueHold::Free;
                apart::QueueUse::RefusedHeld
            } else if matches!(intent.pace, Pace::Escape(_)) {
                bot.queue_hold = apart::QueueHold::Free;
                apart::QueueUse::RefusedEscape
            } else {
                bot.queue_hold = next_hold;
                let sprinting = decision.keys & key::SPRINT != 0;
                match give {
                    apart::Give::Slow => {
                        decision.keys &= !key::SPRINT;
                        if sprinting { apart::QueueUse::SlowDropped } else { apart::QueueUse::SlowNoSprint }
                    }
                    apart::Give::Stop { abreast } => {
                        decision.keys &= !(key::FORWARD | key::SPRINT);
                        if abreast { apart::QueueUse::Yield } else { apart::QueueUse::Stop }
                    }
                    apart::Give::None => apart::QueueUse::Idle,
                }
            };
            #[cfg(test)]
            {
                bot.bench_queue = used;
            }
            #[cfg(not(test))]
            let _ = used;
        } else {
            bot.queue_hold = next_hold;
        }
    }
    // [lip guard] On a lip's floors the keys of this tick are played forward to a stop: a key that carries the
    // body over the rim (the walk's own diagonal, a side step, the eight-way keys of a walk that aims) is let
    // go for one that stops on the floor, unless the route drops there. Every unplanned fall of the bench was
    // off a lip (`WalkGrid::near_lip`), with the body's keys pushing it over or its glide carrying it.
    bot.key_tick.after(super::key_sources::Stage::Queue, decision.keys);
    let lift_stepped = decision.keys & lift_wants == lift_wants;
    lip_held(bot, &mut decision, time);
    // [CPU] The bench's split of the ticks' time (`bench_cpu`): timing only.
    #[cfg(test)]
    let lip_span = super::bench_cpu::Span::begin();
    guard_keys_at(bot, &mut decision, me, here, tactics, tuning, time, route_prog);
    #[cfg(test)]
    lip_span.end(super::bench_cpu::Part::LipGuard);
    bot.key_tick.after(super::key_sources::Stage::LipGuard, decision.keys);
    // [#2081] The own-trap guard, the last say on the move keys: no step ends within contact of a known own trap (or one it noticed)
    // unless it moves away from it (`traps::own_trap_guard`); its replacement keys pass the lip guard's test too.
    let lip_ok = lip_ok_of(me, here, tactics, tuning, decision.turn.0, route_prog);
    if let Some(keys) = traps::guard_own_traps_at(bot, decision.keys, decision.turn.0, me, here, tuning, &tactics.world.grid, lip_ok, time) {
        decision.keys = keys;
    }
    bot.key_tick.after(super::key_sources::Stage::OwnTrap, decision.keys);
    let lift_guarded = decision.keys & lift_wants == lift_wants;
    // The stance and pace.
    if intent.crouch || intent.pace == Pace::Sneak {
        decision.keys |= key::CROUCH;
        decision.keys &= !key::SPRINT;
    }
    bot.key_tick.after(super::key_sources::Stage::Stance, decision.keys);
    bot.pace.saw(intent.pace);
    match intent.pace {
        Pace::Run | Pace::Escape(_) => bot.pace.unasked(),
        Pace::Cruise | Pace::Arrive => {
            let raw_gate = pace_gate(bot, me.feet, &intent, tuning, time);
            let dash_held_line = !intent.crouch
                && !over.fire
                && over.keys & (key::AIM | key::RELOAD | key::GRENADE | key::CROUCH) == 0
                && pose.sprint_block.is_none()
                && crossing_held_line(
                    threat,
                    me.feet,
                    bot.route.as_ref().map(|(r, _)| (r, bot.motor.heights())),
                );
            let gate = held_line_dash_override(raw_gate, dash_held_line);
            if dash_held_line && matches!(raw_gate, pace::Gate::Walk(_)) {
                log::trace!(
                    "drive: bot {} overrides calm_sprint Gate::Walk to dash across held-line danger",
                    bot.place
                );
            }
            let stripped = apply_calm_sprint_gate(&mut decision.keys, gate, bot.motor.keeps_sprint());
            bot.pace.caused(stripped, bot.motor.released_by_bar());
        }
        Pace::Walk | Pace::Sneak => {
            decision.keys &= !key::SPRINT;
            bot.pace.unasked();
        }
    }
    // [A331] A battery carrier does not sprint (the owner: "battery cariers cant sprint"; `can_sprint` 0x2DBF40 refuses while the
    // hands' item byte +0x388 != 0, fx-review A332; PROVEN: the battery item's `can_sprint` returns false, vtable 0xA13DBC,
    // and carrying rows sprinting 0 of 56,753 and 0 of 44,093, grid/aim-gates/FINDINGS.md, exactness 2026-11-12T16:20Z): the
    // bot does not ask for it while it carries.
    decision.keys = carrier_keys(decision.keys, me.carrying.is_some());
    // [#2081] On a fallback route by a team trap, no sprint: the tight walk (`traps::walks_tight`).
    if tight {
        decision.keys &= !key::SPRINT;
    }
    let lift_paced = decision.keys & lift_wants == lift_wants;
    // The pull is the kick's part taken back, in the game's pitch unit: as a rise of the elevation at this pitch (`pitch.rs`).
    decision.turn.1 += Pitch::of_elevation(me.pitch).rise(over.pull);
    if over.fire && !using {
        decision.keys |= key::FIRE;
        decision.keys &= !key::SPRINT;
    } else if over.fire {
        // The shot the reflex counted this tick is not fired: given back.
        bot.reflex.hold_fire(time);
        bot.reflex.gate_using(time);
    }
    let lift_fired = decision.keys & lift_wants == lift_wants;
    decision.keys |= over.keys;
    if over.keys & (key::GRENADE | key::RELOAD | key::AIM | key::CROUCH) != 0 {
        decision.keys &= !key::SPRINT;
    }
    decision.keys |= intent.hold | std::mem::take(&mut bot.press);
    keep_use_press(bot, me, me.eye(), pressed_on_meet, decision.keys, time);
    bot.key_tick.after(super::key_sources::Stage::Reflex, decision.keys);
    let lift_overridden = decision.keys & lift_wants == lift_wants;
    // Lining up for a jump of its route, and in it: standing (a crouched
    // body seldom jumps: 9 route jumps of 12 pressed crouched did in the
    // owner's matches, 6 unstick jumps of 23, against 149 of 159 standing;
    // `player_bots_stuck.md` §8.9), and no sprint.
    // A sprint jump is run up to at a sprint (`Feel::band_jump_gate`), and a forecast press's sprint walk-in too (`Motor::lined_keys`).
    decision.keys = bot.motor.lined_keys(decision.keys);
    bot.key_tick.after(super::key_sources::Stage::LiningUp, decision.keys);
    if decision.keys & key::QUICK[0] != 0 {
        bot.features.stock.medkits_used = bot.features.stock.medkits_used.saturating_add(1);
    }
    for (quick, bit) in key::QUICK.into_iter().enumerate() {
        if decision.keys & bit != 0 {
            bot.features.stock.pantry.pressed(quick, time);
        }
    }
    let by = bot.motor.jumped().map(|by| match by {
        JumpBy::Route => "route",
        JumpBy::Hop => "hop",
    });
    // [trap_react] A noticed trap on the route, a little ahead: the same jump.
    // [2d] A carried route jump's clip: no other jump goes out (`jump_carry`); the trap's jump waits for it.
    let by = if bot.motor.carrying {
        None
    } else {
        by.or_else(|| (bot.control.reacts() && trap_react::jump_due(bot, me, time, &tuning.traps.react)).then_some("trap"))
    };
    // [C2 riser] A route's walk up a 0.76-0.80 m riser (`WalkGait::SprintOrJump`): sprint into it, else a walking jump at it.
    let by = match riser_gait(bot, me, &mut decision.keys, time, Some(&tactics.world.grid), tuning) {
        Some(RiserStep::Press(line)) if by.is_none() && !bot.motor.carrying => {
            // [S6] The riser's press and why it is pressed, not sprinted into, for the log.
            bot.nav_log.push(super::nav_log::Kind::Jump, time, line);
            Some("riser")
        }
        // [fix-move, owner-16 row 2] Neither the sprint nor a press it can make: its top is shut to this body's searches until its
        // next think and the route is planned again from here (a way round, or this riser again once the sprint is the body's),
        // as a sprint link the client refuses now is ([A386] `Walked::JumpRefused`); the refusal goes to the log.
        Some(RiserStep::Refused { top, line }) if by.is_none() && !bot.motor.carrying && bot.control.reacts() => {
            let hold_ms = tuning.think.think_ms.1;
            let route_goal = bot.route.as_ref().map(|&(_, at)| at);
            bot.nav_log.push(super::nav_log::Kind::Route, time, line);
            bot.stuck.refused_jump(time, top, hold_ms);
            if let Some(at) = route_goal
                && goal_is_on_landing(top, at)
            {
                bot.no_way = Some((at, time + hold_ms));
                #[cfg(test)]
                {
                    bot.bench_no_way_why = "riser refused";
                }
                log::debug!(
                    "player {} at {} ms: RiserStep::Refused with goal {:?} on riser top {:?}: holding no_way for {} ms",
                    me.place,
                    time,
                    at.to_array(),
                    top.to_array(),
                    hold_ms
                );
            }
            bot.end_route(RouteEnd::JumpRefused, time);
            riser_counts::note(5);
            by
        }
        _ => by,
    };
    bot.key_tick.after(super::key_sources::Stage::Riser, decision.keys);
    if lift_face {
        let stage = if walking_aimed {
            motor::lifts::Keys::AimedWalk
        } else if !lift_asked {
            motor::lifts::Keys::MotorOff
        } else if !lift_stepped {
            motor::lifts::Keys::SideStep
        } else if !lift_guarded {
            motor::lifts::Keys::LipGuard
        } else if !lift_paced {
            motor::lifts::Keys::PaceOrStance
        } else if !lift_fired {
            motor::lifts::Keys::Fire
        } else if !lift_overridden {
            motor::lifts::Keys::OverrideKeys
        } else if decision.keys & lift_wants != lift_wants {
            motor::lifts::Keys::Lining
        } else {
            motor::lifts::Keys::Held
        };
        motor::lifts::keys(stage);
    }
    decision.keys = jumping(bot, decision.keys, by, me.feet, time);
    bot.key_tick.after(super::key_sources::Stage::Jump, decision.keys);
    decision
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
        let Some(watch) = self.jump_watch.take() else {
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
            self.nav_log.push(super::nav_log::Kind::Jump, time, line);
        }
        if self.tracing {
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
            self.traced.push(line);
        }
    }

    /// [body physics] The bot's own reckoned body at `feet` at `time`, on the ground or not: up the route jump watched, if it stands
    /// up it on the ground ([`motor::is_up`]). The log's word only.
    pub(super) fn jump_reckoned(&mut self, time: u32, feet: Vec3, on_ground: bool) {
        // [jump start] The reckoned feet of the last ticks, for the press's start speed (decision-neutral).
        self.reckoned_recent.rotate_right(1);
        self.reckoned_recent[0] = Some((time, feet));
        if let Some(watch) = self.jump_watch.as_mut()
            && watch.route.is_some()
            && watch.start.is_none()
        {
            let at = |t: u32| self.reckoned_recent.iter().flatten().find(|r| r.0 == t).map(|r| r.1);
            let (one, two) = (watch.at.saturating_sub(survarium::v026g::match_msgs::TICK_MS), watch.at.saturating_sub(2 * survarium::v026g::match_msgs::TICK_MS));
            if let (Some(a), Some(b)) = (at(one), at(two)) {
                watch.start = Some(a.distance_xz(b) / super::kin::TICK_S);
            }
        }
        if let Some(watch) = self.jump_watch.as_mut()
            && let Some(route) = watch.route
            && time > watch.at
            && on_ground
        {
            if watch.up_reckoned.is_none() && motor::is_up(feet, route.take_off, route.landing) {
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
    /// watched, if it is ([`motor::is_up`]), and on its landing, if it is
    /// ([`motor::on_landing`], for the log only).
    pub(super) fn jump_seen(&mut self, time: u32, feet: Vec3) {
        if let Some(watch) = self.jump_watch.as_mut()
            && let Some(route) = watch.route
            && time > watch.at
        {
            if watch.up.is_none() && motor::is_up(feet, route.take_off, route.landing) {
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
    if bot.sent_keys & key::USE != 0 {
        take_counts::count(take_counts::Count::MeetLetGo);
        return None;
    }
    match plays::collect::view_ray_meets_at(&tactics.world.sight, me.feet, eye, me.yaw, me.pitch, at) {
        // The view held for a grenade between its press and its launch: no use then (`Gates::using`).
        RayMeets::Meets if !using => {
            take_counts::count(take_counts::Count::MeetTick);
            take_counts::count(take_counts::Count::OnTheMoveRefused);
            log::debug!("player {} (the server's bot) at {} ms: take's press refused: the view is held for a throw", me.place, time);
            None
        }
        RayMeets::Meets => {
            take_counts::count(take_counts::Count::MeetTick);
            bot.press |= key::USE;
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
    bot.use_pressed = Some(UsePresses::pressed(bot.use_pressed, at, time));
    take_counts::count(take_counts::Count::PressOnTheMove);
    log::debug!(
        "player {} (the server's bot) at {} ms: take pressed on the tick its view ray met the battery at ({:.1}, {:.1}, {:.1}), {:.2} m from the eye (press {} of this take)",
        me.place,
        time,
        at.x,
        at.y,
        at.z,
        (at - eye).length(),
        bot.use_pressed.map_or(0, |p| p.count)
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
    let (points, n) = match (bot.route.as_mut(), intent.go) {
        (Some((route, _)), _) => pace::ahead_points(route, feet, look_m),
        (None, Go::To { at, .. }) => pace::line_points(feet, at, look_m),
        (None, Go::Stay) => ([feet; pace::MAX_AHEAD], 0),
    };
    let goal = match (intent.pace, intent.go) {
        (Pace::Arrive, Go::To { at, .. }) => Some(at),
        _ => None,
    };
    bot.pace.decide(&tuning.pace, time, feet, &points[..n], goal, &bot.memory)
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
    let airborne = bot.jump_watch.as_ref().is_some_and(|watch| time < watch.at + super::body::JUMP_AIR_MS);
    let by = match by.filter(|_| bot.jump_hold == 0) {
        Some(_) if airborne => {
            press_gate::note(1);
            None
        }
        by => by,
    };
    // [F3] A press from a crouch (the key held now or on the tick before) lets the crouch go and holds the jump until the
    // capsule stands.
    let crouched = (keys | bot.sent_keys) & key::CROUCH != 0;
    if let Some(by) = by {
        let lately = firing || bot.fired_at.is_some_and(|at| time < at + JUMP_HOLD_MS);
        bot.jump_hold = if lately {
            (JUMP_HOLD_MS as f32 / (kin::TICK_S * 1000.0)).round() as u32
        } else {
            1
        };
        if crouched {
            bot.jump_hold = bot.jump_hold.max(CROUCH_JUMP_HOLD_TICKS);
            bot.jump_crouch = true;
            press_gate::note(2);
        } else {
            bot.jump_crouch = false;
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
            bot.nav_log.push(super::nav_log::Kind::Sprint, time, line);
        }
        if bot.tracing {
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
            bot.traced.push(line);
        }
        bot.jump_watch = Some(JumpWatch {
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
    if bot.jump_hold == 0 {
        if firing {
            bot.fired_at = Some(time);
        }
        return keys;
    }
    bot.jump_hold -= 1;
    if firing {
        bot.reflex.hold_fire(time);
        bot.reflex.gate_jump(time);
    }
    // [F3] A press from a crouch keeps the crouch key up while the jump is held.
    let crouch = if bot.jump_crouch { key::CROUCH } else { 0 };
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
    let repeat = bot.last_relaid.is_some_and(|(prev_from, prev_to, prev_at)| {
        time.saturating_sub(prev_at) <= RELAY_REPEAT_MS
            && from.distance_xz(prev_from) <= RELAY_REPEAT_M
            && to.distance_xz(prev_to) <= RELAY_REPEAT_M
    });
    match laid {
        Some(_) if repeat => {
            bot.last_relaid = Some((from, to, time));
            path::unverified::relay_none();
            let line = format!(
                "nav: route leg {} -> {} repeat relay refused ({}) at {}",
                super::nav_log::at(from),
                super::nav_log::at(to),
                if under_body { "the body on it" } else { "ahead" },
                super::nav_log::at(feet)
            );
            bot.nav_log.push(super::nav_log::Kind::Route, time, line);
            false
        }
        Some(new) => {
            bot.last_relaid = Some((from, to, time));
            path::unverified::relaid(under_body);
            let line = format!(
                "nav: route leg {} -> {} unwalked by the client's walk ({}): laid again from its floors in place ({} points), walked on from {}",
                super::nav_log::at(from),
                super::nav_log::at(to),
                if under_body { "the body on it" } else { "ahead" },
                new.points().len(),
                super::nav_log::at(feet)
            );
            bot.nav_log.push(super::nav_log::Kind::Route, time, line);
            if let Some((route, _)) = bot.route.as_mut() {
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
    let riser = bot.route.as_ref().and_then(|(route, _)| route.riser_ahead(me.feet, RISER_SPRINT_M));
    let Some(riser) = riser.filter(|_| *keys & key::FORWARD != 0) else {
        bot.riser_face = None;
        return None;
    };
    let top = riser.top;
    let leg_free = bot.hurt.leg_damage.at(time) == super::legs::LegGate::Free;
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
    bot.riser_face = RiserFace::next(bot.riser_face, top, may_sprint && top.distance_xz(me.feet) <= RISER_JUMP_M, time);
    let held_ms = bot.riser_face.map_or(0, |face| face.held_ms(time));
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
    let may_jump = bot.hurt.may_jump(time) && bot.stamina.may_jump();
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
                        bot.riser_face = None;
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
                    bot.riser_face = None;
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
    let again = bot.jump_watch.as_ref().is_some_and(|watch| time < watch.at + RISER_JUMP_AGAIN_MS);
    if !may_jump {
        riser_counts::note(2);
        refused("no jump now")
    } else if near && !again && bot.jump_hold == 0 {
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
    let route = &bot.route.as_ref()?.0;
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
    bot.reckoned.filter(|(at, _)| at.client.is_some())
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
    let unstick = bot.unstick?;
    if unstick.keys == 0 {
        bot.unstick = None;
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
            bot.nav_log.push(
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
        bot.unstick = None;
        return None;
    }
    // [NV1] A hop along a turned way: the view turns to it first, with no key, at the bots' own turn limits; its keys go out on
    // the first tick it faces the way with the body on the ground (as the lip guard tells it), its hold counted from there. A
    // body off the ground (the catch's world showed it on the spot; it has walked off since: the bench's two hops that "fell"
    // of 2026-12-05 were pressed 6 ticks into such a fall) waits. A turn or a wait not done within its ticks presses nothing.
    if let super::UnstickPress::Facing { yaw, turn_ticks } = unstick.press
        && (kin::wrap(yaw - me.yaw).abs() > super::stuck::HOP_FACE_RAD
            || bot.footing != motor::Footing::Ground
            || bot.reckoned_kept.is_some_and(|kept| kept.airborne()))
    {
        if turn_ticks == 0 {
            bot.motor.stop_turn();
            bot.nav_log.push(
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
            bot.unstick = None;
            return None;
        }
        bot.unstick = Some(super::Unstick { press: super::UnstickPress::Facing { yaw, turn_ticks: turn_ticks - 1 }, ..unstick });
        let pose = motor::Pose { feet: me.feet, yaw: me.yaw, pitch: me.pitch, ..Default::default() };
        bot.motor.turn_time = None;
        bot.motor.track = None;
        let turn = bot.motor.turn_to(&pose, yaw);
        bot.reflex.skipped_tick(time);
        let keys = jumping(bot, 0, None, me.feet, time);
        return Some(Decision { keys, turn });
    }
    // [NV1] The hop goes out this tick: the spot's hop is made (a world off the spot after it tells it freed the body).
    if let super::UnstickPress::Facing { yaw, turn_ticks } = unstick.press {
        bot.stuck.hopped(time, unstick.start);
        bot.nav_log.push(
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
    bot.unstick = (unstick.ticks > 1).then_some(super::Unstick {
        keys: unstick.keys & !key::JUMP,
        ticks: unstick.ticks - 1,
        start: unstick.start,
        kind: unstick.kind,
        press: super::UnstickPress::Now,
    });
    // [S5] Along a thin top (last tick's mode) only the escape keys that step along its line, by their way in the world (the
    // keys are the view's); on or onto one with no line to judge by, no move key at all: a step off the line is off the top.
    const MOVES: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT;
    let kept = match bot.motor.precise {
        super::precise::Precise::Steer { line, .. } => line.keys_along(unstick.keys, me.yaw),
        super::precise::Precise::Guard => unstick.keys & !MOVES,
        super::precise::Precise::Off => unstick.keys,
    };
    if kept != unstick.keys {
        super::precise::counts::add(super::precise::counts::Slot::Escape);
    }
    let keys = kept;
    bot.motor.turn_time = None;
    bot.motor.track = None;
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
            bot.unstick = None;
        }
    }
    let by = (decision.keys & key::JUMP != 0 && !bot.motor.carrying).then_some("unstick");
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
            bot.route.as_mut().map_or_else(Vec::new, |(route, _)| {
                let (walked, _) = route_prog.of(route, me.feet);
                route.drop_landings(walked, PLANNED_DROP_M)
            })
        });
        let full = true;
        let kept = bot.reckoned_kept;
        let client = client_estimate(bot);
        let margin = bot.reckon_error.margin_m(me.speed());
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
    let jumping = bot.motor.lining_up() || bot.motor.jumped().is_some() || bot.motor.carrying || bot.motor.press_flight();
    decision.keys = bot.lip_hold.hold(decision.keys, time, jumping);
    bot.key_tick.after(super::key_sources::Stage::LipGuard, decision.keys);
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
        bot.bench_guard = 0;
    }
    // Off (the default): nothing is looked at.
    if bot.motor.feel.lip_guard_ticks == 0 {
        return;
    }
    // [fix-lip] The route jump's flight: on the ground is the reckoned body neither in an arc or a fall nor its kept controller off
    // the ground.
    let on_ground = bot.footing == motor::Footing::Ground && !bot.reckoned_kept.is_some_and(|kept| kept.airborne());
    let was = bot.jump_air;
    bot.jump_air = bot.jump_air.next(bot.motor.carrying, on_ground, time);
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
        .route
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
            bot.bench_guard = 5;
        }
        return;
    }
    // [fix-lip] A route jump carried through its clip (`jump_carry`, `Feel::carry_jumps`): the carry has the last word on the tick's
    // keys (forward and the sprint as pressed, `JumpCarry::hold`, applied after this guard in `drive_tick`), so a brake or a swap here
    // changed no key the client got. It only wrote a "braked" line (the spot suite counted it as the start's error) and fed the
    // give-up watch (`LipWatch`) a held tick for each tick of the flight, which could leave the guard given up after the landing.
    if bot.motor.carrying {
        take_off_note(bot, me, here, tactics, tuning, decision, time, "left", "carried jump", None);
        #[cfg(test)]
        {
            bot.bench_guard = 5;
        }
        return;
    }
    // [fix-lip] Flown on after the carry, not yet on the ground: the guard leaves it as it left the carry (`JumpAir`). The first such
    // tick of a flight writes a line.
    if let JumpAir::After { .. } = bot.jump_air {
        jump_air_left::left();
        if matches!(was, JumpAir::Carried { .. }) {
            let speed = me.velocity[0].hypot(me.velocity[1]);
            bot.nav_log.push(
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
            bot.bench_guard = 5;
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
    let kept = bot.reckoned_kept;
    let client = client_estimate(bot);
    let hold = bot.motor.feel.lip_guard_ticks;
    let (planned, own_drop, own_drop_path) = bot.route.as_mut().map_or_else(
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
            bot.bench_guard = 5;
        }
        return;
    }
    let full = true;
    // [fix-lip] The stop forecast's margin: the reckoning's error the bot measured at its last worlds, at most `RECKONING_M`.
    // Widen slightly on floors adjacent to a fixed lethal damage zone so drift cannot step off a rim into instant death.
    const LETHAL_LIP_MARGIN_EXTRA_M: f32 = 0.15;
    let mut margin = bot.reckon_error.margin_m(me.speed());
    if here.is_some_and(|node| tactics.near_lethal_zone(node)) {
        margin = (margin + LETHAL_LIP_MARGIN_EXTRA_M).max(body::RECKONING_M);
    }
    let hold = bot.motor.feel.lip_guard_ticks;
    let kept = bot.reckoned_kept;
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
            bot.lip_watch,
            LipWatch::GaveUp { feet: at, keys: held }
                if me.feet.distance_xz(at) < LIP_RESUME_M && decision.keys & MOVE == held & MOVE
        );
    let on_way = |end: Vec3| {
        let hit = bot.route.as_ref().is_some_and(|(route, _)| {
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
            .lip_memo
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
        let outcome = if matches!(bot.lip_watch, LipWatch::Off(until) if time < until) {
            LipOutcome { guard: LipGuard::Clear, plain_falls: false, has_sides: false }
        } else {
            let ask = LipAsk::of(me, decision.turn.0, decision.keys, hold, full, kept, margin, client);
            bot.lip_memo.answer(ask, &planned, || {
                lip_guard_detail(&tactics.world.grid, &tuning.kin, me, here, decision.turn.0, decision.keys, &planned, hold, full, kept, margin, client)
            })
        };
        let guard = outcome.guard;
        if full {
            let (watch, may) = bot.lip_watch.after_full(guard, time, me.feet, decision.keys);
            bot.lip_watch = watch;
            match may {
                LipMay::Keys => (guard, false),
                // Given up on a stationary (`held & MOVE == 0`) self-induced brake loop: stop applying `glide`
                // brakes forever, while still braking genuine glides when `GaveUp` was entered while moving.
                LipMay::Glide
                    if decision.keys & MOVE == 0
                        && matches!(bot.lip_watch, LipWatch::GaveUp { keys: held, .. } if held & MOVE == 0) =>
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
            let (watch, may) = bot.lip_watch.after(guard, time);
            bot.lip_watch = watch;
            (if may { guard } else { LipGuard::Clear }, false)
        }
    };
    // [S5] Along a thin top the walk is on its line: no keys swapped sideways, and no brake off the rest bar (a stop there slides
    // the body off, F2).
    let guard = match (bot.motor.precise.line(), guard) {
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
        let edge = super::nav_log::EdgeWord::at(&tactics.world.grid, me.feet, bot.reckoned_kept.as_ref().map(|kept| kept.airborne()));
        let speed = me.velocity[0].hypot(me.velocity[1]);
        // [fix-lip] With the stop forecast's margin it was judged with.
        let line = format!("{}, margin {margin:.2} m", super::nav_log::guard_line(verdict, me.feet, decision.keys, to, speed, edge));
        bot.nav_log.push(super::nav_log::Kind::Guard, time, line);
    }
    #[cfg(test)]
    {
        bot.bench_guard_at = (me.velocity, me.feet);
        bot.bench_guard = match guard {
            LipGuard::Clear => 0,
            LipGuard::Safe => 1,
            LipGuard::Swapped(_) => 2,
            LipGuard::Braked(_) | LipGuard::Doomed => 3,
        };
        bot.bench_guard_why = if matches!(guard, LipGuard::Swapped(_) | LipGuard::Braked(_) | LipGuard::Doomed) { GUARD_WHY.get() } else { 0 };
        if matches!(guard, LipGuard::Swapped(_) | LipGuard::Braked(_)) && bot.bench_guard_dbg < 6 && std::env::var_os("SRP_GUARD_DEBUG").is_some() {
            bot.bench_guard_dbg += 1;
            let route = bot.route.as_ref().map(|(r, goal)| (r.length(), r.points().len(), goal.to_array()));
            eprintln!("GUARDDBG t={time} place={} guard={guard:?} keys={:#x} feet={:?} v={:?} planned={planned:?} route={route:?} intent={:?}", bot.place, decision.keys, me.feet.to_array(), me.velocity, bot.intent.go);
        }
        match guard {
            LipGuard::Swapped(_) => motor::counts::lip_guard(true),
            LipGuard::Braked(_) | LipGuard::Doomed => motor::counts::lip_guard(false),
            _ => {}
        }
        // A269c: what made the keys the guard changed, on what floors.
        if matches!(guard, LipGuard::Swapped(_) | LipGuard::Braked(_)) {
            const MOVE: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;
            let from = match (bot.bench_keys_from, bot.bench_walk) {
                (1, _) => motor::counts::GuardFrom::SideStep,
                (2, _) => motor::counts::GuardFrom::Apart,
                _ if decision.keys & MOVE == 0 => motor::counts::GuardFrom::Glide,
                (_, 2) => motor::counts::GuardFrom::RouteAimed,
                (_, 1) if bot.bench_lane == apart::LaneUse::Applied => motor::counts::GuardFrom::RouteLane,
                (_, 1) => motor::counts::GuardFrom::Route,
                _ => motor::counts::GuardFrom::Keys,
            };
            motor::counts::guard_from(from, GUARD_FLOOR.get());
        }
    }
    // [keys] The swap is held its ticks (`LipHold`).
    if let LipGuard::Swapped(to) = guard {
        bot.lip_hold.swapped(to, time);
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
        bot.route.as_ref().and_then(|(route, _)| take_off_near(route, me.feet).map(|(link, take_off)| (link, take_off, route.record_counts())))
    else {
        return;
    };
    let kind = if to.is_some() { Kind::TakeOff } else { Kind::TakeOffLeft };
    if !bot.nav_log.due(kind, time) {
        bot.nav_log.push(kind, time, String::new());
        return;
    }
    let grid = &tactics.world.grid;
    let at = body::Estimate { kept: bot.reckoned_kept, ..body::Estimate::of_view(me, here) };
    let stop = body::Stop { kin: &tuning.kin, level: 1.0, grid, planned: &[], hold: bot.motor.feel.lip_guard_ticks, margin: body::RECKONING_M };
    let end = body::stop_path(&at, decision.keys, decision.turn.0, &stop).last().copied();
    let air = bot.footing == motor::Footing::Air;
    let line = super::nav_log::take_off_line(verdict, rule, me.feet, link, take_off, end, bot.motor.carrying, air, decision.keys, to.unwrap_or(decision.keys), records);
    bot.nav_log.push(kind, time, line);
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
    bot.nav_log.push(super::nav_log::Kind::Lane, time, line.to_owned());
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
        let ahead = bot.route.as_mut().map(|(route, _)| {
            let (walked, _) = route_prog.of(route, me.feet);
            lane_draw::Ahead { to_end_m: (route.length() - walked).max(0.0) }
        });
        lanes.publish(bot.place, ahead, fighting);
    }
    // Its walk ended with its pincer under way: why, for its teammate's read (its claim went with the walk: gone).
    if let Some((p, why)) = bot.features.lane.take_ended() {
        let play = bot.assignment.as_ref().map(|a| (a.kind, a.reason));
        let line = format!("{} [{why:?}]", pincer::lines::walk_ended(p.mate, play));
        bot.nav_log.push(super::nav_log::Kind::Lane, time, line);
    }
    // A teammate's flank paired with its walk: its own lane is its way in.
    if bot.features.lane.pincer().is_none()
        && let Some(goal) = bot.features.lane.held_goal()
        && let Some(q) = lanes.paired(bot.place).filter(|q| q.state == Shared::Walking)
    {
        let joined = Pincer { mate: q.mate, goal, phase: Phase::ToStage { found: None }, flank: false, since: time };
        bot.features.lane.start_pincer(joined);
        bot.nav_log.push(super::nav_log::Kind::Lane, time, pincer::lines::joined(q.mate, goal));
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
            if let Some((route, planned)) = bot.route.as_ref()
                && planned.distance_xz(p.goal) <= away
                && found.is_none_or(|(m, _)| (m - route.length()).abs() >= 0.01)
            {
                let len = route.length();
                let points: Vec<Vec3> = route.points().iter().map(|w| w.at).collect();
                // Off a held shooter's cover too (the lane draw's exposure, `threat::Covered`).
                let covered = |p: Vec3| bot.threat.exposed_at(grid, p);
                let on = pincer::stage_on(&points, |a, b| tactics.sees(a, b), covered);
                bot.nav_log.push(super::nav_log::Kind::Lane, time, pincer::lines::stage(p.mate, on, len));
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
                    bot.nav_log.push(super::nav_log::Kind::Lane, time, pincer::lines::both(p.mate, stage));
                } else {
                    bot.features.lane.pincer_phase(Phase::Staged { since: time });
                    lanes.share(bot.place, Shared::Staged);
                    let look = p.goal + Vec3::new(0.0, pincer::EYE_M, 0.0);
                    bot.reflex.hold_for_pincer(stage, look, time, cap_ms);
                    bot.nav_log.push(super::nav_log::Kind::Lane, time, pincer::lines::staged(stage));
                }
            }
        }
        Phase::Staged { .. } => {
            // Its stage under a held shooter's cover since it staged: it lets go.
            if bot.threat.exposed_at(grid, me.feet) {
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
    bot.nav_log.push_once(super::nav_log::Kind::Route, key, time, super::nav_log::route_line(from, at, &verdict));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [fix-lip] A route jump's flight: carried while the carry holds, then flown on in the air until the body is on the ground or
    /// `JUMP_AIR_MAX_MS` after the carry; a new carry starts again.
    #[test]
    fn a_route_jump_is_flown_on_after_its_carry_until_on_the_ground() {
        let air = JumpAir::Ground.next(false, false, 0);
        assert_eq!(air, JumpAir::Ground, "a fall with no route jump is not one");
        let air = air.next(true, false, 1_000);
        assert_eq!(air, JumpAir::Carried { at: 1_000 });
        let air = air.next(false, false, 1_050);
        assert_eq!(air, JumpAir::After { carried_at: 1_000 });
        assert_eq!(air.next(false, false, 1_500), JumpAir::After { carried_at: 1_000 });
        assert_eq!(air.next(false, true, 1_500), JumpAir::Ground, "on the ground");
        assert_eq!(air.next(false, false, 1_000 + JUMP_AIR_MAX_MS), JumpAir::Ground, "at most the watch's wait");
        assert_eq!(JumpAir::Carried { at: 1_000 }.next(false, true, 1_050), JumpAir::Ground, "landed within the carry");
    }

    /// [Go::To arrival] A goal 1.03 m up a ledge, within its reach across, is still walked to from under it (as the level_04
    /// ledge spots' were not); on its floor it is reached; beyond its reach across it is walked to. A point over the feet's own
    /// floor (a use point a metre up) is reached from under it: its floor is the feet's.
    #[test]
    fn a_goal_up_a_ledge_within_its_reach_across_is_walked_to_from_under_it() {
        // A floor at 0 and a ledge 1.03 m high from x 10 on.
        use crate::v026g::bots::body::tests::{floor, wall_x};
        let mut triangles: Vec<mapdata::Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        triangles.extend(floor(10.0, 0.0, 20.0, 10.0, 1.03));
        triangles.extend(wall_x(10.0, 0.0, 10.0).map(|mut t| {
            t.v.iter_mut().for_each(|v| v.y = v.y.min(1.03));
            t
        }));
        let grid = mapdata::WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, mapdata::Body::default());
        let goal = Vec3::new(10.4, 1.03, 5.0);
        let go = Go::To { at: goal, within_m: 1.0 };
        let under = Vec3::new(9.8, 0.0, 5.0);
        let up = Arrival::of(go, under, &grid);
        assert!(matches!(up, Arrival::UpTo { at, rise } if at == goal && (rise - 1.03).abs() < 0.05), "{up:?}");
        assert_eq!(up.goal(), Some(goal));
        assert_eq!(Arrival::of(go, Vec3::new(10.6, 1.03, 5.0), &grid), Arrival::Rests);
        assert_eq!(Arrival::of(go, Vec3::new(5.0, 0.0, 5.0), &grid), Arrival::Walks(goal));
        let use_point = Go::To { at: Vec3::new(5.4, 1.0, 5.0), within_m: 1.0 };
        assert_eq!(Arrival::of(use_point, Vec3::new(5.0, 0.0, 5.0), &grid), Arrival::Rests);
        assert_eq!(Arrival::of(Go::Stay, under, &grid), Arrival::Rests);
        assert!(super::super::nav_log::arrival_up_line(goal, 1.03, under).starts_with("nav: goal up a ledge kept: goal "));
        // [T3] A goal under the ledge, within its reach across of feet on the ledge's top (1.03 m over its floor): walked to.
        let low = Go::To { at: Vec3::new(9.0, 0.0, 5.0), within_m: 2.0 };
        let down = Arrival::of(low, Vec3::new(10.6, 1.03, 5.0), &grid);
        assert!(matches!(down, Arrival::DownTo { drop, .. } if (drop - 1.03).abs() < 0.05), "{down:?}");
        assert_eq!(down.goal(), Some(Vec3::new(9.0, 0.0, 5.0)));
        assert_eq!(Arrival::of(low, Vec3::new(8.5, 0.0, 5.0), &grid), Arrival::Rests);
        assert!(super::super::nav_log::arrival_down_line(goal, 1.03, under).starts_with("nav: goal down kept: goal "));
    }

    /// [`Pace::Escape`]: the sights, crouch and side steps of the reflex's wish are let go by every reason, the trigger by a blast's only; a
    /// grenade key stays.
    #[test]
    fn an_escape_lets_go_of_the_sights_the_crouch_and_the_side_steps_and_by_its_reason_the_trigger() {
        let wish = reflex::Override {
            keys: key::AIM | key::CROUCH | key::GRENADE,
            strafe: key::LEFT,
            strafe_away: true,
            fire: true,
            ..reflex::Override::default()
        };
        let blast = escape_legs(EscapeWhy::Grenade).of(wish);
        assert_eq!(blast.keys, key::GRENADE);
        assert_eq!((blast.strafe, blast.strafe_away, blast.fire), (0, false, false));
        let zone = escape_legs(EscapeWhy::Zone).of(wish);
        assert_eq!(zone.keys, key::GRENADE);
        assert_eq!((zone.strafe, zone.strafe_away, zone.fire), (0, false, true));
    }

    fn intent(fire: bool, let_go: bool, zone_ok: bool) -> Intent {
        Intent { fire, let_go, zone_ok, ..Intent::stay() }
    }

    /// The side step is tested over the move the keys make: a weave of a walk
    /// forward is the diagonal, not the pure side step; with the switch off,
    /// or keys that cancel, the pure side step of the `strafe` side.
    #[test]
    fn the_side_step_is_tested_over_the_move_the_keys_make() {
        let pure = |yaw: f32, left: bool| {
            let [sx, sz] = kin::forward(yaw + std::f32::consts::FRAC_PI_2);
            let sign = if left { 1.0 } else { -1.0 };
            Vec3::new(sign * sx * STRAFE_CLEAR_M, 0.0, sign * sz * STRAFE_CLEAR_M)
        };
        let near = |a: Vec3, b: Vec3| (a - b).length() < 1e-4;
        for yaw in [0.0_f32, 0.7, 2.5, -1.9] {
            for (strafe, left) in [(key::LEFT, true), (key::RIGHT, false)] {
                // Standing: the pure side step either way.
                for by_keys in [false, true] {
                    let moved = side_step(strafe, strafe, yaw, by_keys);
                    assert!(near(moved, pure(yaw, left)));
                }
                // Off: the pure side step whatever the walk.
                for walk in [key::FORWARD, key::BACK] {
                    let moved = side_step(walk | strafe, strafe, yaw, false);
                    assert!(near(moved, pure(yaw, left)));
                }
                // On: a weave forward or back is the diagonal, a stride long.
                for walk in [key::FORWARD, key::BACK] {
                    let moved = side_step(walk | strafe, strafe, yaw, true);
                    assert!(near(moved, unstick_step(walk | strafe, yaw)));
                    assert!((moved.length() - STRAFE_CLEAR_M).abs() < 1e-4);
                    assert!(!near(moved, pure(yaw, left)));
                    // Its side is the step's side.
                    assert!(moved.dot(pure(yaw, left)) > 0.0);
                }
            }
            // Keys that cancel move nowhere: the pure side step.
            let moved = side_step(key::LEFT | key::RIGHT, key::LEFT, yaw, true);
            assert!(near(moved, pure(yaw, true)));
        }
    }

    /// The fight's side step: its own side if clear; refused at a lip, the other side when `slides`, else it
    /// stands; the step away from a teammate is never turned over; with the lip switch off it stands as it did.
    #[test]
    fn a_refused_side_step_slides_to_the_clear_side_only_when_asked_to() {
        let (walk, left, right) = (key::FORWARD, key::LEFT, key::RIGHT);
        // The left side is refused, the right clear; and the reverse.
        let only = |clear: u32| move |_: u32, strafe: u32| strafe == clear;
        let choose = |keys, strafe, away, sees, slides, ask: &dyn Fn(u32, u32) -> bool| {
            choose_step(keys, strafe, away, sees, slides, false, ask)
        };
        for (keys, strafe) in [
            (left, left),
            (walk | left, left),
            (right, right),
            (walk | right, right),
        ] {
            let other = if strafe == left { right } else { left };
            let flipped = (keys & !(left | right)) | other;
            let (own, ask_other) = (only(strafe), only(other));
            // Its own side clear: taken.
            assert_eq!(
                choose(keys, strafe, false, true, true, &own).0,
                Step::Own(keys)
            );
            // Refused, the other clear: slides with the switch, stands without it or with the lip switch off.
            assert_eq!(
                choose(keys, strafe, false, true, true, &ask_other).0,
                Step::Slid(flipped)
            );
            assert_eq!(
                choose(keys, strafe, false, true, false, &ask_other).0,
                Step::Stand
            );
            assert_eq!(
                choose(keys, strafe, false, false, true, &ask_other).0,
                Step::Stand
            );
            // The step away from a teammate is never turned over.
            assert_eq!(
                choose(keys, strafe, true, true, true, &ask_other).0,
                Step::Stand
            );
            // Both refused: it stands.
            assert_eq!(
                choose(keys, strafe, false, true, true, &|_, _| false).0,
                Step::Stand
            );
            // The weave keeps its walk key: only the side key changes.
            assert_eq!(
                flipped & (key::FORWARD | key::BACK),
                keys & (key::FORWARD | key::BACK)
            );
        }
        // The other side is asked for the counts when the switch is off (nothing changes), and only then.
        let counted = choose_step(left, left, false, true, false, true, only(right));
        assert_eq!(counted, (Step::Stand, Some(true)));
        assert_eq!(
            choose_step(left, left, false, true, false, false, only(right)),
            (Step::Stand, None)
        );
        assert_eq!(
            choose_step(left, left, true, true, false, true, only(right)),
            (Step::Stand, None)
        );
    }

    /// Standing to throw a smoke or hold for a cloud keeps the route; any other stand drops it.
    #[test]
    fn standing_to_throw_a_smoke_keeps_the_route() {
        let legs = |why| Some(Legs { at: Vec3::ZERO, within_m: 1.0, run: false, crouch: false, why });
        assert!(Gates::keeps_route(legs(LegsWhy::ThrowingSmoke)));
        assert!(Gates::keeps_route(legs(LegsWhy::WaitingForCloud)), "a hold for a cloud walks on through the crossing");
        assert!(!Gates::keeps_route(legs(LegsWhy::Throwing)), "a frag throw drops it as before");
        assert!(!Gates::keeps_route(legs(LegsWhy::Range)));
        assert!(!Gates::keeps_route(None));
    }

    /// The fight's stand gives way to a take's walk (its use look), a straight step and the way into their base; not to a
    /// plain route, and no other legs give way.
    #[test]
    fn the_fight_stand_gives_way_to_objective_work() {
        let legs = |why| Legs { at: Vec3::ZERO, within_m: 1.0, run: false, crouch: false, why };
        let walk = Intent::to(Vec3::new(8.0, 0.0, 0.0), Pace::Walk);
        let stand = legs(LegsWhy::Stand);
        assert!(!Gates::stand_yields(&stand, &walk, None), "a plain route: the stand holds");
        assert!(!Gates::stand_yields(&stand, &walk, Some(PlayKind::Flank)), "a fight play's route: the stand holds");
        assert!(Gates::stand_yields(&stand, &walk, Some(PlayKind::Collect)), "a take's walk in, along its path");
        assert!(Gates::stand_yields(&stand, &walk, Some(PlayKind::Intercept)), "the walk that cuts a thief off");
        assert!(Gates::stand_yields(&stand, &walk.looking(Look::Use(Vec3::new(8.0, 0.5, 0.0))), None));
        assert!(Gates::stand_yields(&stand, &walk.into_base(), None));
        assert!(Gates::stand_yields(&stand, &Intent { straight: true, ..walk }, None));
        assert!(!Gates::stand_yields(&legs(LegsWhy::Range), &walk, Some(PlayKind::Collect)), "only the stand gives way");
    }

    #[test]
    fn a_carrier_fires_only_when_its_play_let_go_of_the_battery() {
        for (fire, let_go, carrying, expect) in [
            (true, false, false, true),
            (true, false, true, false),
            (true, true, true, true),
            (true, true, false, true),
            (false, true, false, false),
            (false, false, true, false),
        ] {
            assert_eq!(Gates::may_fire(&intent(fire, let_go, false), carrying), expect, "{fire} {let_go} {carrying}");
        }
    }

    /// The ticks the tests count the keys held.
    const HOLD: u32 = 2;

    /// A body of the slab 2 m over the field, at `x` on its z = 33 line, walking at `speed` along `yaw`.
    pub(super) fn on_the_slab(x: f32, yaw: f32, speed: f32) -> PlaceView {
        let [fx, fz] = kin::forward(yaw);
        PlaceView {
            place: 0,
            team: 0,
            bot: true,
            present: true,
            alive: true,
            feet: Vec3::new(x, 2.0, 33.0),
            yaw,
            pitch: 0.0,
            velocity: [fx * speed, fz * speed],
            keys: key::FORWARD,
            health: 1.0,
            spawned: 0,
            kills: 0,
            deaths: 0,
            streak: 0,
            carrying: None,
            seen_at: 0,
            late_ms: 0,
            known_at: 0,
            quiet_steps: 0.0,
            capsule_crouched: false,
            fix_feet: None,
            colliding_with_player: false,
        }
    }

    pub(super) fn slab() -> Arc<World> {
        let solids = crate::v026g::bots::body::tests::floor(50.0, 30.0, 56.0, 36.0, 2.0);
        crate::v026g::bots::tactics::tests::field_with_solids(&solids, |_| {})
    }

    /// A walk at a 2 m drop's rim is braked where its stop would take the body over, and left alone
    /// walking away from it, along it, far from it, or to a landing the route drops to.
    #[test]
    fn a_walk_that_would_carry_the_body_over_a_rim_is_let_go() {
        let world = slab();
        let grid = &world.grid;
        let kin = kin::Kinematics::default();
        let toward = -std::f32::consts::FRAC_PI_2; // facing +x, the rim at x = 56
        let guard = |me: &PlaceView, planned: &[Vec3]| lip_guard(grid, &kin, me, 0.0, key::FORWARD, planned, HOLD);
        let at_rim = on_the_slab(55.4, toward, 3.5);
        // It brakes: the stop from 55.4 at 3.5 m/s is past the rim even braking (the reckoning's margin).
        let swapped = |guard: LipGuard| match guard {
            LipGuard::Swapped(keys) | LipGuard::Braked(keys) => Some(keys),
            _ => None,
        };
        assert_eq!(swapped(guard(&at_rim, &[])), Some(key::BACK));
        // The same body walking away, along the rim, or from far inside.
        assert_eq!(guard(&on_the_slab(55.4, -toward, 3.5), &[]), LipGuard::Safe);
        assert_eq!(guard(&on_the_slab(55.6, 0.0, 3.5), &[]), LipGuard::Safe);
        assert_eq!(guard(&on_the_slab(52.0, toward, 3.5), &[]), LipGuard::Clear);
        // The route drops off this rim, to a landing past it: its fall is planned.
        assert_eq!(guard(&at_rim, &[Vec3::new(56.5, 0.0, 33.0)]), LipGuard::Safe);
        // A landing elsewhere is not.
        assert_eq!(swapped(guard(&at_rim, &[Vec3::new(40.0, 0.0, 10.0)])), Some(key::BACK));
        // With no keys held there is nothing to let go of.
        assert_eq!(lip_guard(grid, &kin, &at_rim, 0.0, 0, &[], HOLD), LipGuard::Clear);
    }

    /// [gave-up fall] A given-up guard stops a walk whose own forecast goes over the rim, and leaves alone one that stays up: along
    /// the rim, away from it, far from it.
    #[test]
    fn a_given_up_guard_still_stops_a_walk_over_the_rim() {
        let world = slab();
        let grid = &world.grid;
        let kin = kin::Kinematics::default();
        let toward = -std::f32::consts::FRAC_PI_2; // facing +x, the rim at x = 56
        let fall = |me: &PlaceView, keys: u32| fall_after_give_up(grid, &kin, me, 0.0, keys, &[], HOLD, None, body::RECKONING_M, None, |_| false);
        let changed = |f: GaveUpFall| matches!(f, GaveUpFall::Changed(LipGuard::Swapped(_) | LipGuard::Braked(_)));
        let sprint = key::FORWARD | key::SPRINT;
        assert!(changed(fall(&on_the_slab(55.4, toward, 3.5), sprint)), "over the rim");
        assert!(changed(fall(&on_the_slab(55.4, toward, 0.5), sprint)), "from a walk, sprinting on");
        assert_eq!(fall(&on_the_slab(55.4, -toward, 3.5), sprint), GaveUpFall::Up, "away");
        assert_eq!(fall(&on_the_slab(55.6, 0.0, 3.5), key::FORWARD), GaveUpFall::Up, "along");
        assert_eq!(fall(&on_the_slab(52.0, toward, 3.5), sprint), GaveUpFall::Up, "far");
        // The route's way goes down over this rim (its drop from the rim to the slab's foot, the forecast's end, at (56.44, 0, 33.1),
        // no more than a lip's height under the drop's leg there): the fall is the route's. A way that stays on top does not take it.
        let route = |points: &[(f32, f32, f32)]| {
            super::super::path::Route::new(
                points.iter().map(|&(x, y, z)| super::super::path::Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false }).collect(),
            )
        };
        let down = route(&[(55.0, 2.0, 33.0), (56.0, 2.0, 33.0), (56.6, 0.0, 33.0), (60.0, 0.0, 33.0)]);
        let top = route(&[(55.0, 2.0, 33.0), (55.5, 2.0, 30.0)]);
        let at_rim = on_the_slab(55.4, toward, 3.5);
        let by = |r: &super::super::path::Route| {
            fall_after_give_up(grid, &kin, &at_rim, 0.0, sprint, &[], HOLD, None, body::RECKONING_M, None, |end| {
                r.ends_on_way(0, at_rim.feet, end, GAVE_UP_WAY_AHEAD_M, GAVE_UP_WAY_M, mapdata::grid::LIP_DROP_M)
            })
        };
        assert_eq!(by(&down), GaveUpFall::OnTheWay, "the route's way down");
        assert!(changed(by(&top)), "off the route's way");
        // Short 0.25 m legs (8 legs = 2.0 m ahead): still within GAVE_UP_WAY_AHEAD_M (3.0 m), even beyond 3 legs.
        let fine_down = route(&[
            (55.0, 2.0, 33.0),
            (55.25, 2.0, 33.0),
            (55.50, 2.0, 33.0),
            (55.75, 2.0, 33.0),
            (56.0, 2.0, 33.0),
            (56.25, 1.0, 33.0),
            (56.6, 0.0, 33.0),
            (57.0, 0.0, 33.0),
        ]);
        assert_eq!(by(&fine_down), GaveUpFall::OnTheWay, "fine legs within 3 m ahead");
        // Long 10 m leg: checks 3 m ahead of feet, not past it.
        let long = route(&[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0)]);
        assert!(long.ends_on_way(0, Vec3::new(5.0, 0.0, 0.0), Vec3::new(7.5, 0.0, 0.0), GAVE_UP_WAY_AHEAD_M, GAVE_UP_WAY_M, 1.0));
        assert!(!long.ends_on_way(0, Vec3::new(1.0, 0.0, 0.0), Vec3::new(6.0, 0.0, 0.0), GAVE_UP_WAY_AHEAD_M, GAVE_UP_WAY_M, 1.0));
    }

    /// [#2081] A trap on one side, a drop on the other: a body at rest by a 2 m rim, facing it, walks the diagonal toward a known own
    /// trap at its side. Straight on misses the trap but its stop goes over the rim; the own-trap guard takes no replacement the lip
    /// guard's test refuses, so it stops instead.
    #[test]
    fn dodging_an_own_trap_never_steps_off_a_ledge() {
        let world = slab();
        let grid = &world.grid;
        let kin = kin::Kinematics::default();
        let toward = -std::f32::consts::FRAC_PI_2; // facing +x, the rim at x = 56
        let at_rest = |x: f32| PlaceView { velocity: [0.0, 0.0], keys: 0, ..on_the_slab(x, toward, 0.0) };
        let lip_ok = |me: &PlaceView, k: u32| matches!(lip_guard_with(grid, &kin, me, 0.0, k, &[], HOLD, true, None, body::RECKONING_M, None), LipGuard::Clear | LipGuard::Safe);
        // Where the walk straight on goes over and a stop stays up.
        let me = (0..20)
            .map(|k| at_rest(55.0 + 0.05 * k as f32))
            .find(|me| !lip_ok(me, key::FORWARD) && lip_ok(me, 0))
            .expect("a place by the rim where straight on falls");
        let at = body::Estimate::of_view(&me, grid.locate(me.feet, 1.5));
        let stop = body::Stop { kin: &kin, level: 1.0, grid, planned: &[], hold: traps::GUARD_HOLD_TICKS, margin: body::RECKONING_M };
        let path_of = |k: u32| body::stop_path(&at, k, 0.0, &stop);
        let diagonal = key::FORWARD | key::LEFT;
        let touches = |k: u32, t: Vec3| traps::path_touches(&path_of(k), &[t.into()], me.feet);
        // A trap at its side the diagonal runs into, and neither straight on nor a stop does.
        let trap = (-12..=12)
            .flat_map(|dz| (-6..=6).map(move |dx| Vec3::new(me.feet.x + 0.1 * dx as f32, 2.0, me.feet.z + 0.1 * dz as f32)))
            .find(|&t| touches(diagonal, t) && !touches(key::FORWARD, t) && !touches(0, t))
            .expect("a trap the diagonal touches");
        let blind = traps::own_trap_guard(path_of, |_| true, me.feet, me.velocity, me.yaw, 0.0, diagonal, &[trap.into()], false);
        assert_eq!(blind, traps::OwnTrapGuard::Swapped(key::FORWARD), "without the lip test it walks straight on, over the rim");
        let guarded = traps::own_trap_guard(path_of, |k| lip_ok(&me, k), me.feet, me.velocity, me.yaw, 0.0, diagonal, &[trap.into()], false);
        assert_eq!(guarded, traps::OwnTrapGuard::Swapped(0), "with it the body stops, on the slab and off the trap");
    }

    /// [fix-move, owner-16 rows 1-3] The quiet look yields to a route jump whose take-off is within the motor's line-up plus the
    /// way the held gun's aim needs to come down, and to a riser whose top is within the riser gait's sprint reach plus that way;
    /// not to one a little further, nor to a plain walk.
    #[test]
    fn the_quiet_look_yields_to_a_route_jump_or_a_riser_close_ahead() {
        use crate::v026g::bots::reflex::SightsYield;
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let me = PlaceView { velocity: [0.0, 0.0], ..on_the_slab(52.0, -std::f32::consts::FRAC_PI_2, 0.0) };
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        assert_eq!(sights_yield(&bot, &me), None, "no route");
        let way = |x: f32, jump| path::Waypoint { at: Vec3::new(x, 2.0, 33.0), node: 0, jump, low: false };
        let lower = bot.reflex.held_gun().aim_ms as f32 / 1000.0 * RISER_WALK_MPS + RISER_TICK_WALK_M;
        assert!(lower > RISER_TICK_WALK_M, "the gun's aim time counts: {lower}");
        let reach = motor::SPRINT_LINE_UP_FROM_M + lower;
        let jump_at = |take_off: f32| {
            path::Route::new(vec![way(52.0, None), way(take_off, None), way(take_off + 1.0, Some(path::Leap::Ledge))])
        };
        for (take_off, want) in [(52.0 + reach - 0.1, Some(SightsYield::Jump)), (52.0 + reach + 0.1, None)] {
            let route = jump_at(take_off);
            bot.route = Some((route.clone(), route.end()));
            assert_eq!(sights_yield(&bot, &me), want, "take-off {:.2} m on", take_off - 52.0);
        }
        let walk = path::Route::new(vec![way(52.0, None), way(54.0, None), way(60.0, None)]);
        bot.route = Some((walk.clone(), walk.end()));
        assert_eq!(sights_yield(&bot, &me), None, "a plain walk");
        let riser = |x: f32| path::RiserUp {
            top: Vec3::new(x, 3.0, 33.0),
            take_off: Vec3::new(x - 0.4, 2.0, 33.0),
            press: path::RiserPress::Unflown,
        };
        for (top, want) in [(52.0 + RISER_SPRINT_M + lower - 0.05, Some(SightsYield::Riser)), (52.0 + RISER_SPRINT_M + lower + 0.05, None)] {
            bot.route = Some((walk.clone().with_riser(riser(top)), walk.end()));
            assert_eq!(sights_yield(&bot, &me), want, "riser top {:.2} m on", top - 52.0);
        }
    }

    /// [fix-move, owner-16 row 2] At a riser's face a body that may sprint sprints into it; one that may not (here the aim held) is
    /// pressed up by the grid's walking jump when it has one, and with none flown the riser is refused with its top and the
    /// refusal's reason for the log (the route is then planned again without it).
    #[test]
    fn a_riser_with_neither_the_sprint_nor_a_press_is_refused() {
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let me = PlaceView { velocity: [0.0, 0.0], ..on_the_slab(52.0, -std::f32::consts::FRAC_PI_2, 0.0) };
        let top = Vec3::new(52.6, 3.0, 33.0);
        let way = |x: f32| path::Waypoint { at: Vec3::new(x, 2.0, 33.0), node: 0, jump: None, low: false };
        let gait = |press: path::RiserPress, keys: u32| {
            let mut bot = Bot::new(1, 0, 0, None, &tuning);
            let route = path::Route::new(vec![way(52.0), way(56.0)])
                .with_riser(path::RiserUp { top, take_off: Vec3::new(52.2, 2.0, 33.0), press });
            bot.route = Some((route.clone(), route.end()));
            let mut keys = keys;
            let step = riser_gait(&mut bot, &me, &mut keys, 1_000, None, &tuning);
            (step, keys)
        };
        let (step, keys) = gait(path::RiserPress::NoPress, key::FORWARD);
        assert_eq!((step, keys & key::SPRINT), (None, key::SPRINT), "free: sprinted into");
        match gait(path::RiserPress::NoPress, key::FORWARD | key::AIM) {
            (Some(RiserStep::Refused { top: at, line }), keys) => {
                assert_eq!(at, top);
                assert_eq!(keys & key::SPRINT, 0);
                assert!(line.contains("keys 0x80 held") && line.contains("no press flown"), "{line}");
            }
            other => panic!("{other:?}"),
        }
        assert!(
            matches!(gait(path::RiserPress::Unflown, key::FORWARD | key::AIM).0, Some(RiserStep::Press(_))),
            "a walking jump at the face"
        );
    }

    /// [fix-move S284] A body that may sprint sprints into a riser's face; held there for the lift's wait with the top still over
    /// it, the sprint is given up and the riser is played as for a body that may not sprint (here its walking jump at the face, with
    /// the hold as its reason). Off the face the hold starts again; a riser with no press is refused after the same wait.
    #[test]
    fn a_riser_sprint_held_at_its_face_past_the_lift_wait_is_given_up() {
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let toward = -std::f32::consts::FRAC_PI_2; // facing +x
        let me = PlaceView { velocity: [0.0, 0.0], ..on_the_slab(52.0, toward, 0.0) };
        let away = PlaceView { velocity: [0.0, 0.0], ..on_the_slab(51.75, toward, 0.0) };
        let top = Vec3::new(52.6, 3.0, 33.0);
        let way = |x: f32| path::Waypoint { at: Vec3::new(x, 2.0, 33.0), node: 0, jump: None, low: false };
        let bot_at = |press: path::RiserPress| {
            let mut bot = Bot::new(1, 0, 0, None, &tuning);
            let route = path::Route::new(vec![way(50.0), way(56.0)])
                .with_riser(path::RiserUp { top, take_off: Vec3::new(52.2, 2.0, 33.0), press });
            bot.route = Some((route.clone(), route.end()));
            bot
        };
        let tick = |bot: &mut Bot, me: &PlaceView, time: u32| {
            let mut keys = key::FORWARD;
            let step = riser_gait(bot, me, &mut keys, time, None, &tuning);
            (step, keys & key::SPRINT)
        };
        let start = 1_000;
        let mut bot = bot_at(path::RiserPress::Unflown);
        for time in (start..start + RISER_LIFT_WAIT_MS).step_by(50) {
            assert_eq!(tick(&mut bot, &me, time), (None, key::SPRINT), "sprinted into at {time}");
        }
        match tick(&mut bot, &me, start + RISER_LIFT_WAIT_MS) {
            (Some(RiserStep::Press(line)), 0) => assert!(line.contains("the sprint held at its face 1000 ms, not lifted"), "{line}"),
            other => panic!("{other:?}"),
        }
        // Off the face (still within the sprint's reach of the riser), and back: the hold starts again.
        let later = start + RISER_LIFT_WAIT_MS + 50;
        assert_eq!(tick(&mut bot, &away, later), (None, key::SPRINT));
        assert_eq!(tick(&mut bot, &me, later + 50), (None, key::SPRINT), "the hold starts again");
        assert_eq!(bot.riser_face.map(|face| face.held_ms(later + 50)), Some(0));
        // No press flown: refused after the same wait, with the hold as its reason.
        let mut bot = bot_at(path::RiserPress::NoPress);
        for time in (start..start + RISER_LIFT_WAIT_MS).step_by(50) {
            assert_eq!(tick(&mut bot, &me, time), (None, key::SPRINT));
        }
        match tick(&mut bot, &me, start + RISER_LIFT_WAIT_MS) {
            (Some(RiserStep::Refused { top: at, line }), 0) => {
                assert_eq!(at, top);
                assert!(line.contains("not lifted") && line.contains("no press flown"), "{line}");
            }
            other => panic!("{other:?}"),
        }
    }

    /// [#2081] A route over a noticed trap that the own-trap guard holds at rest (the walk on it refused, no other key) past the
    /// longest think gap ends, and the trap is shut for the bot's searches; a route the guard lets walk is kept.
    #[test]
    fn a_route_the_own_trap_guard_holds_at_rest_ends_and_shuts_the_trap() {
        let world = slab();
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let toward = -std::f32::consts::FRAC_PI_2; // facing +x
        let me = PlaceView { velocity: [0.0, 0.0], keys: 0, ..on_the_slab(52.0, toward, 0.0) };
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        let trap = Vec3::new(52.7, 2.0, 33.0);
        bot.features.traps.react.notice_standing(&[trap], &world.grid);
        let way = |x: f32| path::Waypoint { at: Vec3::new(x, 2.0, 33.0), node: 0, jump: None, low: false };
        let route = path::Route::new(vec![way(52.0), way(55.5)]);
        let goal = route.end();
        bot.route = Some((route, goal));
        let start = 1_000;
        let mut now = start;
        while bot.route.is_some() && now < start + 3_000 {
            let keys = traps::guard_own_traps(&mut bot, key::FORWARD, 0.0, &me, &tuning, &world.grid, |_| true, now);
            assert_eq!(keys.map(|k| k & key::FORWARD), Some(0), "the walk onto it is held at {now}");
            now += 50;
        }
        assert!(bot.route.is_none(), "the route ended");
        assert!(now - start > tuning.think.think_ms.1, "only past the longest think gap: {} ms", now - start);
        let shut = bot.features.traps.react.blocked_field();
        assert!(!shut.is_empty() && !shut.open(world.grid.locate(trap, 1.5).unwrap()), "the trap is shut for its searches");
        // Walking away the guard says nothing and the route stands.
        bot.route = Some((path::Route::new(vec![way(52.0), way(50.5)]), Vec3::new(50.5, 2.0, 33.0)));
        for k in 0..20 {
            assert_eq!(traps::guard_own_traps(&mut bot, key::BACK, 0.0, &me, &tuning, &world.grid, |_| true, now + 50 * k), None);
        }
        assert!(bot.route.is_some());
    }

    /// [#2081 a-c] The guard's own-trap discs: a jump's line-up and a press held for its gate walk on the ground and are guarded,
    /// the jump's air is not; a promised trap takes the world's armed trap's place as soon as a world shows it (the bench's batt s2:
    /// the promise lay 0.26 m off the trap); every disc's contact carries the reckoning's margin.
    #[test]
    fn the_own_trap_guard_keeps_line_ups_off_and_reads_the_worlds_trap() {
        let world = slab();
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let toward = -std::f32::consts::FRAC_PI_2; // facing +x
        let me = PlaceView { velocity: [0.0, 0.0], keys: 0, ..on_the_slab(52.0, toward, 0.0) };
        let fresh = || {
            let mut bot = Bot::new(1, 0, 0, None, &tuning);
            bot.features.traps.field = Arc::new(crate::v026g::bots::trap_know::TrapField::round(vec![Vec3::new(53.0, 2.0, 33.0)], &world.grid));
            bot
        };
        let guard = |bot: &mut Bot, keys: u32| traps::guard_own_traps(bot, keys, 0.0, &me, &tuning, &world.grid, |_| true, 1_000);
        // The walk on toward a trap 1.0 m ahead: within contact + the reckoning's margin (0.80 m at a fresh world), refused.
        assert_eq!(guard(&mut fresh(), key::FORWARD).map(|k| k & key::FORWARD), Some(0));
        // A line-up and a held press are guarded as the walk.
        let mut bot = fresh();
        bot.motor.test_line_up();
        assert_eq!(guard(&mut bot, key::FORWARD).map(|k| k & key::FORWARD), Some(0), "a line-up walks on the ground");
        let mut bot = fresh();
        bot.jump_hold = 2;
        assert_eq!(guard(&mut bot, key::FORWARD).map(|k| k & key::FORWARD), Some(0), "a held press too");
        // The press's own tick is left to the route.
        assert_eq!(guard(&mut fresh(), key::FORWARD | key::JUMP), None);
        // A promise 1.6 m ahead that no world shows yet: within contact + both margins (1.51 m) of the stop, refused.
        let mut bot = fresh();
        bot.features.traps.field = Arc::new(crate::v026g::bots::trap_know::TrapField::round(vec![Vec3::new(53.6, 2.0, 33.0)], &world.grid));
        assert_eq!(guard(&mut bot, key::FORWARD).map(|k| k & key::FORWARD), Some(0), "the promise's margin");
        // The world shows it 0.1 m past the promise: its place, without the promise's margin (0.80 m), and the walk stands.
        bot.features.traps.world_armed = Arc::new(vec![Vec3::new(53.7, 2.0, 33.0)]);
        assert_eq!(guard(&mut bot, key::FORWARD), None, "the world's trap 1.7 m ahead");
        // The world shows it 0.6 m nearer: its place is read at once.
        bot.features.traps.world_armed = Arc::new(vec![Vec3::new(53.0, 2.0, 33.0)]);
        assert_eq!(guard(&mut bot, key::FORWARD).map(|k| k & key::FORWARD), Some(0), "the world's trap 1.0 m ahead");
        // The reckoning's margin grows with the world's age: a trap 0.85 m past the stop's reach is clear of a fresh world's
        // (0.80 m) and not of a second-old one's (0.90 m).
        let at = body::Estimate::of_view(&me, world.grid.locate(me.feet, 1.5));
        let stop = body::Stop { kin: &tuning.kin, level: 1.0, grid: &world.grid, planned: &[], hold: traps::GUARD_HOLD_TICKS, margin: body::RECKONING_M };
        let reach = body::stop_path(&at, key::FORWARD, 0.0, &stop).iter().map(|p| p.x).fold(f32::MIN, f32::max);
        bot.features.traps.world_armed = Arc::new(vec![Vec3::new(reach + 0.85, 2.0, 33.0)]);
        bot.features.traps.field = Arc::new(crate::v026g::bots::trap_know::TrapField::round(vec![Vec3::new(reach + 0.85, 2.0, 33.0)], &world.grid));
        assert_eq!(guard(&mut bot, key::FORWARD), None, "a fresh world");
        let old = PlaceView { seen_at: 0, known_at: 1_000, ..me.clone() };
        assert_eq!(
            traps::guard_own_traps(&mut bot, key::FORWARD, 0.0, &old, &tuning, &world.grid, |_| true, 1_000).map(|k| k & key::FORWARD),
            Some(0),
            "a second-old world"
        );
        // A world trap past the promise match is another trap: the promise stands, with its margin.
        bot.features.traps.world_armed = Arc::new(vec![Vec3::new(60.0, 2.0, 33.0)]);
        assert_eq!(guard(&mut bot, key::FORWARD).map(|k| k & key::FORWARD), Some(0));
    }

    /// [#2081 d] A fall onto an own trap below: a body walking off a 2 m rim, the trap on the field under its landing. The guard tests
    /// each forecast leg against the traps of its own floor (the bench's tdm s3: a placer fell onto its own trap 1.5 m down).
    #[test]
    fn the_own_trap_guard_refuses_a_fall_onto_an_own_trap_below() {
        let world = slab();
        let grid = &world.grid;
        let kin = kin::Kinematics::default();
        let toward = -std::f32::consts::FRAC_PI_2; // facing +x, the rim at x = 56
        let me = on_the_slab(55.6, toward, 3.5);
        let at = body::Estimate::of_view(&me, grid.locate(me.feet, 1.5));
        let stop = body::Stop { kin: &kin, level: 1.0, grid, planned: &[], hold: traps::GUARD_HOLD_TICKS, margin: body::RECKONING_M };
        let path = body::stop_path(&at, key::FORWARD, 0.0, &stop);
        let landing = *path.last().unwrap();
        assert!(landing.y < 1.0, "the walk on falls off the rim: {landing:?}");
        let below = Vec3::new(landing.x, 0.0, landing.z);
        assert!(traps::path_touches(&path, &[below.into()], me.feet), "the landing on the trap below");
        let guard = traps::own_trap_guard(|k| body::stop_path(&at, k, 0.0, &stop), |_| true, me.feet, me.velocity, me.yaw, 0.0, key::FORWARD, &[below.into()], false);
        assert_ne!(guard, traps::OwnTrapGuard::Clear);
        // A trap on the field far from the landing is no matter; one under the walk on the slab's own floor is (the start's floor).
        assert!(!traps::path_touches(&path, &[Vec3::new(landing.x, 0.0, landing.z + 3.0).into()], me.feet));
    }

    /// [#2081] The unstick replay's keys pass the own-trap guard: a replay walking a bot onto its own trap is let go, its jump press
    /// left alone.
    #[test]
    fn the_unstick_replay_passes_the_own_trap_guard() {
        let world = slab();
        let tactics = crate::v026g::bots::tactics::Tactics::new(world.clone(), 1.0);
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let toward = -std::f32::consts::FRAC_PI_2; // facing +x
        let me = PlaceView { velocity: [0.0, 0.0], keys: 0, ..on_the_slab(52.0, toward, 0.0) };
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        let trap = Vec3::new(52.8, 2.0, 33.0);
        bot.features.traps.field = Arc::new(crate::v026g::bots::trap_know::TrapField::round(vec![trap], &world.grid));
        assert!(bot.arm_unstick(key::FORWARD, 10, me.feet, super::UnstickKind::Floor));
        let d = unstick_replay(&mut bot, &me, &tactics, &tuning, 1_000).expect("a replay tick");
        assert_eq!(d.keys & key::FORWARD, 0, "the walk onto the trap is let go: {:#x}", d.keys);
        // Away from the trap the replay's keys stand.
        assert!(bot.arm_unstick(key::BACK, 10, me.feet, super::UnstickKind::Floor));
        let d = unstick_replay(&mut bot, &me, &tactics, &tuning, 1_050).expect("a replay tick");
        assert_ne!(d.keys & key::BACK, 0, "{:#x}", d.keys);
        // No trap: the replay as it was.
        bot.features.traps.field = Arc::default();
        assert!(bot.arm_unstick(key::FORWARD, 10, me.feet, super::UnstickKind::Floor));
        let d = unstick_replay(&mut bot, &me, &tactics, &tuning, 1_100).expect("a replay tick");
        assert_ne!(d.keys & key::FORWARD, 0, "{:#x}", d.keys);
    }

    /// [NV1] The ladder's hop along a way behind the body turns the view to it with no key, tick by tick at the bots' turn limits,
    /// and presses FORWARD and the jump on the first tick it faces it; facing it off the ground it waits; with too few ticks for
    /// the turn it presses nothing.
    #[test]
    fn a_hop_turns_to_its_way_and_then_jumps_forward() {
        let world = slab();
        let tactics = crate::v026g::bots::tactics::Tactics::new(world, 1.0);
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let toward = -std::f32::consts::FRAC_PI_2; // facing +x
        let behind = kin::wrap(toward + std::f32::consts::PI * 0.75);
        let mut me = PlaceView { velocity: [0.0, 0.0], keys: 0, ..on_the_slab(53.0, toward, 0.0) };
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        // The turn's budget, as the ladder gives it: the bot's own turn for the angle, half again and two ticks.
        let budget = super::super::stuck::hop_turn_budget(bot.motor.turn_ticks(kin::wrap(behind - toward), super::super::stuck::HOP_FACE_RAD, super::super::stuck::HOP_TURN_CAP_TICKS));
        assert!(budget < super::super::stuck::HOP_TURN_CAP_TICKS, "a 135 deg turn within the cap: {budget}");
        bot.arm_hop(behind, budget, 16, me.feet, super::UnstickKind::Floor);
        let mut turned = 0;
        let jumped = loop {
            let d = unstick_replay(&mut bot, &me, &tactics, &tuning, 1_000 + turned * 50).expect("a hop tick");
            if d.keys != 0 {
                break d;
            }
            assert!(d.turn.0.abs() > 0.0, "a tick of the turn turns");
            me.yaw = kin::wrap(me.yaw + d.turn.0);
            turned += 1;
            assert!(turned <= budget, "turned within its ticks");
        };
        assert!(turned > 1, "a 135 deg turn takes more than a tick: {turned}");
        assert_eq!(jumped.keys & (key::FORWARD | key::JUMP | key::BACK | key::LEFT | key::RIGHT), key::FORWARD | key::JUMP, "{:#x}", jumped.keys);
        assert!(kin::wrap(me.yaw - behind).abs() <= crate::v026g::bots::stuck::HOP_FACE_RAD);
        // Its hold goes on with FORWARD and no jump.
        let next = unstick_replay(&mut bot, &me, &tactics, &tuning, 2_000).expect("the hold");
        assert_eq!(next.keys & (key::FORWARD | key::JUMP), key::FORWARD, "{:#x}", next.keys);
        // Facing its way but off the ground (walked off the spot since the catch): it waits with no key; on the ground, it hops.
        let me = PlaceView { velocity: [0.0, 0.0], keys: 0, ..on_the_slab(53.0, toward, 0.0) };
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        bot.arm_hop(toward, 4, 16, me.feet, super::UnstickKind::Floor);
        bot.footing = motor::Footing::Air;
        let d = unstick_replay(&mut bot, &me, &tactics, &tuning, 2_500).expect("waiting");
        assert_eq!(d.keys, 0, "no press in the air: {:#x}", d.keys);
        bot.footing = motor::Footing::Ground;
        let d = unstick_replay(&mut bot, &me, &tactics, &tuning, 2_550).expect("the hop");
        assert_eq!(d.keys & (key::FORWARD | key::JUMP), key::FORWARD | key::JUMP, "{:#x}", d.keys);
        // Two ticks for the same turn: it turns, then gives up with no key pressed.
        let mut me = PlaceView { velocity: [0.0, 0.0], keys: 0, ..on_the_slab(53.0, toward, 0.0) };
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        bot.arm_hop(behind, 2, 16, me.feet, super::UnstickKind::Floor);
        for k in 0..3 {
            match unstick_replay(&mut bot, &me, &tactics, &tuning, 3_000 + k * 50) {
                Some(d) => {
                    assert_eq!(d.keys, 0, "turning only: {:#x}", d.keys);
                    me.yaw = kin::wrap(me.yaw + d.turn.0);
                }
                None => {
                    assert!(bot.unstick.is_none());
                    return;
                }
            }
        }
        panic!("a turn not done in its ticks presses nothing");
    }

    #[test]
    fn unstick_never_arms_zero_keys_exits_early_on_progress_and_respects_lip_guard() {
        let world = slab();
        let tactics = crate::v026g::bots::tactics::Tactics::new(world, 1.0);
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let toward = -std::f32::consts::FRAC_PI_2; // facing +x, rim at x = 56
        let start_me = PlaceView { velocity: [0.0, 0.0], keys: 0, ..on_the_slab(52.0, toward, 0.0) };
        let mut bot = Bot::new(1, 0, 0, None, &tuning);

        // Zero keys never arm unstick (and clear any stale replay).
        assert!(!bot.arm_unstick(0, 15, start_me.feet, super::UnstickKind::Floor));
        assert!(bot.unstick.is_none());
        assert!(unstick_replay(&mut bot, &start_me, &tactics, &tuning, 1_000).is_none());

        // Exits early once moved > UNSTICK_CLEAR_M (0.6 m) from start.
        assert!(bot.arm_unstick(key::FORWARD, 15, start_me.feet, super::UnstickKind::Floor));
        let moved_me = PlaceView { feet: Vec3::new(52.7, start_me.feet.y, start_me.feet.z), ..start_me.clone() };
        assert!(unstick_replay(&mut bot, &moved_me, &tactics, &tuning, 1_050).is_none());
        assert!(bot.unstick.is_none(), "early exit must clear unstick");

        // Near the rim (x = 55.4 facing +x): Floor unstick walking off the rim is caught by lip_guard and cancelled.
        let rim_me = on_the_slab(55.4, toward, 3.5);
        assert!(bot.arm_unstick(key::FORWARD, 15, rim_me.feet, super::UnstickKind::Floor));
        let d = unstick_replay(&mut bot, &rim_me, &tactics, &tuning, 1_100).expect("guarded tick");
        assert_ne!(d.keys, key::FORWARD, "lip_guard must brake or swap off-rim unstick");
        assert!(bot.unstick.is_none(), "lip_guard intervention must cancel remaining unstick ticks");

        // Intentional LedgeDrop unstick skips lip_guard so trapped-ledge drops still execute.
        assert!(bot.arm_unstick(key::FORWARD, 15, rim_me.feet, super::UnstickKind::LedgeDrop));
        let d = unstick_replay(&mut bot, &rim_me, &tactics, &tuning, 1_150).expect("ledge-drop tick");
        assert_eq!(d.keys, key::FORWARD);
        assert!(bot.unstick.is_some());
    }

    #[test]
    fn bot_new_life_resets_nav_and_lip_state() {
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        let feet = Vec3::new(10.0, 0.0, 10.0);
        bot.lip_watch = LipWatch::GaveUp { feet, keys: key::FORWARD };
        bot.lip_hold.swapped(key::LEFT, 1_000);
        bot.jump_air = JumpAir::Carried { at: 1_000 };
        bot.no_way = Some((feet, 5_000));
        bot.no_way_to.push((feet, 5_000));
        bot.queue_hold = apart::QueueHold::Holding { since: 1_000, abreast: false };
        bot.lane = apart::Lane::Over { side: apart::Side::Left, until: 5_000 };
        assert!(bot.arm_unstick(key::BACK, 10, feet, super::UnstickKind::Floor));

        bot.new_life(0.5, None, Vec3::new(0.0, 0.0, 0.0));
        assert_eq!(bot.lip_watch, LipWatch::default());
        assert_eq!(bot.jump_air, JumpAir::default());
        assert!(matches!(bot.held, Held::Free));
        assert!(bot.no_way.is_none());
        assert!(bot.no_way_to.is_empty());
        assert_eq!(bot.queue_hold, apart::QueueHold::Free);
        assert_eq!(bot.lane, apart::Lane::Centre);
        assert!(bot.unstick.is_none());
    }

    /// [fix-lip] The guard leaves a carried route jump (the carry's keys are the client's, `JumpCarry::hold`); the same walk at the
    /// same rim, not carried, is still held.
    #[test]
    fn the_guard_leaves_a_carried_jump() {
        let world = slab();
        let tactics = crate::v026g::bots::tactics::Tactics::new(world.clone(), 1.0);
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let toward = -std::f32::consts::FRAC_PI_2; // facing +x, the rim at x = 56
        let me = on_the_slab(55.4, toward, 3.5);
        let guarded = |bot: &mut Bot| {
            let mut decision = Decision { keys: key::FORWARD, turn: (0.0, 0.0) };
            guard_keys(bot, &mut decision, &me, &tactics, &tuning, 1_000);
            decision.keys
        };
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        assert!(bot.motor.feel.lip_guard_ticks > 0, "the guard is on");
        assert_ne!(guarded(&mut bot), key::FORWARD, "on the ground the walk over the rim is held");
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        bot.motor.carrying = true;
        assert_eq!(guarded(&mut bot), key::FORWARD, "a carried jump");
    }

    /// [body physics S4b] The guard leaves a line-up walking straight ahead at a rim (its take-off's lip), and judges one walking
    /// there with a side key (a line-up whose view the fight holds elsewhere): held as any walk.
    #[test]
    fn the_guard_leaves_a_straight_line_up_only() {
        let world = slab();
        let tactics = crate::v026g::bots::tactics::Tactics::new(world.clone(), 1.0);
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let me = on_the_slab(55.4, -std::f32::consts::FRAC_PI_2, 3.5);
        let guarded = |bot: &mut Bot, keys: u32| {
            let mut decision = Decision { keys, turn: (0.0, 0.0) };
            guard_keys(bot, &mut decision, &me, &tactics, &tuning, 1_000);
            (decision.keys, bot.bench_guard)
        };
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        bot.motor.test_line_up();
        assert_eq!(guarded(&mut bot, key::FORWARD), (key::FORWARD, 5), "a line-up straight ahead is left");
        // The route's jump off the rim: its take-off at the feet's level.
        let way = |x: f32, y: f32, jump| path::Waypoint { at: Vec3::new(x, y, 33.0), node: 0, jump, low: false };
        let route = path::Route::new(vec![way(52.0, 2.0, None), way(55.9, 2.0, None), way(57.5, 0.0, Some(path::Leap::Ledge))]);
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        bot.route = Some((route.clone(), route.end()));
        bot.motor.test_line_up();
        let (keys, verdict) = guarded(&mut bot, key::FORWARD | key::RIGHT | key::AIM);
        assert!(verdict != 5 && keys & (key::FORWARD | key::RIGHT) != key::FORWARD | key::RIGHT, "a line-up with a side key is judged: {keys:#x} {verdict}");
        // Up on a landing a metre over that take-off, still lining up: left (a brake there walked bodies back off the top).
        let up = PlaceView { feet: me.feet + Vec3::new(0.0, 1.0, 0.0), ..me.clone() };
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        bot.route = Some((route.clone(), route.end()));
        bot.motor.test_line_up();
        let mut decision = Decision { keys: key::FORWARD | key::RIGHT, turn: (0.0, 0.0) };
        guard_keys(&mut bot, &mut decision, &up, &tactics, &tuning, 1_000);
        assert_eq!((decision.keys, bot.bench_guard), (key::FORWARD | key::RIGHT, 5), "up on the landing: left");
    }

    /// [press forecast] The guard leaves a forecast press in its flight (`Motor::press_flight`): the same walk at the same rim, out
    /// of it, is still held.
    #[test]
    fn the_guard_leaves_a_forecast_press_in_its_flight() {
        let world = slab();
        let tactics = crate::v026g::bots::tactics::Tactics::new(world.clone(), 1.0);
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let me = on_the_slab(55.4, -std::f32::consts::FRAC_PI_2, 3.5);
        let guarded = |bot: &mut Bot| {
            let mut decision = Decision { keys: key::FORWARD, turn: (0.0, 0.0) };
            guard_keys(bot, &mut decision, &me, &tactics, &tuning, 1_000);
            decision.keys
        };
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        assert_ne!(guarded(&mut bot), key::FORWARD, "on the ground the walk over the rim is held");
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        bot.motor.test_press_flight();
        assert_eq!(guarded(&mut bot), key::FORWARD, "a forecast press in its flight");
    }

    /// A slab 6 m over the field, deeper than the harmless drop, so no link leaves its rim and no floor of it is a lip:
    /// under the controller edge the guard does not look (the body model holds the body there as at a wall).
    #[test]
    fn a_walk_at_a_rim_with_no_link_is_clear_under_controller_edge() {
        let floor = crate::v026g::bots::body::tests::floor;
        let mut triangles: Vec<mapdata::Triangle> = floor(40.0, 20.0, 70.0, 46.0, 0.0).to_vec();
        triangles.extend(floor(50.0, 30.0, 56.0, 36.0, 6.0));
        let grid = mapdata::WalkGrid::build(&triangles, [40.0, 20.0, 70.0, 46.0], 0.25, mapdata::Body::default())
            .with_open_sides(&triangles, crate::v026g::bots::body::SUPPORT_M);
        let toward = -std::f32::consts::FRAC_PI_2; // facing +x, the rim at x = 56
        let at_rim = PlaceView { feet: Vec3::new(55.4, 6.0, 33.0), ..on_the_slab(55.4, toward, 3.5) };
        let rim = grid.locate(Vec3::new(55.875, 6.0, 33.125), 0.1).unwrap();
        assert!(!grid.is_lip(rim) && !grid.near_lip(rim) && grid.near_open_side(rim), "an open rim, no lip");
        let client = kin::Kinematics::default();
        assert_eq!(lip_guard(&grid, &client, &at_rim, 0.0, key::FORWARD, &[], HOLD), LipGuard::Clear);
    }

    /// A sprint at a rim is stopped before it, never doomed: with the stop forecast's margin at the body's edge (A93), which falls
    /// late, the sprint is safe further on and then braked: 5 m/s on the slab is safe to 54.5 m and braked from 55.3 m (the rim at
    /// 56), with no walk that stays up in between.
    #[test]
    fn a_sprint_at_a_rim_is_stopped_before_it() {
        let world = slab();
        let toward = -std::f32::consts::FRAC_PI_2;
        let keys = key::FORWARD | key::SPRINT;
        let kin = kin::Kinematics::default();
        let mut seen = Vec::new();
        for x in [53.5f32, 54.0, 54.5, 55.0, 55.3, 55.5, 55.7] {
            let me = on_the_slab(x, toward, 5.0);
            let guard = lip_guard(&world.grid, &kin, &me, 0.0, keys, &[], HOLD);
            seen.push((x, guard));
            if let LipGuard::Swapped(k) = guard {
                assert_eq!(k & key::SPRINT, 0, "{x}: {k:#x}");
            }
        }
        assert!(!seen.iter().any(|&(_, guard)| guard == LipGuard::Doomed), "{seen:?}");
        assert!(seen.iter().any(|&(_, guard)| matches!(guard, LipGuard::Braked(_) | LipGuard::Swapped(_))), "{seen:?}");
    }

    /// [`Feel::lip_guard_full`], the key-less tick: a body at a rim that has let go of its keys glides on over it, and only the
    /// full guard asks (and brakes it); it leaves a body that is slow, or far from the rim, alone.
    #[test]
    fn a_glide_over_a_rim_with_no_key_held_is_braked_by_the_full_guard() {
        let world = slab();
        let grid = &world.grid;
        let kin = kin::Kinematics::default();
        let toward = -std::f32::consts::FRAC_PI_2;
        let at_rim = on_the_slab(55.4, toward, 3.5);
        assert_eq!(lip_guard(grid, &kin, &at_rim, 0.0, 0, &[], HOLD), LipGuard::Clear, "as it was: nothing to let go of");
        assert!(matches!(lip_guard_with(grid, &kin, &at_rim, 0.0, 0, &[], HOLD, true, None, body::RECKONING_M, None), LipGuard::Braked(_) | LipGuard::Swapped(_)));
        assert_eq!(lip_guard_with(grid, &kin, &on_the_slab(55.4, toward, 0.2), 0.0, 0, &[], HOLD, true, None, body::RECKONING_M, None), LipGuard::Clear, "no glide");
        assert_eq!(lip_guard_with(grid, &kin, &on_the_slab(52.0, toward, 3.5), 0.0, 0, &[], HOLD, true, None, body::RECKONING_M, None), LipGuard::Clear, "far from the rim");
        // With the keys held it is the same as ever.
        let walk = |full: bool| lip_guard_with(grid, &kin, &at_rim, 0.0, key::FORWARD, &[], HOLD, full, None, body::RECKONING_M, None);
        assert_eq!(walk(true), walk(false));
    }

    /// [`Feel::lip_guard_full`], the floors about the reckoned feet: at the edge of the lip's band the full guard looks where the
    /// old one does not, and never the other way about.
    #[test]
    fn the_full_guard_looks_at_the_floors_about_the_reckoned_feet() {
        let world = slab();
        let grid = &world.grid;
        let kin = kin::Kinematics::default();
        let toward = -std::f32::consts::FRAC_PI_2;
        let (mut wider, mut narrower) = (0, 0);
        for k in 0..60 {
            let me = on_the_slab(50.0 + k as f32 * 0.1, toward, 0.1);
            let old = lip_guard(grid, &kin, &me, 0.0, key::FORWARD, &[], HOLD) != LipGuard::Clear;
            let new = lip_guard_with(grid, &kin, &me, 0.0, key::FORWARD, &[], HOLD, true, None, body::RECKONING_M, None) != LipGuard::Clear;
            wider += usize::from(new && !old);
            narrower += usize::from(old && !new);
        }
        assert_eq!((wider > 0, narrower), (true, 0), "wider {wider} narrower {narrower}");
    }

    /// The stop forecast's margin at the body's edge: a walk along the rim on the slab's last floor (its centre 0.125 m inside the
    /// rim) stays up, the body held by the client's edge, with the full guard and the plain one (the full guard still holds a body
    /// whose side is past the support), and a walk toward the rim is stopped.
    #[test]
    fn a_walk_along_a_rim_is_not_held_with_the_margin_at_the_bodys_edge() {
        let world = slab();
        let grid = &world.grid;
        let body = kin::Kinematics::default();
        let held = |guard: LipGuard| matches!(guard, LipGuard::Swapped(_) | LipGuard::Braked(_) | LipGuard::Doomed);
        let walk = |kin: &kin::Kinematics, x: f32, yaw: f32, full: bool| lip_guard_with(grid, kin, &on_the_slab(x, yaw, 3.5), 0.0, key::FORWARD, &[], HOLD, full, None, body::RECKONING_M, None);
        // Along the rim on its last floor.
        assert_eq!(walk(&body, 55.875, 0.0, true), LipGuard::Safe);
        // Reckoned 0.1 m past the boundary (within the support).
        assert_eq!(walk(&body, 56.1, 0.0, false), LipGuard::Safe);
        // There a reckoning's error further out is past the support (0.225 + 0.3 > `SUPPORT_M`): the full guard holds it still.
        assert!(held(walk(&body, 56.1, 0.0, true)));
        // Toward the rim: stopped.
        let toward = -std::f32::consts::FRAC_PI_2;
        for full in [false, true] {
            assert!(held(walk(&body, 55.4, toward, full)), "{full}");
        }
    }

    /// [`Feel::lip_guard_full`], the give-up is a state with what ends it: kept while the body stays near where it was given up and
    /// holds the same move keys (asked for the glide only), watched again once it has moved or presses other keys.
    #[test]
    fn a_bot_given_up_is_watched_again_when_it_moves_or_changes_its_keys() {
        let (home, keys) = (Vec3::new(10.0, 2.0, 10.0), key::FORWARD);
        let mut watch = LipWatch::default();
        let mut may = LipMay::Keys;
        for k in 0..u32::from(LIP_GIVE_UP / LIP_HELD_SCORE + 1) {
            (watch, may) = watch.after_full(LipGuard::Swapped(0), k * 50, home, keys);
        }
        assert_eq!((watch, may), (LipWatch::GaveUp { feet: home, keys }, LipMay::Glide));
        // Minutes later, still there and still pressing it: still given up (no timer).
        let (kept, may) = watch.after_full(LipGuard::Safe, 600_000, home + Vec3::new(0.2, 0.0, 0.0), keys | key::CROUCH);
        assert_eq!((kept, may), (watch, LipMay::Glide));
        // Moved 0.5 m, or other move keys: watched again, the guard may change keys.
        let (moved, may) = watch.after_full(LipGuard::Safe, 1_000, home + Vec3::new(LIP_RESUME_M, 0.0, 0.0), keys);
        assert_eq!((moved, may), (LipWatch::Watching(0), LipMay::Keys));
        let (turned, may) = watch.after_full(LipGuard::Safe, 1_000, home, key::BACK);
        assert_eq!((turned, may), (LipWatch::Watching(0), LipMay::Keys));
    }

    #[test]
    fn the_guard_gives_a_bot_up_that_it_keeps_stopping() {
        let mut watch = LipWatch::default();
        let mut time = 0;
        let mut may = true;
        // Keys changed tick after tick: given up at the score.
        for _ in 0..(LIP_GIVE_UP / LIP_HELD_SCORE + 1) {
            (watch, may) = watch.after(LipGuard::Swapped(0), time);
            time += 50;
        }
        assert!(!may);
        assert!(matches!(watch, LipWatch::Off(_)));
        // Left alone while it is off, picked up again after.
        assert!(!watch.after(LipGuard::Swapped(0), time).1);
        let LipWatch::Off(until) = watch else { unreachable!() };
        assert_eq!(watch.after(LipGuard::Safe, until).0, LipWatch::Watching(0));
        // A change every other tick adds up too, a change now and then does not.
        let (mut watch, mut tripped) = (LipWatch::default(), false);
        for k in 0..200 {
            let guard = if k % 2 == 0 { LipGuard::Swapped(0) } else { LipGuard::Safe };
            let (next, may) = watch.after(guard, k * 50);
            watch = next;
            tripped |= !may;
        }
        assert!(tripped);
        let (mut watch, mut tripped) = (LipWatch::default(), false);
        for k in 0..200 {
            let guard = if k % 10 == 0 { LipGuard::Swapped(0) } else { LipGuard::Safe };
            let (next, may) = watch.after(guard, k * 50);
            watch = next;
            tripped |= !may;
        }
        assert!(!tripped);
    }

    /// [take.press_on_meet] While the play asks ([`Intent::use_on_meet`]) and the view ray meets the battery's box, USE goes
    /// down on every other tick, let go on the tick between (the client starts a use only on the key's down edge, 0x2D88B1), the
    /// presses counted for the play; none with the view held for a throw, none with the view off the box (no timed press),
    /// none when the play asks for none, none for a carrier, none kept when the tick's keys lost it; a press at another battery
    /// begins anew.
    #[test]
    fn a_take_presses_use_on_every_other_tick_its_view_ray_meets_the_box() {
        use crate::v026g::bots::kin::yaw_of;
        use crate::v026g::bots::plays::collect::UsePresses;
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let mut s = crate::v026g::bots::plays::tests::Scenario::field(crate::v026g::bots::view::Mode::Batteries);
        let at = Vec3::new(25.0, 0.0, 12.0);
        let me = s.bot(0, 0, Vec3::new(26.0, 0.0, 12.0));
        me.keys = 0;
        for _ in 0..4 {
            let eye = me.eye();
            me.yaw = yaw_of([at.x - eye.x, at.z - eye.z]);
            me.pitch = (at.y - eye.y).atan2(eye.distance_xz(at));
        }
        let me = s.view.places[0].clone();
        let asks = Intent::stay().looking(Look::Use(at)).pressing_use_on_meet(at);
        // Six ticks of 50 ms, each tick's keys sent as the next tick's `sent_keys`.
        let run = |bot: &mut Bot, me: &PlaceView, intent: &Intent, using: bool, from: u32| -> Vec<bool> {
            (0..6)
                .map(|tick| {
                    let time = from + tick * 50;
                    let at = press_on_meet(bot, me, me.eye(), intent, using, &s.tactics, time);
                    let keys = std::mem::take(&mut bot.press);
                    keep_use_press(bot, me, me.eye(), at, keys, time);
                    bot.sent_keys = keys;
                    bot.sent_keys & key::USE != 0
                })
                .collect()
        };
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        assert_eq!(run(&mut bot, &me, &asks, true, 1_000), [true, false, true, false, true, false]);
        assert_eq!(bot.use_pressed, Some(UsePresses { at, first: 1_000, last: 1_200, count: 3 }));
        // The view held for a throw: no press.
        assert_eq!(run(&mut bot, &me, &asks, false, 2_000), [false; 6]);
        // The view off the box: no press, however long.
        let away = PlaceView { yaw: me.yaw + std::f32::consts::PI, ..me.clone() };
        assert_eq!(run(&mut bot, &away, &asks, true, 3_000), [false; 6]);
        // The play asks for none: no press.
        assert_eq!(run(&mut bot, &me, &Intent::stay().looking(Look::Use(at)), true, 4_000), [false; 6]);
        assert_eq!(bot.use_pressed.map(|p| p.count), Some(3));
        // Another battery: its presses begin anew.
        let other = Intent::stay().looking(Look::Use(at)).pressing_use_on_meet(at + Vec3::new(0.0, 0.0, 0.05));
        let mut fresh = Bot::new(1, 0, 0, None, &tuning);
        fresh.use_pressed = bot.use_pressed;
        assert!(run(&mut fresh, &me, &other, true, 5_000)[0]);
        assert_eq!(fresh.use_pressed.map(|p| (p.first, p.count)), Some((5_000, 3)));
        // A carrier: no press (and no ray).
        let carrier = PlaceView { carrying: Some(0), ..me.clone() };
        assert_eq!(run(&mut fresh, &carrier, &asks, true, 6_000), [false; 6]);
        // A press the tick's keys lost (the escape's strip) is not kept as one.
        let mut stripped = Bot::new(1, 0, 0, None, &tuning);
        let pressed = press_on_meet(&mut stripped, &me, me.eye(), &asks, true, &s.tactics, 7_000);
        assert_eq!(pressed, Some(at));
        keep_use_press(&mut stripped, &me, me.eye(), pressed, 0, 7_000);
        assert_eq!(stripped.use_pressed, None);
    }

    #[test]
    fn a_use_takes_the_view_when_in_reach_and_the_reflex_holds_none_for_a_grenade() {
        let eye = super::view::still_eye(Vec3::ZERO, false);
        let look = |at| Intent { look: Look::Use(at), ..Intent::stay() };
        let near = Vec3::new(0.0, 0.5, 1.0);
        let far = Vec3::new(0.0, 0.5, USE_LOOK_M + 1.0);
        assert!(Gates::using(&look(near), eye, false));
        assert!(!Gates::using(&look(near), eye, true));
        assert!(!Gates::using(&look(far), eye, false));
        assert!(!Gates::using(&Intent::stay(), eye, false));
    }

    #[test]
    fn a_zone_way_out_is_wanted_with_no_goal_and_a_play_that_does_not_stand_there_on_purpose() {
        let goal = Some(Vec3::new(1.0, 0.0, 2.0));
        assert!(Gates::wants_zone_way_out(&intent(true, false, false), None));
        assert!(!Gates::wants_zone_way_out(&intent(true, false, false), goal));
        assert!(!Gates::wants_zone_way_out(&intent(true, false, true), None));
        assert!(!Gates::wants_zone_way_out(&intent(true, false, true), goal));
    }

    #[test]
    fn a_body_in_a_hurting_zone_runs_unless_already_escaping_or_reflex_maneuvers_legs() {
        assert!(Gates::runs_out(Pace::Walk, true, true));
        assert!(Gates::runs_out(Pace::Cruise, true, true));
        assert!(Gates::runs_out(Pace::Arrive, true, true));
        assert!(Gates::runs_out(Pace::Run, true, true));
        assert!(Gates::runs_out(Pace::Sneak, true, true), "sneaking in a hurting zone must stand and run out");
        assert!(!Gates::runs_out(Pace::Escape(EscapeWhy::Grenade), true, true));
        assert!(!Gates::runs_out(Pace::Escape(EscapeWhy::Zone), true, true));
        assert!(!Gates::runs_out(Pace::Walk, false, true));
        assert!(!Gates::runs_out(Pace::Walk, true, false));
    }

    /// Fix 3: `Gates::keeps_zone_take_stance` preserves crouch and walk pace on `zone_ok` take stands
    /// (`Go::Stay` or crouched `Look::Use`), while upright transit and all non-`zone_ok` intents
    /// still run out of hurting zones.
    #[test]
    fn zone_ok_take_stance_is_preserved_while_non_zone_ok_and_transit_still_run_out() {
        let bat = Vec3::new(20.0, 0.0, 20.0);
        let stay_crouched = Intent::stay().crouched().looking(Look::Use(bat)).zone_ok();
        let stay_upright = Intent::stay().looking(Look::Use(bat)).zone_ok();
        let close_crouched = Intent::to(bat, Pace::Walk).crouched().looking(Look::Use(bat)).zone_ok();
        let upright_transit = Intent::to(bat, Pace::Run).looking(Look::Use(bat)).zone_ok();
        let non_zone_ok_stay = Intent::stay().crouched().looking(Look::Use(bat));
        let non_zone_ok_walk = Intent::to(bat, Pace::Walk).crouched().looking(Look::Use(bat));

        assert!(Gates::keeps_zone_take_stance(&stay_crouched));
        assert!(Gates::keeps_zone_take_stance(&stay_upright));
        assert!(Gates::keeps_zone_take_stance(&close_crouched));
        assert!(!Gates::keeps_zone_take_stance(&upright_transit), "upright transit across a zone still runs out");
        assert!(!Gates::keeps_zone_take_stance(&non_zone_ok_stay), "non-zone_ok standing crouched still runs out");
        assert!(!Gates::keeps_zone_take_stance(&non_zone_ok_walk), "non-zone_ok walking crouched still runs out");
    }

    #[test]
    fn a_straight_walk_gives_way_to_a_zone_way_out() {
        assert!(Gates::straight(true, false));
        assert!(!Gates::straight(true, true));
        assert!(!Gates::straight(false, false));
        assert!(!Gates::straight(false, true));
    }

    #[test]
    fn only_a_goal_within_nothing_is_an_exact_spot() {
        let at = Vec3::new(3.0, 0.0, 4.0);
        let go = |within_m| Intent { go: Go::To { at, within_m }, ..Intent::stay() };
        assert_eq!(Gates::exact_spot(&go(0.0)), Some(at));
        assert_eq!(Gates::exact_spot(&go(0.5)), None);
        assert_eq!(Gates::exact_spot(&Intent::stay()), None);
    }

    /// [NAV-4] Intents with `0 < within_m < feel.arrive_m` tighten `Motor::exact_end` to match `Arrival::of`
    /// (floored at `TIGHT_ARRIVE_MIN_M`), eliminating age-0 `Walked::Arrived` churn while preserving exact-spot radii.
    #[test]
    fn tighter_within_m_syncs_exact_end_with_arrival_of() {
        let at = Vec3::new(5.0, 0.0, 0.0);
        let arrive_m = motor::ARRIVE_M;
        let go = |within_m, exact_arrive_m| Intent { go: Go::To { at, within_m }, exact_arrive_m, ..Intent::stay() };
        assert_eq!(exact_end_radius(&go(0.25, None), at, arrive_m), Some(0.25));
        assert_eq!(exact_end_radius(&go(0.3, None), at, arrive_m), Some(0.3));
        assert_eq!(exact_end_radius(&go(0.05, None), at, arrive_m), Some(TIGHT_ARRIVE_MIN_M));
        assert_eq!(exact_end_radius(&go(0.0, Some(0.1)), at, arrive_m), Some(0.1));
        assert_eq!(exact_end_radius(&go(0.0, None), at, arrive_m), Some(arrive_m));
        assert_eq!(exact_end_radius(&go(0.8, None), at, arrive_m), None);
        assert_eq!(exact_end_radius(&go(0.25, None), Vec3::new(9.0, 0.0, 0.0), arrive_m), None);

        // Motor::walk agrees with Arrival::of when exact_end is set from exact_end_radius.
        let p = |x: f32| path::Waypoint { at: Vec3::new(x, 0.0, 0.0), node: 0, jump: None, low: false };
        let mut rng = crate::v026g::bots::rng::Rng::new(7);
        let mut motor = motor::Motor::new(motor::Feel::default(), &mut rng);
        motor.exact_end = exact_end_radius(&go(0.3, None), at, motor.feel.arrive_m);
        let pose = |x: f32| motor::Pose { feet: Vec3::new(x, 0.0, 0.0), yaw: kin::yaw_of([1.0, 0.0]), ..Default::default() };
        assert_eq!(motor.walk(&mut path::Route::new(vec![p(0.0), p(5.0)]), &pose(4.55), 5.0, |_| true).1, motor::Walked::OnTheWay);
        assert_eq!(motor.walk(&mut path::Route::new(vec![p(0.0), p(5.0)]), &pose(4.75), 5.0, |_| true).1, motor::Walked::Arrived);
    }

    /// [NAV-4] When `from == to` (`there == true`) on a walkable floor while `feet.distance_xz(at) > within_m`,
    /// `drive_tick_inner` micro-steps via `Motor::step_to` instead of setting `bot.no_way` and standing idle.
    #[test]
    fn same_floor_goal_micro_steps_via_step_to_instead_of_no_way() {
        let world = slab();
        let tactics = crate::v026g::bots::tactics::Tactics::new(world.clone(), 1.0);
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        // Locate a reachable ground floor node and pick two points inside the same cell > 0.25 m apart.
        let cell = world.grid.locate(Vec3::new(30.125, 0.0, 30.125), 1.5).expect("ground floor");
        let center = world.grid.position(cell);
        let feet = Vec3::new(center.x - 0.11, center.y, center.z - 0.11);
        let goal = Vec3::new(center.x + 0.11, center.y, center.z + 0.11);
        assert_eq!(world.grid.locate(feet, 1.5), Some(cell));
        assert_eq!(path::goal_floor(&world.grid, goal), Some(cell));
        assert!(feet.distance_xz(goal) > 0.25, "dist={}", feet.distance_xz(goal));

        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        bot.intent = Intent { go: Go::To { at: goal, within_m: 0.20 }, pace: Pace::Walk, fire: false, ..Intent::stay() };
        let me = PlaceView { feet, yaw: kin::yaw_of([1.0, 0.0]), velocity: [0.0, 0.0], ..on_the_slab(feet.x, kin::yaw_of([1.0, 0.0]), 0.0) };
        let view = MatchView {
            clock: 1_000,
            mode: super::view::Mode::Batteries,
            time_left_s: 600.0,
            total_s: 600.0,
            points: [0, 0],
            places: vec![me.clone()],
            batteries: Vec::new(),
            marks: Vec::new(),
            containers: Vec::new(),
            sounds: Vec::new(),
            deaths: Vec::new(),
            world_time: 1_000,
            can_respawn: [true, true],
            next_battery: None,
            grenades: Vec::new(),
            smoke: super::smoke::Clouds::default(),
        };
        let mut searching = Searching::default();
        searching.new_poll(10_000, [1, 0]);
        let mut press = body::PressMatch::default();
        let mut lanes = lane_draw::TeamLanes::default();
        let mut route_prog = RouteProgressCache::default();
        let decision = drive_tick_inner(
            &mut bot,
            &me,
            &view,
            &tactics,
            &tuning,
            1_000,
            &mut searching,
            &mut press,
            &mut lanes,
            &threat::Picture::default(),
            &mut route_prog,
        );
        assert_eq!(bot.no_way, None, "same-floor clear goal must not set bot.no_way");
        assert_ne!(decision.keys & (key::FORWARD | key::BACK | key::LEFT | key::RIGHT), 0, "must micro-step toward goal: {:#x}", decision.keys);

        // Off-grid goal (no floor under goal): must NOT micro-step.
        let off_grid = Vec3::new(-5.0, center.y, -5.0);
        let off_intent = Intent { go: Go::To { at: off_grid, within_m: 0.20 }, ..Intent::stay() };
        assert_eq!(can_there_step(&off_intent, off_grid, feet, motor::ARRIVE_M, &tactics, 1_000, None), None);
    }

    /// [NAV-7] A `Flown(Cap)` riser pinned at its face after `RISER_LIFT_WAIT_MS` (or non-sprinting with
    /// `before <= 0.1 && along < 0.5`) emits `RiserStep::Refused` instead of returning `None` forever.
    #[test]
    fn a_riser_flown_cap_pinned_at_face_is_refused() {
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let toward = -std::f32::consts::FRAC_PI_2; // facing +x
        let top = Vec3::new(52.6, 3.0, 33.0);
        let take_off = Vec3::new(52.2, 2.0, 33.0);
        let cap_press = path::RiserPress::Flown(path::Leap::Gap(path::GapPress {
            lead: mapdata::PressLead::from_metres(0.5),
            walk: path::WalkPress::Cap,
            share: mapdata::Share::FULL,
            aim: path::PressAim::STRAIGHT,
            way: None,
        }));
        let way = |x: f32| path::Waypoint { at: Vec3::new(x, 2.0, 33.0), node: 0, jump: None, low: false };
        let make_bot = || {
            let mut bot = Bot::new(1, 0, 0, None, &tuning);
            let route = path::Route::new(vec![way(50.0), way(56.0)])
                .with_riser(path::RiserUp { top, take_off, press: cap_press });
            bot.route = Some((route.clone(), route.end()));
            bot
        };
        // Pinned right at the face (before = 0.0, along = 0.0) past RISER_LIFT_WAIT_MS: refused.
        let pinned_me = PlaceView { feet: take_off, velocity: [0.0, 0.0], ..on_the_slab(take_off.x, toward, 0.0) };
        let mut bot = make_bot();
        let start = 1_000;
        for time in (start..start + RISER_LIFT_WAIT_MS).step_by(50) {
            let mut keys = key::FORWARD;
            assert_eq!(riser_gait(&mut bot, &pinned_me, &mut keys, time, None, &tuning), None);
            assert_ne!(keys & key::SPRINT, 0);
        }
        let mut keys = key::FORWARD;
        match riser_gait(&mut bot, &pinned_me, &mut keys, start + RISER_LIFT_WAIT_MS, None, &tuning) {
            Some(RiserStep::Refused { top: at, .. }) => assert_eq!(at, top),
            other => panic!("expected RiserStep::Refused after lift wait, got {other:?}"),
        }
        assert_eq!(bot.riser_face, None);

        // Non-sprinting (aim held) and pinned at face (before = 0.05, along = 0.0): refused immediately.
        let mut bot = make_bot();
        let near_face = PlaceView { feet: Vec3::new(take_off.x - 0.05, take_off.y, take_off.z), velocity: [0.0, 0.0], ..pinned_me };
        let mut keys = key::FORWARD | key::AIM;
        assert!(matches!(riser_gait(&mut bot, &near_face, &mut keys, start, None, &tuning), Some(RiserStep::Refused { top: at, .. }) if at == top));
    }

    /// Standable floor with `key::CROUCH` at a riser clears crouch and sprints over the riser;
    /// crouch-only floor (`!can_stand`) stays crouched and refuses.
    #[test]
    fn riser_gait_clears_crouch_on_standable_floor() {
        let tri = |a, b, c| mapdata::Triangle { v: [a, b, c], walker: mapdata::WalkerBehaviour::BySlope };
        // Ground slab across x in [0, 10], z in [0, 10], y = 0; low ceiling slab at y = 1.4 over x in [5, 10]
        // (stand height is ~1.8 m, crouch height is ~1.1 m -> x < 5 standable, x > 5 crouch-only).
        let triangles = [
            tri(Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 10.0)),
            tri(Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 10.0), Vec3::new(0.0, 0.0, 10.0)),
            tri(Vec3::new(5.0, 1.4, 0.0), Vec3::new(10.0, 1.4, 10.0), Vec3::new(10.0, 1.4, 0.0)),
            tri(Vec3::new(5.0, 1.4, 0.0), Vec3::new(5.0, 1.4, 10.0), Vec3::new(10.0, 1.4, 10.0)),
        ];
        let grid = mapdata::WalkGrid::build(&triangles, [0.0, 0.0, 10.0, 10.0], 0.5, mapdata::Body::default());
        let stand_node = grid.locate(Vec3::new(2.25, 0.0, 5.25), 0.5).expect("standable node");
        let low_node = grid.locate(Vec3::new(7.75, 0.0, 5.25), 0.5).expect("low-ceiling node");
        assert!(grid.can_stand(stand_node), "open floor must be standable");
        assert!(!grid.can_stand(low_node), "under low ceiling must be crouch-only");

        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let toward = -std::f32::consts::FRAC_PI_2;
        let run_case = |node: mapdata::NodeId| {
            let feet = grid.position(node);
            let top = Vec3::new(feet.x + 0.6, feet.y + 0.8, feet.z);
            let way = |x: f32| path::Waypoint { at: Vec3::new(x, feet.y, feet.z), node, jump: None, low: false };
            let mut bot = Bot::new(1, 0, 0, None, &tuning);
            let route = path::Route::new(vec![way(feet.x), way(feet.x + 4.0)])
                .with_riser(path::RiserUp { top, take_off: feet, press: path::RiserPress::NoPress });
            bot.route = Some((route.clone(), route.end()));
            let me = PlaceView { feet, velocity: [0.0, 0.0], ..on_the_slab(feet.x, toward, 0.0) };
            let mut keys = key::FORWARD | key::CROUCH;
            let step = riser_gait(&mut bot, &me, &mut keys, 1_000, Some(&grid), &tuning);
            (step, keys, top)
        };

        // Standable floor: crouch cleared and sprint set.
        let (step, keys, _) = run_case(stand_node);
        assert_eq!(step, None, "standable floor clears crouch and sprints over riser");
        assert_eq!(keys & key::CROUCH, 0, "CROUCH must be cleared");
        assert_ne!(keys & key::SPRINT, 0, "SPRINT must be set");

        // Crouch-only floor: crouch kept and riser refused.
        let (step, keys, top) = run_case(low_node);
        assert!(matches!(step, Some(RiserStep::Refused { top: at, .. }) if at == top), "crouch-only floor still refuses: {step:?}");
        assert_ne!(keys & key::CROUCH, 0, "CROUCH must remain held under low ceiling");
        assert_eq!(keys & key::SPRINT, 0, "must not sprint under low ceiling");
    }

    /// Repeated in-place `relaid_leg` on the same leg within 5 s refuses the relay so the caller cuts/ends and
    /// replans, without shutting Walk links in `walk_shuts`; relays on a different leg or after > 5 s are still allowed.
    #[test]
    fn repeated_relaid_leg_refuses_without_shutting_walk_shuts() {
        let from = Vec3::new(4.25, 0.0, 5.25);
        let to = Vec3::new(4.75, 0.0, 5.25);
        let from_wp = path::Waypoint { at: from, node: 1, jump: None, low: false };
        let next_wp = path::Waypoint { at: to, node: 2, jump: None, low: false };
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        let route = path::Route::new(vec![from_wp, next_wp]);
        bot.route = Some((route.clone(), route.end()));

        // First relay: accepted and recorded.
        assert!(apply_leg_relay(&mut bot, from, from, to, true, Some(route.clone()), 10_000));
        assert!(bot.stuck.shut_walks(10_000).is_none());

        // Repeat within 5 s on the same leg (within 2 m): refused without shutting Walk links.
        assert!(!apply_leg_relay(
            &mut bot,
            from,
            from + Vec3::new(0.5, 0.0, 0.0),
            to + Vec3::new(0.0, 0.0, 0.5),
            true,
            Some(route.clone()),
            13_000,
        ));
        assert!(bot.stuck.shut_walks(13_000).is_none(), "must not shut Walk links on repeat relay");
        assert!(bot.stuck.tell_failed_links().is_empty());

        // Different leg (> 2 m away) within 5 s: allowed.
        let other_from = Vec3::new(14.0, 0.0, 5.25);
        let other_to = Vec3::new(15.0, 0.0, 5.25);
        assert!(apply_leg_relay(&mut bot, other_from, other_from, other_to, false, Some(route.clone()), 14_000));

        // Same leg after > 5 s: allowed again.
        assert!(apply_leg_relay(&mut bot, other_from, other_from, other_to, true, Some(route), 19_500));
    }

    /// [NAV-7] `goal_is_on_landing` matches goals on the refused landing/riser top and rejects far or vertically off goals.
    #[test]
    fn goal_on_landing_guard_matches_only_goals_on_that_landing() {
        let landing = Vec3::new(10.0, 2.0, 10.0);
        assert!(goal_is_on_landing(landing, Vec3::new(10.2, 2.1, 10.0)));
        assert!(!goal_is_on_landing(landing, Vec3::new(15.0, 2.0, 10.0)));
        assert!(!goal_is_on_landing(landing, Vec3::new(10.0, 5.0, 10.0)));
    }

    /// [sprint link] The bug: a play sneaking (or walking, or crouched) toward a goal whose last leg is a sprint ledge had its own
    /// pace read as a blocked sprint, and the motor refused the link at its take-off on every tick (the lattice bench's level_03
    /// TDM seed 7, a Cut bot 52 s at its spot's foot). Within the sprint's line-up of such a link the play's slow pace and
    /// crouch give way to a run, and nothing blocks the sprint; out of it, or for a link a walk gets up, the play's pace stands.
    #[test]
    fn a_plays_slow_pace_gives_way_to_a_sprint_link_ahead() {
        use super::path::{Leap, Route, Waypoint};
        let route = |leap: Leap| {
            let p = |x: f32, y: f32, jump: Option<Leap>| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump, low: false };
            Route::new(vec![p(0.0, 0.0, None), p(6.0, 0.0, None), p(7.0, 1.6, Some(leap))])
        };
        let ledge = route(Leap::SprintLedge);
        // A plain ledge 1.6 m up is over the standing jump too: only a sprint gets up it.
        assert!(route(Leap::Ledge).sprint_link_within(2.0, motor::SPRINT_LINE_UP_FROM_M).is_some());
        let walked = {
            let p = |x: f32, y: f32, jump: Option<Leap>| Waypoint { at: Vec3::new(x, y, 0.0), node: 0, jump, low: false };
            Route::new(vec![p(0.0, 0.0, None), p(6.0, 0.0, None), p(7.0, 0.9, Some(Leap::Ledge))])
        };
        let sneak = Intent { pace: Pace::Sneak, ..Intent::stay() };
        let walk = Intent { pace: Pace::Walk, crouch: true, ..Intent::stay() };
        // The take-off is 6 m along: out of the line-up from the start, in it 2 m on.
        assert_eq!(ledge.sprint_link_within(0.0, motor::SPRINT_LINE_UP_FROM_M), None);
        assert_eq!(ledge.sprint_link_within(2.0, motor::SPRINT_LINE_UP_FROM_M), Some(Vec3::new(7.0, 1.6, 0.0)), "its landing");
        assert_eq!(walked.sprint_link_within(2.0, motor::SPRINT_LINE_UP_FROM_M), None);
        for intent in [sneak, walk] {
            assert_eq!(tick_sprint_block(false, false, 0, &intent, false), Some(motor::SprintBlock::Busy), "the bug: the play's pace blocks");
            let paced = sprint_link_pace(intent, ledge.sprint_link_within(2.0, motor::SPRINT_LINE_UP_FROM_M).is_some());
            assert!(paced.pace == Pace::Run && !paced.crouch);
            assert_eq!(tick_sprint_block(false, false, 0, &paced, false), None);
            // The client's blocks and the tight walk stay.
            assert_eq!(tick_sprint_block(false, false, key::AIM, &paced, false), Some(motor::SprintBlock::Aiming));
            assert_eq!(tick_sprint_block(false, false, 0, &paced, true), Some(motor::SprintBlock::Busy));
            // No sprint link ahead: the play's pace stands.
            assert_eq!(sprint_link_pace(intent, walked.sprint_link_within(2.0, motor::SPRINT_LINE_UP_FROM_M).is_some()), intent);
        }
    }

    #[test]
    fn tick_sprint_block_syncs_same_tick_sprint_strips_into_pose() {
        let run = Intent { pace: Pace::Run, ..Intent::stay() };
        let walk = Intent { pace: Pace::Walk, ..Intent::stay() };
        let sneak = Intent { pace: Pace::Sneak, ..Intent::stay() };
        let crouch = Intent { crouch: true, pace: Pace::Run, ..Intent::stay() };

        assert_eq!(tick_sprint_block(false, false, 0, &run, false), None);
        assert_eq!(tick_sprint_block(false, false, key::AIM, &run, false), Some(motor::SprintBlock::Aiming));
        assert_eq!(tick_sprint_block(false, false, key::RELOAD, &run, false), Some(motor::SprintBlock::Reloading));
        assert_eq!(tick_sprint_block(true, false, 0, &run, false), Some(motor::SprintBlock::Busy));
        // Firing suppressed by `using` does not strip sprint on this tick.
        assert_eq!(tick_sprint_block(true, true, 0, &run, false), None);
        assert_eq!(tick_sprint_block(false, false, key::GRENADE, &run, false), Some(motor::SprintBlock::Busy));
        assert_eq!(tick_sprint_block(false, false, key::CROUCH, &run, false), Some(motor::SprintBlock::Busy));
        assert_eq!(tick_sprint_block(false, false, 0, &crouch, false), Some(motor::SprintBlock::Busy));
        assert_eq!(tick_sprint_block(false, false, 0, &walk, false), Some(motor::SprintBlock::Busy));
        assert_eq!(tick_sprint_block(false, false, 0, &sneak, false), Some(motor::SprintBlock::Busy));
        assert_eq!(tick_sprint_block(false, false, 0, &run, true), Some(motor::SprintBlock::Busy));
    }

    #[test]
    fn calm_sprint_walk_gate_keeps_sprint_while_motor_keeps_sprint() {
        let walk_gate = pace::Gate::Walk(pace::Walk::Hold);

        // Normal cruise walk under Gate::Walk strips SPRINT.
        let mut keys = key::FORWARD | key::SPRINT;
        let stripped = apply_calm_sprint_gate(&mut keys, walk_gate, false);
        assert!(stripped, "Gate::Walk without keeps_sprint strips SPRINT");
        assert_eq!(keys, key::FORWARD);

        // Lined sprint jump (`motor.keeps_sprint() == true`) preserves SPRINT under Gate::Walk.
        let mut lined_keys = key::FORWARD | key::SPRINT | key::JUMP;
        let stripped = apply_calm_sprint_gate(&mut lined_keys, walk_gate, true);
        assert!(!stripped, "Gate::Walk must not strip SPRINT while motor.keeps_sprint() is true");
        assert_eq!(lined_keys, key::FORWARD | key::SPRINT | key::JUMP);

        // Gate::Run leaves SPRINT untouched regardless.
        let mut run_keys = key::FORWARD | key::SPRINT;
        assert!(!apply_calm_sprint_gate(&mut run_keys, pace::Gate::Run, false));
        assert_eq!(run_keys, key::FORWARD | key::SPRINT);
    }

    #[test]
    fn own_trap_refusal_sets_short_per_bot_backoff_instead_of_500ms_spin() {
        let world = slab();
        let tactics = crate::v026g::bots::tactics::Tactics::new(world.clone(), 1.0);
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let feet = Vec3::new(52.125, 2.0, 33.125);
        let goal = Vec3::new(56.0, 2.0, 33.125);
        let now = 10_000;

        // Non-objective play (Crossfire), route fails FALLBACK_REACH_M (`keeps_contact == false`):
        // backs off OWN_TRAP_NO_WAY_MS (not 500 ms), marks per-bot unreachable, never poisons team `no_way_to`.
        let mut bot = Bot::new(1, 8, 0, None, &tuning);
        bot.assignment = Some(super::team::Assignment {
            kind: plays::PlayKind::Crossfire,
            target: plays::TargetRef::None,
            slot: None,
            score: 1.0,
            since: 1_000,
            reason: "test",
        });
        let me = PlaceView { feet, ..on_the_slab(feet.x, 0.0, 0.0) };
        let (route, refused) = apply_own_trap_checked(
            &mut bot,
            &me,
            &tactics,
            goal,
            false,
            traps::OwnTrapRoute::Refused { keeps_contact: false },
            now,
        );
        assert!(route.is_none());
        assert!(refused);
        assert_eq!(bot.no_way, Some((goal, now + traps::OWN_TRAP_NO_WAY_MS)));
        assert!(bot.no_way_to.is_empty(), "must not poison team-wide no_way_to");
        assert!(bot.unreachable.holds(goal, now + 500), "per-bot unreachable holds during backoff");
        assert_eq!(bot.unreachable.until(goal, now), Some(now + traps::OWN_TRAP_NO_WAY_MS));

        // Route still clears contact (`keeps_contact == true`): backs off REFUSED_HOLD_MS without marking unreachable.
        let mut contact_bot = Bot::new(1, 9, 0, None, &tuning);
        let (route, refused) = apply_own_trap_checked(
            &mut contact_bot,
            &me,
            &tactics,
            goal,
            false,
            traps::OwnTrapRoute::Refused { keeps_contact: true },
            now,
        );
        assert!(route.is_none());
        assert!(refused);
        assert_eq!(contact_bot.no_way, Some((goal, now + traps::REFUSED_HOLD_MS)));
        assert!(contact_bot.unreachable.is_empty(), "contact-clear route waits for REFUSED_HOLD_MS");

        // Objective / Collect / Carrier: backs off OWN_TRAP_NO_WAY_MS to stop replan spin,
        // but never records unreachable or team-wide no_way_to.
        let mut carrier_bot = Bot::new(1, 10, 0, None, &tuning);
        carrier_bot.assignment = Some(super::team::Assignment {
            kind: plays::PlayKind::Collect,
            target: plays::TargetRef::Battery(1),
            slot: None,
            score: 1.0,
            since: 1_000,
            reason: "test",
        });
        let carrier_me = PlaceView { carrying: Some(1), ..me };
        let (route, refused) = apply_own_trap_checked(
            &mut carrier_bot,
            &carrier_me,
            &tactics,
            goal,
            true,
            traps::OwnTrapRoute::Refused { keeps_contact: false },
            now,
        );
        assert!(route.is_none());
        assert!(refused);
        assert_eq!(carrier_bot.no_way, Some((goal, now + traps::OWN_TRAP_NO_WAY_MS)));
        assert!(carrier_bot.no_way_to.is_empty());
        assert!(carrier_bot.unreachable.is_empty(), "never mark Collect/Carrier goals unreachable");
    }

    #[test]
    fn stationary_gave_up_breaks_glide_brake_loop_while_moving_gave_up_still_brakes_glide() {
        let world = slab();
        let tactics = crate::v026g::bots::tactics::Tactics::new(world.clone(), 1.0);
        let tuning = crate::v026g::bots::tuning::Tuning::default();
        let toward = -std::f32::consts::FRAC_PI_2;
        let me = on_the_slab(55.4, toward, 3.5);
        let feet = me.feet;
        let here = world.grid.locate(feet, 1.0);
        let mut route_prog = RouteProgressCache::default();

        // Stationary `GaveUp { keys: 0 }` (entered on self-induced wall-brake loop): glide brake is suppressed.
        let mut bot_stat = Bot::new(0, 0, 0, None, &tuning);
        bot_stat.lip_watch = LipWatch::GaveUp { feet, keys: 0 };
        let mut dec_stat = crate::v026g::bots::Decision { keys: 0, turn: (0.0, 0.0) };
        guard_keys_at(&mut bot_stat, &mut dec_stat, &me, here, &tactics, &tuning, 1_000, &mut route_prog);
        assert_eq!(dec_stat.keys, 0, "stationary GaveUp must suppress infinite glide brake loop");

        // Moving `GaveUp { keys: key::FORWARD }` when bot releases keys while genuinely gliding: still brakes!
        let mut bot_mov = Bot::new(0, 0, 0, None, &tuning);
        bot_mov.lip_watch = LipWatch::GaveUp { feet, keys: key::FORWARD };
        let mut dec_mov = crate::v026g::bots::Decision { keys: 0, turn: (0.0, 0.0) };
        guard_keys_at(&mut bot_mov, &mut dec_mov, &me, here, &tactics, &tuning, 1_000, &mut route_prog);
        assert_ne!(dec_mov.keys, 0, "genuine glide after moving GaveUp must still be braked");
    }
}

#[cfg(test)]
mod carrier_tests {
    use super::*;

    /// [A331] A battery carrier's keys lose SPRINT and nothing else; a body that carries nothing keeps them.
    #[test]
    fn a_carrier_never_asks_for_a_sprint() {
        let keys = key::FORWARD | key::SPRINT | key::JUMP;
        assert_eq!(carrier_keys(keys, true), key::FORWARD | key::JUMP);
        assert_eq!(carrier_keys(keys, false), keys);
    }

    #[test]
    fn held_line_threshold_overrides_calm_sprint_walk_gate() {
        let mut spots = threat::ThreatSpots::default();
        let rules = threat::SpotRules::default();
        // Shooter at (0, 0, 0) covering lane along +x through (30, 0, 0).
        spots.died(Vec3::new(30.0, 0.0, 0.0), 7, Vec3::ZERO, 500, 1_000, rules);
        spots.died(Vec3::new(30.0, 0.0, 0.0), 7, Vec3::ZERO, 1_000, 1_500, rules);
        let pic = threat::Picture { held: spots.held_lines(2_000, rules), ..Default::default() };

        let wp = |x: f32, z: f32| path::Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
        // Route approaching the lane from z = 14 -> z = 0 at x = 30 (enters lane around z <= 10.9 m, i.e., ~3.1 m ahead).
        let route = path::Route::new(vec![wp(30.0, 14.0), wp(30.0, 0.0)]);
        assert!(!pic.line_at(Vec3::new(30.0, 0.0, 14.0)).is_some());
        assert!(
            crossing_held_line(&pic, Vec3::new(30.0, 0.0, 14.0), Some((&route, path::RouteHeight::Chord))),
            "route entering held line within 2..=6 m triggers threshold dash"
        );
        // Far away from the lane: no override.
        let safe_route = path::Route::new(vec![wp(30.0, 30.0), wp(30.0, 20.0)]);
        assert!(!crossing_held_line(&pic, Vec3::new(30.0, 0.0, 30.0), Some((&safe_route, path::RouteHeight::Chord))));

        // Under calm_sprint Gate::Walk, held_line_dash_override converts to Gate::Run and preserves SPRINT.
        let walk_gate = pace::Gate::Walk(pace::Walk::Hold);
        let mut keys = key::FORWARD | key::SPRINT;
        let effective = held_line_dash_override(walk_gate, true);
        assert_eq!(effective, pace::Gate::Run);
        assert!(!apply_calm_sprint_gate(&mut keys, effective, false));
        assert_eq!(keys, key::FORWARD | key::SPRINT);
    }

    #[test]
    fn replan_moved_m_scales_only_for_distant_targets() {
        assert_eq!(replan_moved_m(0.0), REPLAN_MOVED_M);
        assert_eq!(replan_moved_m(16.0), REPLAN_MOVED_M);
        assert_eq!(replan_moved_m(16.5), REPLAN_MOVED_M, "clamped monotonically at >= REPLAN_MOVED_M");
        assert!((replan_moved_m(25.0) - 3.0).abs() < 1e-4);
        assert!((replan_moved_m(40.0) - 4.8).abs() < 1e-4);
        assert_eq!(replan_moved_m(50.0), 5.0, "capped at 5.0 m");
        assert_eq!(replan_moved_m(200.0), 5.0);
    }

    #[test]
    fn lip_ask_ignores_pitch_and_kick_changes() {
        let mut me_a = PlaceView {
            feet: Vec3::new(10.0, 2.0, 5.0),
            velocity: [2.0, 0.0],
            yaw: 0.5,
            pitch: 0.1,
            keys: key::FORWARD,
            ..tests::on_the_slab(10.0, 0.5, 2.0)
        };
        let me_b = PlaceView { pitch: -0.45, ..me_a.clone() };
        let mut est_a = body::Estimate::of_view(&me_a, Some(7));
        est_a.pitch = 0.2;
        est_a.kick = 0.05;
        let est_b = body::Estimate { pitch: -0.3, kick: 0.0, ..est_a };
        let ask_a = LipAsk::of(&me_a, 0.0, key::FORWARD, 2, true, None, body::RECKONING_M, Some((est_a, 1.0)));
        let ask_b = LipAsk::of(&me_b, 0.0, key::FORWARD, 2, true, None, body::RECKONING_M, Some((est_b, 1.0)));
        assert_eq!(ask_a, ask_b, "aim pitch and recoil kick must not bust LipMemo");
        me_a.yaw = 0.6;
        let ask_c = LipAsk::of(&me_a, 0.0, key::FORWARD, 2, true, None, body::RECKONING_M, Some((est_a, 1.0)));
        assert_ne!(ask_a, ask_c, "yaw change must still invalidate LipMemo");
    }

    #[test]
    fn route_progress_cache_matches_progress_and_invalidates_on_cut() {
        let wp = |x: f32| path::Waypoint { at: Vec3::new(x, 0.0, 0.0), node: 0, jump: None, low: false };
        let mut route = path::Route::new(vec![wp(0.0), wp(5.0), wp(10.0), wp(15.0)]);
        let mut cache = RouteProgressCache::default();
        let feet = Vec3::new(2.5, 0.0, 0.3);
        let first = cache.of(&mut route, feet);
        let second = cache.of(&mut route, feet);
        assert_eq!(first.0.to_bits(), second.0.to_bits());
        assert_eq!(first.1.to_bits(), second.1.to_bits());
        // Cutting the route changes `points.len()` and `length()`, invalidating the cache cleanly.
        route.cut_before(1);
        let after_cut = cache.of(&mut route, Vec3::new(4.0, 0.0, 0.0));
        let mut fresh = route.clone();
        assert_eq!(after_cut.0.to_bits(), fresh.progress(Vec3::new(4.0, 0.0, 0.0)).0.to_bits());
    }

    #[test]
    fn corridor_keeps_plain_exposure_skips_only_when_no_bypass_exists() {
        use crate::v026g::bots::tactics::tests::field_with;
        let world = field_with(|_| {});
        let grid = &world.grid;
        let regions = mapdata::regions::Regions::build(grid, None);
        let (a, b) = (grid.locate(Vec3::new(5.0, 0.0, 10.0), 1.5).unwrap(), grid.locate(Vec3::new(35.0, 0.0, 10.0), 1.5).unwrap());
        let plain = path::plan_where(grid, a, b, |_| true).unwrap();
        let mid_pt = plain.at(plain.length() * 0.5, path::RouteHeight::Chord);
        let mid_r = regions.of(grid.locate(mid_pt, 1.5).unwrap());
        let covered = threat::Covered::build(vec![mid_r], regions.len(), {
            let of: Vec<u32> = (0..grid.len() as NodeId).map(|n| regions.of(n)).collect();
            Arc::new(move |n| of[n as usize])
        });
        let seen = threat::exposure(&plain, path::RouteHeight::Chord, |p| covered.exposed_at(grid, p), &[grid.position(a), grid.position(b)]);
        let all_open = vec![true; regions.len()];
        assert!(
            corridor_keeps_plain_exposure(grid, &regions, &plain, path::RouteHeight::Chord, &seen, &covered, &[], &all_open),
            "when room still includes all exposed covered regions of plain, fine search is futile"
        );
        let mut bypassed = all_open;
        bypassed[mid_r as usize] = false;
        assert!(
            !corridor_keeps_plain_exposure(grid, &regions, &plain, path::RouteHeight::Chord, &seen, &covered, &[], &bypassed),
            "when room excludes any covered region of plain, fine search must run"
        );
    }

    #[test]
    fn look_urgent_keeps_aim_during_frag_and_smoke_throws_under_view_schedule() {
        let plain = reflex::Override::default();
        assert!(!is_look_urgent(false, &plain, false, false, Look::Path));
        // Pinned throw (`view_held`) must mark look urgent even when no target/fire/AIM is set.
        assert!(is_look_urgent(false, &plain, false, true, Look::Path));
        for why in [LegsWhy::Throwing, LegsWhy::ThrowingSmoke] {
            let throwing = reflex::Override {
                legs: Some(reflex::Legs { at: Vec3::ZERO, within_m: 1.0, run: false, crouch: false, why }),
                ..reflex::Override::default()
            };
            assert!(is_look_urgent(false, &throwing, false, false, Look::Path), "{why:?} must be look_urgent");
            // Verify ViewRule::Schedule takes Look (never Course) when urgent is true while walking.
            let view = view_schedule::View::default();
            let (_, take) = view.step(view_schedule::Ask { look: true, urgent: true, walking: true }, 1_000);
            assert_eq!(take, view_schedule::Take::Look);
        }
        // Non-throw legs without target/fire/view_held are not urgent by themselves.
        let stand = reflex::Override {
            legs: Some(reflex::Legs { at: Vec3::ZERO, within_m: 1.0, run: false, crouch: false, why: LegsWhy::Stand }),
            ..reflex::Override::default()
        };
        assert!(!is_look_urgent(false, &stand, false, false, Look::Path));
    }

    #[test]
    fn lip_hold_holds_walk_swaps_but_not_stop_swaps() {
        // Swapping FORWARD|SPRINT -> FORWARD (walk key remains) holds for LIP_HOLD_TICKS.
        let mut hold = LipHold::default();
        assert_eq!(hold.hold(key::FORWARD | key::SPRINT, 1_000, false), key::FORWARD | key::SPRINT);
        hold.swapped(key::FORWARD, 1_000);
        assert_eq!(hold.hold(key::FORWARD | key::SPRINT, 1_050, false), key::FORWARD);
        assert_eq!(hold.hold(key::FORWARD | key::SPRINT, 1_150, false), key::FORWARD);
        assert_eq!(hold.hold(key::FORWARD | key::SPRINT, 1_200, false), key::FORWARD | key::SPRINT);

        // Swapping FORWARD -> 0 (stop) must NOT be held (holding 0 re-triggers glide/Braked loops).
        let mut stop = LipHold::default();
        assert_eq!(stop.hold(key::FORWARD, 2_000, false), key::FORWARD);
        stop.swapped(0, 2_000);
        assert_eq!(stop.hold(key::FORWARD, 2_050, false), key::FORWARD);
    }

    #[test]
    fn blast_around_way_out_avoids_own_traps() {
        use grenade_threat::{Blast, Surroundings};
        let world = tactics::tests::field();
        let tactics = Tactics::new(world.clone(), 1.0);
        let grid = &world.grid;
        let tuning = Tuning::default();
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        let feet = Vec3::new(23.0, 0.0, 20.0);
        let rest = Vec3::new(20.0, 0.0, 20.0);
        let me = PlaceView { feet, velocity: [0.0, 0.0], known_at: 1_000, seen_at: 1_000, ..super::tests::on_the_slab(23.0, 0.0, 0.0) };
        let blast = Blast { rest, radius: 4.5, blast_at: 3_000 };
        let smoke = super::super::smoke::Clouds::default();
        let around_clean = BlastAround {
            tactics: &tactics,
            veil: smoke.veil(1_000, &tuning.smoke),
            stuck: &bot.stuck,
            traps: &bot.features.traps,
            side: Some(0),
            time: 1_000,
            objective: false,
        };
        let (first_to, _) = around_clean.way_out(&me, &blast, 8.0, 8.0, true).expect("clean way out");
        // Place an own trap directly on `first_to`; BlastAround must now pick a different floor clear of the trap.
        bot.features.traps.field = Arc::new(crate::v026g::bots::trap_know::TrapField::round(vec![first_to], grid));
        let around_trapped = BlastAround {
            tactics: &tactics,
            veil: smoke.veil(1_000, &tuning.smoke),
            stuck: &bot.stuck,
            traps: &bot.features.traps,
            side: Some(0),
            time: 1_000,
            objective: false,
        };
        let (avoided_to, _) = around_trapped.way_out(&me, &blast, 8.0, 8.0, true).expect("way out around own trap");
        assert!(
            avoided_to.distance_xz(first_to) >= traps::FIELD_M - 0.3,
            "BlastAround::way_out picked floor inside own trap: {avoided_to:?} vs trap {first_to:?}"
        );
    }

    #[test]
    fn pace_escape_skips_trap_press_and_crouch_and_keeps_pinned_throw_aim() {
        let throw_aim = Some((1.2, 0.35));
        let trap_look = Some((0.0, -1.0));
        let react_look = Some((0.5, -0.5));

        // EscapeWhy::Grenade with pinned throw (`view_held = true`): skips trap/react presses & crouch,
        // clears AIM/FIRE/USE from press, but KEEPS throw_aim so the grenade finishes its arc.
        let mut over = reflex::Override { keys: key::AIM | key::CROUCH, fire: true, ..reflex::Override::default() };
        let mut press = key::AIM | key::USE;
        let mut crouch = false;
        let res = resolve_escape_and_traps(
            Pace::Escape(EscapeWhy::Grenade),
            &mut over,
            &mut press,
            &mut crouch,
            throw_aim,
            true,
            key::QUICK[0],
            Some(true),
            trap_look,
            key::AIM | key::FIRE,
            react_look,
        );
        assert_eq!(res.aim, throw_aim, "pinned throw aim must survive EscapeWhy::Grenade");
        assert!(!res.clear_track);
        assert!(res.hold_fire && res.clear_aim);
        assert_eq!(press, 0, "escape must strip AIM/FIRE/USE and skip trap/react keys");
        assert!(!crouch, "escape must skip trap.crouch");

        // EscapeWhy::Grenade without pinned throw (`view_held = false`): wipes aim and track.
        let mut over2 = reflex::Override::default();
        let mut press2 = 0;
        let mut crouch2 = false;
        let res2 = resolve_escape_and_traps(
            Pace::Escape(EscapeWhy::Grenade),
            &mut over2,
            &mut press2,
            &mut crouch2,
            throw_aim,
            false,
            key::QUICK[0],
            Some(true),
            trap_look,
            key::AIM | key::FIRE,
            react_look,
        );
        assert_eq!(res2.aim, None);
        assert!(res2.clear_track);
        assert_eq!(press2, 0);
        assert!(!crouch2);

        // EscapeWhy::Zone: skips trap/react presses & crouch so sprint is never lost, while keeping aim/fire.
        let mut over3 = reflex::Override { fire: true, keys: key::AIM, ..reflex::Override::default() };
        let mut press3 = 0;
        let mut crouch3 = false;
        let res3 = resolve_escape_and_traps(
            Pace::Escape(EscapeWhy::Zone),
            &mut over3,
            &mut press3,
            &mut crouch3,
            throw_aim,
            false,
            key::QUICK[0],
            Some(true),
            trap_look,
            key::AIM | key::FIRE,
            react_look,
        );
        assert_eq!(res3.aim, throw_aim);
        assert!(!res3.clear_track && !res3.hold_fire && res3.clear_aim);
        assert_eq!(press3, 0);
        assert!(!crouch3);
        assert!(over3.fire);
        assert_eq!(over3.keys & key::AIM, 0);
    }

    #[test]
    fn off_spin_backs_off_only_after_repeated_immediate_offs_at_same_spot() {
        let mut spin = OffSpin::default();
        let p = Vec3::new(10.0, 4.2, 10.0);
        // 1st immediate Off stays instant.
        assert!(!spin.record_off(p, 0));
        // 2nd immediate Off within 0.25 m XZ triggers backoff.
        assert!(spin.record_off(Vec3::new(10.1, 4.2, 10.0), 50));
        // Moving > 0.25 m XZ resets to count 1.
        assert!(!spin.record_off(Vec3::new(10.5, 4.2, 10.0), 50));
        assert!(spin.record_off(Vec3::new(10.55, 4.2, 10.0), 100));
        // Living > 150 ms clears the streak.
        assert!(!spin.record_off(Vec3::new(10.55, 4.2, 10.0), OFF_SPIN_AGE_MS + 1));
        assert!(!spin.record_off(Vec3::new(10.55, 4.2, 10.0), 0));
        // Walking > 150 ms or > 0.25 m clears the streak.
        spin.note_walk(Vec3::new(10.55, 4.2, 10.0), OFF_SPIN_AGE_MS + 1);
        assert!(!spin.record_off(Vec3::new(10.55, 4.2, 10.0), 0));
        // Non-Off route end (`clear`) resets.
        spin.clear();
        assert!(!spin.record_off(Vec3::new(10.55, 4.2, 10.0), 0));
    }

    #[test]
    fn unshut_keeps_give_up_walk_shuts_closed_and_drains_off_route_walk_off_line() {
        use crate::v026g::bots::body::tests::floor;
        let tris = floor(0.0, 0.0, 10.0, 10.0, 0.0);
        let grid = mapdata::WalkGrid::build(&tris, [0.0, 0.0, 10.0, 10.0], 0.5, mapdata::Body::default());
        let a = grid.locate(Vec3::new(4.25, 0.0, 5.25), 0.5).expect("node a");
        let (b, _) = grid.links(a).find(|&(_, k)| k == mapdata::LinkKind::Walk).expect("walk link");
        let from = super::path::Waypoint { at: grid.position(a), node: a, jump: None, low: false };
        let next = super::path::Waypoint { at: grid.position(b), node: b, jump: None, low: false };

        let tuning = Tuning::default();
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        assert!(bot.stuck.shut_walk_on_give_up(10_000, &grid, from.at, from, next, true, None, None));
        let hard = RouteFilter::open().shutting_walks(bot.stuck.shut_walks(10_000));
        assert!(hard.walks().is_some_and(|w| w.shut_walk_is(a, b)));

        // When only GiveUp walks are shut and no drops are lifted, `unshut_route_filter` returns None.
        assert!(unshut_route_filter(&bot, 10_000, &hard, None, RouteFilter::shutting_landings).is_none());
        // Even if `last_resort` lifts a drop shut, `unshut_route_filter` keeps the GiveUp walk closed.
        let with_lifted = unshut_route_filter(&bot, 10_000, &hard, Some(Vec::new()), RouteFilter::shutting_landings)
            .expect("drop last resort builds filter");
        assert!(with_lifted.walks().is_some_and(|w| w.shut_walk_is(a, b)));

        // Off-route walk-off completion finishes inside `drive_tick_inner` and logs its WalkOff line.
        let world = crate::v026g::bots::tactics::tests::field_with(|_| {});
        let tactics = Tactics::new(world, 1.0);
        let take_off = Vec3::new(30.0, 2.0, 30.0);
        let landing = Vec3::new(30.5, 0.0, 30.0);
        let wp = |at: Vec3| path::Waypoint { at, node: 0, jump: None, low: false };
        let mut drop_route = path::Route::new(vec![wp(Vec3::new(28.0, 2.0, 30.0)), wp(take_off), wp(landing)]).with_walk_offs(vec![
            path::WalkOffRelease {
                take_off,
                landing,
                let_go: path::LetGo::At(0.0),
                crouched: true,
                line: path::DropLine::ToLanding,
            },
        ]);
        let approach_pose = motor::Pose {
            feet: take_off + Vec3::new(0.05, 0.0, 0.0),
            yaw: kin::yaw_of([1.0, 0.0]),
            footing: motor::Footing::Ground,
            speed: 2.0,
            velocity: [2.0, 0.0],
            ..Default::default()
        };
        let _ = bot.motor.walk_with(&mut drop_route, &approach_pose, OFF_ROUTE_M, |_| true, None, None);
        assert!(bot.motor.letting_go(), "entered WalkOff::LetGo on route");

        // Play ends / returns `Intent::stay()`, clearing `bot.route`. Landing on ground off-route finishes `LetGo` cleanly.
        bot.route = None;
        bot.intent = Intent::stay();
        bot.footing = motor::Footing::Ground;
        let me = PlaceView {
            feet: landing,
            yaw: kin::yaw_of([1.0, 0.0]),
            velocity: [0.0, 0.0],
            known_at: 10_000,
            seen_at: 10_000,
            ..super::tests::on_the_slab(landing.x, kin::yaw_of([1.0, 0.0]), 0.0)
        };
        let view = MatchView {
            clock: 10_000,
            mode: super::view::Mode::Batteries,
            time_left_s: 600.0,
            total_s: 600.0,
            points: [0, 0],
            places: vec![me.clone()],
            batteries: Vec::new(),
            marks: Vec::new(),
            containers: Vec::new(),
            sounds: Vec::new(),
            deaths: Vec::new(),
            world_time: 10_000,
            can_respawn: [true, true],
            next_battery: None,
            grenades: Vec::new(),
            smoke: super::smoke::Clouds::default(),
        };
        let mut searching = Searching::default();
        let mut press = body::PressMatch::default();
        let mut lanes = lane_draw::TeamLanes::default();
        let mut route_prog = RouteProgressCache::default();
        let _ = drive_tick_inner(
            &mut bot,
            &me,
            &view,
            &tactics,
            &tuning,
            10_000,
            &mut searching,
            &mut press,
            &mut lanes,
            &threat::Picture::default(),
            &mut route_prog,
        );
        assert!(!bot.motor.letting_go(), "WalkOff::LetGo must terminate off-route in drive_tick");
        let walk_off_logs: Vec<_> = bot
            .nav_log
            .take()
            .into_iter()
            .filter(|(_, line)| line.contains("walk-off") && line.contains("landed"))
            .collect();
        assert!(!walk_off_logs.is_empty(), "off-route walk-off completion must drain WalkOff log line");
    }

    #[test]
    fn active_throw_suppresses_apart_nudge_and_emergency_threat_cancels_unpressed_throw() {
        use crate::v026g::bots::live_grenades::{LiveGrenade, Phase, Whose};

        let world = super::tests::slab();
        let tactics = crate::v026g::bots::tactics::Tactics::new(world.clone(), 1.0);
        let tuning = crate::v026g::bots::tuning::Tuning::default();

        // Start a smoke throw in Turning phase while a teammate stands 0.4 m to the side:
        // active throw must suppress non-emergency `apart::key_away` sideways nudges.
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        bot.reflex.set_smoke_key(Some(key::QUICK[3]));
        let target = Vec3::new(30.0, 0.0, 42.0);
        let smoke_plan = super::smoke::SmokePlan {
            at: target,
            aim: super::smoke::SmokeAim { yaw: 0.0, pitch: 0.25, rest: target },
            for_use: super::smoke::SmokeUse::CrossLane,
            covers_m: 6.0,
            line: super::smoke::SmokeLine { eye: target, target, crossing: target },
            placed_by: super::smoke::PlacedBy::Between,
        };
        assert!(bot.reflex.start_smoke(smoke_plan, 2_000, None));

        let me = PlaceView {
            feet: Vec3::new(30.0, 0.0, 30.0),
            yaw: 0.0,
            velocity: [0.0, 0.0],
            ..super::tests::on_the_slab(30.0, 0.0, 0.0)
        };
        let close_mate = PlaceView {
            place: 2,
            team: 0,
            feet: Vec3::new(30.4, 0.0, 30.0),
            ..me.clone()
        };
        let view = MatchView {
            clock: 2_050,
            mode: super::view::Mode::Batteries,
            time_left_s: 600.0,
            total_s: 600.0,
            points: [0, 0],
            places: vec![me.clone(), close_mate],
            batteries: Vec::new(),
            marks: Vec::new(),
            containers: Vec::new(),
            sounds: Vec::new(),
            deaths: Vec::new(),
            world_time: 2_050,
            can_respawn: [true, true],
            next_battery: None,
            grenades: Vec::new(),
            smoke: super::smoke::Clouds::default(),
        };
        let mut searching = Searching::default();
        let mut press = body::PressMatch::default();
        let mut lanes = lane_draw::TeamLanes::default();
        let mut route_prog = RouteProgressCache::default();
        let decision = drive_tick_inner(
            &mut bot,
            &me,
            &view,
            &tactics,
            &tuning,
            2_050,
            &mut searching,
            &mut press,
            &mut lanes,
            &threat::Picture::default(),
            &mut route_prog,
        );
        assert_eq!(
            decision.keys & (key::LEFT | key::RIGHT | key::FORWARD | key::BACK),
            0,
            "apart::key_away must not nudge thrower sideways during active throw: keys={:#x}",
            decision.keys
        );

        // Emergency live grenade right at the bot's feet cancels the unpressed Turning throw once noticed.
        let mut bot2 = Bot::new(1, 0, 0, None, &tuning);
        bot2.reflex.set_smoke_key(Some(key::QUICK[3]));
        assert!(bot2.reflex.start_smoke(smoke_plan, 2_000, None));
        let mut threat_view = view.clone();
        threat_view.grenades.push(LiveGrenade {
            by: 9,
            team: 1,
            press: 500,
            phase: Phase::Flying {
                launched: 1_400,
                lands: 1_900,
                rest: me.feet + Vec3::new(0.5, 0.1, 0.5),
            },
            grenade: *super::arc::Grenade::bots(),
            whose: Whose::Bot,
        });
        for t in (2_050..=2_800).step_by(50) {
            threat_view.clock = t;
            threat_view.world_time = t;
            let _ = drive_tick_inner(
                &mut bot2,
                &me,
                &threat_view,
                &tactics,
                &tuning,
                t,
                &mut searching,
                &mut press,
                &mut lanes,
                &threat::Picture::default(),
                &mut route_prog,
            );
            if !bot2.reflex.throwing_or_smoking() {
                break;
            }
        }
        assert!(
            !bot2.reflex.throwing_or_smoking(),
            "emergency grenade_threat must cancel unpressed Turning smoke throw"
        );
    }

    /// `CastKeys::Tap(_)` (`press_tapping()`) is exempt from the lip guard so `BACK`/`LEFT`/`RIGHT` placement
    /// taps from rest toward a stored take-off rest are not braked.
    #[test]
    fn lip_guard_exempts_forecast_placement_taps() {
        let world = crate::v026g::bots::tactics::tests::field_with(|_| {});
        let tactics = Tactics::new(world, 1.0);
        let tuning = Tuning::default();
        let mut bot = Bot::new(1, 0, 0, None, &tuning);
        bot.motor.feel.lip_guard_ticks = 2;
        bot.motor.test_line_up();
        let me = super::tests::on_the_slab(0.3, kin::yaw_of([1.0, 0.0]), 0.0);
        bot.motor.test_press_tapping(key::BACK);
        let mut decision = Decision { keys: key::BACK, ..Default::default() };
        guard_keys(&mut bot, &mut decision, &me, &tactics, &tuning, 5_000);
        assert_eq!(decision.keys, key::BACK, "placement tap must not be braked by lip guard");
        assert_eq!(bot.bench_guard, 5, "placement tap must exit via the left/exempt branch");
    }
}
