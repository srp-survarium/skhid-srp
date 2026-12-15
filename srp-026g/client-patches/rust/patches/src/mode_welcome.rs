//! The start line of srp's modes (patches 142, 171, 270 and 279): at update_ui's
//! mark of the welcome message (`game_world_ui.welcome`, 0x23B36A), once a
//! world as its countdown ends, the line of a mode the game has no text for,
//! the one way for every such mode. The game's own modes show theirs in
//! update_ui before the mark (0x23B336: modes 2, 3 and 4, Blackout's the
//! batteries' mode 2's; Research's 5 by `research_026g.asm`); Freeze Tag has
//! none (its mode notice says how it plays).
//!
//! Each mode says whether a match is its own and what its line needs
//! ([`Welcome`]: `free_for_all::welcome`, `artefact_hunt::welcome`,
//! `catch_battery::welcome`, `arms_race::welcome`); this shows it: the dictionary's text, its
//! `%1$s` the value, for [`MESSAGE_MS`] as the game's welcome.

#![forbid(unsafe_code)]

use core::ffi::CStr;
use core::num::NonZeroU16;

use crate::vostok::{Context, Flow, GameWorldUi, NoExit, Thread};

/// The hud's messages stay this long, as the game's welcome (0x23B35B).
pub const MESSAGE_MS: u32 = 6000;
/// Where a text has its value.
const VALUE: &[u8] = b"%1$s";

/// A match's start line: its mode and what the text says of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Welcome {
    /// Free for all (mode 8) to a kill target: the kills.
    FreeForAll { kills: NonZeroU16 },
    /// Artifact Hunt (mode 13).
    ArtefactHunt,
    /// Catch the Artifact (mode 19): the held time that wins, in seconds, as m:ss.
    CatchTheArtifact { seconds: u32 },
    /// Arms Race (mode 20).
    ArmsRace,
}

impl Welcome {
    /// Its text's key in the dictionaries.
    fn key(self) -> &'static CStr {
        match self {
            Self::FreeForAll { .. } => c"st_start_match_welcome_message_8",
            Self::ArtefactHunt => c"st_start_match_welcome_message_13",
            Self::CatchTheArtifact { .. } => c"st_start_match_welcome_message_19",
            Self::ArmsRace => c"st_start_match_welcome_message_20",
        }
    }

    /// `text` (the key's translation) with its value, into `out`.
    fn line<'o>(self, text: &CStr, out: &'o mut [u8; 0x200]) -> &'o CStr {
        let mut value = [0; 8];
        let value: &[u8] = match self {
            Self::FreeForAll { kills } => decimal(u32::from(kills.get()), &mut value),
            Self::ArtefactHunt | Self::ArmsRace => b"",
            Self::CatchTheArtifact { seconds } => clock(seconds, &mut value),
        };
        with_value(text.to_bytes(), value, out)
    }
}

/// The mark of the welcome message: the line of the mode the match plays,
/// if it is one of srp's.
pub fn on_welcome(ctx: &mut Context) -> Flow<NoExit> {
    let Some(welcome) = of_match(ctx.thread()) else { return Flow::Continue };
    let Some(ui) = GameWorldUi::at_welcome(ctx) else { return Flow::Continue };
    let (mut translated, mut text) = ([0; 0x200], [0; 0x200]);
    let line = welcome.line(ui.translate(welcome.key(), &mut translated), &mut text);
    if let Some(movie) = ui.hud_movie() {
        movie.show_message(line, MESSAGE_MS);
    }
    Flow::Continue
}

/// The match's mode's line: at most one of them plays a match.
fn of_match(thread: &Thread) -> Option<Welcome> {
    crate::free_for_all::welcome(thread)
        .or_else(|| crate::artefact_hunt::welcome(thread))
        .or_else(|| crate::catch_battery::welcome(thread))
        .or_else(|| crate::arms_race::welcome(thread))
}

