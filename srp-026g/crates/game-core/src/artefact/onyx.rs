//! What an Onyx does to a hit on a part of the body that it protects (0.26g `artefact_onyx_core::protect`, 0x312BF0).

/// Its passive's or its active's numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnyxProtection {
    pub damage_add: f32,
    pub damage_mul: f32,
    pub piercing_add: f32,
    pub piercing_mul: f32,
    /// The most its active takes off a hit; its passive has none.
    pub absorb: Option<f32>,
}

impl OnyxProtection {
    /// A hit's damage and piercing after it.
    pub fn protect(self, damage: f32, piercing: f32) -> (f32, f32) {
        let reduced = (damage + self.damage_add) * self.damage_mul;
        let damage = match self.absorb {
            None => reduced,
            Some(absorb) => {
                let taken = damage - reduced;
                damage - if absorb > taken { taken } else { absorb }
            }
        };
        (damage, (piercing + self.piercing_add) * self.piercing_mul)
    }

    /// The same of one that has only so much of its power.
    pub fn at_power(self, power: f32, damage: f32, piercing: f32) -> (f32, f32) {
        let (d, p) = self.protect(damage, piercing);
        if power == 1.0 { (d, p) } else { (damage + (d - damage) * power, piercing + (p - piercing) * power) }
    }
}

/// Whether its active is over: its time is, or it can take nothing off a hit.
pub fn is_over(left: u32, absorb: f32) -> bool {
    left == 0 || absorb == 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_active_takes_no_more_than_it_can() {
        let passive = OnyxProtection { damage_add: 0.0, damage_mul: 0.95, piercing_add: 0.0, piercing_mul: 0.95, absorb: None };
        let active = OnyxProtection { damage_mul: 0.25, piercing_mul: 0.25, absorb: Some(5.0), ..passive };
        assert_eq!(passive.protect(100.0, 0.4), (95.0, 0.4 * 0.95));
        assert_eq!(active.protect(4.0, 0.4), (1.0, 0.1));
        assert_eq!(active.protect(100.0, 0.4), (95.0, 0.1));
    }

    #[test]
    fn one_without_power_leaves_the_hit() {
        let active = OnyxProtection {
            damage_add: 0.0, damage_mul: 0.25, piercing_add: 0.0, piercing_mul: 0.25, absorb: Some(5.0),
        };
        assert_eq!(active.at_power(0.0, 4.0, 0.4), (4.0, 0.4));
        assert_eq!(active.at_power(1.0, 4.0, 0.4), active.protect(4.0, 0.4));
    }
}
