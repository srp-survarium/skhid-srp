// SPDX-License-Identifier: GPL-3.0-or-later
//! The probes and the ambient lights of a map: ours as `scene` has them, and what the game gives its programs for each,
//! written down apart from ours.

use std::cmp::Reverse;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use game_files::ambient_lights::{self, AmbientLight, Facing, Towards};
use game_files::probes::{Counts, Edge, Probe, Reach, Tier, TierReach, TierShape};
use game_files::project::{Kind, Look as Whose, ObjectId, Project};
use game_files::space::{Map as InMap, Metres, Placement};
use game_files::weather::{ByHeight, V011Skylight, Weather};
use game_files::{Files, Path as GamePath};
use host::GameFiles;
use scene::ambient::Ambient;
use shaders::ambient::{Falls, ProbeReach, ProbeRow};
use shaders::weather::Look;

use crate::random::dot;
use crate::shipped::light;
use crate::weathers::{base, to_sun};

pub type Constants = Vec<(&'static str, Vec<f32>)>;

pub struct Room {
    pub project: String,
    pub whole: Whole,
    pub ours: Ambient,
    /// By the rows of ours.
    pub probes: Vec<TheirProbe>,
    pub ambient_lights: Vec<TheirAmbientLight>,
    /// The rows in the order that the game draws them in.
    pub probes_drawn: Vec<usize>,
    pub ambient_lights_drawn: Vec<usize>,
}

/// What holds for all of a map.
pub struct Whole {
    pub look: Look,
    pub by_height: bool,
    pub constants: Constants,
}

/// An object's own frame, whose axes reach 1 as far as its scale says.
#[derive(Clone, Copy, Debug)]
pub struct Boxed {
    pub at: [f64; 3],
    /// Where its axes point, of length 1.
    pub axes: [[f64; 3]; 3],
    pub scale: [f64; 3],
}

pub struct TheirProbe {
    pub drawn_by: ProbeProgram,
    pub boxed: Boxed,
    /// The place of a ball ends here.
    pub ball: Option<f64>,
    pub constants: Constants,
    pub mips: u32,
    /// Its cube, by the number that ours has, and the side of the file.
    pub cube: usize,
    pub side: u32,
}

/// The families and their switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeProgram {
    V026g {
        shines: bool,
        by_normal: bool,
        in_box: bool,
    },
    V011 {
        in_box: bool,
    },
    Tier {
        shines: bool,
        tier: Tier,
    },
}

pub struct TheirAmbientLight {
    /// `LIGHT_TYPE`.
    pub kind: u32,
    pub in_box: bool,
    pub mirrored: bool,
    /// Of the second list.
    pub adds: bool,
    pub boxed: Boxed,
    pub ball: Option<f64>,
    /// Its colour times its strength, and the number in the place of its power.
    pub colour: [f32; 3],
    pub power: f32,
    pub radius: f32,
    pub local_side: [f32; 3],
}

impl Room {
    /// With each of its probes in tiers made another kind, on both sides: no map has all that 0.69d's can be.
    pub fn with_all_kinds_of_tiers(mut self) -> Self {
        let shapes = [
            (TierShape::Box, ProbeReach::EvenBox),
            (TierShape::Cylinder, ProbeReach::EvenCylinder),
            (TierShape::Ball, ProbeReach::EvenBall),
        ];
        let falls = [(false, Falls::AtTheEdge), (true, Falls::Upwards)];
        let powers = [1.0, 0.5, 2.0, 0.05];
        let mut kinds = (0..).map(|n| (shapes[n % 3], falls[n / 3 % 2], powers[n / 6 % 4]));
        let mut theirs = self.probes.iter_mut();
        self.ours.probes = self.ours.probes.map(|_, row| {
            let probe = theirs.next().expect("a row each");
            let ProbeProgram::Tier { .. } = probe.drawn_by else {
                return *row;
            };
            let ((shape, reach), (gradient, falls), power) = kinds.next().expect("no end");
            for (name, value) in &mut probe.constants {
                if *name == "light_range" {
                    *value = vec![code(shape, gradient, power)];
                }
            }
            ProbeRow {
                reach,
                falls,
                power,
                ..*row
            }
        });
        self
    }
}

