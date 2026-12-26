//! Whether a condition can go either way. One that is decided before the match says nothing, and is a slip.

use std::fmt;

use mission::condition::Comparison;
use mission::{Head, Humans, Name};

use super::written::{Asked, Side, Written};
use crate::forms::ReadingKind;
use crate::lists::{Kind, Range, Thing, Unit, lists};
use crate::names::Seen;
use crate::rules::Men;

/// A condition that comes out the same whatever happens in the match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settled {
    condition: String,
    holds: bool,
    /// What each value it asks for can be: `job_taken is 0 to 1`.
    values: Vec<String>,
}

impl Settled {
    /// Whether it can never hold; else it always does.
    pub(crate) fn never(&self) -> bool {
        !self.holds
    }

    /// None for a condition that can go either way, as far as each of its values alone can tell.
    pub(crate) fn of(
        condition: &str,
        written: &Written,
        names: Seen,
        head: &Head,
        men: &Men,
    ) -> Option<Settled> {
        let mut asks = Asks {
            names,
            head,
            men,
            unknowns: Vec::new(),
            numbers: Vec::new(),
        };
        let test = asks.test(written);
        Some(Settled {
            condition: condition.to_owned(),
            holds: test.settled(&cases(&asks.unknowns, &asks.numbers))?,
            values: asks.unknowns.iter().map(Unknown::to_string).collect(),
        })
    }
}

/// A condition over the unknown values that it asks for.
enum Test {
    All(Vec<Test>),
    Any(Vec<Test>),
    Not(Box<Test>),
    Compared {
        left: Operand,
        is: Comparison,
        right: Operand,
    },
}

enum Operand {
    Known(f64),
    /// The one at this place.
    Unknown(usize),
}

/// A value that is known only in the match.
struct Unknown {
    /// As the condition writes it.
    written: String,
    can: CanBe,
}

enum CanBe {
    /// One of these; its place among them is its number.
    Words(Vec<String>),
    /// A whole number.
    Whole(Range),
    Measured(Range),
}

/// A condition with more cases than this is taken to go either way.
const MOST_CASES: usize = 100_000;

impl Test {
    /// The one answer in all `cases`, the values that each unknown is tried with, if there is one. Where there
    /// is nothing to try an unknown with, there is none.
    fn settled(&self, cases: &[Vec<f64>]) -> Option<bool> {
        let count = cases
            .iter()
            .try_fold(1, |count: usize, values| count.checked_mul(values.len()))
            .filter(|count| (1..=MOST_CASES).contains(count))?;
        let answer = |case: usize| {
            let mut rest = case;
            let mut values = Vec::new();
            for own in cases {
                values.push(own[rest % own.len()]);
                rest /= own.len();
            }
            self.holds(&values)
        };
        let first = answer(0);
        (1..count)
            .all(|case| answer(case) == first)
            .then_some(first)
    }

    /// Whether it holds with these `values`, one for each unknown.
    fn holds(&self, values: &[f64]) -> bool {
        match self {
            Test::All(parts) => parts.iter().all(|part| part.holds(values)),
            Test::Any(parts) => parts.iter().any(|part| part.holds(values)),
            Test::Not(part) => !part.holds(values),
            Test::Compared { left, is, right } => {
                let value = |operand: &Operand| match operand {
                    Operand::Known(number) => *number,
                    Operand::Unknown(place) => values[*place],
                };
                is.holds(value(left).partial_cmp(&value(right)))
            }
        }
    }
}

impl CanBe {
    fn whole(least: i64, most: i64) -> CanBe {
        CanBe::Whole(Range {
            least: Some(least as f64),
            most: Some(most as f64),
        })
    }

    fn bounds(&self) -> impl Iterator<Item = f64> {
        let range = match self {
            CanBe::Words(_) => None,
            CanBe::Whole(range) | CanBe::Measured(range) => Some(range),
        };
        range
            .into_iter()
            .flat_map(|range| [range.least, range.most])
            .flatten()
    }
}

