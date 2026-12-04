//! Patch 294: the lobby movie given what an inventory action changed, not the whole inventory
//! (docs/notes/lobby-prediction.md, "One item, one item's work"; the owner, 2026-12-05: "1-2
//! frame freezes" changing a modification or upgrading).
//!
//! lobby_client::process_succeeded_inventory_action gives the movie the whole inventory
//! (fill_inventory_contents: an object built for every item, root.setup_inventory_data) after
//! three answers, each of which changed one item or none:
//!
//! - `83 46 07`, a modification's offer: the item's reroll_time written, which srp keeps at 0 and
//!   the movie does not show: nothing is given;
//! - `83 46 08`, a modification chosen: the item alone (update_inventory_item), when the whole
//!   inventory would give it nothing else ([`vostok::lobby_inventory::chosen_alone`]); else the
//!   whole inventory as before;
//! - `83 46 09`, an upgrade: nothing; srp follows every upgrade with the account's push (its `89`,
//!   the inventory with the donor gone), which the exe gives the movie whole.
//!
//! The rest of the game reads its own inventory, written by then; fill_inventory_contents only
//! builds the movie's array and raises the lobby logic's `inventory_content_filled`, whose one
//! handler is the tutorial's (srp has none).
//!
//! With `SKHID_LOBBY_TIMING=on` (read once, at the start, where the timing's hooks are then
//! written; off, the exe keeps the game's bytes there) each movie call of the lobby's thread is
//! timed: root.setup_inventory_data and root.update_inventory_item always logged, with the time
//! the whole inventory's objects took to build before, any other call of 1 ms or more.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::vostok::clock::{counter, divide, frequency};
use crate::vostok::log::{Piece, line};
use crate::vostok::{
    Context, Flow, LobbyInventoryOnChoiceExit, LobbyInventoryOnOfferExit, LobbyInventoryOnUpgradeExit, Lock, NoExit,
    Thread, ThreadId, lobby_inventory,
};

/// `83 46 07`: nothing given (the offer changes nothing the movie shows).
pub fn on_offer(_ctx: &mut Context<'_>) -> Flow<LobbyInventoryOnOfferExit> {
    Flow::Exit(LobbyInventoryOnOfferExit::Sent)
}

/// `83 46 08`: the chosen item alone, or the whole inventory when that would differ.
pub fn on_choice(ctx: &mut Context<'_>) -> Flow<LobbyInventoryOnChoiceExit> {
    if lobby_inventory::chosen_alone(ctx) {
        Flow::Exit(LobbyInventoryOnChoiceExit::Sent)
    } else {
        Flow::Continue
    }
}

/// `83 46 09`: nothing given (srp's `89` after the upgrade gives the inventory).
pub fn on_upgrade(_ctx: &mut Context<'_>) -> Flow<LobbyInventoryOnUpgradeExit> {
    Flow::Exit(LobbyInventoryOnUpgradeExit::Sent)
}

/// memory.arenas_ready: the timing's hooks written when `SKHID_LOBBY_TIMING` is on.
pub fn on_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if lobby_inventory::timing_asked(ctx.thread()) {
        // a refusal leaves the game's bytes: the timing stays off (nothing to log this early)
        let _ = lobby_inventory::start_timing(ctx);
    }
    Flow::Continue
}

/// The calls timed: the movie calls run nested (a movie's handler calls the exe, which calls the
/// movie), so each open call keeps its start.
const DEPTH: usize = 8;

#[derive(Clone, Copy)]
struct Open {
    method: Option<&'static CStr>,
    start: u64,
    /// The whole inventory's objects' build, for root.setup_inventory_data.
    built: Option<u64>,
}

struct Timing {
    /// The lobby's thread: fill_inventory_contents' (the movie's other callers are not timed).
    lobby: Option<ThreadId>,
    /// fill_inventory_contents' start, until its setup_inventory_data call.
    filling: Option<u64>,
    open: [Option<Open>; DEPTH],
    /// Calls open, those past [`DEPTH`] counted only.
    depth: usize,
}

static TIMING: Lock<Timing> = Lock::new(Timing { lobby: None, filling: None, open: [None; DEPTH], depth: 0 });

const SETUP: &[u8] = b"root.setup_inventory_data";
const UPDATE: &[u8] = b"root.update_inventory_item";

/// fill_inventory_contents' start: on the lobby's thread, its build timed.
pub fn on_fill(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let me = ThreadId::current(thread);
    let now = counter(thread);
    TIMING.with(thread, |timing| {
        if *timing.lobby.get_or_insert(me) == me {
            timing.filling = Some(now);
        }
    });
    Flow::Continue
}

/// Movie::Invoke's start.
pub fn on_invoke(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let me = ThreadId::current(thread);
    let method = lobby_inventory::invoked_method(ctx);
    let now = counter(thread);
    TIMING.with(thread, |timing| {
        if timing.lobby != Some(me) {
            return;
        }
        let built = if method.is_some_and(|m| m.to_bytes() == SETUP) {
            timing.filling.take().map(|start| now.wrapping_sub(start))
        } else {
            None
        };
        if let Some(place) = timing.open.get_mut(timing.depth) {
            *place = Some(Open { method, start: now, built });
        }
        timing.depth += 1;
    });
    Flow::Continue
}

/// Movie::Invoke's end: the call's time logged.
pub fn on_invoked(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let me = ThreadId::current(thread);
    let now = counter(thread);
    let closed = TIMING.with(thread, |timing| {
        if timing.lobby != Some(me) || timing.depth == 0 {
            return None;
        }
        timing.depth -= 1;
        timing.open.get_mut(timing.depth).and_then(Option::take)
    });
    if let Some(open) = closed {
        report(thread, open, now.wrapping_sub(open.start));
    }
    Flow::Continue
}

/// `ticks` of the performance counter in tenths of a millisecond.
fn tenths(thread: &Thread, ticks: u64) -> u32 {
    let frequency = frequency(thread).max(1);
    u32::try_from(divide(ticks.saturating_mul(10_000), frequency)).unwrap_or(u32::MAX)
}

fn report(thread: &Thread, open: Open, ticks: u64) {
    let took = tenths(thread, ticks);
    let name = open.method.map_or(&b"(unnamed)"[..], CStr::to_bytes);
    let inventory = name == SETUP || name == UPDATE;
    if !inventory && took < 10 {
        return;
    }
    let name = core::str::from_utf8(name).unwrap_or("(not text)");
    match open.built {
        Some(built) => {
            let built = tenths(thread, built);
            line(&[
                Piece::Text("lobby timing: "), Piece::Text(name), Piece::Text(" "), Piece::Dec(took / 10), Piece::Text("."),
                Piece::Dec(took % 10), Piece::Text(" ms in the movie, its objects built in "), Piece::Dec(built / 10),
                Piece::Text("."), Piece::Dec(built % 10), Piece::Text(" ms before"),
            ]);
        }
        None => line(&[
            Piece::Text("lobby timing: "), Piece::Text(name), Piece::Text(" "), Piece::Dec(took / 10), Piece::Text("."),
            Piece::Dec(took % 10), Piece::Text(" ms in the movie"),
        ]),
    }
}