impl Boxed {
    /// 0x2F8770: scaled, turned about x, then y, then z, and moved.
    pub fn new(position: [f32; 3], rotation: [f32; 3], scale: [f32; 3]) -> Self {
        let [(sin_x, cos_x), (sin_y, cos_y), (sin_z, cos_z)] =
            rotation.map(|angle| f64::from(angle).sin_cos());
        Self {
            at: position.map(f64::from),
            axes: [
                [cos_y * cos_z, -cos_y * sin_z, sin_y],
                [
                    sin_x * sin_y * cos_z + cos_x * sin_z,
                    cos_x * cos_z - sin_x * sin_y * sin_z,
                    -sin_x * cos_y,
                ],
                [
                    sin_x * sin_z - cos_x * sin_y * cos_z,
                    cos_x * sin_y * sin_z + sin_x * cos_z,
                    cos_x * cos_y,
                ],
            ],
            scale: scale.map(f64::from),
        }
    }

    fn of(place: &Placement<InMap>) -> Self {
        Self::new(place.position.xyz, place.rotation.0, place.scale.0)
    }

    /// Each from -1 to 1 inside.
    pub fn along(&self, place: [f64; 3]) -> [f64; 3] {
        let away = std::array::from_fn(|i| place[i] - self.at[i]);
        std::array::from_fn(|axis| dot(self.axes[axis], away) / self.scale[axis])
    }

    /// The other way round.
    pub fn place(&self, along: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|i| {
            let parts = (0..3).map(|axis| self.axes[axis][i] * self.scale[axis] * along[axis]);
            self.at[i] + parts.sum::<f64>()
        })
    }

    pub fn half(&self) -> [f64; 3] {
        self.scale.map(f64::abs)
    }

    /// A matrix from the map into the box, row by row, where places are counted from `eye` and turned by `view`.
    pub fn matrix(&self, view: &[[f64; 3]; 3], eye: [f64; 3]) -> Vec<f32> {
        let away = std::array::from_fn(|i| eye[i] - self.at[i]);
        let mut rows = Vec::new();
        for axis in 0..3 {
            let row = self.axes[axis].map(|part| part / self.scale[axis]);
            rows.extend(view.map(|way| dot(way, row) as f32));
            rows.push(dot(row, away) as f32);
        }
        rows.extend([0.0, 0.0, 0.0, 1.0]);
        rows
    }
}

/// The map's own axes.
pub const MAP: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn room(files: &mut GameFiles, name: &str) -> Result<Room> {
    let path = GamePath::new(name)?;
    let built = scene::build(files, &path)?;
    let map = built.map;
    let mut bytes = Vec::new();
    let project = Project::parse(&path, files.read(&path, &mut bytes)?)?;
    let settings = project
        .objects
        .iter()
        .find_map(|object| match &object.kind {
            Kind::Environment(settings) => Some(settings),
            _ => None,
        });
    let settings = settings.context("a map has a weather")?;
    let own = match &project.look {
        Whose::V026g => None,
        Whose::V011(own) => Some(own),
        Whose::V021d => anyhow::bail!("a sky of 0.21d"),
    };
    let look = match own {
        None => Look::V026g,
        Some(_) => Look::V011,
    };
    let ours = map.ambient().clone();
    let object = |ObjectId(number): ObjectId| &project.objects[number as usize];

    let mut probes = Vec::new();
    let mut orders = Vec::new();
    for ((_, id), row) in map.objects().probes.iter().zip(ours.probes.rows()) {
        let object = object(*id);
        let Kind::EnvironmentProbe(probe) = &object.kind else {
            anyhow::bail!("the row of a probe is another object's");
        };
        let cube = row.cube as usize;
        let side = ours.cubes.files.rows()[cube].side;
        let boxed = Boxed::of(&object.place);
        let times = [settings.ambient.diffuse, settings.ambient.mirrored];
        orders.push(order(probe, &boxed));
        probes.push(their_probe(probe, boxed, look, times, (cube, side)));
    }
    let mut probes_drawn: Vec<_> = (0..probes.len()).collect();
    probes_drawn.sort_by_key(|row| orders[*row]);

    let mut ambient_lights = Vec::new();
    for (_, id) in map.objects().ambient_lights.iter() {
        let object = object(*id);
        let Kind::AmbientLight { light, .. } = &object.kind else {
            anyhow::bail!("the row of an ambient light is another object's");
        };
        let number = ambient_lights.len();
        ambient_lights.push(their_ambient_light(light, Boxed::of(&object.place), number));
    }
    let mut ambient_lights_drawn: Vec<_> = (0..ambient_lights.len()).collect();
    ambient_lights_drawn.sort_by(|one, other| {
        let radius = |row: &usize| ambient_lights[*row].radius;
        radius(other).total_cmp(&radius(one))
    });
    let base = match base(settings) {
        // One of 0.21d's marks, which none of these programs knows.
        nothing if nothing.is_nan() => 0.0,
        base => base,
    };
    // `static_globals`, row 18: by what the environment has as the height of its dust some programs know a map.
    let mut constants = vec![(
        "atmosphere_parameters3",
        vec![f32::NAN, f32::NAN, f32::NAN, base],
    )];
    constants.extend((settings.ambient.by_height.iter()).flat_map(by_height));
    constants.extend(own.iter().flat_map(|own| skylight(&own.skylight, settings)));
    let rows = (ours.probes.rows().len(), ours.ambient_lights.rows().len());
    ensure!(rows == (probes.len(), ambient_lights.len()), "a row each");
    Ok(Room {
        project: name.to_owned(),
        whole: Whole {
            look,
            by_height: settings.ambient.by_height.is_some(),
            constants,
        },
        ours,
        probes,
        ambient_lights,
        probes_drawn,
        ambient_lights_drawn,
    })
}

