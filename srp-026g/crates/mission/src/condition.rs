//! Conditions: what must hold before a rule, a step, a clock or a task goes on.

use serde::{Deserialize, Serialize};

use crate::words::{Alarm, Alert, Relation};
use crate::{Company, Name, Place, Who};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Condition {
    All(Vec<Condition>),
    Any(Vec<Condition>),
    Not(Box<Condition>),
    Numbers {
        left: Quantity,
        is: Comparison,
        right: Quantity,
    },
    /// How sure a group is of somebody.
    Alert {
        group: Name,
        is: Comparison,
        level: Level<Alert>,
    },
    /// The highest a group has been told in this run.
    Alarm {
        group: Name,
        is: Comparison,
        level: Level<Alarm>,
    },
    /// How two sides stand to each other.
    Relation {
        sides: [Name; 2],
        is: Relation,
    },
    /// This option of the variant was drawn.
    Drawn {
        variant: Name,
        option: Name,
    },
    /// The question got this answer; None while it has none.
    Answered {
        question: Name,
        answer: Option<Name>,
    },
    /// The match is of this difficulty.
    Difficulty(Name),
}

/// How the left side stands to the right one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Comparison {
    Equal,
    Unequal,
    Less,
    AtMost,
    More,
    AtLeast,
}

/// What a level is compared with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Level<T> {
    Is(T),
    /// The level of another group.
    Of(Name),
}

/// What gives a number. Where the language asks whether something is so, the number is 1 or 0.
///
/// Everything but a [`Reading`] is the story's own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Quantity {
    Number(f64),
    Fact(Name),
    /// Whether this task is ticked.
    Done(Name),
    /// Whether this task is lost.
    Failed(Name),
    RestartsUsed,
    Reading(Reading),
}

/// What the match around the story knows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Reading {
    Alive(Company),
    Killed(Who),
    Humans,
    HumansStanding,
    HumansDown,
    HumansIn(Name),
    /// In per cent.
    Health(Name),
    /// In metres.
    Near(Place, Place),
    Carried(Name),
    Waiting(Name),
    HeldBy {
        thing: Name,
        who: Who,
    },
    Delivered(Name),
    Found(Name),
    Armed(Name),
    Open(Name),
    Asked(Name),
    Radio(Name),
    /// Those who live, and those who are ordered and have not come yet.
    Left(Company),
    FoesIn(Name),
    Lives(Name),
    Thrown(Name),
}
