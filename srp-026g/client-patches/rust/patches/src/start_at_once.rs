//! Patch 310: a match made for one place plays from its first entry
//! (client_patch.md "A match of one starts at once"; the owner, 2026-12-06:
//! "awaiting match in 1vs0 should not happen at all").
//!
//! The game's time rule (timelimit_rule_core) waits for its players, counts
//! down the mode config's `countdown_time` (20 s in every config) with the
//! warmup camera, and only then begins play. The countdown is the time the
//! others have to load in; a match made for one place has nobody to load, and
//! its one player sat through the 20 s alone. srp marks such a match in its
//! block after the options ("SRPX", tag 12, one byte 1: static_info.rs
//! `Start::AtOnce`), decided once when the match is made and the same in
//! every static info of it (a late joiner's, a replay's), and the rule's
//! constructor (`time_rule.countdown`, 0x317E92) then stores a countdown of
//! 0 ms: the rule goes from waiting to the countdown at the first entry and
//! to play at its next tick, by its own code (logic_tick 0x318100), with
//! every event of a match's start as in any match.
//!
//! The options last read decide (a match's or a replay's), as for patches 65
//! and 160: the world's rules are made after them. A match without the entry
//! (every match of two places or more, an older server's, an older
//! recording) keeps the config's countdown. The server's copy of the rule
//! counts the same (`rules::TimelimitParams::of`).

#![forbid(unsafe_code)]

use crate::vostok::parse::Reader;
use crate::vostok::{Context, Flow, GameCell, NoExit, OptionsRead, Reg};

/// srp's block after the options: its magic, then `{u8 tag, u8 len, bytes}`.
const SRPX: [u8; 4] = *b"SRPX";
/// A match that plays from its first entry: one byte, 1 (the server's
/// `SRPX_START_AT_ONCE`).
const TAG_START_AT_ONCE: u8 = 12;

/// When the play of the match whose options were last read begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Start {
    /// After the mode config's countdown: a match without the entry, or no
    /// options read yet.
    Countdown,
    /// With its first entry: the time rule counts down 0 ms.
    AtOnce,
}

impl Start {
    /// What srp's block after the options says: an entry of another tag is
    /// stepped over, a cut one ends the block.
    fn of_match(mut rest: Reader<'_>) -> Start {
        if rest.array::<4>() != Some(SRPX) {
            return Start::Countdown;
        }
        let mut start = Start::Countdown;
        while let (Some(tag), Some(len)) = (rest.u8(), rest.u8()) {
            let Some(entry) = rest.take(usize::from(len)) else { break };
            if (tag, entry) == (TAG_START_AT_ONCE, &[1][..]) {
                start = Start::AtOnce;
            }
        }
        start
    }

    /// The countdown the time rule is built with, of the config's `config_ms`.
    fn countdown_ms(self, config_ms: u32) -> u32 {
        match self {
            Start::Countdown => config_ms,
            Start::AtOnce => 0,
        }
    }
}

static START: GameCell<Start> = GameCell::new(Start::Countdown);

fn options_read(ctx: &Context<'_>, read: Option<OptionsRead<'_>>) -> Flow<NoExit> {
    let start = read.map_or(Start::Countdown, |read| Start::of_match(read.rest()));
    START.set(ctx.thread(), start);
    Flow::Continue
}

/// process_static_match_info after its deserialize (0x27B92D).
pub fn on_static_info(ctx: &mut Context<'_>) -> Flow<NoExit> {
    options_read(ctx, OptionsRead::at_static_info(ctx))
}

/// A replay's chunk 1 after its deserialize (0x1F0971).
pub fn on_replay_options(ctx: &mut Context<'_>) -> Flow<NoExit> {
    options_read(ctx, OptionsRead::at_replay(ctx))
}

/// timelimit_rule_core's constructor storing its countdown (0x317E92): ECX
/// the config's, in ms, as the store after this takes it.
pub fn on_countdown(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let countdown = START.get(ctx.thread()).countdown_ms(ctx.reg(Reg::Ecx));
    ctx.set_reg(Reg::Ecx, countdown);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_alone_starts_a_match_at_once() {
        let start = |bytes: &'static [u8]| Start::of_match(Reader::new(bytes));
        for bytes in [&b"SRPX\x0c\x01\x01"[..], b"SRPX\x08\x01\x01\x0c\x01\x01", b"SRPX\x09\x03xyz\x0c\x01\x01\x04\x02\x2c\x01"] {
            assert_eq!(start(bytes), Start::AtOnce, "{bytes:?}");
        }
        // No block, a block without it, another value or length, a cut entry, another magic.
        for bytes in [&b""[..], b"SRPX", b"SRPX\x08\x01\x01", b"SRPX\x0c\x01\x00", b"SRPX\x0c\x02\x01\x01", b"SRPX\x0c\x01", b"SRPY\x0c\x01\x01"] {
            assert_eq!(start(bytes), Start::Countdown, "{bytes:?}");
        }
        assert_eq!((Start::AtOnce.countdown_ms(20_000), Start::Countdown.countdown_ms(20_000)), (0, 20_000));
    }
}
