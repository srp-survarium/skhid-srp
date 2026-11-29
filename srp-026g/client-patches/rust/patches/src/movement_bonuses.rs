//! Patch 228: the armour rolls that change how fast a player moves (docs/notes/built-in-bonuses.md,
//! "Rolled kinds of srp's"). Both in `base_player::movement_speed` (0x2DBB50), every player of
//! every game alike.
//!
//! - Crouch-walk speed (trousers, 1380-1384): the six crouch states' speeds, desired and minimal,
//!   times 1 + the kit's srp crouch-walk speed (patch 229, `srp_modifiers`).
//! - Backpedal speed (trousers, 1390-1394): the four backward states' speeds (walk_back,
//!   walk_aim_back, crouch_back, crouch_aim_back) times 1 + the kit's srp backpedal speed; a
//!   crouched one takes both factors.
//! - Movement while aiming (boots, 1370-1374; Battle stance): the aimed speed took the lower of
//!   v x (1 + S4) and v x (1 + S4 + S20), so modifier 20 only ever slowed; it is the second.
//!   Held off since revision 76 ([`AIMED_BONUS`]): the native's lower of the two again.
#![forbid(unsafe_code)]

use crate::vostok::{Context, Flow, NoExit, movement};

/// Whether movement while aiming counts a bonus on modifier 20 (`movement.aimed`). Off since
/// 2026-11-29: revision 76's live matches split on a moving player's `linear_horizontal_speed`
/// (one game of a match, the player aiming), seen only since this rule counts a positive 20
/// (Battle stance, which every account has, and the boots' roll); off, the aimed speed is the
/// native's lower of v x (1 + S4) and v x (1 + S4 + S20), as through revision 75. The hook stays
/// and leaves XMM0 as the native made it. `check_movement_bonuses_026g.py` reads this constant.
pub const AIMED_BONUS: bool = false;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Posture {
    Standing,
    Crouched,
}

/// Which of a posture's states 0x2F0980 takes, by its direction table (0x2F0A34).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heading {
    Forward,
    Sideways,
    Back,
}

/// What 0x2F0980 picks a speed ratio by: the mode 3 is the sprint (`sprint_fwd`, the one sprint
/// state) whatever the posture and direction; a direction of 0 or 1 is no move (1.0); the others
/// pick forward, sideways or back of the posture's table. A direction the native's table has no
/// state for jumps through a null entry: none comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gait {
    Still,
    Move(Posture, Heading),
    Sprint,
}

impl Gait {
    pub fn parse(direction: u32, posture: u32, mode: u32) -> Option<Self> {
        if mode == 3 {
            return Some(Self::Sprint);
        }
        let heading = match direction {
            0 | 1 => return Some(Self::Still),
            6 | 7 | 12 | 13 | 48 | 49 => Heading::Forward,
            18 | 19 | 42 | 43 => Heading::Sideways,
            24 | 25 | 30 | 31 | 36 | 37 => Heading::Back,
            _ => return None,
        };
        let posture = if posture == 0 { Posture::Standing } else { Posture::Crouched };
        Some(Self::Move(posture, heading))
    }
}

/// The kit's srp modifiers of movement (patch 229).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rolls {
    pub crouch: f32,
    pub backpedal: f32,
}

/// The factor a state's speeds take from the kit's rolls: 1 + the crouch-walk speed crouched,
/// times 1 + the backpedal speed going back; 1 for still and the sprint.
pub fn speed_factor(gait: Option<Gait>, rolls: Rolls) -> f32 {
    let Some(Gait::Move(posture, heading)) = gait else { return 1.0 };
    let crouch = match posture {
        Posture::Crouched => 1.0 + rolls.crouch,
        Posture::Standing => 1.0,
    };
    match heading {
        Heading::Back => crouch * (1.0 + rolls.backpedal),
        Heading::Forward | Heading::Sideways => crouch,
    }
}

/// `movement.ratios`: a state's desired and minimal ratios times the kit's factor.
pub fn on_ratios(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movement::ratios(ctx);
    Flow::Continue
}

/// `movement.aimed`: the aimed speed with modifier 20 counted both ways, while [`AIMED_BONUS`].
pub fn on_aimed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if AIMED_BONUS {
        movement::aimed(ctx);
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_directions_pick_as_the_natives_table() {
        for (directions, heading) in [
            (&[6, 7, 12, 13, 48, 49][..], Heading::Forward),
            (&[18, 19, 42, 43][..], Heading::Sideways),
            (&[24, 25, 30, 31, 36, 37][..], Heading::Back),
        ] {
            for &direction in directions {
                assert_eq!(Gait::parse(direction, 1, 0), Some(Gait::Move(Posture::Crouched, heading)));
                assert_eq!(Gait::parse(direction, 0, 0), Some(Gait::Move(Posture::Standing, heading)));
                assert_eq!(Gait::parse(direction, 1, 3), Some(Gait::Sprint));
            }
        }
        assert_eq!(Gait::parse(0, 1, 0), Some(Gait::Still));
        assert_eq!(Gait::parse(2, 1, 0), None);
    }

    #[test]
    fn each_roll_speeds_its_states() {
        let rolls = Rolls { crouch: 0.12, backpedal: 0.1 };
        let factor = |posture, heading| speed_factor(Some(Gait::Move(posture, heading)), rolls);
        let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
        assert_eq!(factor(Posture::Standing, Heading::Forward), 1.0);
        assert_eq!(factor(Posture::Standing, Heading::Sideways), 1.0);
        assert!(near(factor(Posture::Standing, Heading::Back), 1.1));
        assert!(near(factor(Posture::Crouched, Heading::Forward), 1.12));
        assert!(near(factor(Posture::Crouched, Heading::Sideways), 1.12));
        assert!(near(factor(Posture::Crouched, Heading::Back), 1.12 * 1.1));
        for gait in [None, Some(Gait::Still), Some(Gait::Sprint)] {
            assert_eq!(speed_factor(gait, rolls), 1.0);
        }
        // without a backpedal roll a crouch back keeps the crouch-walk factor to the bit
        let crouch_only = Rolls { crouch: 0.12, backpedal: 0.0 };
        let back = speed_factor(Some(Gait::Move(Posture::Crouched, Heading::Back)), crouch_only);
        assert_eq!(back.to_bits(), (1.0f32 + 0.12).to_bits());
    }
}