/// The values to try each of the `unknowns` with, so that every way in which they can lie to each other and to
/// the `numbers` of the condition comes: each number that matters, and as many values on either side of it as
/// there are unknowns.
fn cases(unknowns: &[Unknown], numbers: &[f64]) -> Vec<Vec<f64>> {
    let bounds = unknowns.iter().flat_map(|unknown| unknown.can.bounds());
    let marks = sorted(bounds.chain(numbers.iter().copied()));
    let apart = marks.windows(2).map(|pair| pair[1] - pair[0]);
    // Smaller steps than that would do for no value between the nearest two.
    let step = apart.fold(1.0, f64::min) / (unknowns.len() + 1) as f64;
    let beside = |mark: f64, step: f64| {
        let steps = (0..=unknowns.len()).map(move |count| count as f64 * step);
        steps.flat_map(move |by| [mark - by, mark + by])
    };
    let values = |can: &CanBe| match can {
        CanBe::Words(words) => (0..words.len()).map(|place| place as f64).collect(),
        CanBe::Whole(range) => {
            let marks = marks.iter().flat_map(|mark| [mark.floor(), mark.ceil()]);
            sorted(
                marks
                    .flat_map(|mark| beside(mark, 1.0))
                    .filter(|value| range.has(*value)),
            )
        }
        CanBe::Measured(range) => {
            let values = marks.iter().flat_map(|mark| beside(*mark, step));
            sorted(values.filter(|value| range.has(*value)))
        }
    };
    unknowns
        .iter()
        .map(|unknown| values(&unknown.can))
        .collect()
}

fn sorted(numbers: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut numbers: Vec<f64> = numbers.collect();
    numbers.sort_by(f64::total_cmp);
    numbers.dedup();
    numbers
}

/// Gathers what a condition asks for.
struct Asks<'a> {
    names: Seen<'a>,
    head: &'a Head,
    /// The most men that there can be.
    men: &'a Men,
    unknowns: Vec<Unknown>,
    /// What the unknowns are compared with.
    numbers: Vec<f64>,
}

impl Asks<'_> {
    fn test(&mut self, written: &Written) -> Test {
        let mut all = |parts: &[Written]| parts.iter().map(|part| self.test(part)).collect();
        match written {
            Written::All(parts) => Test::All(all(parts)),
            Written::Any(parts) => Test::Any(all(parts)),
            Written::Not(part) => Test::Not(Box::new(self.test(part))),
            Written::Compared { left, is, right } => Test::Compared {
                left: self.operand(left, right),
                is: *is,
                right: self.operand(right, left),
            },
        }
    }

    fn operand(&mut self, side: &Side, other: &Side) -> Operand {
        match side {
            Side::Number(number) => self.known(number.get()),
            Side::Reading(asked) => self.unknown(asked.to_string(), self.gives(asked)),
            Side::Word(word) => match self.fact(word) {
                Some(can) => self.unknown(word.clone(), can),
                None => self.known(self.place(word, other)),
            },
        }
    }

    fn known(&mut self, number: f64) -> Operand {
        self.numbers.push(number);
        Operand::Known(number)
    }

    fn unknown(&mut self, written: String, can: CanBe) -> Operand {
        let known = self.unknowns.iter().position(|own| own.written == written);
        Operand::Unknown(known.unwrap_or_else(|| {
            self.unknowns.push(Unknown { written, can });
            self.unknowns.len() - 1
        }))
    }

    fn fact(&self, word: &str) -> Option<CanBe> {
        let mut facts = self.head.facts.iter();
        let fact = facts.find(|fact| fact.name.as_str() == word)?;
        Some(CanBe::whole(fact.min, fact.max))
    }

    /// The number of a `word` among those that the reading beside it gives. A word that it does not give in
    /// this mission has a number behind them all.
    fn place(&self, word: &str, beside: &Side) -> f64 {
        let Side::Reading(asked) = beside else {
            panic!("a checked condition compares the word '{word}' with {beside:?}")
        };
        let CanBe::Words(words) = self.gives(asked) else {
            panic!("a checked condition compares the word '{word}' with the number {asked}")
        };
        let place = words.iter().position(|own| own == word);
        place.unwrap_or(words.len()) as f64
    }

    /// What a reading can give in this mission: what the lists say, or less where the head of the mission or
    /// the names say more.
    fn gives(&self, asked: &Asked) -> CanBe {
        let Humans { least, most } = self.head.humans;
        let inside = |thing| {
            let given = self.names.all_inside(&asked.about[0], thing);
            given.map(Name::to_string).collect::<Vec<_>>()
        };
        match asked.kind {
            ReadingKind::Humans => CanBe::whole(least, most),
            ReadingKind::HumansStanding | ReadingKind::HumansDown | ReadingKind::HumansIn => {
                CanBe::whole(0, most)
            }
            ReadingKind::RestartsUsed => CanBe::whole(0, self.head.restarts),
            ReadingKind::Counted | ReadingKind::Killed if self.is_character(&asked.about[0]) => {
                CanBe::whole(0, 1)
            }
            ReadingKind::Alive | ReadingKind::Counted | ReadingKind::Left | ReadingKind::Killed
                if self.men.most(&asked.about[0]).is_some() =>
            {
                CanBe::whole(0, self.men.most(&asked.about[0]).unwrap_or_default())
            }
            ReadingKind::FoesIn | ReadingKind::Sees if self.men.everybody().is_some() => {
                CanBe::whole(0, self.men.everybody().unwrap_or_default())
            }
            ReadingKind::Variant => CanBe::Words(inside(Thing("option"))),
            ReadingKind::Answer => {
                let mut answers = inside(Thing("answer"));
                answers.push("none".to_owned());
                CanBe::Words(answers)
            }
            ReadingKind::Difficulty => {
                let offered = self.head.difficulties.iter();
                CanBe::Words(offered.map(Name::to_string).collect())
            }
            ReadingKind::Alive
            | ReadingKind::Counted
            | ReadingKind::Killed
            | ReadingKind::Alert
            | ReadingKind::WasAlarmed
            | ReadingKind::Health
            | ReadingKind::Near
            | ReadingKind::Carried
            | ReadingKind::Waiting
            | ReadingKind::HeldBy
            | ReadingKind::Relation
            | ReadingKind::Delivered
            | ReadingKind::Found
            | ReadingKind::Armed
            | ReadingKind::Open
            | ReadingKind::Done
            | ReadingKind::Asked
            | ReadingKind::Radio
            | ReadingKind::Left
            | ReadingKind::FoesIn
            | ReadingKind::Sees
            | ReadingKind::Failed
            | ReadingKind::Lives
            | ReadingKind::Thrown
            | ReadingKind::Stashes
            | ReadingKind::There => match &asked.form.gives {
                Kind::Number(Unit::Whole, range) => CanBe::Whole(*range),
                Kind::Number(_, range) => CanBe::Measured(*range),
                Kind::Word(list) => {
                    let words = lists().words(list).iter();
                    CanBe::Words(words.map(|word| word.word.to_owned()).collect())
                }
                kind => panic!("nobody knows what {asked} can be: the lists give {kind}"),
            },
        }
    }

    fn is_character(&self, word: &str) -> bool {
        self.names.one(Thing("character"), word).is_some()
    }
}

