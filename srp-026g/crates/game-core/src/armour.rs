//! A worn piece of armour (0.26g `armor` 0x33F0C0 to 0x33F4E0): what it adds to each part of the body it covers, and how the
//! hits on those wear it.

use crate::hit::HitKind;
use crate::modifiers::{Modifier, Modifiers};

/// The parts of a body whose regeneration, as armour gives it, a modifier changes.
pub const LIMBS: [&core::ffi::CStr; 4] = [c"left_leg", c"right_leg", c"left_arm", c"right_arm"];

/// A part's numbers, which every worn piece that covers it adds to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strength {
    pub most: f32,
    /// A second.
    pub regeneration: f32,
    /// Against each kind of hit.
    pub armour: [f32; HitKind::ALL.len()],
}

impl Strength {
    /// A part of a body with one more piece on.
    pub fn with(self, piece: Strength, is_limb: bool, kit: &impl Modifiers) -> Strength {
        let regeneration = if is_limb {
            kit.applied(Modifier::CriticalRegenDuration, piece.regeneration)
        } else {
            piece.regeneration
        };
        let mut armour = self.armour;
        for (all, more) in armour.iter_mut().zip(piece.armour) {
            *all += more;
        }
        Strength { most: piece.most + self.most, regeneration: self.regeneration + regeneration, armour }
    }
}

/// What a hit leaves of a piece's condition, of which each point of damage takes `per_damage`.
pub fn worn(condition: f32, per_damage: f32, damage: f32) -> f32 {
    let wear = per_damage * damage;
    condition - if wear > condition { condition } else { wear }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A kit whose every modifier is a number.
    struct All(f32);

    impl Modifiers for All {
        fn sum(&self, _: Modifier) -> f32 {
            self.0
        }
    }

    #[test]
    fn a_piece_adds_to_a_part_and_the_kit_changes_only_a_limb() {
        let body = Strength { most: 100.0, regeneration: 1.0, armour: [0.5; 8] };
        let piece = Strength { most: 20.0, regeneration: 2.0, armour: [0.25; 8] };
        let torso = body.with(piece, false, &All(0.5));
        assert_eq!(torso, Strength { most: 120.0, regeneration: 3.0, armour: [0.75; 8] });
        assert_eq!(body.with(piece, true, &All(0.5)), Strength { regeneration: 4.0, ..torso });
    }

    #[test]
    fn a_piece_wears_down_to_nothing() {
        assert_eq!(worn(1.0, 0.25, 2.0), 0.5);
        assert_eq!(worn(0.5, 0.25, 4.0), 0.0);
    }
}
