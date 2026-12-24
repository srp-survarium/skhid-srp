//! What a Lifebone gives the parts of its player's body: its passive a better regeneration (0.26g
//! `artefact_lifebone_core::regeneration_modifier`, 0x312590), its active their whole health.

/// How a part of the body regenerates: its rate a second, how long it waits after a hit, ms, and up to which share of its
/// health it comes back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Regeneration {
    pub rate: f32,
    pub delay_ms: u32,
    pub limit: f32,
}

/// What its passive makes of that, of one part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LifeboneRegeneration {
    pub rate_add: f32,
    pub rate_mul: f32,
    /// Seconds.
    pub delay_add: f32,
    pub delay_mul: f32,
    pub limit_add: f32,
    pub limit_mul: f32,
}

impl LifeboneRegeneration {
    /// A used Sponge heals more slowly. Its recovery ceiling and delay stay the same.
    pub fn at_charge(self, charge: f32) -> Self {
        Self { rate_add: self.rate_add * charge, ..self }
    }

    /// The same of one that has only so much of its power.
    pub fn at_power(self, part: Regeneration, power: f32) -> Regeneration {
        if power == 0.0 {
            return part;
        }
        let full = self.apply(part);
        if power == 1.0 {
            return full;
        }
        Regeneration {
            rate: part.rate + (full.rate - part.rate) * power,
            limit: part.limit + (full.limit - part.limit) * power,
            delay_ms: (part.delay_ms as f32 + (full.delay_ms as f32 - part.delay_ms as f32) * power) as u32,
        }
    }

    /// A delay below nothing wraps, and that part waits for ever.
    pub fn apply(self, part: Regeneration) -> Regeneration {
        let delay = (part.delay_ms as f32 + self.delay_add * 1000.0) * self.delay_mul;
        Regeneration {
            rate: (part.rate + self.rate_add) * self.rate_mul,
            delay_ms: delay as i64 as u32,
            limit: (part.limit + self.limit_add) * self.limit_mul,
        }
    }
}

/// How much its active heals a part of the body: all that it lacks, if it lacks any.
pub fn healed(health: f32, maximum: f32) -> Option<f32> {
    let lacks = maximum - health;
    (lacks > 0.0).then_some(lacks)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIFEBONE: LifeboneRegeneration =
        LifeboneRegeneration { rate_add: 0.1, rate_mul: 1.0, delay_add: -2.0, delay_mul: 0.5, limit_add: 1.0, limit_mul: 1.0 };
    const PART: Regeneration = Regeneration { rate: 0.03, delay_ms: 8000, limit: 0.5 };

    #[test]
    fn a_part_regenerates_sooner_faster_and_further() {
        assert_eq!(LIFEBONE.apply(PART), Regeneration { rate: 0.03 + 0.1, delay_ms: 3000, limit: 1.5 });
        assert_eq!(LIFEBONE.at_power(PART, 1.0), LIFEBONE.apply(PART));
        assert_eq!(LIFEBONE.at_power(PART, 0.0), PART);
    }

    #[test]
    fn a_delay_below_nothing_wraps() {
        assert_eq!(LifeboneRegeneration { delay_add: -9.0, ..LIFEBONE }.apply(PART).delay_ms, u32::MAX - 499);
    }

    #[test]
    fn a_whole_part_is_not_healed() {
        assert_eq!((healed(0.4, 1.0), healed(1.0, 1.0), healed(1.5, 1.0)), (Some(1.0 - 0.4), None, None));
    }
}
