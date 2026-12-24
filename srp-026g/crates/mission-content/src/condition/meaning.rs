//! What a condition means once its names are known. Both sides of a comparison are of one kind.

use std::fmt;

use mission::Name;
use mission::condition::{Comparison, Condition, Level, Quantity, Reading};
use mission::words::{Alarm, Alert, Relation, Word};

use super::{Asked, Written, written::Side};
use crate::check::Not;
use crate::fault::What;
use crate::forms::ReadingKind;
use crate::lists::Thing;
use crate::names::{Naming, Seen, Stands};

/// Two sides that cannot be compared.
#[derive(Clone, Debug, PartialEq)]
pub enum Mismatch {
    /// A word beside a word: neither is a fact.
    NoValue(String),
    /// A word that is no fact, beside a number.
    NoNumber(String),
    /// A word that the reading beside it never gives.
    OneOf {
        word: String,
        list: &'static str,
    },
    NoOption {
        word: String,
        variant: Name,
    },
    NoAnswer {
        word: String,
        question: Name,
    },
    NoDifficulty(String),
    OtherKinds,
    /// More or less of something that has no order.
    NoOrder,
}

/// One side of a comparison, by what it gives.
enum Value {
    Number(Quantity),
    /// Of a group.
    Alert(Name),
    /// Of a group.
    Alarm(Name),
    /// Between two sides.
    Relation([Name; 2]),
    Variant(Name),
    Answer(Name),
    Difficulty,
    Word(String),
}

/// What a `written` condition means.
pub(crate) fn condition(written: &Written, names: Seen) -> Result<Condition, What> {
    let all = |parts: &[Written]| {
        let parts = parts.iter().map(|part| condition(part, names));
        parts.collect::<Result<Vec<_>, _>>()
    };
    Ok(match written {
        Written::All(parts) => Condition::All(all(parts)?),
        Written::Any(parts) => Condition::Any(all(parts)?),
        Written::Not(part) => Condition::Not(Box::new(condition(part, names)?)),
        Written::Compared { left, is, right } => compare(
            Value::of(left, names)?,
            *is,
            Value::of(right, names)?,
            names,
        )?,
    })
}

/// What a reading that is counted gives.
pub(crate) fn counted(asked: &Asked, names: Seen) -> Result<Quantity, Naming> {
    match Value::asked(asked, names)? {
        Value::Number(quantity) => Ok(quantity),
        _ => panic!("a checked reading that is counted gives no number: {asked:?}"),
    }
}

fn compare(left: Value, is: Comparison, right: Value, names: Seen) -> Result<Condition, What> {
    let (left, is, right) = match left {
        Value::Word(_) => (right, turned(is), left),
        left => (left, is, right),
    };
    let same = |condition| match is {
        Comparison::Equal => Ok(condition),
        Comparison::Unequal => Ok(Condition::Not(Box::new(condition))),
        Comparison::Less | Comparison::AtMost | Comparison::More | Comparison::AtLeast => {
            Err(Mismatch::NoOrder)
        }
    };
    let condition = match (left, right) {
        (Value::Word(_), Value::Word(word)) => Err(Mismatch::NoValue(word)),
        (Value::Number(left), Value::Number(right)) => Ok(Condition::Numbers { left, is, right }),
        (Value::Number(_), Value::Word(word)) => Err(Mismatch::NoNumber(word)),
        (Value::Alert(group), Value::Alert(other)) => Ok(Condition::Alert {
            group,
            is,
            level: Level::Of(other),
        }),
        (Value::Alert(group), Value::Word(word)) => one_of::<Alert>(word)
            .map(Level::Is)
            .map(|level| Condition::Alert { group, is, level }),
        (Value::Alarm(group), Value::Alarm(other)) => Ok(Condition::Alarm {
            group,
            is,
            level: Level::Of(other),
        }),
        (Value::Alarm(group), Value::Word(word)) => one_of::<Alarm>(word)
            .map(Level::Is)
            .map(|level| Condition::Alarm { group, is, level }),
        (Value::Relation(sides), Value::Word(word)) => {
            one_of::<Relation>(word).and_then(|is| same(Condition::Relation { sides, is }))
        }
        (Value::Variant(variant), Value::Word(word)) => {
            match names.inside(&variant, Thing("option"), &word) {
                Some(option) => same(Condition::Drawn { variant, option }),
                None => Err(Mismatch::NoOption { word, variant }),
            }
        }
        (Value::Answer(question), Value::Word(word)) => {
            let answer = names.inside(&question, Thing("answer"), &word);
            if answer.is_some() || word == "none" {
                same(Condition::Answered { question, answer })
            } else {
                Err(Mismatch::NoAnswer { word, question })
            }
        }
        (Value::Difficulty, Value::Word(word)) => match names.one(Thing("difficulty"), &word) {
            Some(difficulty) => same(Condition::Difficulty(difficulty)),
            None => Err(Mismatch::NoDifficulty(word)),
        },
        _ => Err(Mismatch::OtherKinds),
    };
    condition.map_err(What::from)
}

fn one_of<T: Word>(word: String) -> Result<T, Mismatch> {
    T::of(&word).ok_or(Mismatch::OneOf {
        word,
        list: T::LIST,
    })
}

