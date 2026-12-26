//! The side and the name by which the game shows a place. Most of the game reads them from the place's record as
//! it goes. Each of the place's players took them from it when he was built: the side into his character
//! controller, which lets those of one side pass through each other, and the name into the copy that the icon over
//! his head is made with.

use super::artefact_skills::match_core;
use super::world::read;
use crate::raw;

/// The bytes of a place's name with its zero.
pub const NAME_ROOM: usize = 64;

/// How a place is shown.
#[derive(Clone, Copy)]
pub struct Shown {
    pub team: u8,
    /// Zeros after the name.
    pub name: [u8; NAME_ROOM],
}

/// The kits that a place brings into a match.
const KITS: usize = 3;

/// Shows `place` so from now on.
pub fn show(place: u8, shown: &Shown) {
    write_record(place, shown);
    write_players(usize::from(place), shown);
}

/// Shows `place` so in its record alone, which the lines and lists that are written from now on read.
pub fn show_in_record(place: u8, shown: &Shown) {
    write_record(place, shown);
}

/// The name in the record of `place` as it is now: a player's own, or what a body was last shown as. None while the
/// game has no options of a match, or the match has not this place.
pub fn recorded_name(place: u8) -> Option<[u8; NAME_ROOM]> {
    // SAFETY: as write_record's: the pointers of the static game, 0 when absent; the client's own options, a place
    // under their count, its name 64 bytes, read on the game's thread.
    unsafe {
        let game = raw::image::engine_world().world().and_then(|world| world.game())?;
        let options = game.network_client().and_then(|client| raw::engine_match_options(Some(client)))?;
        if place >= read(options.places()) {
            return None;
        }
        let mut name = [0; NAME_ROOM];
        core::ptr::copy_nonoverlapping(options.first_place().at(usize::from(place)).name(), name.as_mut_ptr(),
                                       NAME_ROOM);
        Some(name)
    }
}

/// The record of `place` in the options of the game's match.
fn write_record(place: u8, shown: &Shown) {
    // SAFETY: the image's engine world slot, the engine world, its game and the game's network client live while the
    // game runs (each pointer 0 when absent); the options are the client's own, a place under their count is one of
    // theirs, its name 64 bytes, and nobody reads them while a hook writes.
    unsafe {
        let Some(game) = raw::image::engine_world().world().and_then(|world| world.game()) else { return };
        let Some(options) = game.network_client().and_then(|client| raw::engine_match_options(Some(client))) else {
            return;
        };
        if place >= read(options.places()) {
            return;
        }
        let record = options.first_place().at(usize::from(place));
        record.team().write(u32::from(shown.team));
        core::ptr::copy_nonoverlapping(shown.name.as_ptr(), record.name(), NAME_ROOM);
    }
}

/// What the players of `place` keep of it; nothing while the match has none.
fn write_players(place: usize, shown: &Shown) {
    let Some(core) = match_core() else { return };
    // SAFETY: the core of the game's match; its places vector, bounded by its end; a place's kits and their players,
    // each with its controller and its name of 64 bytes, for the hook.
    unsafe {
        let Some((first, end)) = core.places().zip(core.places_end()) else { return };
        if end.index_from(first).is_none_or(|places| place >= places) {
            return;
        }
        for kit in 0..KITS {
            let Some(player) = first.at(place).kits().at(kit).player() else { continue };
            if let Some(controller) = player.character_controller().and_then(|wrapper| wrapper.controller()) {
                controller.side().write(shown.team);
            }
            core::ptr::copy_nonoverlapping(shown.name.as_ptr(), player.shown_name(), NAME_ROOM);
        }
    }
}
