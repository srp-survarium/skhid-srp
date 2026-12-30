// SPDX-License-Identifier: GPL-3.0-or-later
//! The light from all sides of a map as the shaders read it: its probes and their cubes, its ambient lights, and which of
//! them a place has.

use std::cmp::Ordering;

use game_files::Path;
use game_files::ambient_lights::{self, AmbientLight, Facing, Towards};
use game_files::probes::{self, Counts, Probe, Tier, TierReach, TierShape};
use game_files::project::Look as Whose;
use game_files::space::{Map as InMap, Metres, Placement};
use game_files::weather::{ByHeight, V011Skylight, Weather as Settings};
use shaders::ambient::{
    AT_ONCE, AmbientLightRow, AmbientReach, AmbientRow, Does, Falls, Gives, Mixed, ProbeLight,
    ProbeReach, ProbeRow,
};
use shaders::shared::UNUSED;
use shaders::surface::LinearRgb;
use shaders::weather::Look;

use crate::cells::{Cells, Volume};
use crate::ids::{AmbientLightId, Column, CubeId, ProbeId, TextureId};
use crate::material::{NoLight, light, light_of};
use crate::space::WorldFromOwn;
use crate::weather::to_sun;

#[derive(Clone, Debug, PartialEq)]
pub struct Ambient {
    pub row: AmbientRow,
    pub probes: Column<ProbeId, ProbeRow>,
    pub ambient_lights: Column<AmbientLightId, AmbientLightRow>,
    pub cells: Cells,
    pub cubes: Cubes,
    /// How much a surface mirrors, by its roughness and the way it is seen, for all but 0.69d's probes.
    pub fresnel: TextureId,
}

/// What the probes saw. All lie in one array, a smaller one in the smaller mips of its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Cubes {
    /// Of the largest.
    pub side: u32,
    pub files: Column<CubeId, Cube>,
}

/// Files with the same bytes have one.
#[derive(Clone, Debug, PartialEq)]
pub struct Cube {
    /// Its last mip is 4 by 4.
    pub sharp: Path,
    pub side: u32,
    /// The same from all sides at once.
    pub diffuse: Path,
}

impl Cubes {
    /// Of a cube with this side, down to the mip of 4 by 4.
    pub fn mips(side: u32) -> u32 {
        side.ilog2() - 1
    }

    /// The array's mip that is the cube's largest.
    pub fn first_mip(&self, cube: &Cube) -> u32 {
        self.side.ilog2() - cube.side.ilog2()
    }
}

/// A box in the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Placed {
    pub at: [f32; 3],
    /// Of length 1. Against a scale below 0 they point the other way.
    pub axes: [[f32; 3]; 3],
    pub half: [f32; 3],
}

impl Placed {
    /// `None`: its scale has a 0.
    pub fn of(place: &Placement<InMap>) -> Option<Self> {
        let scale = place.scale.0;
        let turned = WorldFromOwn::turned(place);
        let axis = |axis: usize| {
            let sign = 1_f32.copysign(scale[axis]);
            turned.rows().map(|row| row[axis] * sign)
        };
        scale.iter().all(|side| *side != 0.0).then(|| Self {
            at: place.position.xyz,
            axes: std::array::from_fn(axis),
            half: scale.map(f32::abs),
        })
    }
}

/// How much less counts a metre further, from all at `inner` to nothing at `outer`.
fn per_metre(inner: f32, outer: f32) -> f32 {
    if inner == outer {
        AT_ONCE
    } else {
        1.0 / (outer - inner)
    }
}

/// How a ball's program ends before its radius (0x180F11, 0x181C46).
const BALL_ENDS: f32 = 0.98;