impl fmt::Display for Unknown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} is ", self.written)?;
        match &self.can {
            CanBe::Words(words) if words.len() == 1 => f.write_str(&words[0]),
            CanBe::Words(words) => write!(f, "one of {}", words.join(", ")),
            CanBe::Whole(range) | CanBe::Measured(range) => match (range.least, range.most) {
                (Some(least), Some(most)) if least == most => write!(f, "{least}"),
                (Some(least), Some(most)) => write!(f, "{least} to {most}"),
                (Some(least), None) => write!(f, "{least} or more"),
                (None, Some(most)) => write!(f, "{most} or less"),
                (None, None) => f.write_str("any number"),
            },
        }
    }
}

impl fmt::Display for Settled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let comes_out = if self.holds {
            "always holds, so it says nothing"
        } else {
            "can never hold"
        };
        write!(f, "the condition \"{}\" {comes_out}", self.condition)?;
        if self.values.is_empty() {
            Ok(())
        } else {
            write!(f, ": {}", self.values.join("; "))
        }
    }
}

#[cfg(test)]
mod tests {
    use mission::condition::Comparison;

    use super::{CanBe, Operand, Range, Test, Unknown, cases};

    #[test]
    fn numbers_without_bounds_beside_each_other_can_go_either_way() {
        let unknowns = ["one", "other"].map(|written| Unknown {
            written: written.to_owned(),
            can: CanBe::Whole(Range {
                least: None,
                most: None,
            }),
        });
        let less = Test::Compared {
            left: Operand::Unknown(0),
            is: Comparison::Less,
            right: Operand::Unknown(1),
        };
        assert_eq!(less.settled(&cases(&unknowns, &[])), None);
    }

    #[test]
    fn a_number_without_bounds_is_tried_on_both_sides_of_what_it_is_compared_with() {
        let bounds = Range {
            least: None,
            most: None,
        };
        for can in [CanBe::Whole(bounds), CanBe::Measured(bounds)] {
            let unknown = Unknown {
                written: String::new(),
                can,
            };
            let values = cases(&[unknown], &[5.0]).remove(0);
            assert!(matches!(values.as_slice(), [under, 5.0, over] if *under < 5.0 && *over > 5.0));
        }
    }
}
