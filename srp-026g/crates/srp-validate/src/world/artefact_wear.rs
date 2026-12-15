//! Successful activations of one combat artefact since its anomaly spawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArtefactWear(u16);

/// The share of its power a copy keeps per activation: its holder's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WearRate {
    /// 80 %.
    Standard,
    /// 90 %: a holder with the Artifact-master in a pocket.
    Master,
}

impl WearRate {
    /// The share kept, as (numerator, denominator).
    pub fn kept_ratio(self) -> (u32, u32) {
        match self {
            Self::Standard => (4, 5),
            Self::Master => (9, 10),
        }
    }

    /// Exactly 0.8 and 0.9: an IEEE division is correctly rounded.
    fn kept(self) -> f64 {
        let (kept, of) = self.kept_ratio();
        f64::from(kept) / f64::from(of)
    }
}

impl ArtefactWear {
    pub const FRESH: Self = Self(0);
    /// Reserved low state 7. Followed by the little-endian count and native state.
    pub const EXTENDED: u8 = 0xff;

    pub fn new(uses: u16) -> Self { Self(uses) }
    pub fn uses(self) -> u16 { self.0 }

    pub fn after_use(self) -> Self { Self(self.0.saturating_add(1)) }

    /// The activation in progress uses the power from before it was paid for.
    pub fn firing(self) -> Self { Self(self.0.saturating_sub(1)) }

    pub fn power(self, rate: WearRate) -> f32 {
        let mut exponent = self.0;
        let mut power = 1.0_f64;
        let mut factor = rate.kept();
        while exponent != 0 {
            if exponent & 1 != 0 { power *= factor; }
            exponent >>= 1;
            factor *= factor;
        }
        // Preserve a positive multiplier even below the game's float precision.
        (power as f32).max(f32::from_bits(1))
    }

    /// Existing worlds encode a small count directly above the three state bits; a state past
    /// them (an exploded Sponge's, 8) takes the extended form.
    pub fn inline(self, state: u8) -> Option<u8> {
        (self.0 < 32 && state < 8).then_some(((self.0 as u8) << 3) | state)
    }

    pub fn from_inline(byte: u8) -> (u8, Self) { (byte & 7, Self(u16::from(byte >> 3))) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn continues_across_five_uses_and_the_inline_wire_limit() {
        let mut wear = ArtefactWear::FRESH;
        for uses in 0..512 {
            let next = wear.after_use();
            assert_eq!(next.firing(), wear);
            for (rate, kept) in [(WearRate::Standard, 0.8_f64), (WearRate::Master, 0.9)] {
                let expected = (kept.powi(uses) as f32).max(f32::from_bits(1));
                assert_eq!(wear.power(rate), expected);
            }
            assert_eq!(wear.inline(4).map(ArtefactWear::from_inline), (uses < 32).then_some((4, wear)));
            assert_eq!(wear.inline(8), None);
            wear = next;
        }
        for rate in [WearRate::Standard, WearRate::Master] {
            assert!(ArtefactWear::new(u16::MAX).after_use().power(rate) > 0.0);
        }
    }
}
