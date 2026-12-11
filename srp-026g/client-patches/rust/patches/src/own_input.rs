//! Patch 351: an own input the frame comes too late for is put on the
//! current tick, where it can still be sent.
//!
//! A game makes its player's input at its frame's time and, unless the
//! input is a precise one, sends it from the next grid tick: the first
//! frame at or after that tick moves the input onto it, replays its world
//! from before it and sends it. The sender takes only inputs newer than its
//! horizon (500 ms). So when the frame after an input comes half a second
//! or more late, the input goes into the game's own world at its old tick
//! and is sent to nobody: the worlds differ from that tick on, and the game
//! is resynced. A frame less late sends the input, late by the gap: every
//! other game replays that far back, or the server refuses it and the game
//! has to take it back.
//!
//! Nobody has the input yet at that moment, so its tick is still the
//! game's to choose. Once the frame is [`REACH_MS`] or more past the
//! input's own tick the input is put on the last tick before the frame
//! instead: the game's own code moves it there, replays its world from the
//! state before the input's old time (all of the history is still held:
//! this is before the frame moves the world) and sends it as an input of
//! this frame. What the player gets: the keys and the turn made just before
//! the hitch act after it, not during it.
//!
//! Decided in the two snaps (player inputs, kit choices), which only an
//! own, plain, unsent input reaches with a tick that is not its own time.
#![forbid(unsafe_code)]

use crate::vostok::log::{Limited, Piece::{Dec, Text}};
use crate::vostok::own_input::{Current, Snap, Standing, Which};
use crate::vostok::{Context, Flow, NoExit};

/// How far behind the frame an input's own tick may be and the input still
/// go out at it, ms. The longest way an input may take to the server and
/// land at its tick is the same number in the bound draft #3547 proposes: what is
/// later than this the others would not be given at its tick anyway.
pub const REACH_MS: u32 = 150;

/// The tick an own input goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    /// The game's: the first at or after the input's time. Also its answer
    /// for a tick still ahead of the frame (the input waits).
    Own,
    /// The last one before the frame.
    Current(Current),
}

/// Where `snap`'s input goes.
pub fn tick(snap: &Snap) -> Tick {
    let Standing::Own { newer } = snap.standing else { return Tick::Own };
    // on its tick already (sent from there, or about to be), or its tick not reached
    if snap.tick == snap.time || !snap.tick.not_after(snap.now) || snap.now.since(snap.tick) < REACH_MS {
        return Tick::Own;
    }
    let Some(current) = snap.current else { return Tick::Own };
    // the current tick lies after the input's own, and before every newer input of the list (the one
    // this frame made is at the frame's time, after it); anything else is not this patch's case
    let ahead = current.time().since(snap.tick);
    if ahead == 0 || ahead >= 1 << 31 || newer.is_some_and(|newer| newer.not_after(current.time())) {
        return Tick::Own;
    }
    Tick::Current(current)
}

static STAMPED: Limited = Limited::new("put on the current tick");

fn on_snap(ctx: &mut Context<'_>, which: Which) -> Flow<NoExit> {
    let Some(snap) = Snap::at(ctx, which) else { return Flow::Continue };
    match tick(&snap) {
        Tick::Own => Flow::Continue,
        Tick::Current(current) => {
            let what = match which {
                Which::Player => "own_input: the input of ",
                Which::Kit => "own_input: the kit choice of ",
            };
            STAMPED.line(ctx.thread(), &[Text(what), Dec(snap.time.0), Text(" ms goes on "), Dec(current.time().0),
                                         Text(", not "), Dec(snap.tick.0), Text(": the frame is at "), Dec(snap.now.0)]);
            snap.put_on(ctx, current)
        }
    }
}

/// `own_input.snap_tick`: snap_input<player_input> making an own input's tick.
pub fn on_snap_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    on_snap(ctx, Which::Player)
}

/// `own_input.kit_snap_tick`: the same of a kit choice.
pub fn on_kit_snap_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    on_snap(ctx, Which::Kit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vostok::types::GameTime;

    const ORIGIN: GameTime = GameTime(50);

    /// An own input made at `time`, met by a frame at `now`.
    fn snap(time: u32, now: u32) -> Snap {
        Snap {
            now: GameTime(now),
            time: GameTime(time),
            tick: GameTime(time.div_ceil(50) * 50),
            current: Current::before(GameTime(now), ORIGIN),
            standing: Standing::Own { newer: None },
        }
    }

    fn current(snap: &Snap) -> Option<u32> {
        match tick(snap) {
            Tick::Own => None,
            Tick::Current(current) => Some(current.time().0),
        }
    }

    #[test]
    fn a_frame_in_reach_keeps_the_games_tick() {
        // the next frame, 19 ms on (the tick itself), and frames of 100 and 168 ms: the tick is under 150 ms behind
        for gap in [19, 100, 168] {
            assert_eq!(current(&snap(57_731, 57_731 + gap)), None, "{gap}");
        }
        // its tick not reached: the input waits, as the game has it
        assert_eq!(current(&snap(57_731, 57_740)), None);
    }

    #[test]
    fn a_late_frame_puts_the_input_on_the_tick_before_it() {
        // the local match's numbers: an input at 57.731, the next frame at 58.492
        assert_eq!(current(&snap(57_731, 58_492)), Some(58_450));
        for (gap, tick) in [(400, 58_100), (600, 58_300), (1_500, 59_200)] {
            assert_eq!(current(&snap(57_731, 57_731 + gap)), Some(tick), "{gap}");
        }
        // exactly the reach behind: late
        assert_eq!(current(&snap(57_731, 57_900)), Some(57_850));
        assert_eq!(current(&snap(57_731, 57_899)), None);
        // a frame on a tick takes the tick before it, so an input the frame makes at its time stays after
        assert_eq!(current(&snap(57_731, 58_500)), Some(58_450));
    }

    #[test]
    fn an_input_on_its_tick_stays() {
        // sent from there long ago, or about to be: its time is its tick
        assert_eq!(current(&snap(57_750, 58_492)), None);
    }

    #[test]
    fn only_a_plain_own_input_moves() {
        let late = snap(57_731, 58_492);
        assert_eq!(tick(&Snap { standing: Standing::Precise, ..late }), Tick::Own);
        assert_eq!(tick(&Snap { standing: Standing::Shared, ..late }), Tick::Own);
        // the frame's own new input, at its time, is after the current tick
        assert_eq!(current(&Snap { standing: Standing::Own { newer: Some(GameTime(58_492)) }, ..late }), Some(58_450));
        // an input between: the order of the list is kept, the game's tick stays
        for newer in [57_800, 58_450] {
            assert_eq!(tick(&Snap { standing: Standing::Own { newer: Some(GameTime(newer)) }, ..late }), Tick::Own);
        }
    }

    #[test]
    fn a_world_at_its_origin_keeps_the_games_tick() {
        assert_eq!(tick(&Snap { current: None, ..snap(57_731, 58_492) }), Tick::Own);
    }
}