/// What the game sorts its probes by (0x1B6B54): 0.69d's in their tiers come after all others, as their radius is below
/// 0; of the others the wider first, to 0.1 m, and of two as wide the larger, to 10 litres.
fn order(probe: &Probe<'_>, boxed: &Boxed) -> (Option<Tier>, Reverse<i64>, Reverse<i64>) {
    let Counts::Over {
        width: Metres(width),
        reach,
    } = probe.counts
    else {
        let Counts::Mixed { tier, .. } = probe.counts else {
            unreachable!("the one other way to count")
        };
        return (Some(tier), Reverse(0), Reverse(0));
    };
    let width = f64::from(width);
    let cubic = match reach {
        Reach::Ball { .. } => 4.0 / 3.0 * std::f64::consts::PI * width.powi(3),
        Reach::Box { .. } => 8.0 * boxed.half().iter().product::<f64>(),
    };
    let [tenths, tens_of_litres] = [width * 10.0, cubic * 100.0].map(|x| x.round() as i64);
    (None, Reverse(tenths), Reverse(tens_of_litres))
}

/// `times`: the environment's, for the diffuse part and for what is mirrored.
pub fn their_probe(
    probe: &Probe<'_>,
    boxed: Boxed,
    look: Look,
    times: [f32; 2],
    (cube, side): (usize, u32),
) -> TheirProbe {
    let shines = probe.diffuse.is_some();
    let floats = |v: [f64; 3]| v.map(|x| x as f32).to_vec();
    let half = boxed.half();
    let mut constants = vec![
        ("probe_location", floats(boxed.at)),
        ("world_to_outer_probe", boxed.matrix(&MAP, [0.0; 3])),
        ("outer_cube_side_sizes", floats(half)),
        (
            "color_parameters",
            vec![
                probe.diffuse.unwrap_or(0.0) * times[0],
                probe.mirrored * times[1],
                f32::NAN,
                f32::NAN,
            ],
        ),
    ];
    let mut ball = None;
    let drawn_by = match probe.counts {
        Counts::Over {
            width: Metres(radius),
            reach,
        } => {
            // 0x180EEF, 0x180F11
            let side = match reach {
                Reach::Ball { side } | Reach::Box { side, .. } => side.0,
            };
            constants.push(("inner_radius", vec![radius - side - 0.05]));
            constants.push(("light_range", vec![radius * 0.98]));
            // The lengths of a matrix scaled to what is left (0x290417).
            let inner = half.map(|half| (half - f64::from(side)).abs());
            constants.push(("inner_cube_side_sizes", floats(inner)));
            let (in_box, by_normal) = match reach {
                Reach::Ball { .. } => {
                    ball = Some(f64::from(radius));
                    (false, false)
                }
                Reach::Box { edge, .. } => (true, edge != Edge::ByPlace),
            };
            match look {
                // There is no program of 0.11e for a box that asks for the normal.
                Look::V011 if !by_normal => ProbeProgram::V011 { in_box },
                _ => ProbeProgram::V026g {
                    shines,
                    by_normal,
                    in_box,
                },
            }
        }
        Counts::Mixed {
            tier,
            reach:
                TierReach {
                    shape,
                    side,
                    power,
                    gradient,
                },
        } => {
            constants.push(("light_range", vec![code(shape, gradient, power)]));
            constants.push(("inner_radius", vec![side.0]));
            constants.push(("inner_cube_side_sizes", vec![0.0; 3]));
            ProbeProgram::Tier { shines, tier }
        }
    };
    TheirProbe {
        drawn_by,
        boxed,
        ball,
        constants,
        // 0x1C30F0
        mips: probe.side.ilog2() + 1,
        cube,
        side,
    }
}

