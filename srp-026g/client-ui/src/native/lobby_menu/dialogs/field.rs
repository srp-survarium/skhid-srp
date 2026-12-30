//! The boxes with a field: another name for something of the player's, and
//! for the player.
use super::super::ids::{ItemId, Silver};
use super::super::kits::loadouts::Loadout;
use super::action::Action as Call;
use super::message::NameCheck;
use std::ops::RangeInclusive;
use std::time::Duration;
use ui_model::kit::Index;

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Renamed {
    Kit(Index),
    /// The stock name is the hint in its empty field.
    Item {
        item: ItemId,
        stock: String,
    },
    Loadout(Loadout),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Rename {
    pub what: Renamed,
    was: String,
    text: String,
}

impl Rename {
    /// In UTF-16 units, as the movie counts. The field takes no more.
    pub const LETTERS: RangeInclusive<usize> = 3..=16;

    pub(super) fn new(what: Renamed, name: String) -> Self {
        Self {
            what,
            text: name.clone(),
            was: name,
        }
    }

    pub(super) fn typed(&mut self, text: String) {
        self.text = text;
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Another name than it has. Without one an item or a loadout has its
    /// stock name again, and a kit has none.
    pub(super) fn is_good(&self) -> bool {
        let is_name = match self.text.encode_utf16().count() {
            0 => !matches!(self.what, Renamed::Kit(_)),
            letters => Self::LETTERS.contains(&letters),
        };
        is_name && self.text != self.was
    }
}

/// How far the server's word on the name is.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Check {
    /// It is the player's own.
    Own,
    /// It is asked when nothing is typed until then. The wheel turns.
    Typing {
        ask: Duration,
    },
    /// The wheel turns until then.
    Asked {
        until: Duration,
    },
    /// No answer came in time. One that comes yet counts.
    Silent,
    Good,
    /// And why, in the player's language. The sign beside the field says it:
    /// it grows for a second, stays three and goes in 0.7 s, whatever is
    /// typed meanwhile.
    Bad(String),
}

/// The player's own name, for silver.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct ChangeName {
    pub price: Silver,
    own: String,
    text: String,
    check: Check,
}

impl ChangeName {
    /// The field takes no more, in UTF-16 units.
    pub const LETTERS: usize = 20;
    /// After the last letter.
    const PAUSE: Duration = Duration::from_secs(1);
    const PATIENCE: Duration = Duration::from_secs(6);

    pub(super) fn new(own: String, price: Silver) -> Self {
        Self {
            price,
            text: own.clone(),
            own,
            check: Check::Own,
        }
    }

    pub(super) fn typed(&mut self, text: String, now: Duration) {
        self.check = if text == self.own {
            Check::Own
        } else {
            Check::Typing {
                ask: now + Self::PAUSE,
            }
        };
        self.text = text;
    }

    pub(super) fn clock(&mut self, now: Duration) -> Option<Call> {
        match self.check {
            Check::Typing { ask } if now >= ask => {
                self.check = Check::Asked {
                    until: now + Self::PATIENCE,
                };
                Some(Call::CheckName(self.text.clone()))
            }
            Check::Asked { until } if now >= until => {
                self.check = Check::Silent;
                None
            }
            _ => None,
        }
    }

    /// The game answers an empty or a profane name itself, within the ask.
    /// An answer on a name typed before says nothing of this one.
    pub(super) fn checked(&mut self, answer: NameCheck) {
        if self.check != Check::Own && self.text == answer.name {
            self.check = match answer.verdict {
                Ok(()) => Check::Good,
                Err(why) => Check::Bad(why),
            };
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn check(&self) -> &Check {
        &self.check
    }

    pub(super) fn is_good(&self, silver: Option<Silver>) -> bool {
        self.check == Check::Good && silver.is_some_and(|silver| silver >= self.price)
    }
}
