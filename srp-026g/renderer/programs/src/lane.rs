//! One component of a register: 32 bits, and what else a card may hold there.

use crate::number::{Decision, Floats, Number};

const ALL_ONES: u32 = u32::MAX;

/// The bits a register component holds on a machine that computes nominally, and what others may hold.
#[derive(Clone, Copy, Debug)]
pub struct Lane {
    bits: u32,
    may: May,
}

/// What a card may hold in a lane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum May {
    /// These bits and no others.
    Only,
    /// One of these floats. Read as a whole number, nothing is known of it.
    Among(Floats),
    /// 0 or all ones: the outcome of a comparison that is open.
    EitherMask,
}

impl Lane {
    pub const fn bits(bits: u32) -> Self {
        Self {
            bits,
            may: May::Only,
        }
    }

    pub const fn float(x: f32) -> Self {
        Self::bits(x.to_bits())
    }

    /// Nothing is promised of it.
    pub const fn anything(bits: u32) -> Self {
        Self {
            bits,
            may: May::Among(Floats::ANYTHING),
        }
    }

    pub fn nominal(self) -> u32 {
        self.bits
    }

    pub fn may(self) -> May {
        self.may
    }

    /// The bits, when every card holds the same ones.
    pub fn sure(self) -> Option<u32> {
        (self.may == May::Only).then_some(self.bits)
    }

    /// The lane as a float operand reads it: a denormal is its zero.
    pub fn number(self) -> Number {
        let nominal = f32::from_bits(self.bits);
        match self.may {
            May::Only => Number::exact(nominal),
            May::Among(floats) => Number::among(nominal, floats),
            May::EitherMask => Number::among(nominal, Floats::MASK),
        }
    }

    /// The test `any bit set` of `if`, `movc` and `discard`.
    pub fn any_bit(self) -> Decision {
        let nominal = self.bits != 0;
        match self.may {
            May::Only => Decision::Sure(nominal),
            May::EitherMask => Decision::Open { nominal },
            May::Among(floats) if floats.hold(0.0) || floats.hold(-0.0) => {
                Decision::Open { nominal }
            }
            May::Among(_) => Decision::Sure(nominal),
        }
    }

    /// `self` or `other`, with `bits` of the one that is nominal.
    pub fn or(self, other: Self, bits: u32) -> Self {
        let may = match (self.may, other.may) {
            (May::Only, May::Only) if self.bits == other.bits => May::Only,
            (May::Only | May::EitherMask, May::Only | May::EitherMask)
                if self.is_mask() && other.is_mask() =>
            {
                May::EitherMask
            }
            _ => May::Among(self.number().may().or(other.number().may())),
        };
        Self { bits, may }
    }

    /// 0 or all ones, open or not.
    fn is_mask(self) -> bool {
        self.may == May::EitherMask || self.may == May::Only && matches!(self.bits, 0 | ALL_ONES)
    }

    /// `and`. A comparison's mask keeps or drops the other operand.
    pub fn and(self, other: Self) -> Self {
        let bits = self.bits & other.bits;
        match (self.sure(), other.sure()) {
            (Some(0), _) | (_, Some(0)) => Self::bits(0),
            (Some(ALL_ONES), _) => other,
            (_, Some(ALL_ONES)) => self,
            (Some(_), Some(_)) => Self::bits(bits),
            _ if self.may == May::EitherMask => Self::bits(0).or(other, bits),
            _ if other.may == May::EitherMask => Self::bits(0).or(self, bits),
            _ => Self::anything(bits),
        }
    }

    /// `or` of bits.
    pub fn with_bits(self, other: Self) -> Self {
        let bits = self.bits | other.bits;
        match (self.sure(), other.sure()) {
            (Some(ALL_ONES), _) | (_, Some(ALL_ONES)) => Self::bits(ALL_ONES),
            (Some(0), _) => other,
            (_, Some(0)) => self,
            (Some(_), Some(_)) => Self::bits(bits),
            _ if self.may == May::EitherMask => Self::bits(ALL_ONES).or(other, bits),
            _ if other.may == May::EitherMask => Self::bits(ALL_ONES).or(self, bits),
            _ => Self::anything(bits),
        }
    }

    /// An operation on whole numbers.
    pub fn whole_op(self, other: Self, op: impl Fn(u32, u32) -> u32) -> Self {
        let bits = op(self.bits, other.bits);
        if self.sure().is_some() && other.sure().is_some() {
            Self::bits(bits)
        } else {
            Self::anything(bits)
        }
    }

    /// A comparison of whole numbers.
    pub fn compare_whole(self, other: Self, holds: impl Fn(u32, u32) -> bool) -> Decision {
        let nominal = holds(self.bits, other.bits);
        // An open mask is one of two whole numbers.
        let ends = |lane: Self| match lane.may {
            May::Only => Some([lane.bits; 2]),
            May::EitherMask => Some([0, ALL_ONES]),
            May::Among(_) => None,
        };
        let sure = ends(self).zip(ends(other)).is_some_and(|(a, b)| {
            a.into_iter()
                .all(|a| b.into_iter().all(|b| holds(a, b) == nominal))
        });
        if sure {
            Decision::Sure(nominal)
        } else {
            Decision::Open { nominal }
        }
    }

    /// `not`.
    pub fn invert(self) -> Self {
        match self.may {
            May::Only | May::EitherMask => Self {
                bits: !self.bits,
                may: self.may,
            },
            May::Among(_) => Self::anything(!self.bits),
        }
    }
}

impl From<Number> for Lane {
    fn from(x: Number) -> Self {
        let may = if x.sure().is_some() {
            May::Only
        } else {
            May::Among(x.may())
        };
        let nominal = if x.nominal().is_nan() {
            f32::NAN
        } else {
            x.nominal()
        };
        Self {
            bits: nominal.to_bits(),
            may,
        }
    }
}

impl From<Decision> for Lane {
    fn from(it: Decision) -> Self {
        let may = if it.is_open() {
            May::EitherMask
        } else {
            May::Only
        };
        Self {
            bits: if it.nominal() { ALL_ONES } else { 0 },
            may,
        }
    }
}
