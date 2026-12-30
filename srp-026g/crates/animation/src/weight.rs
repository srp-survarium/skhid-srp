//! How much a lexeme counts in the pose: the product of its weights, each a number, a change from one to another, or
//! several joined.

use core::cell::Cell;

use engine_math::GameTime;

use crate::blend::{Change, Gone, between};
use crate::events::{Due, Happens};
use crate::lexeme::Lexeme;

/// What a weight is.
#[derive(Clone, Copy, Debug)]
pub enum Kind<W> {
    Steady(f32),
    Changing(Change<W>),
    /// Of its [`Weight::joined`] ones.
    Joined(Join),
}

/// In the order they have in a lexeme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Join {
    Sum,
    Difference,
    Product,
}

/// A weight in a tree.
pub trait Weight: Copy + PartialEq {
    fn kind(self) -> Kind<Self>;
    /// A change goes on from another weight.
    fn set_from(self, from: Self);
    /// How many it joins, each, and another in one's place.
    fn joined(self) -> usize;
    fn part(self, at: usize) -> Self;
    fn set_part(self, at: usize, part: Self);
}

/// A weight at a moment, and what is to stand in its place when it is a change that is over.
struct Weighed<W> {
    weight: f32,
    rest: Option<W>,
}

fn weigh<W: Weight>(weight: W, now: GameTime) -> Weighed<W> {
    let inner = |weight| weigh(weight, now);
    let change = match weight.kind() {
        Kind::Steady(weight) => return Weighed { weight, rest: None },
        Kind::Joined(join) => return Weighed { weight: joined(weight, join, now), rest: None },
        Kind::Changing(change) => change,
    };
    let ends_at = match change.gone(now) {
        Gone::All => inner(change.to).weight,
        Gone::Part(part) => {
            let from = inner(change.from);
            if let Some(rest) = from.rest {
                weight.set_from(rest);
            }
            let to = inner(change.to);
            // it is over too once it goes from a number to the same
            if from.rest.is_none() || from.weight != to.weight {
                return Weighed { weight: between(from.weight, to.weight, part), rest: to.rest };
            }
            to.weight
        }
    };
    Weighed { weight: ends_at, rest: Some(change.to) }
}

fn joined<W: Weight>(weight: W, join: Join, now: GameTime) -> f32 {
    let mut all = match join {
        Join::Sum | Join::Difference => 0.0,
        Join::Product => 1.0,
    };
    for at in 0..weight.joined() {
        let one = weigh(weight.part(at), now);
        all = match join {
            Join::Sum => one.weight + all,
            Join::Difference if at == 0 => one.weight,
            Join::Difference => all - one.weight,
            Join::Product => one.weight * all,
        };
        if join == Join::Product && all == 0.0 {
            break;
        }
        if let Some(rest) = one.rest {
            weight.set_part(at, rest);
        }
    }
    all
}

/// The weight of a lexeme at a moment (0x3B0B00). The changes that are over by then are taken out of the tree.
///
/// A weight that comes to rest after another was taken out counts twice, and the last one is left out: the original's
/// way, kept.
pub fn settled<L: Lexeme>(lexeme: L, now: GameTime) -> f32 {
    let mut all = lexeme.driven_weight(now).unwrap_or(1.0);
    let count = lexeme.weights();
    let (mut at, mut end) = (0, count);
    while at < end {
        let one = weigh(lexeme.weight(at), now);
        all *= one.weight;
        if let Some(rest) = one.rest {
            // 0x3B0C7D..0x3B0CC6 updates the slot *before* the outer visitor checks
            // for zero or shortens its range. A fade to zero leaves the zero operand.
            if one.weight == 1.0 {
                lexeme.drop_weight(at);
            } else {
                lexeme.set_weight(at, rest);
            }
            if lexeme.weights() != count {
                end -= 1;
            } else {
                at += 1;
            }
        } else {
            at += 1;
        }
        if all == 0.0 {
            break;
        }
    }
    all
}

/// A weight at a moment; the tree stays as it is. `going` counts the changes asked that are on their way (0x3B0D3B).
fn level<W: Weight>(weight: W, now: GameTime, going: &Cell<u32>) -> f32 {
    let parts = || (0..weight.joined()).map(|at| level(weight.part(at), now, going));
    match weight.kind() {
        Kind::Steady(weight) => weight,
        Kind::Changing(change) => match change.gone(now) {
            Gone::All => level(change.to, now, going),
            Gone::Part(part) => {
                going.set(going.get() + 1);
                between(level(change.from, now, going), level(change.to, now, going), part)
            }
        },
        Kind::Joined(Join::Sum) => parts().fold(0.0, |all, one| one + all),
        Kind::Joined(Join::Difference) => parts().reduce(|all, one| all - one).unwrap_or(0.0),
        Kind::Joined(Join::Product) => product(1.0, parts()),
    }
}

