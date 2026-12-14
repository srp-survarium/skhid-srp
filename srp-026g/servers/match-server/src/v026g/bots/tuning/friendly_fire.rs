use super::{Deserialize, Serialize};
use crate::v026g::bots::friends::{Sights, spread_of_data};
use crate::v026g::bots::guns::Gun;

/// How wide a berth a bot gives a teammate when it fires.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct FriendlyFireTuning {
    /// The body's half width, metres (the upper body capsule's 0.215 m
    /// and the arms).
    pub(crate) body_m: f32,
    /// Added for a human teammate, whose body is reckoned between his
    /// inputs, metres.
    pub(crate) human_m: f32,
    /// Legacy handling spread constants (unused; spread always comes from weapon data).
    pub(crate) spread_deg: SpreadDeg,
    /// Teammates this far past the target count too, metres: a miss goes
    /// on, and so do the rounds after a kill (in 0x60aeff4f two bots were
    /// killed on the line 3.5 m and 11.5 m behind the enemy their teammate
    /// fired at; 2 m before 2026-10-24).
    pub(crate) past_target_m: f32,
    /// The least margin, metres, however near the shooter: the body's
    /// half width and the spread alone let a line pass a hand's width
    /// from a teammate a few metres on, and the game's bullet met him
    /// there (0: none).
    pub(crate) near_m: f32,
    /// Added to that lead, ms. GUESS.
    pub(crate) lead_extra_ms: u32,
    /// A teammate whose feet are this near the shooter's, metres, blocks
    /// whatever his angle off the line, if any of his body is in the front
    /// half of it and level with the eye ([`TOUCH_HEIGHT_M`]): the server
    /// reckons each body on from its world without the others in the way,
    /// so bodies that touch are often half a metre or more off in the
    /// bot's picture, and one beside or in front of it can be behind it
    /// there (0: off).
    pub(crate) touch_m: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SpreadDeg {
    pub(crate) auto: f32,
    semi: f32,
    pub(crate) bolt: f32,
    shotgun: f32,
}

impl Default for FriendlyFireTuning {
    fn default() -> Self {
        Self {
            body_m: 0.35,
            human_m: 0.25,
            spread_deg: SpreadDeg {
                auto: 3.0,
                semi: 1.5,
                bolt: 0.75,
                shotgun: 4.0,
            },
            past_target_m: 15.0,
            near_m: 0.63,
            lead_extra_ms: 0,
            touch_m: 2.0,
        }
    }
}

impl FriendlyFireTuning {
    /// The spread of `gun`'s shot, radians from the line, with the sights as `sights`: by the weapon's data.
    pub(crate) fn spread(&self, gun: &Gun, sights: Sights) -> f32 {
        spread_of_data(gun, sights).to_radians()
    }
}
