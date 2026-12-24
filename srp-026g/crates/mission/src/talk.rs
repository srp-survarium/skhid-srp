//! A talk: the players ask in any order, and every reply comes back to the list of questions.

use serde::{Deserialize, Serialize};

use crate::condition::Condition;
use crate::names::{Asks, NameKind};
use crate::story::Step;
use crate::words::{OnDead, OnFight};
use crate::{Metres, Name, Seconds, Speaker};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Talk {
    pub with: Name,
    /// What the speaker does when the talk opens.
    pub greet: Vec<Step>,
    /// As the players see them.
    pub questions: Vec<Question>,
    /// The answer that closes the talk, always there; it can be opened again.
    pub leave: Answer,
    pub on_fight: Option<Fight>,
    pub on_away: Option<Away>,
    pub on_dead: Option<OnDead>,
    /// What a talk that is cut leaves in order.
    pub cleanup: Vec<Step>,
}

/// What a player picks, and what comes of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub label: String,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Question {
    Topic(Topic),
    Job(Job),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Topic {
    pub name: Name,
    pub ask: Answer,
    /// While this does not hold the question is shown dark.
    pub only_if: Option<Condition>,
    /// Why it is dark.
    pub closed: Option<String>,
}

/// The answer that takes the job on. It starts nothing yet: the brief comes first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub name: Name,
    pub ask: String,
    pub brief: Vec<BriefLine>,
    pub start: Answer,
    /// The answer that goes back to the questions.
    pub back: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BriefLine {
    Say {
        speaker: Speaker,
        line: String,
    },
    /// A thing to know. It may hold numbers in braces, which the cast fills.
    Row(String),
}

/// A fight begins near the speaker.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fight {
    pub does: OnFight,
    /// What he says when the talk goes on.
    pub resume: Option<String>,
}

/// The players walk away.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Away {
    pub distance: Metres,
    pub stop_after: Seconds,
    /// What he calls after them.
    pub call: Option<String>,
}

impl Asks for Talk {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Talk {
            with,
            greet,
            questions,
            leave,
            on_fight: _,
            on_away: _,
            on_dead: _,
            cleanup,
        } = self;
        each(NameKind::Character, with);
        greet.asks(each);
        questions.asks(each);
        leave.asks(each);
        cleanup.asks(each);
    }
}

impl Asks for Answer {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Answer { label: _, steps } = self;
        steps.asks(each);
    }
}

impl Asks for Question {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Question::Topic(topic) => topic.asks(each),
            Question::Job(job) => job.asks(each),
        }
    }
}

impl Asks for Topic {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Topic {
            name: _,
            ask,
            only_if,
            closed: _,
        } = self;
        ask.asks(each);
        only_if.asks(each);
    }
}

impl Asks for Job {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Job {
            name: _,
            ask: _,
            brief,
            start,
            back: _,
        } = self;
        brief.asks(each);
        start.asks(each);
    }
}

impl Asks for BriefLine {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            BriefLine::Say { speaker, line: _ } => speaker.asks(each),
            BriefLine::Row(_) => {}
        }
    }
}
