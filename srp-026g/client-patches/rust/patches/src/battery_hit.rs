//! Patch 143: a battery's carrier hits with it (docs/notes/battery-hit.md).
//!
//! The melee key while carrying strikes with the battery: an authored gather
//! and drive (the content's clip), the gun-stock hit's bullet of the
//! carrier's gun on the strike (that clip's end), then the follow-through
//! back to the carry. Two kinds in turn, the ram and the shove (`Strike`),
//! each a swing and a recovery state of the battery's own state machine
//! (`vostok::battery`), so every game runs, saves and loads them as the
//! game's own three; every game deals the hit.

#![forbid(unsafe_code)]

use crate::vostok::battery::{self, BatteryState, MadeBattery, PredicateBuffer, Times, UserSite};
use crate::vostok::{Context, Flow, NoExit, OrigTakeDeactivatable, battery_hit_on_wants_swing_entry,
                    battery_hit_swing_vtable_handle};

/// A strike's states' lengths, the authored clips' (scripts/battery-hit/swing.py,
/// 30 frames a second): 6 frames to the strike, 10.5 back to the carry (7
/// ticks of 50 ms, so the recovery ends on a tick as the swing does).
pub const TIMES: Times = Times { swing: 6.0 / 30.0, recover: 10.5 / 30.0 };

/// The cook's callback once initialize_logic made the take, carry and put:
/// the strikes' states appended. A battery without them would play
/// otherwise than every other game's: a crash, not a skip.
pub fn on_logic(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let battery = MadeBattery::at(ctx).expect("the cook's battery and its results (patch 143)");
    battery.add_strikes(TIMES, battery_hit_swing_vtable_handle(), battery_hit_on_wants_swing_entry())
        .expect("a battery's strikes (patch 143)");
    Flow::Continue
}

/// Carry -> swing: the carrier alive with the melee key down and not in
/// the air, the gun-stock hit's rules for a carrier (after carry -> put,
/// which a switch away takes first).
pub fn on_wants_swing(buffer: PredicateBuffer<'_>) -> bool {
    crate::mission_thing::may_strike(buffer.thread())
        && buffer.carrier().is_some_and(|carrier| carrier.melee_down() && !carrier.airborne())
}

/// fsm::tick leaving a state through a transition it took: a swing (its
/// clip ended, the only time its transitions are tried) whose carrier lives
/// strikes, its kind's. Only the simulation's tick gets here, in every game
/// alike; a battery put away, or a world load removing its carrier, leaves
/// the swing without a strike. A carrier who cannot strike (no gun, never
/// in a match) is a crash, not a skip.
pub fn on_state_left(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(left) = BatteryState::left_at(ctx, battery_hit_swing_vtable_handle())
        && let (Some(strike), Some(carrier)) = (left.swing(), left.carrier())
    {
        carrier.strike(strike).expect("a carrier's strike (patch 143)");
    }
    Flow::Continue
}

/// May the battery be put away during the swing: as from the carry
/// (0x338E90), when its carrier is dead; a living carrier leaves through
/// swing -> put once the clip ended.
pub fn on_deactivatable(_: &OrigTakeDeactivatable, state: &mut BatteryState<'_>) -> bool {
    state.carrier().is_none()
}

/// The entries' filter of the gun reads below: a null user or posture.
pub const NONE: [u32; 1] = [0];

/// player_stance read no user: the gun's player.
pub fn on_stance_user(ctx: &mut Context<'_>) -> Flow<NoExit> {
    battery::substitute_player(ctx, UserSite::Stance);
    Flow::Continue
}

/// player_stance read no posture: the gun's player's held battery's.
pub fn on_stance_posture(ctx: &mut Context<'_>) -> Flow<NoExit> {
    battery::substitute_posture(ctx);
    Flow::Continue
}

/// The melee damage read no user: the gun's player.
pub fn on_melee_damage_user(ctx: &mut Context<'_>) -> Flow<NoExit> {
    battery::substitute_player(ctx, UserSite::MeleeDamage);
    Flow::Continue
}

/// The melee minimum damage read no user: the gun's player.
pub fn on_melee_falloff_user(ctx: &mut Context<'_>) -> Flow<NoExit> {
    battery::substitute_player(ctx, UserSite::MeleeFalloff);
    Flow::Continue
}

/// The kill event's weapon icon: the battery's for a strike's kill. A mission's thing is not shown as a battery, so
/// there the game's own icon stays.
pub fn on_kill_feed_icon(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if !crate::mission_rule::running(ctx.thread()) {
        battery::kill_feed_icon(ctx);
    }
    Flow::Continue
}