/// `number` in decimal, into `out`.
fn decimal(number: u32, out: &mut [u8; 8]) -> &[u8] {
    let mut digits = [0u8; 10];
    let mut first = digits.len();
    let mut rest = number;
    loop {
        first -= 1;
        digits[first] = b'0' + (rest % 10) as u8;
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    let digits = &digits[first..];
    let len = digits.len().min(out.len());
    out[..len].copy_from_slice(&digits[digits.len() - len..]);
    &out[..len]
}

/// `seconds` as the timer shows a time, m:ss, into `out`.
fn clock(seconds: u32, out: &mut [u8; 8]) -> &[u8] {
    let mut minutes = [0; 8];
    let minutes = decimal((seconds / 60).min(9999), &mut minutes);
    let seconds = seconds % 60;
    let len = minutes.len();
    out[..len].copy_from_slice(minutes);
    out[len..len + 3].copy_from_slice(&[b':', b'0' + (seconds / 10) as u8, b'0' + (seconds % 10) as u8]);
    &out[..len + 3]
}

/// `text` with each `%1$s` replaced by `number` in decimal, cut to fit `out`.
pub fn with_number<'o>(text: &[u8], number: u16, out: &'o mut [u8; 0x200]) -> &'o CStr {
    let mut value = [0; 8];
    with_value(text, decimal(u32::from(number), &mut value), out)
}

/// `text` (up to its first nul) with each `%1$s` replaced by `value`, cut to
/// fit `out`: a piece that does not fit is left out whole, and so is all
/// after it.
fn with_value<'o>(text: &[u8], value: &[u8], out: &'o mut [u8; 0x200]) -> &'o CStr {
    let room = out.len() - 1;
    let (mut at, mut len) = (0, 0);
    while at < text.len() && text[at] != 0 {
        let piece: &[u8] = if text[at..].starts_with(VALUE) {
            at += VALUE.len();
            value
        } else {
            at += 1;
            &text[at - 1..at]
        };
        if len + piece.len() > room {
            break;
        }
        out[len..len + piece.len()].copy_from_slice(piece);
        len += piece.len();
    }
    out[len] = 0;
    CStr::from_bytes_until_nul(out).unwrap_or(c"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_modes_line_takes_its_value() {
        let mut out = [0xAA; 0x200];
        let kills = Welcome::FreeForAll { kills: NonZeroU16::new(30).unwrap() };
        assert_eq!(kills.line(c"Free for all. First to %1$s kills wins", &mut out), c"Free for all. First to 30 kills wins");
        let held = Welcome::CatchTheArtifact { seconds: 180 };
        assert_eq!(held.line(c"Hold the artifact for %1$s to win", &mut out), c"Hold the artifact for 3:00 to win");
        assert_eq!(Welcome::ArtefactHunt.line(c"Artifact Hunt", &mut out), c"Artifact Hunt");
        let mut value = [0; 8];
        assert_eq!(clock(75, &mut value), b"1:15");
        assert_eq!(clock(3600, &mut value), b"60:00");
    }

    #[test]
    fn a_text_takes_the_number() {
        let mut out = [0xAA; 0x200];
        assert_eq!(with_number(b"First to %1$s kills wins", 30, &mut out), c"First to 30 kills wins");
        assert_eq!(with_number(b"%1$s", 65535, &mut out), c"65535");
        assert_eq!(with_number(b"%1$s / %1$s", 7, &mut out), c"7 / 7");
        assert_eq!(with_number(b"no number, 100%", 0, &mut out), c"no number, 100%");
        assert_eq!(with_number(b"", 30, &mut out), c"");
        assert_eq!(with_number(b"cut\0here", 30, &mut out), c"cut");
        // Cut to the room, never past it: a number that does not fit is left out whole.
        assert_eq!(with_number(&[b'x'; 0x300], 30, &mut out).to_bytes().len(), 0x1FF);
        let mut edge = [b'x'; 0x202];
        edge[0x1FE..].copy_from_slice(VALUE);
        assert_eq!(with_number(&edge, 30, &mut out).to_bytes(), &[b'x'; 0x1FE]);
    }
}
