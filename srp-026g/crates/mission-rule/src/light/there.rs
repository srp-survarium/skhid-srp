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
pub const MOONLIT_LEVEL: f32 = 0.0126;

/// How near a mission's burning fire a hearth of the map must be for it to give light, m: the fire's point is on the
/// ground, the light above the logs. As the games have it (`client-patches` `lamps.rs`).
pub const HEARTH_REACH_M: f32 = 1.5;
/// A lamp that the mission switches off puts out the map's lamp nearest to its point within this, m. As the games.
pub const SWITCH_REACH_M: f32 = 3.0;

/// What a light of the map belongs to; the lights of one thing have one number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightSource {
    /// A place for a fire: it gives light while a mission's fire burns there.
    Hearth(u16),
    /// A lamp of the map: it gives light unless the mission has switched it off.
    Lamp(u16),
}

/// A light of the map's table of lamps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapLight {
    pub at: [f32; 3],
    /// Where its light ends, m.
    pub reach_m: f32,
    pub source: LightSource,
}

/// How light it is somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightThere {
    /// What the sky gives, about 1 by day ([`DAY_LEVEL`]), [`MOONLIT_LEVEL`] and more by moonlight, less on a dark
    /// night. It knows of no roof.
    pub sky: f32,
    /// What the nearest burning lamp or fire of the map gives: 1 beside it, 0 out of its reach.
    pub lamps: f32,
}

/// The level of a sky: the moon (or sun) on what it shines on, and the light from all around.
pub fn sky_level(sky: &Sky) -> f32 {
    let colour =
        0.2126 * sky.get(Id::MoonRed) + 0.7152 * sky.get(Id::MoonGreen) + 0.0722 * sky.get(Id::MoonBlue);
    // 1.86 is the day's: its sun colour's lightness times its strength of 2.
    0.6 * colour * sky.get(Id::MoonStrength) / 1.86 + 0.4 * sky.get(Id::Probes)
}

impl State {
    /// The lights of the map's table that burn now: those a player sees. A lamp that was shot out is not known here.
    pub fn burning<'a>(&'a self, tables: &'a Tables, map: &'a [MapLight]) -> impl Iterator<Item = &'a MapLight> {
        map.iter().filter(move |light| match light.source {
            LightSource::Lamp(_) => !self.scenery_points(tables, SceneryKind::Lamp, true).any(|off| {
                let nearest = map.iter().filter(|other| matches!(other.source, LightSource::Lamp(_)));
                let nearest = nearest
                    .map(|other| (square(other.at, off), other.source))
                    .filter(|&(square, _)| square <= SWITCH_REACH_M * SWITCH_REACH_M)
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                nearest.is_some_and(|(_, source)| source == light.source)
            }),
            LightSource::Hearth(_) => {
                // A hearth's place is its first light's.
                let Some(first) = map.iter().find(|other| other.source == light.source) else { return false };
                self.scenery_points(tables, SceneryKind::Fire, false)
                    .any(|fire| square(first.at, fire) <= HEARTH_REACH_M * HEARTH_REACH_M)
            }
        })
    }

    /// Where the mission's things of `kind` are that are in their second state, or in their first.
    fn scenery_points<'a>(&'a self, tables: &'a Tables, kind: SceneryKind, second: bool) -> impl Iterator<Item = [f32; 3]> + 'a {
        scenery_rows().filter_map(move |row| {
            let (point, scenery) = tables.scenery(row)?;
            (scenery.kind == kind && self.is_second(tables, row)? == second).then(|| point.position())
        })
    }

    /// How light it is at `position` (metres of the map) at `now`, `map` being the map's own lights.
    pub fn light_at(&self, tables: &Tables, map: &[MapLight], now: u32, position: [f32; 3]) -> LightThere {
        let sky = self.sky(tables, now).map_or(DAY_LEVEL, |sky| sky_level(&sky));
        let lamps = self
            .burning(tables, map)
            // Falls off with the square of the distance, to nothing at its reach.
            .map(|light| 1.0 - square(light.at, position) / (light.reach_m * light.reach_m))
            .fold(0.0_f32, f32::max);
        LightThere { sky, lamps }
    }
}

fn square(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|axis| (a[axis] - b[axis]) * (a[axis] - b[axis])).sum()
}