/// What a probe is besides its cube. `look`: of the project.
pub(crate) fn probe_row(
    probe: &Probe<'_>,
    placed: &Placed,
    (look, all): (Look, &game_files::weather::Ambient),
    (cube, first_mip, side): (CubeId, u32, u32),
) -> (ProbeRow, Volume) {
    let light = match (look, &probe.counts) {
        (_, Counts::Mixed { .. }) => ProbeLight::V069d,
        (Look::V026g, Counts::Over { reach, .. }) => match reach {
            probes::Reach::Box {
                edge: probes::Edge::OfRoom,
                ..
            } => ProbeLight::V026gInBox,
            _ => ProbeLight::V026g,
        },
        (Look::V011, Counts::Over { reach, .. }) => match reach {
            // The packs have no program of 0.11e for it.
            probes::Reach::Box {
                edge: probes::Edge::ByNormal,
                ..
            } => ProbeLight::V026g,
            _ => ProbeLight::V011,
        },
    };
    let mips = match light {
        ProbeLight::V011 => side.ilog2(),
        ProbeLight::V026g | ProbeLight::V026gInBox | ProbeLight::V069d => probe.side.ilog2(),
    };
    let row = ProbeRow {
        x: placed.axes[0],
        y: placed.axes[1],
        z: placed.axes[2],
        at: placed.at,
        light,
        gives: match probe.diffuse {
            Some(_) => Gives::Both,
            None => Gives::MirroredAlone,
        },
        cube: crate::ids::Id::row(cube) as u32,
        first_mip: first_mip as f32,
        mips: mips as f32,
        diffuse: probe.diffuse.unwrap_or(0.0) * all.diffuse,
        mirrored: probe.mirrored * all.mirrored,
        // The rest is the reach's.
        reach: ProbeReach::Box,
        mixed: Mixed::Alone,
        outer: placed.half,
        inner: placed.half,
        per_metre: [AT_ONCE; 3],
        power: 1.0,
        falls: Falls::AtTheEdge,
    };
    let volume = Volume::Box {
        middle: placed.at,
        axes: placed.axes,
        half: placed.half,
    };
    let edges = |inner: [f32; 3], outer: [f32; 3]| {
        std::array::from_fn(|axis| per_metre(inner[axis], outer[axis]))
    };
    match probe.counts {
        Counts::Over {
            width: Metres(radius),
            reach: probes::Reach::Ball { side: Metres(side) },
        } => {
            // 0x180EEF, 0x180F11. Of a wide one with a narrow side the first is past the second. It gives nothing then
            // but in its rim, as far as the ball that the game draws.
            let (inner, ends) = (radius - side - 0.05, radius * BALL_ENDS);
            let row = ProbeRow {
                reach: ProbeReach::Ball,
                outer: [radius, 0.0, 0.0],
                inner: [inner, 0.0, 0.0],
                per_metre: [per_metre(inner, ends), 0.0, 0.0],
                ..row
            };
            let volume = Volume::Ball {
                middle: placed.at,
                radius,
            };
            (row, volume)
        }
        Counts::Over {
            reach: probes::Reach::Box { side, edge },
            ..
        } => {
            // The lengths of a matrix scaled to them (0x290417): never below 0.
            let inner = placed.half.map(|half| (half - side.0).abs());
            let row = ProbeRow {
                reach: match edge {
                    probes::Edge::ByNormal => ProbeReach::BoxByNormal,
                    probes::Edge::ByPlace | probes::Edge::OfRoom => ProbeReach::Box,
                },
                inner,
                per_metre: edges(inner, placed.half),
                ..row
            };
            (row, volume)
        }
        Counts::Mixed {
            tier,
            reach:
                TierReach {
                    shape,
                    side: Metres(side),
                    power,
                    gradient,
                },
        } => {
            let inner = (placed.half).map(|outer| (outer - side).max(0.01).min(outer - 0.001));
            let row = ProbeRow {
                reach: match shape {
                    TierShape::Box => ProbeReach::EvenBox,
                    TierShape::Cylinder => ProbeReach::EvenCylinder,
                    TierShape::Ball => ProbeReach::EvenBall,
                },
                mixed: match tier {
                    Tier::Local => Mixed::WithLocal,
                    Tier::Detail => Mixed::WithDetail,
                },
                inner,
                per_metre: edges(inner, placed.half),
                power,
                falls: falls(gradient),
                ..row
            };
            (row, volume)
        }
    }
}

