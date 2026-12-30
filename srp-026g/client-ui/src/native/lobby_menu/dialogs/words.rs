//! The texts of the boxes, by their keys.
use super::super::notifications::message::NoReplay;
use super::super::notifications::replay::{Ending, Progress, Prompt};
use std::num::NonZeroU64;
use std::time::Duration;

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Words {
    /// The game's or the server's, in the player's language already.
    Said(String),
    Key(&'static str),
    /// The key's text with these for its `%1$s`, `%2$s`.
    Filled(&'static str, Vec<Words>),
}

impl Words {
    /// The same one means the same box, whose numbers may move.
    pub(super) fn key(&self) -> Option<&'static str> {
        match self {
            Self::Said(_) => None,
            Self::Key(key) | Self::Filled(key, _) => Some(key),
        }
    }
}

/// A button's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Label {
    /// `OK`, in every language.
    Ok,
    Key(&'static str),
    /// The key's text in capitals.
    Capitals(&'static str),
    /// The text of `open` and this window's in «», in capitals.
    Open(&'static str),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Button {
    pub label: Label,
    /// Grey when not.
    pub lit: bool,
}

/// `None` for one that is not there: the other then stands in the middle.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Buttons {
    pub accept: Option<Button>,
    pub cancel: Option<Button>,
}

/// As far as the prompt counts the line (`RP_PLACE_MAX`).
const LAST_PLACE: u64 = 999;

pub(super) fn replay(prompt: Prompt, now: Duration) -> Words {
    Words::Key(match prompt {
        Prompt::Waiting(wait) => match wait.progress {
            Progress::Asked => "st_srp_replay_asking",
            Progress::BeingMade(place) => {
                let line = line(place, now.saturating_sub(wait.asked));
                return Words::Filled("st_srp_replay_being_made", vec![line]);
            }
        },
        Prompt::Ready { bytes: 0 } => "st_srp_replay_ready",
        Prompt::Ready { bytes } => {
            return Words::Filled("st_srp_replay_ready_size", vec![megabytes(bytes)]);
        }
        Prompt::Ended(Ending::NoAnswer) => "st_srp_replay_no_answer",
        Prompt::Ended(Ending::StillBeingMade) => "st_srp_replay_still_preparing",
        Prompt::Ended(Ending::Refused(why)) => match why {
            NoReplay::NotRecorded => "st_srp_replay_not_recorded",
            NoReplay::Gone => "st_srp_replay_gone",
            NoReplay::NotYours => "st_srp_replay_not_yours",
            NoReplay::OldGame => "st_srp_replay_old_game",
            NoReplay::Incompatible => "st_srp_replay_incompatible",
            NoReplay::Busy => "st_srp_replay_busy",
            NoReplay::Failed => "st_srp_replay_failed",
            NoReplay::Off => "st_srp_replay_off",
        },
        Prompt::Started => "st_srp_replay_starting",
    })
}

fn number(number: u64) -> Words {
    Words::Said(number.to_string())
}

fn line(place: Option<NonZeroU64>, waited: Duration) -> Words {
    let seconds = number(waited.as_secs());
    match place.map(NonZeroU64::get) {
        None => Words::Filled("st_srp_replay_waiting", vec![seconds]),
        Some(1) => Words::Filled("st_srp_replay_made_now", vec![seconds]),
        Some(place) => Words::Filled(
            "st_srp_replay_place_in_line",
            vec![number(place.min(LAST_PLACE)), seconds],
        ),
    }
}

/// To the nearest tenth, and a tenth at least.
fn megabytes(bytes: u64) -> Words {
    let tenths = (bytes.saturating_mul(10).saturating_add(1 << 19) >> 20).max(1);
    Words::Filled(
        "st_srp_replay_size",
        vec![number(tenths / 10), number(tenths % 10)],
    )
}
