//! What the engine's picture asks of a light: dull things that keep their shade and do not print as flat black, and
//! the map's own mist that follows the hour.

use super::knobs::Id;
use super::row::Sky;

/// The least light from all around on matt things, as a share of the day's. Under it dull materials of the maps (cut
/// wood, bare brick) print as flat black in open air; the engine's last gamma step has no toe. Reckoned from the
/// maps' materials and the post shaders (the night light's handover).
pub const LEAST_PROBES: f32 = 0.03;
/// By night the shine of the light from all around is at most this share of its matt light: a shine that stands
/// alone leaves glossy things visible on matt ones that have gone black.
pub const MOST_SHINE_BY_NIGHT: f32 = 0.7;
/// Under this matt light it is night for [`MOST_SHINE_BY_NIGHT`].
const NIGHT_PROBES: f32 = 0.25;

/// Why the picture would break in a light.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Black {
    /// "around-probes" under [`LEAST_PROBES`].
    TooLittleAround,
    /// "around-shine" over [`MOST_SHINE_BY_NIGHT`] of "around-probes" by night.
    ShineAlone,
}

/// The fault of a light's values, if it has one. A light between two lights without a fault has none either.
pub fn black_fault(sky: &Sky) -> Option<Black> {
    // The knobs travel in thousandths: half of one is room for the rounding.
    const ROOM: f32 = 0.0005;
    let probes = sky.get(Id::Probes);
    if probes < LEAST_PROBES - ROOM {
        return Some(Black::TooLittleAround);
    }
    (probes < NIGHT_PROBES && sky.get(Id::Shine) > MOST_SHINE_BY_NIGHT * probes + ROOM).then_some(Black::ShineAlone)
}

/// The colour of one of the map's mist volumes in a light whose fog has the colour `fog`. The volume's own colour is
/// drawn without any light on it, so by night it would shine as by day: it takes the fog's colour of the hour, and is
/// never made brighter than the map has it.
pub fn mist_colour(own: [f32; 3], fog: [f32; 3]) -> [f32; 3] {
    core::array::from_fn(|at| own[at].min(fog[at]))
}

/// How strong the light from all around is: on shining things and on matt ones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Around {
    pub shine: f32,
    pub probes: f32,
}

/// What water is drawn with where the map has `map` around it and the hour has `hour`. What a pond reflects is a
/// picture of the map's day, and its own colour is the map's too, so no light of the frame reaches either: the
/// reflection (the first three) takes as much of the map's own as shining things have of theirs in this hour, the
/// pond's colour (the fourth) as much as matt things have. Never brighter than the map has it; where the map has no
/// light around there is nothing to measure by, and the water keeps its own.
pub fn water_light(map: Around, hour: Around) -> [f32; 4] {
    let part = |hour: f32, map: f32| if map > 0.0 { (hour / map).clamp(0.0, 1.0) } else { 1.0 };
    let shine = part(hour.shine, map.shine);
    [shine, shine, shine, part(hour.probes, map.probes)]
}
