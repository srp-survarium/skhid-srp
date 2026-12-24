//! Conditions: what must hold before a rule, a step, a clock or a task goes on.

mod meaning;
#[cfg(test)]
mod tests;
mod written;

pub use meaning::Mismatch;
pub use written::Unread;
pub(crate) use written::{Asked, Written};

use crate::forms::{Alarm, Alert, Relation};
use crate::kdl::Number;
use crate::{Company, Name, Place, Who};

#[derive(Clone, Debug, PartialEq)]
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comparison {
    Equal,
    Unequal,
    Less,
    AtMost,
    More,
    AtLeast,
}

/// What a level is compared with.
#[derive(Clone, Debug, PartialEq)]
pub enum Level<T> {
    Is(T),
    /// The level of another group.
    Of(Name),
}

/// What gives a number. Where the language asks whether something is so, the number is 1 or 0.
#[derive(Clone, Debug, PartialEq)]
pub enum Quantity {
    Number(Number),
    Fact(Name),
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
    Done(Name),
    Asked(Name),
    Radio(Name),
    RestartsUsed,
    /// Those who live, and those who are ordered and have not come yet.
    Left(Company),
    FoesIn(Name),
    Failed(Name),
    Lives(Name),
    Thrown(Name),
}

impl Comparison {
    fn of(sign: &str) -> Option<Comparison> {
        Some(match sign {
            "==" => Comparison::Equal,
            "!=" => Comparison::Unequal,
            "<" => Comparison::Less,
            "<=" => Comparison::AtMost,
            ">" => Comparison::More,
            ">=" => Comparison::AtLeast,
            _ => return None,
        })
    }

    /// The same with the two sides changed round.
    fn turned(self) -> Comparison {
        match self {
            Comparison::Equal | Comparison::Unequal => self,
            Comparison::Less => Comparison::More,
            Comparison::AtMost => Comparison::AtLeast,
            Comparison::More => Comparison::Less,
            Comparison::AtLeast => Comparison::AtMost,
        }
    }
}
