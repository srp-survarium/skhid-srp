//! Patch 292: forced rollbacks in a replay (`SKHID_FORCED_ROLLBACK`, docs/notes/side-state.md).
//! A diagnostic, never players': off, its one hook tests a cell and returns.
//!
//! A replay applies each record at once, in time (replay_sur.md), so its worlds are rolled back
//! far less than a live match's, where nearly every input arrives late and the game loads a kept
//! world up to the event horizon back (500 ms) and plays the ticks again. Patch state kept outside
//! the world that goes wrong across such a load (weapon_pickup's copy of 2026-12-04) is then never
//! met. With `SKHID_FORCED_ROLLBACK=<ms>` (50 to 400, whole ticks), each frame reads the replay's
//! records only up to a depth below the game's own bound, the depth drawn anew each frame in
//! 50..=ms: the records after it are applied a frame later, in the past, through the game's own
//! late-input path (insert_impl lowers the valid mark, move loads the kept world before it and
//! plays the ticks again). Inputs are the same, so a world of a tick, once every input of it is in,
//! is the plain replay's: the run's per-tick hashes (`-dump_hashes`, the last one of each tick)
//! compared with a plain run's show what a rollback changes, and a crash shows what it breaks.
#![forbid(unsafe_code)]

use crate::vostok::log::{line, Piece::*};
use crate::vostok::memory_profile::environment;
use crate::vostok::replay_read::{KeyFrameTest, ReadUntil};
use crate::vostok::{Context, Flow, GameCell, NoExit, Thread};

const VARIABLE: &[u8] = b"SKHID_FORCED_ROLLBACK\0";
const TICK_MS: u32 = 50;
/// The deepest: the event horizon (500 ms) less a frame and a tick, so that no input reaches the
/// game past it (change_input moves those to a tick of its own: another world, not a rollback).
const DEEPEST_MS: u32 = 400;

/// The switch, read once at the first frame of a replay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Switch {
    Unread,
    Off,
    /// No rollback forced, but a missed key frame taken (`SKHID_FORCED_ROLLBACK=0`): the plain run
    /// a forced one is compared with, on the same key frames.
    KeyFrames,
    /// Each frame's depth in 1..=ticks ticks.
    On { ticks: u32 },
}

static SWITCH: GameCell<Switch> = GameCell::new(Switch::Unread);

fn parse(value: Option<&[u8]>) -> Switch {
    let ms = value.and_then(|v| core::str::from_utf8(v).ok()).and_then(|v| v.trim().parse::<u32>().ok());
    match ms {
        Some(0) => Switch::KeyFrames,
        Some(ms) if ms >= TICK_MS => Switch::On { ticks: ms.min(DEEPEST_MS) / TICK_MS },
        _ => Switch::Off,
    }
}

fn switch(thread: &Thread) -> Switch {
    match SWITCH.get(thread) {
        Switch::Unread => {
            let mut value = [0u8; 8];
            let read = parse(environment(thread, VARIABLE, &mut value));
            SWITCH.set(thread, read);
            if read == Switch::KeyFrames {
                line(&[Text("forced rollback: none, key frames taken (SKHID_FORCED_ROLLBACK=0)")]);
            }
            if let Switch::On { ticks } = read {
                line(&[Text("forced rollback: on (SKHID_FORCED_ROLLBACK), depth 50 to "), Dec(ticks * TICK_MS),
                       Text(" ms each frame")]);
            }
            read
        }
        known => known,
    }
}

/// A frame's depth (ms), drawn from the bound itself: the same frames give the same depths.
fn depth(until: u32, ticks: u32) -> u32 {
    // A 16-bit golden-ratio multiplier, mixed twice (patches hold no literal of 2^16 or more).
    let mut x = (until / TICK_MS).wrapping_mul(40_503);
    x ^= x >> 7;
    x = x.wrapping_mul(40_503);
    x ^= x >> 11;
    (1 + x % ticks) * TICK_MS
}

/// `replay.read_until` (read_replay_to's bound, each frame of a replay).
pub fn on_read_until(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Switch::On { ticks } = switch(ctx.thread()) else { return Flow::Continue };
    let until = ReadUntil::at(ctx);
    if let Some(lower) = until.ms().checked_sub(depth(until.ms(), ticks)) {
        until.lower_to(ctx, lower);
    }
    Flow::Continue
}


/// `replay.seek_due` (the replay frame's key-frame test): with the switch on, a key frame a long
/// frame stepped past is taken at the next frame, as the plain replay would take it. Rolled-back
/// frames are longer, and a replay that misses a key frame runs on from its own world, another
/// match than the recording's, until the game gives the key frame up 10 s later.
pub fn on_seek_due(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Switch::On { .. } | Switch::KeyFrames = switch(ctx.thread()) {
        KeyFrameTest::at(ctx).take_missed(ctx);
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_takes_whole_ticks_up_to_the_deepest() {
        assert_eq!(parse(None), Switch::Off);
        assert_eq!(parse(Some(b"off")), Switch::Off);
        assert_eq!(parse(Some(b"20")), Switch::Off);
        assert_eq!(parse(Some(b"0")), Switch::KeyFrames);
        assert_eq!(parse(Some(b"50")), Switch::On { ticks: 1 });
        assert_eq!(parse(Some(b"275")), Switch::On { ticks: 5 });
        assert_eq!(parse(Some(b"9000")), Switch::On { ticks: 8 });
    }

    #[test]
    fn depths_are_whole_ticks_within_the_switch_and_all_met() {
        let mut met = [false; 8];
        for until in (50..200_000).step_by(50) {
            let d = depth(until, 8);
            assert!(d.is_multiple_of(TICK_MS) && (TICK_MS..=DEEPEST_MS).contains(&d));
            met[(d / TICK_MS - 1) as usize] = true;
        }
        assert!(met.iter().all(|&m| m));
        assert!((50..10_000).step_by(50).all(|until| depth(until, 1) == TICK_MS));
    }
}
