//! Report an unreadable replay as a user error, before either native assertion,
//! and refuse a replay this game does not play.
//!
//! The server gives a game only the replays its revision plays (the
//! recording's games all of the last simulation change's revision or later,
//! none newer than the asker's: `session::v026g::replays`), but a `.sur`
//! kept from before an update is opened with no server: a rev82 replay in a
//! rev83 game read its items' modifications from rev83's tables and crashed
//! at 0x2F1974 (`item_config_cook::translate_query`, a row 83 took out). srp
//! writes which revisions recorded the match into the version chunk's first
//! string (`match-server`'s `sur::Recorded`, which the reader skips); the
//! game reads it before it reads anything else of the file, by the same rule
//! as the server's, and a replay it does not play is told and closed.
#![forbid(unsafe_code)]

use crate::vostok::baker;
use crate::vostok::log::{self, Piece::*};
use crate::vostok::replay_file::{self, VersionWords};
use crate::vostok::{Context, Flow, NoExit};

pub fn before_open(ctx: &mut Context<'_>) -> Flow<NoExit> {
    replay_file::return_open_errors(ctx);
    Flow::Continue
}

pub fn open_result(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(failure) = replay_file::failure(ctx) {
        failure.tell_and_exit();
    }
    Flow::Continue
}

pub fn version_read(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let words = VersionWords::at(ctx);
    let own = baker::revision();
    let recorded = Recorded::of(words.as_bytes());
    let oldest = oldest_played(own);
    let Some(refusal) = refusal(recorded, own, oldest) else {
        return Flow::Continue;
    };
    let (from, to) = match recorded {
        Recorded::Revisions { from, to } => (u32::from(from), u32::from(to)),
        Recorded::NoPlayers | Recorded::Unknown => (0, 0),
    };
    log::line(&[
        Text("replay_file: refused, recorded by revisions "),
        Dec(from),
        Text("-"),
        Dec(to),
        Text(" (0: not said), this game "),
        Dec(u32::from(own)),
        Text(", the oldest it plays "),
        Dec(u32::from(oldest)),
    ]);
    replay_file::tell_and_exit(&message(refusal, own), c"Skhid - Can't play this replay")
}

/// Who recorded a replay, by its version chunk's first string: srp's words
/// (`skhid revisions 82-83`, `skhid no players`); anything else, and the
/// empty string of every file made before srp wrote them, says nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Recorded {
    Revisions { from: u8, to: u8 },
    NoPlayers,
    Unknown,
}

impl Recorded {
    fn of(words: &[u8]) -> Self {
        if words == b"skhid no players" {
            return Self::NoPlayers;
        }
        let span = words.strip_prefix(b"skhid revisions ").and_then(|span| {
            let dash = span.iter().position(|&b| b == b'-')?;
            Some((revision(&span[..dash])?, revision(&span[dash + 1..])?))
        });
        match span {
            Some((from, to)) if from <= to => Self::Revisions { from, to },
            _ => Self::Unknown,
        }
    }
}

/// A revision as srp writes it: 1 to 255, in decimal, no leading zero.
fn revision(digits: &[u8]) -> Option<u8> {
    if digits.is_empty() || digits.len() > 3 || digits[0] == b'0' || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let value = digits.iter().fold(0u32, |value, &d| value * 10 + u32::from(d - b'0'));
    u8::try_from(value).ok()
}

/// Why this game does not play a replay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refusal {
    /// Recorded by games before the last change of what a match computes.
    Older { from: u8 },
    /// Recorded by a game newer than this one.
    Newer { to: u8 },
    /// The file does not say who recorded it.
    Unknown,
}

/// The server's rule (`replays::Sidecar::refusal`): every game of the
/// recording of `oldest` or later and none newer than `own`.
fn refusal(recorded: Recorded, own: u8, oldest: u8) -> Option<Refusal> {
    match recorded {
        Recorded::NoPlayers => None,
        Recorded::Unknown => Some(Refusal::Unknown),
        Recorded::Revisions { from, .. } if from < oldest => Some(Refusal::Older { from }),
        Recorded::Revisions { to, .. } if to > own => Some(Refusal::Newer { to }),
        Recorded::Revisions { .. } => None,
    }
}

/// The last change of what a match computes, from the server's own list
/// (`simulation_changes.tsv`, read when the exe is built): its last numbered
/// row, and whether a `next` row follows it.
const LAST_CHANGE: (u8, bool) = last_change(
    include_str!("../../../../crates/session/src/v026g/simulation_changes.tsv").as_bytes(),
);

const fn last_change(text: &[u8]) -> (u8, bool) {
    let (mut at, mut last, mut next) = (0, 0u32, false);
    while at < text.len() {
        let start = at;
        while at < text.len() && text[at] != b'\n' {
            at += 1;
        }
        let line = start;
        at += 1;
        if line == at - 1 || text[line] == b'#' {
            continue;
        }
        if text.len() >= line + 5 && text[line] == b'n' && text[line + 1] == b'e' && text[line + 2] == b'x'
            && text[line + 3] == b't' && text[line + 4] == b'\t'
        {
            next = true;
            continue;
        }
        let (mut digit, mut value) = (line, 0u32);
        while digit < text.len() && text[digit].is_ascii_digit() {
            value = value * 10 + (text[digit] - b'0') as u32;
            digit += 1;
        }
        assert!(digit > line && digit < text.len() && text[digit] == b'\t' && value > last && value <= 255);
        assert!(!next, "a row after `next`");
        last = value;
    }
    (last as u8, next)
}

