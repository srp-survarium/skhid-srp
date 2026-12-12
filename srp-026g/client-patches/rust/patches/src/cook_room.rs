//! Patch 355: the match core's cook keeps 24 MiB of its 112 MiB room; three
//! of the engine's fixed arenas are made in the rest (README "The cook's room
//! hosts three arenas", `vostok::cook_room`).
//!
//! The room is the image's zero-filled data, there in every process whether
//! used or not. A game's world takes under 20 MiB of it (26 states at the
//! largest `max_ping_time_in_ms`); the 112 MiB were for
//! `-debug_hash_mismatch`'s 128 states. The resources helper (32 MiB),
//! survarium (32 MiB) and network (16 MiB) arenas, which the engine made
//! with VirtualAlloc at its start, are made in the room's last 88 MiB: 80 MiB
//! of address space and commit left to the video driver. They stay counted
//! in "engine(fixed)", so the resource arenas and the video budget are the
//! original's.
#![forbid(unsafe_code)]

use crate::vostok::cook_room::CookRoom;
use crate::vostok::log::{line, Piece::*};
use crate::vostok::{Context, Flow, NoExit, Reg};
use srp_validate::memory::Name;

/// The bytes the cook keeps: 31 states, 26 at most counted by a game.
const ROOM: CookRoom = CookRoom::keeping(24 << 20);

/// The arenas made in the room's tail, by their names.
fn hosted(name: &Name) -> bool {
    matches!(name.as_str(), "resources helper allocator" | "survarium" | "network")
}

pub fn on_room_made(ctx: &mut Context<'_>) -> Flow<NoExit> {
    ROOM.size_cook(ctx);
    Flow::Continue
}

pub fn on_fixed_counted(ctx: &mut Context<'_>) -> Flow<NoExit> {
    for arena in ROOM.host(ctx, hosted).iter() {
        line(&[
            Text("cook room: arena "),
            Text(arena.name.as_str()),
            Text(" at "),
            Hex(arena.start),
            Text(", "),
            Dec(arena.bytes),
            Text(" bytes, not reserved"),
        ]);
    }
    Flow::Continue
}

/// A world's count of kept states, at most what the room holds: past it the
/// world would run into the arenas (the cook's own test at 0x2CC029 only
/// asserts and goes on). `-debug_hash_mismatch`'s 128 become 31.
pub fn on_history_sized(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let states = ctx.reg(Reg::Edx);
    ctx.set_reg(Reg::Edx, states.min(ROOM.states()));
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_games_counts_fit_the_room() {
        // (max_ping_time_in_ms + 250) / 50 + 1 at its largest, 1000 ms; patch 353's 21
        assert!(ROOM.states() >= 26);
    }
}
