//! Conditions: what must hold before a rule, a step, a clock or a task goes on.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::names::{Asks, NameKind, all};
use crate::words::{Alarm, Alert, Relation};
use crate::{Company, Member, Name, Whereabouts, Who};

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

impl Comparison {
    /// Whether it holds for a left side that stands so to the right one. None: they cannot be compared.
    pub fn holds(self, stands: Option<Ordering>) -> bool {
        match self {
            Comparison::Equal => stands == Some(Ordering::Equal),
            Comparison::Unequal => stands != Some(Ordering::Equal),
            Comparison::Less => stands.is_some_and(Ordering::is_lt),
            Comparison::AtMost => stands.is_some_and(Ordering::is_le),
            Comparison::More => stands.is_some_and(Ordering::is_gt),
            Comparison::AtLeast => stands.is_some_and(Ordering::is_ge),
        }
    }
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
    /// So many men the group itself counts on: whoever died unseen is one of them until he is found or missed.
    Counted(Member),
    Killed(Who),
    Humans,
    HumansStanding,
    HumansDown,
    /// How many stashes the squad has found.
    Stashes,
    HumansIn(Name),
    /// In per cent.
    Health(Name),
    /// In metres.
    Near(Whereabouts, Whereabouts),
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
    /// 1 while somebody has this part of the short scene that runs.
    There(Name),
    /// The living foes of the players inside `area` whom the character `by` sees at this moment, as the server's
    /// senses give it to the bot who plays him. One who is dead, down or without a body sees nobody.
    Sees {
        by: Name,
        area: Name,
    },
}

impl Asks for Condition {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Condition::All(parts) | Condition::Any(parts) => parts.asks(each),
            Condition::Not(part) => part.asks(each),
            Condition::Numbers { left, is: _, right } => {
                left.asks(each);
                right.asks(each);
            }
            Condition::Alert {
                group,
                is: _,
                level,
            } => {
                each(NameKind::Group, group);
                level.asks(each);
            }
            Condition::Alarm {
                group,
                is: _,
                level,
            } => {
                each(NameKind::Group, group);
                level.asks(each);
            }
            Condition::Relation { sides, is: _ } => all(NameKind::Side, sides, each),
            Condition::Drawn { variant, option } => {
                each(NameKind::Variant, variant);
                each(NameKind::Option, option);
            }
            Condition::Answered { question, answer } => {
                each(NameKind::Question, question);
                all(NameKind::Answer, answer, each);
            }
            Condition::Difficulty(level) => each(NameKind::Difficulty, level),
        }
    }
}

impl<T> Asks for Level<T> {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Level::Is(_) => {}
            Level::Of(group) => each(NameKind::Group, group),
        }
    }
}

impl Asks for Quantity {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Quantity::Fact(fact) => each(NameKind::Fact, fact),
            Quantity::Done(task) | Quantity::Failed(task) => each(NameKind::Objective, task),
            Quantity::Reading(reading) => reading.asks(each),
            Quantity::Number(_) | Quantity::RestartsUsed => {}
        }
    }
}

impl Asks for Reading {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Reading::Alive(company) | Reading::Left(company) => company.asks(each),
            Reading::Counted(member) => member.asks(each),
            Reading::Killed(who) => who.asks(each),
            Reading::HumansIn(area) | Reading::FoesIn(area) => each(NameKind::Area, area),
            Reading::Health(who) | Reading::Waiting(who) | Reading::There(who) => each(NameKind::Character, who),
            Reading::Near(one, other) => {
                one.asks(each);
                other.asks(each);
            }
            Reading::HeldBy { thing, who } => {
                each(NameKind::Thing, thing);
                who.asks(each);
            }
            Reading::Carried(thing)
            | Reading::Delivered(thing)
            | Reading::Found(thing)
            | Reading::Thrown(thing) => each(NameKind::Thing, thing),
            Reading::Armed(trap) => each(NameKind::Trap, trap),
            Reading::Open(door) => each(NameKind::Door, door),
            Reading::Asked(topic) => each(NameKind::Topic, topic),
            Reading::Radio(site) => each(NameKind::Site, site),
            Reading::Lives(target) => each(NameKind::Target, target),
            Reading::Sees { by, area } => {
                each(NameKind::Character, by);
                each(NameKind::Area, area);
            }
            Reading::Humans | Reading::HumansStanding | Reading::HumansDown | Reading::Stashes => {}
        }
    }
}
