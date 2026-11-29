//! Patch 228: the armour rolls that change how fast a player moves (docs/notes/built-in-bonuses.md,
//! "Rolled kinds of srp's"). Both in `base_player::movement_speed` (0x2DBB50), every player of
//! every game alike.
//!
//! - Crouch-walk speed (trousers, 1380-1384): the six crouch states' speeds, desired and minimal,
//!   times 1 + the fraction of the kit's sum of player modifier 37 (`kit_marks`).
//! - Movement while aiming (boots, 1370-1374; Battle stance): the aimed speed took the lower of
//!   v x (1 + S4) and v x (1 + S4 + S20), so modifier 20 only ever slowed; it is the second.
#![forbid(unsafe_code)]

use crate::kit_marks::UseArtefact;
use crate::vostok::{Context, Flow, NoExit, movement};

/// What 0x2F0980 picks a speed ratio by: the mode 3 is the sprint whatever the posture; a
/// direction of 0 or 1 is no move (1.0); the others pick forward, sideways or back of the
/// posture's table. A direction the native's table has no state for jumps through a null entry:
/// none comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gait {
    Still,
    Walk,
    Crouch,
    Sprint,
}

impl Gait {
    pub fn parse(direction: u32, posture: u32, mode: u32) -> Option<Self> {
        if mode == 3 {
            return Some(Self::Sprint);
        }
        match direction {
            0 | 1 => Some(Self::Still),
            6 | 7 | 12 | 13 | 18 | 19 | 24 | 25 | 30 | 31 | 36 | 37 | 42 | 43 | 48 | 49 => {
                Some(if posture == 0 { Self::Walk } else { Self::Crouch })
            }
            _ => None,
        }
    }
}

/// The factor a crouch state's speeds take from the kit's marks: 1 + the crouch-walk speed.
pub fn crouch_factor(gait: Option<Gait>, marks: UseArtefact) -> f32 {
    match gait {
        Some(Gait::Crouch) => 1.0 + marks.crouch_speed,
        _ => 1.0,
    }
}

/// `movement.ratios`: a crouch state's desired and minimal ratios times the kit's factor.
pub fn on_ratios(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movement::crouch_speed(ctx);
    Flow::Continue
}

/// `movement.aimed`: the aimed speed with modifier 20 counted both ways.
pub fn on_aimed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movement::aimed(ctx);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_moving_crouch_takes_the_factor() {
        for direction in [6, 7, 12, 13, 18, 19, 24, 25, 30, 31, 36, 37, 42, 43, 48, 49] {
            assert_eq!(Gait::parse(direction, 1, 0), Some(Gait::Crouch));
            assert_eq!(Gait::parse(direction, 0, 0), Some(Gait::Walk));
            assert_eq!(Gait::parse(direction, 1, 3), Some(Gait::Sprint));
        }
        assert_eq!(Gait::parse(0, 1, 0), Some(Gait::Still));
        assert_eq!(Gait::parse(2, 1, 0), None);
        let trousers = UseArtefact::parse(0.12);
        assert!((crouch_factor(Some(Gait::Crouch), trousers) - 1.12).abs() < 1e-6);
        assert!((crouch_factor(Some(Gait::Crouch), UseArtefact::parse(1.12)) - 1.12).abs() < 1e-6);
        assert_eq!(crouch_factor(Some(Gait::Crouch), UseArtefact::parse(1.0)), 1.0);
        for gait in [None, Some(Gait::Still), Some(Gait::Walk), Some(Gait::Sprint)] {
            assert_eq!(crouch_factor(gait, trousers), 1.0);
        }
    }
}
