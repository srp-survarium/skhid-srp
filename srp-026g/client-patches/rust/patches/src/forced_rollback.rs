//! Patch 292: forced rollbacks in a replay (`SKHID_FORCED_ROLLBACK`, docs/notes/side-state.md).
//! A diagnostic, never players': off, its replay hooks are never written (installed on demand at
//! the process's start when the switch is set), so the replay code is the game's byte for byte.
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
use crate::vostok::exact_world::Hashed;
use crate::vostok::files::{self, File, Path};
use crate::vostok::replay_read::{self, KeyFrameTest, ReadUntil};
use crate::vostok::{Context, Flow, ForcedRollbackOnHashedExit, ForcedRollbackOnMoveToCursorExit, GameCell, NoExit, Thread};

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
    /// Every frame the same depth, `ticks` ticks (`SKHID_FORCED_ROLLBACK=<ms>f`): from 100 ms on, every
    /// record is applied after the world passed its time, so two runs roll back alike.
    Fixed { ticks: u32 },
}

static SWITCH: GameCell<Switch> = GameCell::new(Switch::Unread);

fn parse(value: Option<&[u8]>) -> Switch {
    let text = value.and_then(|v| core::str::from_utf8(v).ok()).map(str::trim);
    if let Some(ms) = text.and_then(|t| t.strip_suffix('f')).and_then(|t| t.parse::<u32>().ok()) {
        return if ms >= TICK_MS { Switch::Fixed { ticks: ms.min(DEEPEST_MS) / TICK_MS } } else { Switch::Off };
    }
    match text.and_then(|t| t.parse::<u32>().ok()) {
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
            if let Switch::Fixed { ticks } = read {
                line(&[Text("forced rollback: on (SKHID_FORCED_ROLLBACK), depth "), Dec(ticks * TICK_MS), Text(" ms every frame")]);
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

/// `memory.arenas_ready` (the process's start): the replay hooks written when the switch is set,
/// and `SKHID_WORLD_DUMP` read.
pub fn on_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    read_dump(ctx.thread());
    let mut value = [0u8; 8];
    if parse(environment(ctx.thread(), VARIABLE, &mut value)) != Switch::Off
        && let Err(refused) = replay_read::start_forced_rollback(ctx)
    {
        let why = match refused {
            replay_read::StartRefused::NotTheStart => "not the start",
            replay_read::StartRefused::Site(_) => "a site is not the game's",
        };
        line(&[Text("forced rollback: SKHID_FORCED_ROLLBACK set, the replay hooks not written: "), Text(why)]);
    }
    Flow::Continue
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

/// The bound `ticks` ticks below the game's, every frame.
fn fixed(ctx: &mut Context<'_>, ticks: u32) -> Flow<NoExit> {
    let until = ReadUntil::at(ctx);
    if let Some(lower) = until.ms().checked_sub(ticks * TICK_MS) {
        until.lower_to(ctx, lower);
    }
    Flow::Continue
}

/// `replay.read_until` (read_replay_to's bound, each frame of a replay).
pub fn on_read_until(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let deep = match switch(ctx.thread()) {
        Switch::On { ticks } => move |until| depth(until, ticks),
        Switch::Fixed { ticks } => return fixed(ctx, ticks),
        _ => return Flow::Continue,
    };
    let until = ReadUntil::at(ctx);
    if let Some(lower) = until.ms().checked_sub(deep(until.ms())) {
        until.lower_to(ctx, lower);
    }
    Flow::Continue
}


/// `replay.seek_due` (the replay frame's key-frame test): with the switch on, a key frame a long
/// frame stepped past is taken at the next frame, as the plain replay would take it. Rolled-back
/// frames are longer, and a replay that misses a key frame runs on from its own world, another
/// match than the recording's, until the game gives the key frame up 10 s later.
pub fn on_seek_due(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Switch::On { .. } | Switch::Fixed { .. } | Switch::KeyFrames = switch(ctx.thread()) {
        KeyFrameTest::at(ctx).take_missed(ctx);
    }
    Flow::Continue
}


/// `SKHID_WORLD_DUMP=<from>-<to>` (ms): each world of a whole tick in that window that the game
/// hashes is written to `world_dump\<time>.bin` beside the exe (its body, from the mask on, as
/// srp-world-diff reads it), again at each run of the tick, so the file holds the tick's last run.
/// Read once at the process's start ([`on_start`]): the hash's own path reads no environment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dump {
    Off,
    Window { from: u32, to: u32 },
}

static DUMP: GameCell<Dump> = GameCell::new(Dump::Off);
const DUMP_VARIABLE: &[u8] = b"SKHID_WORLD_DUMP\0";

fn parse_window(value: Option<&[u8]>) -> Dump {
    let text = value.and_then(|v| core::str::from_utf8(v).ok()).map(str::trim);
    let window = text.and_then(|t| t.split_once('-')).and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
    match window {
        Some((from, to)) if from <= to => Dump::Window { from, to },
        _ => Dump::Off,
    }
}

/// `SKHID_WORLD_DUMP` read, at the start.
fn read_dump(thread: &Thread) {
    let mut value = [0u8; 24];
    let read = parse_window(environment(thread, DUMP_VARIABLE, &mut value));
    if let Dump::Window { from, to } = read {
        files::create_folder(Path::new(b"world_dump\0").unwrap_or(Path::EMPTY));
        line(&[Text("world dump: on (SKHID_WORLD_DUMP), "), Dec(from), Text(" to "), Dec(to), Text(" ms")]);
    }
    DUMP.set(thread, read);
}

/// The file name of a tick's world: `world_dump\<time>.bin`, NUL-ended.
fn dump_name(time: u32, into: &mut [u8; 32]) -> Option<Path<'_>> {
    let prefix = b"world_dump\\";
    into[..prefix.len()].copy_from_slice(prefix);
    let mut digits = [0u8; 10];
    let mut n = time;
    let mut len = 0;
    loop {
        digits[len] = b'0' + (n % 10) as u8;
        len += 1;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    let mut at = prefix.len();
    for &d in digits[..len].iter().rev() {
        into[at] = d;
        at += 1;
    }
    into[at..at + 5].copy_from_slice(b".bin\0");
    Path::new(&into[..at + 5])
}

/// `world_hash.serialized` (after patch 211's copy): a tick of the window written out.
pub fn on_hashed(ctx: &mut Context<'_>) -> Flow<ForcedRollbackOnHashedExit> {
    let Dump::Window { from, to } = DUMP.get(ctx.thread()) else { return Flow::Continue };
    let Some(hashed) = Hashed::at(ctx) else { return Flow::Continue };
    if !hashed.time.is_multiple_of(TICK_MS) || hashed.time < from || hashed.time > to {
        return Flow::Continue;
    }
    let mut name = [0u8; 32];
    if let Some(mut file) = dump_name(hashed.time, &mut name).and_then(File::create_always) {
        file.write(hashed.body);
    }
    Flow::Continue
}


/// `replay.move_to_cursor` (read_replay_to moving the world to the time of the record it read last,
/// before it reads the next): with the switch on, skipped. A record is then applied at its own time
/// with the world where the frame left it: after its time (a late input: the game's insert marks the
/// rollback, the frame's move plays it), or before it (it waits in the history for its time), as a
/// match's game takes an input. Played, the move takes the world back to a record's time behind it
/// (a frame's load of an older world, which no match does) and applies inputs at a rewound world.
pub fn on_move_to_cursor(ctx: &mut Context<'_>) -> Flow<ForcedRollbackOnMoveToCursorExit> {
    match switch(ctx.thread()) {
        Switch::On { .. } | Switch::Fixed { .. } | Switch::KeyFrames => Flow::Exit(ForcedRollbackOnMoveToCursorExit::Skipped),
        _ => Flow::Continue,
    }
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
        assert_eq!(parse(Some(b"200f")), Switch::Fixed { ticks: 4 });
        assert_eq!(parse(Some(b"20f")), Switch::Off);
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
