//! A friend's comments on what happens.

use serde::{Deserialize, Serialize};

use crate::condition::Condition;
use crate::names::{Asks, NameKind};
use crate::story::{Event, Fires};
use crate::{Name, Text};

/// On this event the character says one of the lines. It takes the event, the condition and the times of a rule, and does
/// nothing else: it is not said over a talk or another line, and then it counts as said.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Remark {
    pub speaker: Name,
    pub on: Event,
    pub only_if: Option<Condition>,
    pub fires: Fires,
    /// Only while no player is in a fight.
    pub calm: bool,
    /// One at least. One of them is drawn, never the same twice in a row.
    pub lines: Vec<Text>,
}

impl Asks for Remark {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Remark {
            speaker,
            on,
            only_if,
            fires: _,
            calm: _,
            lines,
        } = self;
        each(NameKind::Character, speaker);
        on.asks(each);
        only_if.asks(each);
        lines.asks(each);
    }
}
