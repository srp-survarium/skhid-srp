//! What a fall does to who lands: only how fast they come down counts.

use crate::modifiers::{Modifier, Modifiers};

/// The player's config of falls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Falls {
    /// Up to this speed a landing does nothing, m/s;
    pub harmless: f32,
    /// over this one it does all it can,
    pub fatal: f32,
    /// so much to each leg.
    pub damage: f32,
}

impl Falls {
    /// What a landing does to each leg, when it does anything. An artefact keeps `kept` of it off, 1 being all.
    pub fn hurts(&self, speed: f32, kit: &impl Modifiers, kept: f32) -> Option<f32> {
        if kept >= 1.0 {
            return None;
        }
        let share = if speed > self.fatal {
            1.0
        } else if speed > self.harmless {
            1.0 - (self.fatal - speed.abs()) / (self.fatal - self.harmless)
        } else {
            return None;
        };
        Some(kit.applied(Modifier::FallDamage, self.damage) * share * (1.0 - kept).max(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Kit(f32);

    impl Modifiers for Kit {
        fn sum(&self, kind: Modifier) -> f32 {
            if kind == Modifier::FallDamage { self.0 } else { 0.0 }
        }
    }

    const FALLS: Falls = Falls { harmless: 10.0, fatal: 14.0, damage: 1.5 };

    #[test]
    fn a_landing_hurts_from_a_speed_on_and_no_more_than_so_much() {
        let of = |speed| FALLS.hurts(speed, &Kit(0.0), 0.0);
        assert_eq!([10.0, 12.0, 14.0, 20.0].map(of), [None, Some(0.75), Some(1.5), Some(1.5)]);
    }

    #[test]
    fn a_skill_and_an_artefact_take_from_it() {
        assert_eq!(FALLS.hurts(20.0, &Kit(-0.5), 0.0), Some(0.75));
        assert_eq!(FALLS.hurts(20.0, &Kit(-0.5), 0.5), Some(0.375));
        assert_eq!(FALLS.hurts(20.0, &Kit(0.0), 1.0), None);
    }
}
