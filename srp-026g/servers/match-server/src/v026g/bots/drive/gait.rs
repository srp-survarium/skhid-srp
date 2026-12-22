//! How fast the tick's keys may go: why a body cannot sprint now ([`sprint_block`]), the pace before a sprint link, and what a calm walk,
//! a held line and a ring of enemies do to the sprint key ([`apply_calm_sprint_gate`], [`pace_gate`]).

use super::super::side::Side;
use super::super::{Bot, Go, Intent, Pace, PlaceView, Tuning, Vec3, key, motor, pace, path, threat};
#[cfg(test)]
use super::super::plays;

/// [A331] The keys a bot sends while it carries a battery: no SPRINT (a carrier cannot sprint). Others as they are.
pub(super) fn carrier_keys(keys: u32, carrying: bool) -> u32 {
    if carrying { keys & !key::SPRINT } else { keys }
}

/// Why the client takes no sprint jump now, as far as the bot knows (`base_player::can_sprint` and the stagger, the
/// sprint-jump RE §1.4 and §1.8): the keys it sent in the tick before (aiming, firing or throwing), a reload on, a hit
/// within [`motor::STAGGER_SPRINT_MS`], the reckoned bar in its low state, a battery carried.
pub(super) fn sprint_block(bot: &Bot, me: &PlaceView, time: u32, stamina_on: bool) -> Option<motor::SprintBlock> {
    let sent = bot.keying.sent_keys;
    if me.carrying.is_some() {
        Some(motor::SprintBlock::Carrying)
    } else if sent & key::AIM != 0 {
        Some(motor::SprintBlock::Aiming)
    } else if sent & (key::FIRE | key::GRENADE) != 0 {
        Some(motor::SprintBlock::Busy)
    } else if bot.reflex.reload_state().is_some_and(|(_, until)| time < until) {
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
pub(super) fn sprint_link_pace(intent: Intent, sprint_ahead: bool) -> Intent {
    if sprint_ahead && slow_pace(&intent) {
        Intent { pace: Pace::Run, crouch: false, ..intent }
    } else {
        intent
    }
}

/// [sprint link] Whether the slow pace of a play of `side` gives way at a sprint link ahead that lands at `landing`
/// ([`sprint_link_pace`]), on the way to `goal`. A team's: only with the goal on the landing. A player alone runs up to any: it walks
/// within 20 m of its goal across, however high that is over it, and the search gives it sprint links all the same. On Training Camp it
/// was refused at such a link beside the tank's stair, went the other way up while the refusal lasted (0.4 s), and was sent back by the
/// next search: up and down the stair for a minute, 72 to 373 refusals in a match.
pub(super) fn runs_up_to_a_sprint_link(side: Side, landing: Vec3, goal: Vec3) -> bool {
    match side {
        Side::Team(_) => super::goal_is_on_landing(landing, goal),
        Side::Lone(_) => true,
    }
}

/// [sprint link] A play's slow pace: a walk, a sneak or a crouch ([`sprint_link_pace`]).
pub(super) fn slow_pace(intent: &Intent) -> bool {
    matches!(intent.pace, Pace::Walk | Pace::Sneak) || intent.crouch
}

/// Sprint-stripping conditions decided on this tick before the motor runs and applied to
/// `decision.keys` after it: feeding them into [`motor::Pose::sprint_block`] prevents the
/// motor from emitting a sprint jump (`key::JUMP | key::SPRINT`) whose `SPRINT` is stripped
/// later in the same tick.
pub(super) fn tick_sprint_block(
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
pub(super) fn apply_calm_sprint_gate(keys: &mut u32, gate: pace::Gate, keeps_sprint: bool) -> bool {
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
pub(super) fn crossing_held_line(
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
pub(super) fn held_line_dash_override(gate: pace::Gate, dash_held_line: bool) -> pace::Gate {
    if dash_held_line && matches!(gate, pace::Gate::Walk(_)) {
        pace::Gate::Run
    } else {
        gate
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
pub(super) fn urgent(bot: &Bot, intent: &Intent, me: &PlaceView, time: u32) -> bool {
    intent.pace == Pace::Run
        && (intent.objective
            || bot.memory.tracks().iter().any(|track| {
                track
                    .own
                    .is_some_and(|(at, when)| time.wrapping_sub(when) <= FIGHT_KNOWN_MS && at.distance_xz(me.feet) <= FIGHT_M)
            }))
}

/// A tick's keys with its jump. A jump pressed now (`by`: the route's, a
/// hop, getting unstuck) is traced and watched; with the trigger down now or
/// within [`JUMP_HOLD_MS`] it is held that long with the trigger let go, the
/// shot of this tick given back ([`Reflex::hold_fire`]), as the weapon takes
/// no jump while it fires.
/// The sprint gate for a play that may run (`pace.rs`): the ring is looked at along the route the bot walks, or along the
/// line to the intent's goal without one.
pub(crate) fn pace_gate(bot: &mut Bot, feet: Vec3, intent: &Intent, tuning: &Tuning, time: u32) -> pace::Gate {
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

/// [sprint link] The bench's counts of the route-walking ticks at a play's slow pace ([`slow_pace`]) and of those it gave way to
/// a sprint link ([`sprint_link_pace`]), all plays and Cut's (test builds; logging only).
#[cfg(test)]
pub(crate) mod sprint_link_counts {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    /// Slow ticks, of them given way; the same for Cut.
    static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
    pub(crate) fn count(intent: &super::Intent, ahead: bool, play: Option<super::plays::PlayKind>) {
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
    pub(crate) fn counts() -> [u64; 4] {
        std::array::from_fn(|k| COUNTS[k].load(Relaxed))
    }
}
