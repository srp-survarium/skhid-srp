//! Patch 277: a resync's world carries its replay (`srp_validate::carried`,
//! match.md section 30), and no world older than the newest 0xE5 taken loads.
//!
//! - **The replay.** Patch 87 parses the world and the replay it carries,
//!   and once it has taken them hands the replay here ([`feed`]): each
//!   message goes to its own handler before the load. The input lists and
//!   events outlive the load (0xE8 loads in mode 1), so its catch-up plays
//!   them; a copy of a relay that comes after the load is a duplicate by
//!   time.
//! - **No older world after a newer 0xE5.** The 0xE5 handler takes a
//!   generation newer than the last world loaded and does not store it
//!   (0x27B570); the 0xE8 handler takes one at least as new as that world
//!   (0x27C006). So after a sync done again (g, then g + 1), world g, its
//!   parts still sent again for their 1.75 s, could complete and load while
//!   g + 1's is on its way: the game then has a history and a clock, and
//!   g + 1's replay, fed before its load, would be moved (`change_input`
//!   0x1FAD1E). The newest 0xE5 generation taken is kept here, and a world
//!   older than it is skipped before patch 87 (order 1): not loaded, no
//!   receipt (the server has moved on to the newer one).
#![forbid(unsafe_code)]

use srp_validate::carried::Carried;

use crate::vostok::{
    closing_client, Context, Flow, GameCell, NoExit, SetTime, WorldLoad, WorldReplayOnRawExit,
    WorldReplayOnUnpackedExit,
};

/// The newest 0xE5 generation a client took in its match.
#[derive(Clone, Copy)]
struct Timed {
    client: u32,
    generation: u8,
}
static TIMED: GameCell<Option<Timed>> = GameCell::new(None);

/// Whether generation `a` is after `b` as the game counts them: ahead by 1
/// to 127, mod 256 (its 0xE5 test, 0x27B5A9..0x27B5CD).
fn after(a: u8, b: u8) -> bool {
    (1..=127).contains(&a.wrapping_sub(b))
}

/// The newest 0xE5 generation after the client takes `set`'s, if it does.
fn timed(record: Option<Timed>, set: &SetTime) -> Option<Timed> {
    if !after(set.generation, set.loaded) {
        return record;
    }
    let taken = Timed { client: set.client, generation: set.generation };
    match record {
        // Its match has a world: a late copy of an older 0xE5 is no newer.
        Some(kept) if kept.client == set.client && set.loaded != 0xFF && after(kept.generation, set.generation) => {
            Some(kept)
        }
        _ => Some(taken),
    }
}

/// Whether a world of `generation` on `client` is older than an 0xE5 it took.
fn stale(record: Option<Timed>, client: u32, generation: u8) -> bool {
    record.is_some_and(|kept| kept.client == client && after(kept.generation, generation))
}

pub fn on_set_time(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(set) = SetTime::at(ctx) {
        TIMED.set(ctx.thread(), timed(TIMED.get(ctx.thread()), &set));
    }
    Flow::Continue
}

pub fn on_unpacked(ctx: &mut Context<'_>) -> Flow<WorldReplayOnUnpackedExit> {
    let Some(load) = WorldLoad::at_unpacked(ctx) else { return Flow::Continue };
    if skipped(ctx, load) { Flow::Exit(WorldReplayOnUnpackedExit::Refused) } else { Flow::Continue }
}

pub fn on_raw(ctx: &mut Context<'_>) -> Flow<WorldReplayOnRawExit> {
    let Some(load) = WorldLoad::at_raw(ctx) else { return Flow::Continue };
    if skipped(ctx, load) { Flow::Exit(WorldReplayOnRawExit::Refused) } else { Flow::Continue }
}

/// Skips the world if it is older than the newest 0xE5 taken.
fn skipped(ctx: &Context<'_>, load: WorldLoad<'_>) -> bool {
    if !stale(TIMED.get(ctx.thread()), load.client_key(), load.generation()) {
        return false;
    }
    load.skip();
    true
}

/// The match closes on its client: its 0xE5s are of no later match.
pub fn on_close(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let client = closing_client(ctx);
    if TIMED.get(ctx.thread()).is_some_and(|kept| Some(kept.client) == client) {
        TIMED.set(ctx.thread(), None);
    }
    Flow::Continue
}

/// The replay a world patch 87 took carries (`world` its time and body's
/// bytes): each message to its handler, then the packet's reader of a raw
/// world ends at the world.
pub fn feed(load: &WorldLoad<'_>, world: usize, replay: Carried<'_>) {
    for message in replay.messages() {
        load.feed(message);
    }
    load.end_at_world(world);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(generation: u8, loaded: u8) -> SetTime {
        SetTime { client: 1, generation, loaded }
    }

    #[test]
    fn a_world_older_than_the_newest_set_time_taken_is_stale() {
        // Loaded g = 4; 0xE5(5) taken, then 0xE5(6) after a sync done again.
        let record = timed(timed(None, &set(5, 4)), &set(6, 4));
        assert!(stale(record, 1, 5));
        assert!(!stale(record, 1, 6));
        assert!(!stale(record, 2, 5));
        // A late copy of 0xE5(5) keeps 6.
        assert!(stale(timed(record, &set(5, 4)), 1, 5));
        // Across 255 and 0.
        let wrapped = timed(None, &set(1, 254));
        assert!(stale(wrapped, 1, 255) && !stale(wrapped, 1, 1));
        // A new match (no world loaded yet) starts over.
        assert!(!stale(timed(record, &set(0, 0xFF)), 1, 0));
    }
}
