//! A run of a mission by test players in the stand-in game.

use serde::{Deserialize, Serialize};

use crate::names::{Asks, NameKind, all};
use crate::words::TestResult;
use crate::{Name, Seconds, Whereabouts};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trial {
    pub humans: i64,
    /// The stage it starts from; None: the first.
    pub from: Option<Name>,
    /// Done to the world at the start.
    pub acts: Vec<Act>,
    /// The posts that this run mans beside those that are always manned; none: its seed draws them.
    pub posts: Vec<Name>,
    /// The routes that this run walks where one of several is drawn; none: its seed draws them.
    pub routes: Vec<Name>,
    /// What the players do in each stage.
    pub stages: Vec<(Name, Vec<Hint>)>,
    pub expect: Vec<Expect>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Act {
    Kill(Name),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hint {
    /// Walk to this point, round that group.
    Walk {
        to: Name,
        avoid: Option<Name>,
    },
    Use(Whereabouts),
    /// Fight that group until none is left.
    Clear(Name),
    Answer(Pick),
    /// Take the job, in the open brief.
    Start,
    /// Go back to the questions, in the open brief.
    Back,
}

/// Something to pick in an open talk or question.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pick {
    Topic(Name),
    Answer(Name),
}

/// What must come out.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Expect {
    pub result: Option<TestResult>,
    pub within: Option<Seconds>,
}

impl Asks for Trial {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Trial {
            humans: _,
            from,
            acts,
            posts,
            routes,
            stages,
            expect: _,
        } = self;
        all(NameKind::Stage, from, each);
        all(NameKind::Post, posts, each);
        all(NameKind::Route, routes, each);
        acts.asks(each);
        for (stage, hints) in stages {
            each(NameKind::Stage, stage);
            hints.asks(each);
        }
    }
}

impl Asks for Act {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Act::Kill(name) => each(NameKind::Character, name),
        }
    }
}

impl Asks for Hint {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Hint::Walk { to, avoid } => {
                each(NameKind::Point, to);
                all(NameKind::Group, avoid, each);
            }
            Hint::Use(at) => at.asks(each),
            Hint::Clear(group) => each(NameKind::Group, group),
            Hint::Answer(Pick::Topic(topic)) => each(NameKind::Topic, topic),
            Hint::Answer(Pick::Answer(answer)) => each(NameKind::Answer, answer),
            Hint::Start | Hint::Back => {}
        }
    }
}
