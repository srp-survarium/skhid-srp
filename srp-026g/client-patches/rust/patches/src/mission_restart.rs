//! Patch 600's part for a run that begins anew, and for a checkpoint: what ends in the game's world, and the players'
//! new lives. The rule's own state is changed by its command (`mission_rule::State`); this is what the game keeps
//! beside it. The bodies are taken out by the server, by their leaves in the same tick.
#![forbid(unsafe_code)]

use ::mission_rule::{BACK_SAFE_MS, PLACES, Place, State, TRAPS, TrapRow};

use crate::vostok::artefact_hunt::RespawnTick;
use crate::vostok::mission_restart as native;
use crate::{departed, mission_rule, mission_traps, weapon_pickup};

/// The run has begun anew in this tick, `before` the rule as it was: nothing that was thrown, laid, lit or dropped
/// stays, no body is due, and every player begins a life, whether he stands, lies or is dead.
pub fn begin_anew(tick: &RespawnTick<'_>, before: &State) {
    let thread = tick.thread();
    let laid = (0..TRAPS).filter_map(TrapRow::new).filter(|&trap| before.laid(trap));
    laid.for_each(|trap| mission_traps::change(thread, trap, None, tick.time()));
    native::end_what_lies(tick);
    if let Some(world) = tick.world() {
        weapon_pickup::end_every_drop(thread, world.key(), tick.time());
    }
    departed::forget_drops(thread);
    tick.end_sponge_clouds();
    for place in (0..PLACES).filter_map(Place::new) {
        if mission_rule::is_body(thread, place) {
            // it has left the match, and the time of a life that the game gave it must not bring it back
            tick.void(place.get());
        } else {
            begin_player_life(tick, place);
        }
    }
}

/// A checkpoint has moved where the players begin: whoever of them is dead, or lay as `before` has it, begins his
/// life there now. Who stands is left as he is.
pub fn stand_up(tick: &RespawnTick<'_>, before: &State) {
    let thread = tick.thread();
    for place in (0..PLACES).filter_map(Place::new) {
        if !mission_rule::is_body(thread, place) && (before.lies(place) || tick.is_dead(place.get())) {
            begin_player_life(tick, place);
        }
    }
}

/// The player at `place`, if somebody plays there, begins a life at his point, safe for a moment ([`BACK_SAFE_MS`]; patch
/// 179 ends it at his first shot). Where the match lays no points for players, the game chooses.
pub fn begin_player_life(tick: &RespawnTick<'_>, place: Place) {
    match mission_rule::players_point(tick.thread(), place) {
        Some(point) => {
            tick.begin_player_life(place.get(), point.position(), point.yaw(), BACK_SAFE_MS);
        }
        None => tick.due_now(place.get()),
    }
}