fn falls(gradient: bool) -> Falls {
    if gradient {
        Falls::Upwards
    } else {
        Falls::AtTheEdge
    }
}

/// Which of two probes is drawn first, and so lies below: 0.26g's before 0.69d's, and of those the ones of the larger
/// tier. Of two of 0.26g the wider (0x1B6B54).
///
/// The game adds up to 0.1 m to that by the probe's address in memory (0x1C36F0), so which of two of one radius lies on
/// top is chance there. Here it is the one that really is smaller, and of two of one size the project's order holds.
pub(crate) fn drawn_first(
    (one, placed): (&Probe<'_>, &Placed),
    (other, others): (&Probe<'_>, &Placed),
) -> Ordering {
    let tier = |probe: &Probe<'_>| match probe.counts {
        Counts::Over { .. } => None,
        Counts::Mixed { tier, .. } => Some(tier),
    };
    let sizes = |probe: &Probe<'_>, placed: &Placed| match probe.counts {
        Counts::Mixed { .. } => [0.0; 2],
        Counts::Over { width, reach } => {
            let cubic = match reach {
                probes::Reach::Ball { .. } => 4.0 / 3.0 * std::f32::consts::PI * width.0.powi(3),
                probes::Reach::Box { .. } => 8.0 * placed.half.iter().product::<f32>(),
            };
            // To 0.1 m and to 10 litres.
            [(width.0 * 10.0).round(), (cubic * 100.0).round()]
        }
    };
    let ([radius, cubic], [others_radius, others_cubic]) =
        (sizes(one, placed), sizes(other, others));
    (tier(one).cmp(&tier(other)))
        .then(others_radius.total_cmp(&radius))
        .then(others_cubic.total_cmp(&cubic))
}

pub(crate) fn ambient_light_row(
    of: &AmbientLight,
    placed: &Placed,
) -> Result<(AmbientLightRow, Volume), NoLight> {
    let turns = of.intensity <= 1.0;
    let strength = if turns {
        of.intensity
    } else {
        of.intensity - 1.0
    };
    let row = AmbientLightRow {
        x: placed.axes[0],
        y: placed.axes[1],
        z: placed.axes[2],
        at: placed.at,
        colour: light(light_of(of.colour)?.shares().map(|share| share * strength))?,
        does: match (turns, of.mirrored) {
            (false, _) => Does::Adds,
            (true, false) => Does::Turns,
            (true, true) => Does::TurnsMirroredToo,
        },
        // The rest is the reach's.
        reach: AmbientReach::Box,
        falls: Falls::AtTheEdge,
        power: 1.0,
        outer: placed.half,
        inner: placed.half,
        per_metre: [AT_ONCE; 3],
        towards_power: 0.0,
        towards_cutoff: 0.0,
        unused: UNUSED,
        unused_too: UNUSED,
    };
    let in_box = |row: AmbientLightRow| {
        let volume = Volume::Box {
            middle: placed.at,
            axes: placed.axes,
            half: placed.half,
        };
        let per_metre = |axis: usize| per_metre(row.inner[axis], row.outer[axis]);
        let row = AmbientLightRow {
            per_metre: std::array::from_fn(per_metre),
            ..row
        };
        (row, volume)
    };
    Ok(match of.reach {
        ambient_lights::Reach::Ball { power, facing } => {
            let outer = of.radius.0 * BALL_ENDS;
            let (reach, towards) = match facing {
                Facing::Any => (AmbientReach::Ball, None),
                Facing::Cosine => (AmbientReach::BallCosine, None),
                Facing::Half => (AmbientReach::BallHalf, None),
                Facing::Towards(towards) => (AmbientReach::BallTowards, Some(towards)),
            };
            let row = AmbientLightRow {
                reach,
                outer: [outer, 0.0, 0.0],
                inner: [0.0; 3],
                per_metre: [0.0; 3],
                power,
                towards_power: towards.map_or(0.0, |towards| towards.power),
                towards_cutoff: towards.map_or(0.0, |towards| towards.cutoff),
                ..row
            };
            let volume = Volume::Ball {
                middle: placed.at,
                radius: outer,
            };
            (row, volume)
        }
        ambient_lights::Reach::Box { side, edge } => in_box(AmbientLightRow {
            reach: match edge {
                ambient_lights::Edge::ByPlace => AmbientReach::Box,
                ambient_lights::Edge::ByNormal => AmbientReach::BoxByNormal,
            },
            inner: placed.half.map(|half| half - side.0),
            ..row
        }),
        ambient_lights::Reach::BoxOf069d {
            side,
            power,
            round,
            gradient,
            towards:
                Towards {
                    power: towards_power,
                    cutoff,
                },
        } => in_box(AmbientLightRow {
            reach: if round {
                AmbientReach::CylinderTowards
            } else {
                AmbientReach::BoxTowards
            },
            inner: placed.half.map(|half| (half - side.0).max(0.01)),
            power,
            falls: falls(gradient),
            towards_power,
            towards_cutoff: cutoff,
            ..row
        }),
    })
}

