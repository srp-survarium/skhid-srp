//! A friend's comments on what happens.

use serde::{Deserialize, Serialize};

use crate::condition::Condition;
use crate::names::{Asks, NameKind};
use crate::story::{Event, Fires, Gesturing};
use crate::{Name, Seconds, Text, Whereabouts};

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
    /// Every line is said once in a run, and after the last he is silent; a restart from a checkpoint keeps what was said.
    pub each_once: bool,
    /// Said in a low voice.
    pub low: bool,
    /// What he turns to before he speaks.
    pub face: Option<Whereabouts>,
    /// The sign that he makes before he speaks.
    pub gesture: Option<Gesturing>,
    /// How long after he has turned and signed the line comes.
    pub after: Seconds,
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
            each_once: _,
            low: _,
            face,
            gesture,
            after: _,
            lines,
        } = self;
        each(NameKind::Character, speaker);
        on.asks(each);
        only_if.asks(each);
        face.asks(each);
        gesture.asks(each);
        lines.asks(each);
    }
}