/// The oldest revision whose recordings a game of `own` plays: the last
/// change's. A `next` change is the release's own revision: a release
/// builds its exe with that number, above the last row's; a build that says
/// the last release's revision (a test build) takes the last row.
fn oldest_played(own: u8) -> u8 {
    oldest_of(LAST_CHANGE, own)
}

fn oldest_of((last, next): (u8, bool), own: u8) -> u8 {
    if next && own > last { own } else { last }
}

/// The box's text, NUL-terminated.
fn message(refusal: Refusal, own: u8) -> [u8; 400] {
    let mut text = BoxText::default();
    match refusal {
        Refusal::Older { from } => {
            text.push(b"This replay was recorded by an older version of the game (revision ");
            text.number(from);
            text.push(b"), which plays matches differently. Your game (revision ");
            text.number(own);
            text.push(b") cannot play it.");
        }
        Refusal::Newer { to } => {
            text.push(b"This replay was recorded by a newer version of the game (revision ");
            text.number(to);
            text.push(b"). Update your game with the launcher to watch it.");
        }
        Refusal::Unknown => {
            text.push(b"This replay file does not say which version of the game recorded it (it was made before replays said so). Your game cannot play it.");
        }
    }
    text.push(b"\r\n\r\nThis replay window will now close.");
    text.bytes
}

/// A NUL-terminated ANSI text that grows to its room less one byte.
struct BoxText {
    bytes: [u8; 400],
    len: usize,
}

impl Default for BoxText {
    fn default() -> Self {
        Self { bytes: [0; 400], len: 0 }
    }
}

impl BoxText {
    fn push(&mut self, part: &[u8]) {
        for &byte in part {
            if self.len + 1 < self.bytes.len() {
                self.bytes[self.len] = byte;
                self.len += 1;
            }
        }
    }

    fn number(&mut self, value: u8) {
        let digits = [value / 100, value / 10 % 10, value % 10];
        let first = digits.iter().position(|&d| d != 0).unwrap_or(2);
        for &d in &digits[first..] {
            self.push(&[b'0' + d]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    #[test]
    fn srps_words_are_read() {
        assert_eq!(Recorded::of(b"skhid revisions 82-83"), Recorded::Revisions { from: 82, to: 83 });
        assert_eq!(Recorded::of(b"skhid revisions 255-255"), Recorded::Revisions { from: 255, to: 255 });
        assert_eq!(Recorded::of(b"skhid no players"), Recorded::NoPlayers);
        for other in [&b""[..], b"skhid revisions 83-82", b"skhid revisions 082-83", b"skhid revisions 82-256",
                      b"skhid revisions 82", b"skhid revisions -83", b"skhid revisions 0-1", b"x"] {
            assert_eq!(Recorded::of(other), Recorded::Unknown, "{}", core::str::from_utf8(other).unwrap());
        }
    }

    #[test]
    fn the_servers_rule() {
        let revisions = |from, to| Recorded::Revisions { from, to };
        assert_eq!(refusal(revisions(83, 83), 83, 83), None);
        assert_eq!(refusal(revisions(83, 84), 84, 83), None);
        // The owner's crash: a rev82 replay kept, the game updated to 83.
        assert_eq!(refusal(revisions(82, 82), 83, 83), Some(Refusal::Older { from: 82 }));
        assert_eq!(refusal(revisions(82, 83), 83, 83), Some(Refusal::Older { from: 82 }));
        assert_eq!(refusal(revisions(83, 84), 83, 83), Some(Refusal::Newer { to: 84 }));
        assert_eq!(refusal(Recorded::Unknown, 83, 83), Some(Refusal::Unknown));
        assert_eq!(refusal(Recorded::NoPlayers, 83, 200), None);
    }

    #[test]
    fn the_oldest_is_the_last_change() {
        assert_eq!(oldest_of((83, false), 83), 83);
        assert_eq!(oldest_of((83, false), 84), 83);
        // `next`: the release that builds with 84 is the change.
        assert_eq!(oldest_of((83, true), 84), 84);
        // A test build says the last release's revision.
        assert_eq!(oldest_of((83, true), 83), 83);
        let list = b"# a comment\n#\n11\tthe first\n82\tone\n83\tanother\n";
        assert_eq!(last_change(list), (83, false));
        assert_eq!(last_change(b"82\tone\n83\tanother\nnext\tpending\n"), (83, true));
        let real = include_str!("../../../../crates/session/src/v026g/simulation_changes.tsv");
        let rows: Vec<&str> = real.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        let last = rows.iter().rev().find_map(|r| r.split('\t').next()?.parse::<u8>().ok()).unwrap();
        assert_eq!(LAST_CHANGE, (last, rows.last().unwrap().starts_with("next\t")));
    }

    #[test]
    fn the_box_says_why() {
        let text = |refusal| {
            let bytes = message(refusal, 83);
            let end = bytes.iter().position(|&b| b == 0).unwrap();
            std::string::String::from_utf8(bytes[..end].to_vec()).unwrap()
        };
        let older = text(Refusal::Older { from: 82 });
        assert!(older.contains("older version of the game (revision 82)") && older.contains("(revision 83) cannot"));
        assert!(text(Refusal::Newer { to: 100 }).contains("newer version of the game (revision 100)"));
        assert!(text(Refusal::Unknown).ends_with("This replay window will now close."));
    }
}
