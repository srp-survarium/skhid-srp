//! The mission report: the lobby's message with a mission's facts for one player, which the results screen shows
//! (`docs/notes/mission_report.md`). One definition for the server that writes it ([`write()`]) and the game that
//! reads it ([`Report::read`]).
//!
//! A message is its type, the match's id, and parts: each a tag, its length and its bytes. A reader skips a part it
//! does not know and the bytes of a part past what it knows, so a later field goes at a part's end. All numbers are
//! little-endian; a string is a length of one byte and UTF-8.

#![no_std]
#![forbid(unsafe_code)]

mod read;
mod write;

#[cfg(test)]
mod tests;

pub use read::{Items, Outcomes, Report, Tasks};
pub use write::write;

/// The message's type among the lobby's (`ServerId::MissionReport`).
pub const MESSAGE: u8 = 0xA8;
/// No message has more tasks.
pub const MOST_TASKS: usize = 32;
/// A mission has at most three stashes, so no message has more stash items: the results screen's box holds three.
pub const MOST_ITEMS: usize = 3;
/// No stash item is longer: the longest item the lobby writes, eight modifications and three upgrades, is 111 bytes.
pub const MOST_ITEM: usize = 128;
/// No message has more outcomes.
pub const MOST_OUTCOMES: usize = 8;
/// No message is longer: more than the longest the writer makes (about 17 KiB, every string at its longest), with room
/// for later fields.
pub const MOST_BYTES: usize = 20 * 1024;
/// No string is longer; the writer cuts a longer one at a letter's end.
pub const MOST_TEXT: usize = u8::MAX as usize;

/// The parts' tags.
const HEAD: u8 = 1;
const TIME: u8 = 2;
const TASKS: u8 = 3;
const STASHES: u8 = 4;
const OUTCOMES: u8 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Easy = 0,
    Normal = 1,
    Hard = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Open = 0,
    Done = 1,
    Failed = 2,
}

/// Why a task failed, or the mission was lost. The words for all but `Told` are the reader's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why<'a> {
    Nothing,
    TimeOut,
    NobodyStanding,
    /// Somebody the mission needed died: the name a player reads.
    Died(&'a str),
    /// The mission's own words.
    Told(&'a str),
}

impl<'a> Why<'a> {
    /// The reason's number in the message, and its words.
    pub fn code(self) -> (u8, &'a str) {
        match self {
            Why::Nothing => (0, ""),
            Why::TimeOut => (1, ""),
            Why::NobodyStanding => (2, ""),
            Why::Died(name) => (3, name),
            Why::Told(words) => (4, words),
        }
    }

    /// A number this reader does not know is no reason: a game shows a later server's report without it.
    fn of(code: u8, words: &'a str) -> Why<'a> {
        match code {
            1 => Why::TimeOut,
            2 => Why::NobodyStanding,
            3 => Why::Died(words),
            4 => Why::Told(words),
            _ => Why::Nothing,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head<'a> {
    /// The mission's title.
    pub title: &'a str,
    /// The map, by its folder's name (`level_01`).
    pub map: &'a str,
    pub difficulty: Difficulty,
    /// Why the mission was lost; `Nothing` while it was not, and for who left before it ended.
    pub lost: Why<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Time {
    /// Played.
    pub seconds: u32,
    pub restarts_used: u8,
    pub restarts_allowed: u8,
}

/// So many of so many; of none: the task counts nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counted {
    pub done: u8,
    pub of: core::num::NonZeroU8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Task<'a> {
    pub state: State,
    pub optional: bool,
    /// The task of the goal that stood when the mission was lost: the reason stands under it.
    pub lost_the_mission: bool,
    pub counted: Option<Counted>,
    pub title: &'a str,
    pub why: Why<'a>,
}

/// The flags of a task.
const OPTIONAL: u8 = 1;
const LOST_THE_MISSION: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stashes {
    pub found: u8,
    pub total: u8,
}

/// What this player got from one found stash: the item as the lobby's messages write one (`0x98`'s, the server's
/// `item_bytes`), which the game's own reader takes, and the rarity it is shown with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StashItem<'a> {
    pub rarity: u8,
    pub item: &'a [u8],
}

/// One story outcome shown on the results screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome<'a> {
    pub good: bool,
    pub label: &'a str,
    pub value: &'a str,
}
