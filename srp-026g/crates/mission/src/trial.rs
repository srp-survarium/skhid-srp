//! A run of a mission by test players in the stand-in game.

use serde::{Deserialize, Serialize};

use crate::words::TestResult;
use crate::{Name, Place, Seconds};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trial {
    pub humans: i64,
    /// The stage it starts from; None: the first.
    pub from: Option<Name>,
    /// Done to the world at the start.
    pub acts: Vec<Act>,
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
    Use(Place),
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
