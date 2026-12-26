//! One light: a value of every knob.

use super::knobs::{Fade, Id, KNOBS, Knob};
use crate::tables::nearest;

/// A light as a mission's tables have it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightRow([i16; KNOBS.len()]);

impl Default for LightRow {
    fn default() -> Self {
        LightRow([0; KNOBS.len()])
    }
}

impl LightRow {
    pub const BYTES: usize = KNOBS.len() * 2;

    /// The row with `value` for `knob`; none for a value that is not of the knob's range.
    pub fn with(mut self, knob: Id, value: f32) -> Option<LightRow> {
        let Knob { least, most, per_one, .. } = KNOBS[knob as usize];
        let units = nearest(value * f32::from(per_one))?;
        self.0[knob as usize] = i16::try_from(units).ok().filter(|units| (least..=most).contains(units))?;
        Some(self)
    }

    /// The knob of this name, as a mission's files write it.
    pub fn knob(name: &str) -> Option<Id> {
        KNOBS.iter().zip(Id::ALL).find(|(knob, _)| knob.name == name).map(|(_, id)| id)
    }

    pub fn get(&self, knob: Id) -> f32 {
        f32::from(self.0[knob as usize]) / f32::from(KNOBS[knob as usize].per_one)
    }

    pub(crate) fn encode(self) -> [u8; Self::BYTES] {
        let mut out = [0; Self::BYTES];
        for (bytes, units) in out.chunks_exact_mut(2).zip(self.0) {
            bytes.copy_from_slice(&units.to_le_bytes());
        }
        out
    }

    pub(crate) fn decode(bytes: &[u8]) -> Option<LightRow> {
        let (pairs, odd) = bytes.as_chunks::<2>();
        if pairs.len() != KNOBS.len() || !odd.is_empty() {
            return None;
        }
        let mut row = LightRow::default();
        for ((units, pair), knob) in row.0.iter_mut().zip(pairs).zip(KNOBS) {
            *units = i16::from_le_bytes(*pair);
            (knob.least..=knob.most).contains(units).then_some(())?;
        }
        Some(row)
    }
}

/// The values of every knob at a moment, which may lie between two rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky([f32; KNOBS.len()]);

impl Sky {
    pub fn of(row: LightRow) -> Sky {
        let mut values = [0.0; KNOBS.len()];
        for ((value, units), knob) in values.iter_mut().zip(row.0).zip(KNOBS) {
            *value = f32::from(units) / f32::from(knob.per_one);
        }
        Sky(values)
    }

    pub fn get(&self, knob: Id) -> f32 {
        self.0[knob as usize]
    }

    /// The sky `part` of the way from this one to `to`; `part` from 0 to 1.
    pub fn toward(&self, to: Sky, part: f32) -> Sky {
        // At its end exactly the other, which sums of floats would miss by a bit.
        if part >= 1.0 {
            return to;
        }
        let part = part.max(0.0);
        let mut values = self.0;
        for ((value, to), knob) in values.iter_mut().zip(to.0).zip(KNOBS) {
            *value = match knob.fade {
                Fade::Even => *value + (to - *value) * part,
                Fade::Round => round(*value, to, part),
                Fade::Root => {
                    let root = root(*value) + (root(to) - root(*value)) * part;
                    root * root
                }
                Fade::AtOnce => to,
            };
        }
        Sky(values)
    }
}

/// `part` of the way from one direction to another, in degrees from 0 to 360, the shorter way round.
fn round(from: f32, to: f32, part: f32) -> f32 {
    let mut way = to - from;
    if way > 180.0 {
        way -= 360.0;
    } else if way < -180.0 {
        way += 360.0;
    }
    let at = from + way * part;
    if at < 0.0 {
        at + 360.0
    } else if at >= 360.0 {
        at - 360.0
    } else {
        at
    }
}

/// The square root of an amount, which is never below zero: Newton's steps, as `core` has none.
fn root(of: f32) -> f32 {
    if of <= 0.0 {
        return 0.0;
    }
    // Half the exponent is a first guess within a few per cent, and three steps reach the last bit that matters.
    let mut guess = f32::from_bits((of.to_bits() >> 1) + 0x1FC0_0000);
    for _ in 0..3 {
        guess = 0.5 * (guess + of / guess);
    }
    guess
}