/// The same comparison with its two sides changed round.
fn turned(is: Comparison) -> Comparison {
    match is {
        Comparison::Equal | Comparison::Unequal => is,
        Comparison::Less => Comparison::More,
        Comparison::AtMost => Comparison::AtLeast,
        Comparison::More => Comparison::Less,
        Comparison::AtLeast => Comparison::AtMost,
    }
}

impl Value {
    fn of(side: &Side, names: Seen) -> Result<Value, Naming> {
        Ok(match side {
            Side::Number(number) => Value::Number(Quantity::Number(number.get())),
            Side::Word(word) => match names.one(Thing("fact"), word) {
                Some(fact) => Value::Number(Quantity::Fact(fact)),
                None => Value::Word(word.clone()),
            },
            Side::Reading(asked) => Value::asked(asked, names)?,
        })
    }

    fn asked(asked: &Asked, names: Seen) -> Result<Value, Naming> {
        let about = About { asked, names };
        Ok(Value::Number(Quantity::Reading(match asked.kind {
            ReadingKind::Alert => return about.one().map(Value::Alert),
            ReadingKind::WasAlarmed => return about.one().map(Value::Alarm),
            ReadingKind::Relation => {
                return about
                    .two()
                    .map(|(one, other)| Value::Relation([one, other]));
            }
            ReadingKind::Variant => return about.one().map(Value::Variant),
            ReadingKind::Answer => return about.one().map(Value::Answer),
            ReadingKind::Difficulty => return Ok(about.nothing(Value::Difficulty)),
            ReadingKind::Done => return Ok(Value::Number(Quantity::Done(about.one()?))),
            ReadingKind::Failed => return Ok(Value::Number(Quantity::Failed(about.one()?))),
            ReadingKind::RestartsUsed => {
                return Ok(about.nothing(Value::Number(Quantity::RestartsUsed)));
            }
            ReadingKind::Alive => Reading::Alive(about.one()?),
            ReadingKind::Killed => Reading::Killed(about.one()?),
            ReadingKind::Humans => about.nothing(Reading::Humans),
            ReadingKind::HumansStanding => about.nothing(Reading::HumansStanding),
            ReadingKind::HumansDown => about.nothing(Reading::HumansDown),
            ReadingKind::HumansIn => Reading::HumansIn(about.one()?),
            ReadingKind::Health => Reading::Health(about.one()?),
            ReadingKind::Near => {
                let (one, other) = about.two()?;
                Reading::Near(one, other)
            }
            ReadingKind::Carried => Reading::Carried(about.one()?),
            ReadingKind::Waiting => Reading::Waiting(about.one()?),
            ReadingKind::HeldBy => {
                let (thing, who) = about.two()?;
                Reading::HeldBy { thing, who }
            }
            ReadingKind::Delivered => Reading::Delivered(about.one()?),
            ReadingKind::Found => Reading::Found(about.one()?),
            ReadingKind::Armed => Reading::Armed(about.one()?),
            ReadingKind::Open => Reading::Open(about.one()?),
            ReadingKind::Asked => Reading::Asked(about.one()?),
            ReadingKind::Radio => Reading::Radio(about.one()?),
            ReadingKind::Left => Reading::Left(about.one()?),
            ReadingKind::FoesIn => Reading::FoesIn(about.one()?),
            ReadingKind::Lives => Reading::Lives(about.one()?),
            ReadingKind::Thrown => Reading::Thrown(about.one()?),
        })))
    }
}

/// The names a reading is asked about. To ask for another number of them than the lists have is a fault of
/// this crate, and panics.
struct About<'a> {
    asked: &'a Asked,
    names: Seen<'a>,
}

impl About<'_> {
    fn nothing<T>(&self, value: T) -> T {
        assert!(self.asked.form.of.is_empty(), "{:?}", self.asked);
        value
    }

    fn one<T: Stands>(&self) -> Result<T, Naming> {
        assert_eq!(self.asked.form.of.len(), 1, "{:?}", self.asked);
        self.at(0)
    }

    fn two<T: Stands, U: Stands>(&self) -> Result<(T, U), Naming> {
        assert_eq!(self.asked.form.of.len(), 2, "{:?}", self.asked);
        Ok((self.at(0)?, self.at(1)?))
    }

    fn at<T: Stands>(&self, place: usize) -> Result<T, Naming> {
        self.names
            .read(&self.asked.form.of[place], &self.asked.about[place])
    }
}

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Mismatch::NoValue(word) => write!(f, "'{word}' is no fact and no reading"),
            Mismatch::NoNumber(word) => write!(f, "'{word}' is no fact and no number"),
            Mismatch::OneOf { word, list } => Not::OneOf {
                value: word.clone(),
                list,
            }
            .fmt(f),
            Mismatch::NoOption { word, variant } => {
                write!(f, "'{word}' is no option of the variant '{variant}'")
            }
            Mismatch::NoAnswer { word, question } => {
                write!(f, "'{word}' is no answer of the question '{question}'")
            }
            Mismatch::NoDifficulty(word) => write!(f, "'{word}' is no difficulty"),
            Mismatch::OtherKinds => f.write_str(
                "these two cannot be compared: a number stands beside a number, anything else beside its own word",
            ),
            Mismatch::NoOrder => {
                f.write_str("only numbers and levels of alertness have an order: use == or !=")
            }
        }
    }
}
