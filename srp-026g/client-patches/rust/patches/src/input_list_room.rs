//! Patch 318: a match's world keeps 512 input events and 128 inputs of each
//! place, where the game keeps 27 of each.
//!
//! A match's world keeps three kinds of lists of 27 nodes, the oldest
//! dropped for a new one: each place's inputs; for the duplicate test, the
//! times of those that came from the network; and the input events, one for
//! each time some place's input changes, every place's in one list, which
//! the world steps by. The game replays them: the last half second when a
//! relay comes for a tick it has played, and from a loaded world's time to
//! the present, a second or more, when it is resynced. With more than 27
//! in what is replayed the first ones are gone, and that game is out of
//! step with the others. The events fill first: a tick in which anyone's
//! input changes is one, 27 in 1.35 s, and each change of a fire key inside
//! a tick is one more. Live, 2026-12-08: a key down and up every 20 ms put
//! up to 100 events within 550 ms, and the other games of its matches were
//! resynced 4 to 51 times a minute.
//!
//! Each list's pool is seated over a room from the process heap as the
//! list is built (512 events; 128 nodes of a place's list), and the room
//! freed as the list is destroyed (the events' with the world core; a
//! place's lists also at a replay's seek). When the heap gives none the
//! list keeps the game's 27, with a line.
#![forbid(unsafe_code)]

use crate::vostok::input_lists::{Built, Destroyed, Kind, NoRoom, Released};
use crate::vostok::log::{self, Piece::{Dec, Text}};
use crate::vostok::{Context, Flow, NoExit, Thread};

/// A place's list's nodes (the game's: 27; 0.46c2's: 125).
const NODES: u32 = 128;

/// The match's input events (the game's: 27). A world on its way is
/// replayed over 4 s at most: 80 ticks, and the rest for the changes inside
/// a tick, every place's (live, the busiest half second without a macro
/// had 37 of them).
const EVENTS: u32 = 512;

fn name(kind: Kind) -> &'static str {
    match kind {
        Kind::Inputs => "an input list",
        Kind::Times => "an input time list",
        Kind::Events => "the input events",
    }
}

fn widen(thread: &Thread, built: Option<Built>) {
    let Some(built) = built else { return };
    let nodes = match built.kind() {
        Kind::Inputs | Kind::Times => NODES,
        Kind::Events => EVENTS,
    };
    match built.widen(nodes) {
        Ok(()) => {}
        Err(NoRoom::NoMemory) => {
            log::refusal(thread, &[Text("input_list_room: "), Text(name(built.kind())),
                                   Text(" keeps the game's 27 nodes: the heap gave no room")]);
        }
        Err(NoRoom::NotFresh { held, capacity }) => {
            log::refusal(thread, &[Text("input_list_room: "), Text(name(built.kind())),
                                   Text(" keeps its nodes: its pool is not a new one ("), Dec(held), Text(" of "),
                                   Dec(capacity), Text(" held)")]);
        }
    }
}

fn release(thread: &Thread, destroyed: Option<Destroyed>) {
    let Some(destroyed) = destroyed else { return };
    match destroyed.release() {
        Released::Inline | Released::Freed => {}
        Released::Held { held } => {
            log::refusal(thread, &[Text("input_list_room: "), Text(name(destroyed.kind())), Text(" destroyed with "),
                                   Dec(held), Text(" nodes held: its room is not freed")]);
        }
        Released::NotFreed => {
            log::refusal(thread, &[Text("input_list_room: the heap did not take the room of "),
                                   Text(name(destroyed.kind())), Text(" back")]);
        }
    }
}

pub fn on_nodes_built(ctx: &mut Context<'_>) -> Flow<NoExit> {
    widen(ctx.thread(), Built::inputs(ctx));
    Flow::Continue
}

pub fn on_times_built(ctx: &mut Context<'_>) -> Flow<NoExit> {
    widen(ctx.thread(), Built::times(ctx));
    Flow::Continue
}

pub fn on_nodes_destroyed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    release(ctx.thread(), Destroyed::inputs(ctx));
    Flow::Continue
}

pub fn on_times_destroyed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    release(ctx.thread(), Destroyed::times(ctx));
    Flow::Continue
}

pub fn on_events_built(ctx: &mut Context<'_>) -> Flow<NoExit> {
    widen(ctx.thread(), Built::events(ctx));
    Flow::Continue
}

pub fn on_core_destroyed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    release(ctx.thread(), Destroyed::events(ctx));
    Flow::Continue
}