/// What holds for the whole map. `ambient_lights_from`: the word that their bits begin at.
pub(crate) fn around(
    whose: &Whose,
    settings: &Settings<'_>,
    ambient_lights_from: u32,
) -> Result<AmbientRow, NoLight> {
    const WHITE: ByHeight = ByHeight {
        low: Metres(0.0),
        high: Metres(1.0),
        power: 1.0,
        low_colour: game_files::space::Authored([1.0; 4]),
        high_colour: game_files::space::Authored([1.0; 4]),
    };
    let height = settings.ambient.by_height.unwrap_or(WHITE);
    let to_sun = to_sun(settings);
    let row = AmbientRow {
        low_colour: light_of(height.low_colour)?,
        low: height.low.0,
        high_colour: light_of(height.high_colour)?,
        per_metre: per_metre(height.low.0, height.high.0),
        power: height.power,
        look: match whose {
            Whose::V011(_) => Look::V011,
            Whose::V026g | Whose::V021d => Look::V026g,
        },
        to_sun,
        ambient_lights_from,
        sky_x: LinearRgb::BLACK,
        sky_minus_x: LinearRgb::BLACK,
        sky_up: LinearRgb::BLACK,
        sky_down: LinearRgb::BLACK,
        sky_z: LinearRgb::BLACK,
        sky_minus_z: LinearRgb::BLACK,
        sky_sun: LinearRgb::BLACK,
        sky_low: 0.0,
        sky_per_metre: 0.0,
        sky_power: 1.0,
        sky_cosine: 1.0,
        sky_sine: 0.0,
    };
    let Whose::V011(own) = whose else {
        return Ok(row);
    };
    let V011Skylight {
        colour,
        lower: Metres(lower),
        upper: Metres(upper),
        power,
        sides,
        sun,
    } = own.skylight;
    let of = |side: [f32; 3], strength: f32| {
        light(std::array::from_fn(|i| side[i] * colour[i] * strength))
    };
    let [x, minus_x, up, down, z, minus_z] = sides;
    // `skylight.vs`: from the sun's place on the horizon, but by x alone.
    let [sun_x, _, sun_z] = to_sun.map(f64::from);
    let turn = if sun_z > 0.0 {
        (-sun_x).acos() + std::f64::consts::PI
    } else {
        sun_x.acos()
    };
    Ok(AmbientRow {
        sky_x: of(x, 1.0)?,
        sky_minus_x: of(minus_x, 1.0)?,
        sky_up: of(up, 1.0)?,
        sky_down: of(down, 1.0)?,
        sky_z: of(z, 1.0)?,
        sky_minus_z: of(minus_z, 1.0)?,
        sky_sun: of(sun, settings.sun.intensity)?,
        sky_low: lower,
        sky_per_metre: per_metre(lower, upper),
        sky_power: power,
        sky_cosine: turn.cos() as f32,
        sky_sine: turn.sin() as f32,
        ..row
    })
}