/// Nothing times anything is nothing, and what it is times is not asked.
fn product(mut all: f32, weights: impl Iterator<Item = f32>) -> f32 {
    for one in weights {
        all *= one;
        if all == 0.0 {
            break;
        }
    }
    all
}

/// The weight of a lexeme at a moment; the tree stays as it is (0x3B0B00 without a lexeme to change).
pub fn at<L: Lexeme>(lexeme: L, now: GameTime) -> f32 {
    seen(lexeme, now).0
}

/// The same, and how many changes on their way it was asked of (0x3B0B00 for one who only looks at a tree).
pub fn seen<L: Lexeme>(lexeme: L, now: GameTime) -> (f32, u32) {
    let going = Cell::new(0);
    let weights = (0..lexeme.weights()).map(|at| level(lexeme.weight(at), now, &going));
    let weight = product(lexeme.driven_weight(now).unwrap_or(1.0), weights);
    (weight, going.get())
}

/// A steady target can precede a later transition. Joined expressions
/// participate in evaluation but supply no target to the deadline visitor.
#[derive(Clone, Copy, Default)]
struct Rests {
    target: Option<f32>,
    at: Option<GameTime>,
}

impl Rests {
    fn of<W: Weight>(weight: W) -> Self {
        match weight.kind() {
            Kind::Steady(weight) => Self { target: Some(weight), at: None },
            Kind::Joined(_) => Self::default(),
            Kind::Changing(change) => {
                let from = Self::of(change.from);
                let end = Some(change.ends());
                let target = match change.to.kind() {
                    Kind::Steady(weight) => Some(weight),
                    Kind::Changing(_) | Kind::Joined(_) => from.target,
                };
                let at = if from.target == target { sooner(end, from.at) } else { end };
                Self { target, at }
            }
        }
    }

    /// The least target wins. A zero keeps the deadline of its first occurrence.
    fn with(self, next: Self) -> Self {
        match (self.target, next.target) {
            (None, Some(_)) => next,
            (Some(current), Some(other)) if current > other => next,
            (Some(0.0), _) => self,
            _ => Self { target: self.target, at: sooner(next.at, self.at) },
        }
    }
}

fn sooner(one: Option<GameTime>, other: Option<GameTime>) -> Option<GameTime> {
    match (one, other) {
        (Some(a), Some(b)) => Some(GameTime(a.0.min(b.0))),
        _ => one.or(other),
    }
}

/// When the next change of a lexeme's weights is over (0x3B6960); a lexeme that weighs nothing then is over itself.
pub fn settles<L: Lexeme>(lexeme: L) -> Option<Due> {
    let rests = (0..lexeme.weights()).map(|at| Rests::of(lexeme.weight(at))).fold(Rests::default(), Rests::with);
    Some(Due {
        time: rests.at?,
        what: if rests.target == Some(0.0) {
            Happens::WEIGHTS_REST | Happens::LEXEME_ENDS
        } else {
            Happens::WEIGHTS_REST
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blend::Blend;

    #[derive(Clone, Copy, PartialEq)]
    enum Fade {
        Off,
        On,
        Run,
        Sprint,
        RunOut,
        SprintOut,
        Jump,
    }

    impl Weight for Fade {
        fn kind(self) -> Kind<Self> {
            use Fade::*;
            let (from, to, start, duration) = match self {
                Off => return Kind::Steady(0.0),
                On => return Kind::Steady(1.0),
                Run => (On, Off, 5000, 0.3),
                Sprint => (Off, On, 5000, 0.3),
                RunOut => (Run, Off, 5100, 0.1),
                SprintOut => (Sprint, Off, 5100, 0.1),
                Jump => (Off, On, 5100, 0.1),
            };
            Kind::Changing(Change { from, to, starts: GameTime(start), blend: Blend::Linear { seconds: duration } })
        }

        fn set_from(self, _: Self) {
            unreachable!()
        }

        fn joined(self) -> usize {
            unreachable!()
        }

        fn part(self, _: usize) -> Self {
            unreachable!()
        }

        fn set_part(self, _: usize, _: Self) {
            unreachable!()
        }
    }

    #[test]
    fn sprint_keeps_rising_under_the_fade_to_jump() {
        // Interrupt a 300 ms run to sprint fade 100 ms in. Freezing both
        // old amounts at interruption gives 1/3 and 1/6 at the midpoint.
        let weights = |ms| [Fade::RunOut, Fade::SprintOut, Fade::Jump].map(|w| weigh(w, GameTime(ms)).weight);
        assert_eq!(weights(5150), [0.25, 0.25, 0.5]);
        assert_eq!(weights(5200), [0.0, 0.0, 1.0]);
        for time in 5100..=5200 {
            assert!((weights(time).iter().sum::<f32>() - 1.0).abs() <= f32::EPSILON);
        }
        assert_eq!(Rests::of(Fade::RunOut).at, Some(GameTime(5200)));
        assert_eq!(Rests::of(Fade::SprintOut).at, Some(GameTime(5200)));
        assert_eq!(Rests::of(Fade::Off).at, None);
    }
}
