//! From one number to another over time: a lexeme's weight, or the speed its clips play at.

use core::cmp::Ordering;

use engine_math::{GameTime, floor, trig};

use crate::seconds;

/// How a change goes (`base_interpolator`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Blend {
    /// At once.
    Instant,
    Linear {
        seconds: f32,
    },
    /// Slow, fast, slow (`fermi_interpolator`); `edge` is how far from its ends the curve is cut.
    Soft {
        seconds: f32,
        edge: f32,
    },
}

impl Blend {
    pub fn seconds(self) -> f32 {
        match self {
            Self::Instant => 0.0,
            Self::Linear { seconds } | Self::Soft { seconds, .. } => seconds,
        }
    }

    /// Which goes first in a tree (`interpolator_comparer`, 0x3A88A0 and 0x3A88F0).
    pub fn order(self, other: Self) -> Ordering {
        let kind = |blend| match blend {
            Self::Instant => (0, 0.0, 0.0),
            Self::Linear { seconds } => (1, seconds, 0.0),
            Self::Soft { seconds, edge } => (2, seconds, edge),
        };
        kind(self).partial_cmp(&kind(other)).unwrap_or(Ordering::Equal)
    }

    /// How much of the way is behind after `into` seconds, fewer than it takes.
    pub(crate) fn part(self, into: f32) -> f32 {
        match self {
            Self::Instant => 1.0,
            Self::Linear { seconds } => into / seconds,
            // 0x397960
            Self::Soft { seconds, edge } => {
                let half = seconds * 0.5;
                let steep = (f64::from(half) / trig::ln(f64::from(1.0 / edge + 1.0))) as f32;
                let power = (into - half) * (-1.0 / steep);
                let part = (edge * 2.0 + 1.0) / (trig::exp(f64::from(power)) as f32 + 1.0) - edge;
                if 0.0 >= part {
                    0.0
                } else if 1.0 >= part {
                    part
                } else {
                    1.0
                }
            }
        }
    }
}

/// A change of a weight or a speed: what it goes from, what to, how and since when.
#[derive(Clone, Copy, Debug)]
pub struct Change<T> {
    pub from: T,
    pub to: T,
    pub blend: Blend,
    pub starts: GameTime,
}

/// How far a change has gone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gone {
    Part(f32),
    All,
}

impl<T> Change<T> {
    pub fn gone(&self, now: GameTime) -> Gone {
        let into = seconds(now.elapsed(self.starts));
        if into >= self.blend.seconds() {
            return Gone::All;
        }
        let part = self.blend.part(into);
        if part == 1.0 { Gone::All } else { Gone::Part(part) }
    }

    pub fn ends(&self) -> GameTime {
        self.starts.after(floor(self.blend.seconds() * 1000.0) as u32)
    }
}

/// A number between two.
pub fn between(from: f32, to: f32, part: f32) -> f32 {
    from * (1.0 - part) + to * part
}
