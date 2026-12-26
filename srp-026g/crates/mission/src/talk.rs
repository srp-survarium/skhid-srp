//! A talk: the players ask in any order, and every reply comes back to the list of questions.

use serde::{Deserialize, Serialize};

use crate::condition::Condition;
use crate::names::{Asks, NameKind, all};
use crate::story::{Gesturing, Step};
use crate::words::{OnDead, OnFight};
use crate::{Metres, Name, Seconds, Speaker, Text};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Talk {
    pub with: Name,
    /// Set in a talk that is held inside a short scene: it has no greeting, no job and no vote, `leave` is its
    /// "done" answer, with no steps, and every player presses it for himself.
    pub staged: Option<Staged>,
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

/// How long a talk inside a short scene waits for the players.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Staged {
    /// So long it takes new questions; an answer that has begun is heard to its end.
    pub lasts: Seconds,
    /// So long with no press of anybody ends it.
    pub idle: Seconds,
}

/// What a player picks, and what comes of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub label: Text,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Question {
    Topic(Topic),
    Job(Job),
}

impl Question {
    pub fn topic(&self) -> Option<&Topic> {
        match self {
            Question::Topic(topic) => Some(topic),
            Question::Job(_) => None,
        }
    }

    pub fn only_if(&self) -> Option<&Condition> {
        match self {
            Question::Topic(topic) => topic.only_if.as_ref(),
            Question::Job(job) => job.only_if.as_ref(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Topic {
    pub name: Name,
    pub ask: Answer,
    /// Whether it can be asked again after it was asked.
    pub repeat: bool,
    /// While this does not hold the question is not in the list.
    pub only_if: Option<Condition>,
}

/// The answer that takes the job on. It starts nothing yet: the brief comes first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub name: Name,
    pub ask: Text,
    /// While this does not hold the job is not in the list.
    pub only_if: Option<Condition>,
    pub brief: Vec<BriefLine>,
    /// The place that the brief's small map shows.
    pub lens: Option<Name>,
    pub start: Answer,
    /// The answer that goes back to the questions.
    pub back: Text,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BriefLine {
    Say {
        speaker: Speaker,
        line: Text,
        gesture: Option<Gesturing>,
    },
    Row(Row),
}

/// A thing to know, by the grey word that stands before it. A text may hold numbers in braces, which the cast fills.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Row {
    Where(Text),
    Who(Text),
    /// None: the panel says the mission's time limit.
    Time(Option<Text>),
    /// None: the panel says what the mission pays.
    Pay(Option<Text>),
}

/// A fight begins near the speaker.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fight {
    pub does: OnFight,
    /// What he says when the talk goes on.
    pub resume: Option<Text>,
}

/// The players walk away.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Away {
    pub distance: Metres,
    pub stop_after: Seconds,
    /// What he calls after them.
    pub call: Option<Text>,
}

impl Asks for Talk {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Talk {
            with,
            staged: _,
            greet,
            questions,
            leave,
            on_fight,
            on_away,
            on_dead: _,
            cleanup,
        } = self;
        each(NameKind::Character, with);
        greet.asks(each);
        questions.asks(each);
        leave.asks(each);
        on_fight.asks(each);
        on_away.asks(each);
        cleanup.asks(each);
    }
}

impl Asks for Answer {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Answer { label, steps } = self;
        label.asks(each);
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
            repeat: _,
            only_if,
        } = self;
        ask.asks(each);
        only_if.asks(each);
    }
}

impl Asks for Job {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Job {
            name: _,
            ask,
            only_if,
            brief,
            lens,
            start,
            back,
        } = self;
        ask.asks(each);
        only_if.asks(each);
        brief.asks(each);
        all(NameKind::Point, lens, each);
        start.asks(each);
        back.asks(each);
    }
}

impl Asks for BriefLine {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            BriefLine::Say {
                speaker,
                line,
                gesture,
            } => {
                speaker.asks(each);
                line.asks(each);
                if let Some(gesture) = gesture {
                    gesture.asks(each);
                }
            }
            BriefLine::Row(row) => row.asks(each),
        }
    }
}

impl Asks for Row {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Row::Where(text) | Row::Who(text) => text.asks(each),
            Row::Time(text) | Row::Pay(text) => text.asks(each),
        }
    }
}

impl Asks for Fight {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Fight { does: _, resume } = self;
        resume.asks(each);
    }
}

impl Asks for Away {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Away {
            distance: _,
            stop_after: _,
            call,
        } = self;
        call.asks(each);
    }
}
