//! How light it is at a place: what the sky gives everywhere, and what the mission's lamps and fires that burn give
//! near them. Whoever looks (a bandit by eye, a soldier through his night glass) makes of the two what he will.

use super::knobs::Id;
use super::row::Sky;
use crate::scenery::{SceneryKind, scenery_rows};
use crate::state::State;
use crate::tables::Tables;

/// The level of the sky in a mission that sets no light: day.
pub const DAY_LEVEL: f32 = 1.0;
/// From this level of the sky on a player finds his way and sees a man without a night glass; below it he needs one.
pub const MOONLIT_LEVEL: f32 = 0.06;

/// How far a lamp's and a fire's light reaches a man, in metres: full beside it, none at the end.
const LAMP_REACH_M: f32 = 8.0;
const FIRE_REACH_M: f32 = 12.0;

/// How light it is somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightThere {
    /// What the sky gives, about 1 by day ([`DAY_LEVEL`]), [`MOONLIT_LEVEL`] and more by moonlight, less on a dark
    /// night. It knows of no roof.
    pub sky: f32,
    /// What the nearest burning lamp or fire of the mission gives: 1 beside it, 0 out of its reach. The map's own
    /// lamps, which the mission does not list, are not known here.
    pub lamps: f32,
}

/// The level of a sky: the moon (or sun) on what it shines on, and the light from all around.
pub fn sky_level(sky: &Sky) -> f32 {
    // The engine takes the colour to the power 2.2; the square is near enough for a level.
    let square = |knob| sky.get(knob) * sky.get(knob);
    let colour = 0.2126 * square(Id::MoonRed) + 0.7152 * square(Id::MoonGreen) + 0.0722 * square(Id::MoonBlue);
    // 1.72 is the day's: its sun colour's lightness times its strength of 2.
    0.6 * colour * sky.get(Id::MoonStrength) / 1.72 + 0.4 * sky.get(Id::Probes)
}

impl State {
    /// How light it is at `position` (metres of the map) at `now`.
    pub fn light_at(&self, tables: &Tables, now: u32, position: [f32; 3]) -> LightThere {
        let sky = self.sky(tables, now).map_or(DAY_LEVEL, |sky| sky_level(&sky));
        let lamps = scenery_rows()
            .filter_map(|row| {
                let (point, scenery) = tables.scenery(row)?;
                let reach = match scenery.kind {
                    SceneryKind::Lamp => LAMP_REACH_M,
                    SceneryKind::Fire => FIRE_REACH_M,
                    _ => return None,
                };
                if self.is_second(tables, row)? {
                    return None;
                }
                let lamp = point.position();
                let square: f32 = (0..3).map(|axis| (lamp[axis] - position[axis]) * (lamp[axis] - position[axis])).sum();
                // Falls off with the square of the distance, to nothing at its reach.
                Some(1.0 - square / (reach * reach))
            })
            .fold(0.0_f32, f32::max);
        LightThere { sky, lamps }
    }
}
