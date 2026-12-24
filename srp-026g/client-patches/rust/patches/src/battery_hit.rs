//! Patch 143: a battery's carrier hits with it (docs/notes/battery-hit.md).
//!
//! The melee key while carrying strikes with the battery: an authored gather and drive (the content's clip), the gun-stock
//! hit's bullet of the carrier's gun on the strike (that clip's end), then the follow-through back to the carry. Two kinds in
//! turn, the ram and the shove, each a swing and a recovery among what a carrier does with a battery (`battery`, patch 515),
//! so every game runs, saves and loads them; every game deals the hit.

#![forbid(unsafe_code)]

use crate::vostok::battery_hit::{self, MadeBattery, Times, UserSite};
use crate::vostok::{Context, Flow, NoExit};

/// A strike's states' lengths, the authored clips' (scripts/battery-hit/swing.py,
/// 30 frames a second): 6 frames to the strike, 10.5 back to the carry (7
/// ticks of 50 ms, so the recovery ends on a tick as the swing does).
pub const TIMES: Times = Times { swing: 6.0 / 30.0, recover: 10.5 / 30.0 };

/// The cook's callback once initialize_logic made the take, carry and put:
/// the strikes' states appended. A battery without them would play
/// otherwise than every other game's: a crash, not a skip.
pub fn on_logic(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let battery = MadeBattery::at(ctx).expect("the cook's battery and its results (patch 143)");
    battery.add_strikes(TIMES).expect("a battery's strikes (patch 143)");
    Flow::Continue
}

/// The entries' filter of the gun reads below: a null user or posture.
pub const NONE: [u32; 1] = [0];

/// player_stance read no user: the gun's player.
pub fn on_stance_user(ctx: &mut Context<'_>) -> Flow<NoExit> {
    battery_hit::substitute_player(ctx, UserSite::Stance);
    Flow::Continue
}

/// player_stance read no posture: the gun's player's held battery's.
pub fn on_stance_posture(ctx: &mut Context<'_>) -> Flow<NoExit> {
    battery_hit::substitute_posture(ctx);
    Flow::Continue
}

/// The melee damage read no user: the gun's player.
pub fn on_melee_damage_user(ctx: &mut Context<'_>) -> Flow<NoExit> {
    battery_hit::substitute_player(ctx, UserSite::MeleeDamage);
    Flow::Continue
}

/// The melee minimum damage read no user: the gun's player.
pub fn on_melee_falloff_user(ctx: &mut Context<'_>) -> Flow<NoExit> {
    battery_hit::substitute_player(ctx, UserSite::MeleeFalloff);
    Flow::Continue
}

/// The kill event's weapon icon: the battery's for a strike's kill.
pub fn on_kill_feed_icon(ctx: &mut Context<'_>) -> Flow<NoExit> {
    battery_hit::kill_feed_icon(ctx);
    Flow::Continue
}
