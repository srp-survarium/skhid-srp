//! Patch 318: a place's input lists keep 128 inputs, where the game keeps 27.
//!
//! A match's world keeps each place's inputs (and, for the duplicate test,
//! the times of those that came from the network) in lists of 27 nodes, the
//! oldest dropped for a new one. The game replays those inputs: the last
//! half second when a relay comes for a tick it has played, and from a
//! loaded world's time to the present, a second or more, when it is
//! resynced. A place with more than 27 inputs in what is replayed is played
//! without its first ones, and that game is out of step with the others.
//! One input a tick is 27 in 1.35 s, and a change of the fire key inside a
//! tick is one more each: live, 2026-12-08, a key down and up every 20 ms
//! put up to 100 inputs of one place within 550 ms, and the other games of
//! its matches were resynced 4 to 51 times a minute.
//!
//! Each list's pool is seated over a room of 128 nodes from the process
//! heap as the list is built, and the room freed as the list is destroyed
//! (a world's lists are built with it, and again by a replay's seek).
//! When the heap gives none the list keeps the game's 27, with a line.
#![forbid(unsafe_code)]

use crate::vostok::input_lists::{Built, Destroyed, Kind, NoRoom, Released};
use crate::vostok::log::{self, Piece::{Dec, Text}};
use crate::vostok::{Context, Flow, NoExit, Thread};

/// A list's nodes (the game's: 27; 0.46c2's: 125).
const NODES: u32 = 128;

fn name(kind: Kind) -> &'static str {
    match kind {
        Kind::Inputs => "an input list",
        Kind::Times => "an input time list",
    }
}

fn widen(thread: &Thread, built: Option<Built>) {
    let Some(built) = built else { return };
    match built.widen(NODES) {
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