/// What patch 203 sends within the radius of a probe in a tier. The width of its edge goes beside it.
fn code(shape: TierShape, gradient: bool, power: f32) -> f32 {
    let shape = match shape {
        TierShape::Box => 0.0,
        TierShape::Cylinder => 1.0,
        TierShape::Ball => 2.0,
    };
    shape + 4.0 * f32::from(u8::from(gradient)) + 8.0 * (power * 20.0).round()
}

pub fn their_ambient_light(light: &AmbientLight, boxed: Boxed, number: usize) -> TheirAmbientLight {
    let adds = light.intensity > 1.0;
    let strength = light.intensity - if adds { 1.0 } else { 0.0 };
    let linear = self::light(light.colour).map(|share| share * strength);
    let locals = |side: f32| boxed.half().map(|half| (f64::from(side) / half) as f32);
    // As the packs write 0.69d's: over the bits of 2^20.
    let coded = |bits: u32| f32::from_bits(1_048_576_f32.to_bits() + bits);
    let of_128 = |power: f32| (power * 128.0).round() as u32;
    let to_middle = |Towards { power, cutoff }: Towards| {
        ((power * 10.0).round() as u32) << 13
            | (((cutoff * 100.0).round() as i32 + 128) as u32) << 21
    };
    let (kind, power, local_side) = match light.reach {
        ambient_lights::Reach::Ball { power, facing } => match facing {
            Facing::Any => (0, power, [0.0; 3]),
            Facing::Cosine => (1, power, [0.0; 3]),
            Facing::Half => (2, power, [0.0; 3]),
            Facing::Towards(towards) => (1, coded(of_128(power) | to_middle(towards)), [0.0; 3]),
        },
        ambient_lights::Reach::Box { side, edge } => {
            let kind = match edge {
                ambient_lights::Edge::ByPlace => 0,
                // Either of its two flags. The programs differ, and in a box they say the same.
                ambient_lights::Edge::ByNormal => 1 + number as u32 % 2,
            };
            (kind, 1.0, locals(side.0))
        }
        ambient_lights::Reach::BoxOf069d {
            side,
            power,
            round,
            gradient,
            towards,
        } => {
            let bits = of_128(power)
                | u32::from(round) << 11
                | u32::from(gradient) << 12
                | to_middle(towards);
            (1, coded(bits), locals(side.0))
        }
    };
    TheirAmbientLight {
        kind,
        in_box: !matches!(light.reach, ambient_lights::Reach::Ball { .. }),
        mirrored: light.mirrored,
        adds,
        ball: matches!(light.reach, ambient_lights::Reach::Ball { .. })
            .then_some(f64::from(light.radius.0)),
        boxed,
        colour: linear,
        power,
        radius: light.radius.0,
        local_side,
    }
}

fn by_height(height: &ByHeight) -> Constants {
    let four = |[x, y, z]: [f32; 3]| vec![x, y, z, 1.0];
    vec![
        (
            "hba_parameters",
            vec![height.low.0, height.high.0, height.power, f32::NAN],
        ),
        ("hba_low_color", four(light(height.low_colour))),
        ("hba_high_color", four(light(height.high_colour))),
    ]
}

/// As our packs give 0.11e's program its numbers.
fn skylight(sky: &V011Skylight, settings: &Weather<'_>) -> Constants {
    let [plus_x, minus_x, plus_y, minus_y, plus_z, minus_z] = sky.sides;
    let with = |[x, y, z]: [f32; 3], w: f32| vec![x, y, z, w];
    let sun_goes = to_sun(settings).map(|x| -x);
    let sun = sky.sun.map(|share| share * settings.sun.intensity);
    vec![
        ("skylight_parameters0", with(sky.colour, 0.0)),
        (
            "skylight_parameters1",
            vec![sky.lower.0, sky.upper.0 - sky.lower.0, sky.power, 0.0],
        ),
        ("skylight_parameters2", with(plus_x, plus_z[0])),
        ("skylight_parameters3", with(minus_x, plus_z[1])),
        ("skylight_parameters4", with(minus_y, plus_z[2])),
        ("skylight_parameters5", with(minus_z, plus_y[0])),
        ("skylight_parameters6", with(sun_goes, plus_y[1])),
        ("skylight_parameters7", with(sun, plus_y[2])),
    ]
}

/// A game folder's projects.
pub struct Rooms(GameFiles);

impl Rooms {
    /// `over`: a folder whose files take the place of the archives'.
    pub fn open(game: &Path, over: Option<&Path>) -> Result<Self> {
        Ok(Self(GameFiles::open(game, over)?))
    }

    pub fn names(&self) -> Vec<String> {
        self.0.projects()
    }

    pub fn room(&mut self, name: &str) -> Result<Room> {
        room(&mut self.0, name).with_context(|| name.to_owned())
    }
}
