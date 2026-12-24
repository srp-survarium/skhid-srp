//! A map's lights as 0.26g draws them: every source a project's config holds, typed, and the light one of them gives a
//! point with nothing in between (docs/notes/baked-light.md).
//!
//! Units: a [`Rgb`] is linear and is what the light programs add to the diffuse accumulator. A surface sends back its
//! albedo times it (`composition.ps`): nothing is divided by π. Addresses are the 0.26g exe's (`tools/re-kit/v026g`),
//! `.ps` and `.h` files `shaders/stock/sm_4_0`'s.

use std::f32::consts::{FRAC_PI_2, PI};

use binary_config_parser::ConfigValue;

use crate::math::{Placement, Vec3};
use crate::probes::{Gather, GatherOf, Probe, Volume};
use crate::scene::{Error, Resources};

pub type Rgb = [f32; 3];

/// The lights of one project.
#[derive(Clone, Debug, PartialEq)]
pub struct Lights {
    /// In the order the game draws them: the skylight, the ambient lights that tint (widest first), those that add
    /// (widest first), the ambient light's change with height, the lamps, the sun.
    pub sources: Vec<Source>,
    /// The environment probes, in the order they are drawn: each hides its share of those before it.
    pub probes: Vec<Probe>,
    /// What the project holds and this list does not.
    pub left_out: Vec<(String, LeftOut)>,
    pub sum: Sum,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    /// The object's `full_name`.
    pub name: String,
    pub kind: Kind,
    /// The breakable fixture it goes out with.
    pub fixture: Option<Fixture>,
}

/// A row of the project's `srp_lamps.lamps`, by its name.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Fixture(pub String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeftOut {
    /// `enabled` is false: the game never draws it, and nothing switches it on.
    Disabled,
    /// A `light` of type 4 (parallel): the game does not draw it (0x1BDE30, `stage_lights::render_light` 0x1949B0).
    Parallel,
    /// A particle effect with a light of its own (`particle_action_light_type`): it lives and dies with its particles.
    ParticleLight,
    /// A probe with `affect_diffuse` false: it only reflects (alpha 0 in the diffuse target).
    OnlyReflects,
    /// The probe a fixture's room has once the fixture is broken (`srp_lamps`, `stand_ins`).
    StandIn,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Point(Point),
    Spot(Spot),
    Sun(Sun),
    Ambient(Ambient),
    HeightAmbient(HeightAmbient),
    Skylight(Skylight),
}

/// The point a light is asked for at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub point: Vec3,
    /// Unit.
    pub normal: Vec3,
    /// What it mirrors seen straight on (the G-buffer's `t_parameters.x`): not sent back as diffuse light.
    pub f0: f32,
}

/// What a source does to a point's light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Light {
    Adds(Rgb),
    /// Lies under the environment probes: seen only where their shares leave it.
    Under(Rgb),
    /// Takes `share` of the ambient light's tint to `toward` ([`Lights::ambient`]).
    Tints {
        toward: Rgb,
        share: f32,
    },
    /// Multiplies the ambient light.
    Scales(Rgb),
}

/// The ambient light of a point with nothing around it: the game multiplies it by the shade
/// ([`Lights::ambient`]).
#[derive(Clone, Debug, PartialEq)]
pub struct AmbientAt {
    /// The sum of its parts and of what is placed.
    pub light: Rgb,
    /// The probes that light it, and what is under them, in the order drawn.
    pub parts: Vec<PartAt>,
    /// What the ambient lights that add give ([`Lights::placed`]).
    pub placed: Rgb,
}

/// What one of the sources that share a point gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartAt {
    pub part: Part,
    /// How much of the point is its own: what the probes drawn after it leave. The shares are 1 in all.
    pub share: f32,
    /// Its light by that share, tinted and changed with the height.
    pub light: Rgb,
}

/// A source that shares each point with the others of its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// By its place in [`Lights::probes`].
    Probe(usize),
    /// What is under the probes: 0.11e's skylight, else nothing, for the target is cleared to black (0x13C777).
    Under,
}

/// The way from a point to a source that casts shadows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    /// Unit.
    pub toward: Vec3,
    /// What stands nearer than this hides the source (up to the near plane of its shadow map; the sun's is endless).
    pub reach: f32,
    /// The part of the light that comes through all the same.
    pub passes: f32,
}

/// A lamp's colour times its intensity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Glow {
    Steady(Rgb),
    /// It runs through a curve of colours every `period` seconds; `mean` is over one run.
    Animated {
        mean: Rgb,
        period: f32,
    },
}

impl Glow {
    pub fn mean(self) -> Rgb {
        match self {
            Self::Steady(light) | Self::Animated { mean: light, .. } => light,
        }
    }
}

/// How the light falls off: `(1 - (distance / range)²)^power`, as our builds' programs have it. The game's own ones keep
/// 0.001 of that base (`point_light.h`), so there a lamp goes on past its range, to the end of the body it is drawn as.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Falloff {
    pub range: f32,
    pub power: f32,
}

impl Falloff {
    fn at(self, square_distance: f32) -> f32 {
        let base = 1.0 - (square_distance / (self.range * self.range)).min(1.0);
        if base == 0.0 {
            0.0
        } else {
            base.powf(self.power)
        }
    }
}

/// The part of the light a program sends back as diffuse: less what the surface mirrors, by Schlick's fresnel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Diffuse {
    /// Fresnel by the angle of the light (`brdf.h`).
    V026g,
    /// 0.21d's lamps (`stock-021d/sm_4_0/brdf.h`) and 0.11e's sun (`v011w/composition_v011w.ps`): fresnel by half the
    /// angle between the eye and the light. A bake has no eye, so this is the most any eye sees, on the light's side: at
    /// 90 degrees from the light an eye sees 0.2 % less, at 120 degrees 3 %.
    ByEye,
}

impl Diffuse {
    fn of(self, cosine: f32, f0: f32) -> f32 {
        let cosine = cosine.clamp(0.0, 1.0);
        let mirrored = match self {
            Self::V026g => f0 + (1.0 - f0) * (1.0 - cosine).powi(5),
            Self::ByEye => f0,
        };
        (cosine * (1.0 - mirrored)).clamp(0.0, 1.0)
    }
}

/// `light_type` 0 (`point_light_accumulator.ps`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub place: Vec3,
    pub glow: Glow,
    pub falloff: Falloff,
    pub diffuse: Diffuse,
    pub shadows: PointShadows,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointShadows {
    None,
    /// Six shadow maps: `faces` says which of +x, -x, +y, -y, +z, -z have one, the others are lit through all.
    Faces {
        faces: [bool; 6],
        passes: f32,
    },
}

/// `light_type` 1 (`spot_light_accumulator.ps`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub place: Vec3,
    /// Unit: its middle.
    pub direction: Vec3,
    pub glow: Glow,
    /// Its range is the edge's: `reach / sin(penumbra / 2)` (0x195086).
    pub falloff: Falloff,
    /// How far along `direction` it is drawn: it ends there at once (0x1CB546).
    pub reach: f32,
    /// The cosine of half the angle within which it has its full strength (`spot_umbra_angle`), and of half the angle
    /// it ends at (`spot_penumbra_angle`).
    pub umbra: f32,
    pub penumbra: f32,
    /// The power of the fall between the two.
    pub edge: f32,
    pub diffuse: Diffuse,
    /// The part of the light that a shadow lets through; `None` casts none.
    pub shadows: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    /// The way its light goes, unit.
    pub direction: Vec3,
    pub light: Rgb,
    pub diffuse: Diffuse,
    pub shadows: bool,
}

/// An `ambient_light` object (`ambient_light.ps`): no shadows, no part taken for what the surface mirrors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ambient {
    pub effect: Effect,
    pub shape: Shape,
}

/// By `intensity`: over 1 it adds, else it tints (0x1816AE).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    /// colour · (intensity − 1)
    Adds(Rgb),
    /// colour · intensity
    Tints(Rgb),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Sphere {
        place: Vec3,
        /// The game adds 0 to 0.1 m, by the light's address in memory (0x1C4339), so that no two are equally wide.
        radius: f32,
        power: f32,
        facing: Facing,
    },
    Box {
        place: Vec3,
        /// Its axes over their half lengths squared: a point's place along them is their products.
        axes: [Vec3; 3],
        /// How much of each half length its edge fades over.
        sides: Vec3,
        /// Whether a surface's normal counts (`dot_normal` or `smart_attenuation`).
        faces: bool,
    },
}

/// How a sphere's light goes by the surface's normal; `smart_attenuation` goes before `dot_normal` (0x181823).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facing {
    Any,
    DotNormal,
    Smart,
}

/// `use_height_based_ambient`: the ambient light's factor from `low_limit` up to `high_limit` (`composition.ps`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeightAmbient {
    pub low_limit: f32,
    pub high_limit: f32,
    pub power: f32,
    pub low: Rgb,
    pub high: Rgb,
}

/// The sky's light of a map with 0.11e's lighting (`v011w/skylight.ps`). 0.26g's own draws none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skylight {
    pub light: Rgb,
    pub lower: f32,
    pub upper: f32,
    pub power: f32,
    /// `environment_skycolor_*`: x, minus_x, up, down, z, minus_z.
    pub faces: [Rgb; 6],
    /// `sun_tint` times the sun's intensity, for what faces the sun.
    pub sun: Rgb,
    /// The way the sun's light goes, unit.
    pub sun_direction: Vec3,
}

/// How the game puts the sun and the rest of a point's light together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sum {
    /// `composition.ps`.
    Plain,
    /// 0.11e's lighting (`v011w/composition_v011w.ps`): the square roots are added, so the two together are more than
    /// each alone.
    SquareRoots,
}

impl Sum {
    /// The diffuse light of a point: `rest` is its ambient light and lamps, `lit` the part of the sun not in shadow.
    pub fn of(self, rest: Rgb, sun: Rgb, lit: f32) -> Rgb {
        std::array::from_fn(|i| match self {
            Self::Plain => rest[i] + sun[i] * lit,
            Self::SquareRoots => {
                let encoded = |light: f32| (light / 8.0).clamp(0.0, 1.0).sqrt();
                (encoded(sun[i]) * lit + encoded(rest[i])).min(1.0).powi(2) * 8.0
            }
        })
    }
}

pub(crate) fn scaled(light: Rgb, factor: f32) -> Rgb {
    light.map(|value| value * factor)
}

pub(crate) fn mixed(from: Rgb, to: Rgb, share: f32) -> Rgb {
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * share)
}

pub(crate) fn length(v: Vec3) -> f32 {
    v.dot(v).sqrt()
}

/// `smoothstep` of HLSL, whose `saturate` makes 0 of what is not a number.
pub(crate) fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = (x - from) / (to - from);
    let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
    t * t * (3.0 - 2.0 * t)
}

/// The nearest a point light's shadow map sees (0xA7A7A0), and a spot's as a part of its reach (0x91A8F0).
const POINT_NEAR: f32 = 0.025;
const SPOT_NEAR: f32 = 0.001;

impl Point {
    /// The place of a point in the face of the six it is drawn in, and how far along that face's middle it is.
    fn face(&self, point: Vec3) -> (usize, f32) {
        let away = (point - self.place).array();
        let axis = (0..3).fold(0, |best, i| {
            if away[i].abs() > away[best].abs() {
                i
            } else {
                best
            }
        });
        (axis * 2 + usize::from(away[axis] < 0.0), away[axis].abs())
    }

    fn at(&self, surface: &Surface) -> Rgb {
        let to = self.place - surface.point;
        let distance = length(to);
        if distance == 0.0 {
            return [0.0; 3];
        }
        let cosine = to.dot(surface.normal) / distance;
        scaled(
            self.glow.mean(),
            self.diffuse.of(cosine, surface.f0) * self.falloff.at(distance * distance),
        )
    }

    fn shadow(&self, point: Vec3) -> Option<Shadow> {
        let PointShadows::Faces { faces, passes } = self.shadows else {
            return None;
        };
        let (face, along) = self.face(point);
        faces[face].then(|| Shadow::before(self.place - point, along, POINT_NEAR, passes))
    }
}

impl Shadow {
    /// To a lamp `to` away that is `along` before its shadow map, which sees from `near` on.
    fn before(to: Vec3, along: f32, near: f32, passes: f32) -> Self {
        let distance = length(to);
        Self {
            toward: to * (1.0 / distance.max(f32::MIN_POSITIVE)),
            reach: distance * (1.0 - near / along.max(near)),
            passes,
        }
    }
}

impl Spot {
    /// `spot_scale_factor` (`spot_light.h`).
    fn cone(&self, cosine: f32) -> f32 {
        if cosine >= self.umbra {
            return 1.0;
        }
        // The inverse width is capped where it is made (0x195162).
        let inverse = 1.0 / (self.umbra - self.penumbra).max(0.0001);
        ((cosine - self.penumbra).max(0.0) * inverse).powf(self.edge)
    }

    fn at(&self, surface: &Surface) -> Rgb {
        let away = surface.point - self.place;
        let distance = length(away);
        let along = away.dot(self.direction);
        if distance == 0.0 || along <= 0.0 || along > self.reach {
            return [0.0; 3];
        }
        let cosine = -away.dot(surface.normal) / distance;
        scaled(
            self.glow.mean(),
            self.diffuse.of(cosine, surface.f0)
                * self.falloff.at(distance * distance)
                * self.cone(along / distance),
        )
    }

    fn shadow(&self, point: Vec3) -> Option<Shadow> {
        let to = self.place - point;
        let along = -to.dot(self.direction);
        self.shadows
            .map(|passes| Shadow::before(to, along, self.reach * SPOT_NEAR, passes))
    }
}

impl Shape {
    /// The light's share of a point.
    fn share(&self, surface: &Surface) -> f32 {
        match *self {
            Self::Sphere {
                place,
                radius,
                power,
                facing,
            } => {
                let to = place - surface.point;
                let square = to.dot(to);
                let ratio = (square / (radius * 0.98).powi(2)).min(1.0);
                let attenuation = (1.0 - ratio).powf(power);
                let cosine = to.dot(surface.normal) / square.sqrt().max(f32::MIN_POSITIVE);
                match facing {
                    Facing::Any => attenuation,
                    Facing::DotNormal => attenuation * cosine.max(0.0),
                    Facing::Smart => ((1.0 - ratio) * (1.0 - (-cosine).max(0.0)) * 0.5
                        + attenuation * 0.5)
                        .clamp(0.0, 1.0),
                }
            }
            Self::Box {
                place,
                axes,
                sides,
                faces,
            } => {
                let away = surface.point - place;
                let local = axes.map(|axis| away.dot(axis));
                let inner = sides.array().map(|side| 1.0 - side);
                let within: f32 = (0..3)
                    .map(|i| 1.0 - smoothstep(inner[i], 1.0, local[i].abs().min(1.0)))
                    .product();
                let outside = (1.0 - within).clamp(0.0, 1.0);
                if !faces {
                    return 1.0 - outside;
                }
                let normal = Vec3::from_array(axes.map(|axis| surface.normal.dot(axis)));
                let normal = normal * (1.0 / length(normal));
                // How much the normal turns to the box, from a point in its edge.
                let facing: f32 = (0..3)
                    .map(|i| {
                        let normal = normal.array()[i];
                        let above = f32::from(local[i] - inner[i] > 0.0);
                        let below = f32::from(-local[i] - inner[i] > 0.0);
                        (-normal * above).clamp(0.0, 1.0) + (normal * below).clamp(0.0, 1.0)
                    })
                    .sum();
                let away = 1.0 - facing;
                let smart = away + (1.0 - away) * outside;
                let outside = outside + (smart - outside) * outside.powf(0.75);
                1.0 - (outside * smart).clamp(0.0, 1.0)
            }
        }
    }
}

impl HeightAmbient {
    fn at(&self, height: f32) -> Rgb {
        let part = (height - self.low_limit) / (self.high_limit - self.low_limit);
        mixed(self.low, self.high, part.clamp(0.0, 1.0).powf(self.power))
    }
}

impl Skylight {
    /// The program's own factor 2.5 meets 0.4, the shade's value in the open.
    fn at(&self, surface: &Surface) -> Rgb {
        // `skylight.vs` turns the faces with the sun.
        let sun = self.sun_direction;
        let angle = if -sun.z > 0.0 {
            sun.x.acos() + PI
        } else {
            (-sun.x).acos()
        };
        let (sine, cosine) = angle.sin_cos();
        let normal = surface.normal;
        let turned = [
            normal.x * cosine - normal.z * sine,
            normal.y,
            normal.x * sine + normal.z * cosine,
        ];
        let [plus_x, minus_x, up, down, plus_z, minus_z] = self.faces;
        // As `v011w_render.rs` packs them: a normal along an axis has the colour named for the other way.
        let faces = [[minus_x, plus_x], [down, up], [minus_z, plus_z]];
        let facing_sun = (-normal.dot(sun)).clamp(0.0, 1.0);
        let ramp = ((surface.point.y - self.lower) / (self.upper - self.lower))
            .clamp(0.0, 1.0)
            .powf(self.power);
        std::array::from_fn(|i| {
            let sky: f32 = (0..3)
                .map(|axis| turned[axis].powi(2) * faces[axis][usize::from(turned[axis] < 0.0)][i])
                .sum();
            (sky + facing_sun * self.sun[i]) * ramp * self.light[i]
        })
    }
}

impl Source {
    /// The light it gives a point with nothing in between, as its program computes the diffuse part at full quality.
    /// The programs also dim a lamp and the sun by the screen's occlusion from their side (`ssdo_light_occlusion`):
    /// that is something in between, and left out.
    pub fn at(&self, surface: &Surface) -> Light {
        match &self.kind {
            Kind::Point(point) => Light::Adds(point.at(surface)),
            Kind::Spot(spot) => Light::Adds(spot.at(surface)),
            Kind::Sun(sun) => Light::Adds(scaled(
                sun.light,
                sun.diffuse
                    .of(-surface.normal.dot(sun.direction), surface.f0),
            )),
            Kind::Ambient(ambient) => {
                let share = ambient.shape.share(surface);
                match ambient.effect {
                    Effect::Adds(light) => Light::Adds(scaled(light, share)),
                    Effect::Tints(toward) => Light::Tints { toward, share },
                }
            }
            Kind::HeightAmbient(height) => Light::Scales(height.at(surface.point.y)),
            Kind::Skylight(sky) => Light::Under(sky.at(surface)),
        }
    }

    /// The way from a point on which something hides it; `None` where it casts no shadow.
    pub fn shadow(&self, point: Vec3) -> Option<Shadow> {
        match &self.kind {
            Kind::Point(lamp) => lamp.shadow(point),
            Kind::Spot(lamp) => lamp.shadow(point),
            Kind::Sun(sun) => sun.shadows.then_some(Shadow {
                toward: sun.direction * -1.0,
                reach: f32::INFINITY,
                passes: 0.0,
            }),
            Kind::Ambient(_) | Kind::HeightAmbient(_) | Kind::Skylight(_) => None,
        }
    }
}

impl Lights {
    /// The ambient light of a point, as `stage_ambient_lighting` adds it up (0x1826F0): each probe is mixed over what is
    /// there by its alpha, the tints are mixed one after another from white and multiplied in once, then the others are
    /// added, and the change with height comes last.
    pub fn ambient(&self, surface: &Surface) -> AmbientAt {
        let mut probes = Vec::new();
        let mut rest = 1.0;
        for (index, probe) in self.probes.iter().enumerate().rev() {
            let share = rest * probe.alpha(surface);
            if share > 0.0 {
                probes.push((index, share));
                rest -= share;
            }
        }
        probes.reverse();
        let mut under = [0.0; 3];
        let (mut tint, mut scale) = ([1.0; 3], [1.0; 3]);
        for source in &self.sources {
            if !matches!(
                source.kind,
                Kind::Ambient(_) | Kind::HeightAmbient(_) | Kind::Skylight(_)
            ) {
                continue;
            }
            match source.at(surface) {
                Light::Tints { toward, share } => tint = mixed(tint, toward, share),
                Light::Adds(_) => {}
                Light::Under(light) => under = light,
                Light::Scales(factor) => scale = factor,
            }
        }
        let own = |part, share: f32, light: Rgb| PartAt {
            part,
            share,
            light: std::array::from_fn(|i| light[i] * share * tint[i] * scale[i]),
        };
        let mut parts: Vec<_> = probes
            .iter()
            .map(|&(index, share)| {
                own(Part::Probe(index), share, self.probes[index].light(surface))
            })
            .collect();
        parts.push(own(Part::Under, rest, under));
        let placed = self.placed(surface);
        AmbientAt {
            light: parts.iter().fold(placed, |sum, part| {
                std::array::from_fn(|i| sum[i] + part.light[i])
            }),
            parts,
            placed,
        }
    }

    /// What the ambient lights that add give a point, as in [`Lights::ambient`]: light their authors put there, from no
    /// direction and with no shadow.
    pub fn placed(&self, surface: &Surface) -> Rgb {
        let (mut sum, mut scale) = ([0.0; 3], [1.0; 3]);
        for source in &self.sources {
            if !matches!(source.kind, Kind::Ambient(_) | Kind::HeightAmbient(_)) {
                continue;
            }
            match source.at(surface) {
                Light::Adds(light) => sum = std::array::from_fn(|i| sum[i] + light[i]),
                Light::Scales(factor) => scale = factor,
                Light::Tints { .. } | Light::Under(_) => {}
            }
        }
        std::array::from_fn(|i| sum[i] * scale[i])
    }

    /// The lights of `projects/{project}/client_project`. An object of a kind not known here, or a light that would be
    /// drawn by a program not read, is an error with its name.
    pub fn load(resources: &mut Resources, project: &str) -> Result<Self, Error> {
        let path = format!("projects/{project}/client_project");
        let config = resources
            .config(&path)?
            .ok_or_else(|| Error(format!("{path} is not in the files")))?;
        let programs = Programs::of(resources, &config)?;
        parse(&config, &programs, |file| resources.read(file))
            .map_err(|Error(what)| Error(format!("{path}: {what}")))
    }
}

/// A file of the game folder by its path.
trait Read: FnMut(&str) -> Result<Option<Vec<u8>>, Error> {}

impl<F: FnMut(&str) -> Result<Option<Vec<u8>>, Error>> Read for F {}

/// Which light programs draw a project's scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Programs {
    point: Diffuse,
    spot: Diffuse,
    /// Whether the ambient lights that go by the normal have 0.69d's facing in their power.
    facing_069: bool,
    /// Whether a probe of a radius below 0 is of one of 0.69d's tiers (`probe_tiers.rs`, marks_069d_scene).
    tiers_069: bool,
    sum: Sum,
}

/// A map of another build is known to the programs by an impossible `mie_fog_base_height`, from here on out either way.
pub(crate) const MARKED: f32 = 32_000.0;

impl Programs {
    fn of(resources: &mut Resources, config: &ConfigValue) -> Result<Self, Error> {
        let mark = environment(config)?
            .get("mie_fog_base_height")
            .and_then(ConfigValue::as_f32)
            .filter(|height| height.abs() > MARKED);
        // The programs compare the height to the marks they know: a mark is in their code as it is.
        let mut knows = |program: &str| -> Result<bool, Error> {
            let Some(mark) = mark else { return Ok(false) };
            for file in resources.files(&format!("shaders/sm_4_0/{program}")) {
                let code = resources.read(&file)?.unwrap_or_default();
                if code.windows(4).any(|word| word == mark.to_le_bytes()) {
                    return Ok(true);
                }
            }
            Ok(false)
        };
        let of = |marked| {
            if marked {
                Diffuse::ByEye
            } else {
                Diffuse::V026g
            }
        };
        Ok(Self {
            point: of(knows("point_light_accumulator.ps")?),
            spot: of(knows("spot_light_accumulator.ps")?),
            facing_069: knows("ambient_light.ps")?,
            tiers_069: mark
                .is_some_and(|mark| (33_000.0..34_000.0).contains(&mark) && mark.fract() == 0.0),
            // `v011w_render.rs`, Look::programs.
            sum: if v011w(config, "inscatter_distance").is_some() {
                Sum::SquareRoots
            } else {
                Sum::Plain
            },
        })
    }
}

fn v011w<'a>(config: &'a ConfigValue, key: &str) -> Option<&'a ConfigValue> {
    config.get("srp_renderer_v011w")?.get(key)
}

fn objects(config: &ConfigValue) -> Result<Vec<&ConfigValue>, Error> {
    config
        .get("client_objects")
        .map(ConfigValue::children)
        .ok_or_else(|| Error("no client_objects".to_owned()))
}

fn kind_of(object: &ConfigValue) -> Result<&str, Error> {
    text(object, "game_object_type")
}

pub(crate) fn environment(config: &ConfigValue) -> Result<&ConfigValue, Error> {
    let mut found = None;
    for object in objects(config)? {
        if kind_of(object)? == "environment" && found.replace(object).is_some() {
            return Err(Error("two environments".to_owned()));
        }
    }
    found
        .and_then(|object| object.get("properties"))
        .ok_or_else(|| Error("no environment with properties".to_owned()))
}

/// Whether a particle effect has a light of its own.
fn particle_lights(lib: &str, read: &mut impl Read) -> Result<bool, Error> {
    fn emits(value: &ConfigValue) -> bool {
        value.as_str() == Some("particle_action_light_type")
            || value.children().into_iter().any(emits)
    }
    let path = format!("particles/{lib}.particle");
    let Some(effect) = read(&path)? else {
        return Ok(false);
    };
    ConfigValue::parse(&effect)
        .map(|effect| emits(&effect))
        .map_err(|error| Error(format!("{path}: {error:?}")))
}

pub(crate) fn number(table: &ConfigValue, key: &str) -> Result<f32, Error> {
    let value = table.f32_at(key).map_err(|error| Error(error.0))?;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(Error(format!("`{key}` is {value}")))
    }
}

pub(crate) fn text<'a>(table: &'a ConfigValue, key: &str) -> Result<&'a str, Error> {
    table.str_at(key).map_err(|error| Error(error.0))
}

pub(crate) fn switch(table: &ConfigValue, key: &str) -> Result<bool, Error> {
    table
        .get(key)
        .and_then(ConfigValue::as_bool)
        .ok_or_else(|| Error(format!("no switch `{key}`")))
}

pub(crate) fn or<'a, T>(
    table: &'a ConfigValue,
    key: &str,
    missing: T,
    read: fn(&'a ConfigValue, &str) -> Result<T, Error>,
) -> Result<T, Error> {
    match table.get(key) {
        Some(_) => read(table, key),
        None => Ok(missing),
    }
}

fn vector(table: &ConfigValue, key: &str) -> Result<Vec3, Error> {
    table
        .float3_at(key)
        .map(Vec3::from_array)
        .map_err(|error| Error(error.0))
}

/// A colour's first three numbers, as they stand.
pub(crate) fn colour(table: &ConfigValue, key: &str) -> Result<Rgb, Error> {
    match table.get(key) {
        Some(&(ConfigValue::Float3([r, g, b]) | ConfigValue::Float4([r, g, b, _]))) => {
            Ok([r, g, b])
        }
        _ => Err(Error(format!("no colour `{key}`"))),
    }
}

/// The game's own gamma (0x3A9B0 with 2.2), not the textures' sRGB.
pub(crate) fn linear(colour: Rgb) -> Rgb {
    colour.map(|value| value.powf(2.2))
}

/// A lamp's colour goes through a byte a channel (`light::set_color_and_intensity`, 0x1C9E40).
fn through_bytes(colour: Rgb) -> Rgb {
    colour.map(|value| f32::from((value * 255.0).floor() as i32 as u8) / 255.0)
}

/// An object's placement (`survarium::load_transform`, 0x2A61F0).
fn placement(object: &ConfigValue) -> Result<(Placement, Vec3), Error> {
    let place = vector(object, "position")?;
    let placed = Placement::new(place, vector(object, "rotation")?, vector(object, "scale")?);
    Ok((placed, place))
}

/// A curve's mean over 0 to 1 (`curve_line_color`: load 0x34FFA0, evaluate 0x268D0): straight between its keys, by time
/// whatever their order in the file, and level before the first and after the last.
fn curve_mean(curve: &ConfigValue) -> Result<Rgb, Error> {
    if let Some(input) = curve.get("Input").and_then(ConfigValue::as_str)
        && input != "Age"
    {
        return Err(Error(format!("a colour curve by {input}")));
    }
    let ramp = curve
        .get("source")
        .and_then(|source| source.get("data"))
        .and_then(|data| data.get("ramp"))
        .ok_or_else(|| Error("an animated light with no curve".to_owned()))?;
    let mut keys = (0..)
        .map_while(|i| ramp.get(&format!("key{i}")))
        .map(|key| Ok((number(key, "key")?, colour(key, "value")?)))
        .collect::<Result<Vec<_>, Error>>()?;
    keys.sort_by(|(a, _), (b, _)| a.total_cmp(b));
    let (Some(&(first, from)), Some(&(last, to))) = (keys.first(), keys.last()) else {
        return Err(Error("a colour curve with no keys".to_owned()));
    };
    let within = |time: f32| time.clamp(0.0, 1.0);
    let mut mean = [0.0; 3];
    let mut add = |light: Rgb, span: f32| mean = std::array::from_fn(|i| mean[i] + light[i] * span);
    add(from, within(first));
    for pair in keys.windows(2) {
        let [(start, from), (end, to)] = [pair[0], pair[1]];
        if end > start {
            let at = |time: f32| mixed(from, to, (time - start) / (end - start));
            let (start, end) = (within(start), within(end));
            add(at((start + end) / 2.0), end - start);
        }
    }
    add(to, 1.0 - within(last));
    Ok(mean)
}

fn glow(object: &ConfigValue) -> Result<Glow, Error> {
    let intensity = number(object, "intensity")?;
    if !switch(object, "is_light_animated")? {
        let light = linear(through_bytes(colour(object, "color")?));
        return Ok(Glow::Steady(scaled(light, intensity)));
    }
    // The curve's colours are linear already (`light::update_animated_color`, 0x1C9CB0).
    let curve = object
        .get("color_curve")
        .ok_or_else(|| Error("an animated light with no curve".to_owned()))?;
    let period = number(object, "light_animation_length")?;
    if period <= 0.0 {
        return Err(Error(format!("an animation of {period} s")));
    }
    Ok(Glow::Animated {
        mean: scaled(curve_mean(curve)?, intensity),
        period,
    })
}

/// A `light` object (`survarium::object_light::load_props_impl`, 0x34F940); `None` for a parallel one.
fn lamp(object: &ConfigValue, programs: &Programs) -> Result<Option<Kind>, Error> {
    let range = number(object, "range")?;
    let power = number(object, "attenuation_power")?;
    let casts = switch(object, "is_cast_shadow")?;
    let passes = number(object, "shadow_transparency")?;
    let kind = object
        .i32_at("light_type")
        .map_err(|error| Error(error.0))?;
    if matches!(kind, 0 | 1) && range <= 0.0 {
        return Err(Error(format!("a range of {range} m")));
    }
    match kind {
        0 => {
            let (_, place) = placement(object)?;
            let mut faces = [false; 6];
            for (face, side) in faces
                .iter_mut()
                .zip(["x", "neg_x", "y", "neg_y", "z", "neg_z"])
            {
                *face = casts && switch(object, &format!("is_cast_shadow_{side}"))?;
            }
            Ok(Some(Kind::Point(Point {
                place,
                glow: glow(object)?,
                falloff: Falloff { range, power },
                diffuse: programs.point,
                // `light::is_cast_shadows`, 0x1C9DC0
                shadows: if faces.contains(&true) {
                    PointShadows::Faces { faces, passes }
                } else {
                    PointShadows::None
                },
            })))
        }
        1 => {
            let (placed, place) = placement(object)?;
            let umbra = number(object, "spot_umbra_angle")? / 2.0;
            let penumbra = number(object, "spot_penumbra_angle")? / 2.0;
            // The pyramid it is drawn in has no sides from a half turn on.
            if !(0.0 < penumbra && penumbra < FRAC_PI_2) {
                return Err(Error(format!("a cone of {} radians", penumbra * 2.0)));
            }
            // Its local -y (0x1BD7F0 turns it by -90 degrees about x, 0x1C9F40 takes the third row).
            let down = placed.apply(Vec3::new(0.0, -1.0, 0.0)) - place;
            let size = length(down);
            if size == 0.0 {
                return Err(Error("a light with no size".to_owned()));
            }
            Ok(Some(Kind::Spot(Spot {
                place,
                direction: down * (1.0 / size),
                glow: glow(object)?,
                falloff: Falloff {
                    range: range / penumbra.sin(),
                    power,
                },
                reach: range,
                umbra: umbra.cos(),
                penumbra: penumbra.cos(),
                edge: number(object, "spot_falloff")?,
                diffuse: programs.spot,
                shadows: casts.then_some(passes),
            })))
        }
        4 => Ok(None),
        // No project has one: their programs (`obb_`, `sphere_`, `capsule_`, `plane_spot_light_accumulator.ps`) and what
        // the exe gives them are not read.
        2 => Err(Error("a box light (light_type 2)".to_owned())),
        3 => Err(Error("a capsule light (light_type 3)".to_owned())),
        5 => Err(Error("a sphere light (light_type 5)".to_owned())),
        6 => Err(Error("a plane-spot light (light_type 6)".to_owned())),
        other => Err(Error(format!("a light of type {other}"))),
    }
}

/// An `ambient_light` object (`survarium::object_ambient_light`: load 0x2907A0, insert 0x290930).
fn ambient(object: &ConfigValue, programs: &Programs) -> Result<Ambient, Error> {
    let packed = object.i32_at("color").map_err(|error| Error(error.0))?;
    let [r, g, b, _] = packed.to_le_bytes().map(|byte| f32::from(byte) / 255.0);
    let colour = linear([r, g, b]);
    let intensity = number(object, "intensity")?.max(0.0);
    let (dot_normal, smart) = (
        switch(object, "dot_normal")?,
        switch(object, "smart_attenuation")?,
    );
    let facing = match (smart, dot_normal) {
        (true, _) => Facing::Smart,
        (false, true) => Facing::DotNormal,
        (false, false) => Facing::Any,
    };
    if programs.facing_069 && facing == Facing::DotNormal {
        return Err(Error(
            "an ambient light with 0.69d's facing in its power".to_owned(),
        ));
    }
    let (placed, place) = placement(object)?;
    let shape = match object.i32_at("geometry").map_err(|error| Error(error.0))? {
        0 => {
            let (radius, power) = (
                number(object, "radius")?,
                number(object, "attenuation_power")?,
            );
            if radius <= 0.0 || power <= 0.0 {
                return Err(Error(format!("a sphere of {radius} m, power {power}")));
            }
            Shape::Sphere {
                place,
                radius,
                power,
                facing,
            }
        }
        1 => {
            let rows = rows(&placed, place)?;
            let side = or(object, "side_width", 0.1, number)?;
            Shape::Box {
                place,
                axes: rows.map(|row| row * (1.0 / row.dot(row))),
                sides: Vec3::from_array(rows.map(|row| side / length(row))),
                faces: facing != Facing::Any,
            }
        }
        other => return Err(Error(format!("a geometry {other}"))),
    };
    Ok(Ambient {
        effect: if intensity > 1.0 {
            Effect::Adds(scaled(colour, intensity - 1.0))
        } else {
            Effect::Tints(scaled(colour, intensity))
        },
        shape,
    })
}

/// Why the game draws no diffuse light of an `environment_probe` object.
fn undrawn(object: &ConfigValue) -> Result<Option<LeftOut>, Error> {
    Ok(if !switch(object, "enabled")? {
        Some(LeftOut::Disabled)
    } else if !switch(object, "affect_diffuse")? {
        Some(LeftOut::OnlyReflects)
    } else {
        None
    })
}

/// An `environment_probe` object (`survarium::object_environment_probe`: load 0x28F3B0, insert 0x28FFD0); `overall` is
/// the environment's multiplier of them all.
fn probe(
    object: &ConfigValue,
    name: String,
    programs: &Programs,
    overall: f32,
    read: &mut impl Read,
) -> Result<Probe, Error> {
    let radius = number(object, "radius")?;
    if programs.tiers_069 && radius < 0.0 {
        return Err(Error("a probe of 0.69d's tiers".to_owned()));
    }
    if let Some(other) = object.get("texture_blend_to").and_then(ConfigValue::as_str)
        && !other.is_empty()
    {
        return Err(Error(format!("a probe that blends to {other}")));
    }
    let side = or(object, "probe_side_width", 0.5, number)?;
    let (placed, place) = placement(object)?;
    // Any geometry but 0 is a box (0x180BBC).
    let volume = if object.i32_at("geometry").map_err(|error| Error(error.0))? == 0 {
        Volume::Sphere { radius, side }
    } else {
        let rows = rows(&placed, place)?;
        Volume::Box {
            axes: rows.map(|row| row * (1.0 / row.dot(row))),
            half: Vec3::from_array(rows.map(length)),
            side,
            smart: switch(object, "smart_attenuation")?,
        }
    };
    let multiplier = number(object, "diffuse_multiplier")? * overall;
    let texture = text(object, "texture")?;
    // 0.11e's programs draw all but the boxes that go by the normal (`probe_tiers.rs`, Draw::technique).
    let native = programs.sum == Sum::Plain || matches!(volume, Volume::Box { smart: true, .. });
    let (path, gather): (_, GatherOf) = if native {
        (
            format!("textures/{texture}_diffuse.dds"),
            Gather::irradiance,
        )
    } else {
        (format!("textures/{texture}.dds"), Gather::cone)
    };
    let file = read(&path)?.ok_or_else(|| Error(format!("{path} is not in the files")))?;
    Ok(Probe {
        name,
        place,
        radius,
        volume,
        gather: gather(&file, multiplier).map_err(|what| Error(format!("{path}: {what}")))?,
        fixture: None,
    })
}

/// A box's half axes.
fn rows(placed: &Placement, place: Vec3) -> Result<[Vec3; 3], Error> {
    let rows = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
        .map(|unit| placed.apply(Vec3::from_array(unit)) - place);
    if rows.iter().any(|row| row.dot(*row) == 0.0) {
        return Err(Error("a box with no size".to_owned()));
    }
    Ok(rows)
}

/// The sun's way: `environment_sun_direction`, 0x34E020, from the azimuth and the height in degrees.
pub(crate) fn sun_direction(environment: &ConfigValue) -> Result<Vec3, Error> {
    let (around, along) = number(environment, "sun_position_azimut")?
        .to_radians()
        .sin_cos();
    let (up, flat) = number(environment, "sun_angle")?.to_radians().sin_cos();
    Ok(Vec3::new(along * flat, -up, around * flat))
}

/// `load_environment_properties_impl`, 0x34E1E0.
fn sun(environment: &ConfigValue, sum: Sum) -> Result<Option<Sun>, Error> {
    if !or(environment, "use_sun", true, switch)? {
        return Ok(None);
    }
    Ok(Some(Sun {
        direction: sun_direction(environment)?,
        light: scaled(
            linear(colour(environment, "sun_color")?),
            number(environment, "sun_intensity")?,
        ),
        diffuse: match sum {
            Sum::Plain => Diffuse::V026g,
            Sum::SquareRoots => Diffuse::ByEye,
        },
        shadows: or(environment, "use_sun_shadows", true, switch)?,
    }))
}

/// What the project leaves out is as `environment_properties`' constructor (0x34D9A0) has it.
fn height_ambient(environment: &ConfigValue) -> Result<Option<HeightAmbient>, Error> {
    if !or(environment, "use_height_based_ambient", false, switch)? {
        return Ok(None);
    }
    Ok(Some(HeightAmbient {
        low_limit: or(environment, "height_based_ambient_low_limit", -5.0, number)?,
        high_limit: or(environment, "height_based_ambient_high_limit", 20.0, number)?,
        power: or(environment, "height_based_ambient_power", 1.0, number)?,
        low: linear(or(
            environment,
            "height_based_ambient_low_color",
            [0.0; 3],
            colour,
        )?),
        high: linear(or(
            environment,
            "height_based_ambient_high_color",
            [1.0; 3],
            colour,
        )?),
    }))
}

/// 0.11e's sky, of a project whose `srp_renderer_v011w` names it (`v011w_render.rs`, Profile::parse).
fn skylight(config: &ConfigValue, environment: &ConfigValue) -> Result<Option<Skylight>, Error> {
    let Some(table) = config.get("srp_renderer_v011w") else {
        return Ok(None);
    };
    if table.get("skylight_light").is_none() {
        return Ok(None);
    }
    let mut faces = [[0.0; 3]; 6];
    for (face, name) in faces
        .iter_mut()
        .zip(["x", "minus_x", "up", "down", "z", "minus_z"])
    {
        *face = colour(table, &format!("environment_skycolor_{name}"))?;
    }
    Ok(Some(Skylight {
        light: colour(table, "skylight_light")?,
        lower: number(table, "skylight_lower")?,
        upper: number(table, "skylight_upper")?,
        power: number(table, "skylight_power")?,
        faces,
        sun: scaled(
            colour(table, "sun_tint")?,
            number(environment, "sun_intensity")?,
        ),
        sun_direction: sun_direction(environment)?,
    }))
}

/// The places a fixture's row names in one of its tables (`lamps.rs`, prepare).
fn bound(config: &ConfigValue, table: &str) -> Result<Vec<(Vec3, Fixture)>, Error> {
    let Some(rows) = config.get("srp_lamps").and_then(|lamps| lamps.get("lamps")) else {
        return Ok(Vec::new());
    };
    let mut places = Vec::new();
    for (name, row) in rows.entries() {
        for light in row
            .get(table)
            .map(ConfigValue::children)
            .unwrap_or_default()
        {
            let place = Vec3::new(
                number(light, "x")?,
                number(light, "y")?,
                number(light, "z")?,
            );
            places.push((place, Fixture(name.clone())));
        }
    }
    Ok(places)
}

/// A light's place and fixture.
type Slot<T> = fn(&mut T) -> Option<(Vec3, &mut Option<Fixture>)>;

/// Gives each light the fixture that names its place; the game finds it the same way (`ProjectPlan::light_at`).
fn bind<T>(lights: &mut [T], places: Vec<(Vec3, Fixture)>, slot: Slot<T>) -> Result<(), Error> {
    for (place, fixture) in places {
        let mut there = lights
            .iter_mut()
            .filter_map(slot)
            .filter(|(of, _)| *of == place);
        let (Some((_, light)), None) = (there.next(), there.next()) else {
            return Err(Error(format!("{}: not one light at {place:?}", fixture.0)));
        };
        if let Some(Fixture(other)) = &light {
            return Err(Error(format!("{}: its light is also {other}'s", fixture.0)));
        }
        *light = Some(fixture);
    }
    Ok(())
}

/// Objects that give no light of their own.
const UNLIT: [&str; 16] = [
    "artefact_container",
    "collision_geometry",
    "damage_zone",
    "decal",
    "effect_zone",
    "environment",
    // An anomaly's own lights are the game's, made while it plays.
    "generic_anomaly_core",
    "lpv_occluder",
    "object_sound",
    "resupply_zone",
    "skeleton_visual",
    "track",
    "vegetation",
    "victory_items_spawn_box",
    "volume_fog",
    "wire_set",
];

fn parse(config: &ConfigValue, programs: &Programs, mut read: impl Read) -> Result<Lights, Error> {
    let environment = environment(config)?;
    let probes_overall = or(
        environment,
        "environment_probes_diffuse_intensity_multiplier",
        1.0,
        number,
    )?;
    let (mut lamps, mut ambients, mut probes) = (Vec::new(), Vec::new(), Vec::new());
    let mut left_out = Vec::new();
    for object in objects(config)? {
        let kind = kind_of(object)?;
        let named = || {
            text(object, "full_name")
                .or_else(|_| text(object, "name"))
                .unwrap_or("?")
                .to_owned()
        };
        let source = |kind| Source {
            name: named(),
            kind,
            fixture: None,
        };
        let of = |Error(what): Error| Error(format!("{}: {what}", named()));
        match kind {
            "light" | "ambient_light" if !switch(object, "enabled").map_err(of)? => {
                left_out.push((named(), LeftOut::Disabled));
            }
            "light" => match lamp(object, programs).map_err(of)? {
                Some(lamp) => lamps.push(source(lamp)),
                None => left_out.push((named(), LeftOut::Parallel)),
            },
            "ambient_light" => {
                let width = number(object, "radius").map_err(of)?;
                ambients.push((
                    width,
                    source(Kind::Ambient(ambient(object, programs).map_err(of)?)),
                ));
            }
            "particle" => {
                if particle_lights(text(object, "lib_name").map_err(of)?, &mut read)? {
                    left_out.push((named(), LeftOut::ParticleLight));
                }
            }
            "environment_probe" => match undrawn(object).map_err(of)? {
                Some(why) => left_out.push((named(), why)),
                None => probes
                    .push(probe(object, named(), programs, probes_overall, &mut read).map_err(of)?),
            },
            kind if UNLIT.contains(&kind) => {}
            other => return Err(Error(format!("{}: an object of kind {other}", named()))),
        }
    }
    bind(&mut lamps, bound(config, "lights")?, |lamp| {
        match lamp.kind {
            Kind::Point(Point { place, .. }) | Kind::Spot(Spot { place, .. }) => {
                Some((place, &mut lamp.fixture))
            }
            _ => None,
        }
    })?;
    for (place, fixture) in bound(config, "stand_ins")? {
        let at = probes.iter().position(|probe: &Probe| probe.place == place);
        let at = at.ok_or_else(|| Error(format!("{}: no probe at {place:?}", fixture.0)))?;
        left_out.push((probes.remove(at).name, LeftOut::StandIn));
    }
    bind(&mut probes, bound(config, "probes")?, |probe| {
        Some((probe.place, &mut probe.fixture))
    })?;
    probes.sort_by(Probe::over);
    // `radius` also orders the boxes (0x1B7210, 0x1B9790). Its last centimetres are the game's (Shape::Sphere).
    ambients.sort_by(|(a, _), (b, _)| b.total_cmp(a));
    let (tints, adds): (Vec<_>, Vec<_>) =
        ambients
            .into_iter()
            .map(|(_, source)| source)
            .partition(|source| {
                matches!(
                    source.kind,
                    Kind::Ambient(Ambient {
                        effect: Effect::Tints(_),
                        ..
                    })
                )
            });
    let mut ambients = [tints, adds].concat();
    bind(
        &mut ambients,
        bound(config, "ambient_lights")?,
        |light| match light.kind {
            Kind::Ambient(Ambient {
                shape: Shape::Sphere { place, .. } | Shape::Box { place, .. },
                ..
            }) => Some((place, &mut light.fixture)),
            _ => None,
        },
    )?;
    let own = |name: &str, kind| Source {
        name: name.to_owned(),
        kind,
        fixture: None,
    };
    let mut sources = Vec::new();
    sources.extend(skylight(config, environment)?.map(|sky| own("skylight", Kind::Skylight(sky))));
    sources.extend(ambients);
    sources.extend(
        height_ambient(environment)?
            .map(|height| own("height ambient", Kind::HeightAmbient(height))),
    );
    sources.extend(lamps);
    sources.extend(sun(environment, programs.sum)?.map(|sun| own("sun", Kind::Sun(sun))));
    Ok(Lights {
        sources,
        probes,
        left_out,
        sum: programs.sum,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    // The numbers of the first three tests are what the game's own programs write for these inputs, their code run
    // step by step on the processor.

    fn surface(point: [f32; 3], normal: [f32; 3]) -> Surface {
        let normal = Vec3::from_array(normal);
        Surface {
            point: Vec3::from_array(point),
            normal: normal * (1.0 / length(normal)),
            f0: 0.04,
        }
    }

    fn near(light: Rgb, expected: Rgb) {
        for (value, expected) in light.into_iter().zip(expected) {
            assert!((value - expected).abs() < 1e-4, "{light:?}, not {expected}");
        }
    }

    #[test]
    fn a_point_lamp_lights_as_its_program() {
        let lamp = Point {
            place: Vec3::new(2.0, 5.0, 2.0),
            glow: Glow::Steady([3.0, 2.0, 1.0]),
            falloff: Falloff {
                range: 8.0,
                power: 1.5,
            },
            diffuse: Diffuse::V026g,
            shadows: PointShadows::Faces {
                faces: [true, true, true, false, true, true],
                passes: 0.0,
            },
        };
        let surface = surface([1.0, 2.0, 3.0], [1.0, 2.0, -1.0]);
        near(lamp.at(&surface), [2.137_245, 1.424_83, 0.712_415]);
        // Below it is the face that is off: lit through walls. Beside it one is on.
        assert_eq!(lamp.shadow(surface.point), None);
        let shadow = lamp.shadow(Vec3::new(6.0, 5.0, 2.0)).unwrap();
        assert_eq!(shadow.toward, Vec3::new(-1.0, 0.0, 0.0));
        assert_eq!(shadow.reach, 4.0 - POINT_NEAR);
        let above =
            |distance: f32| lamp.at(&self::surface([2.0, 5.0 - distance, 2.0], [0.0, 1.0, 0.0]));
        assert!(above(7.99)[0] > 0.0);
        assert_eq!(above(8.0), [0.0; 3]);
    }

    #[test]
    fn a_spot_lamp_lights_as_its_program() {
        let lamp = Spot {
            place: Vec3::new(2.0, 5.0, 2.0),
            direction: Vec3::new(0.0, -1.0, 0.0),
            glow: Glow::Steady([3.0, 2.0, 1.0]),
            falloff: Falloff {
                range: 6.0 / 0.8_f32.sin(),
                power: 1.5,
            },
            reach: 6.0,
            umbra: 0.2_f32.cos(),
            penumbra: 0.8_f32.cos(),
            edge: 2.0,
            diffuse: Diffuse::V026g,
            shadows: None,
        };
        let up = [0.0, 1.0, 0.0];
        let edge = lamp.at(&surface([1.0, 2.0, 3.0], up));
        near(edge, [1.084_175, 0.722_783, 0.361_39]);
        let middle = lamp.at(&surface([2.4, 2.0, 2.5], up));
        near(middle, [2.234_432, 1.489_622, 0.744_811]);
        assert_eq!(lamp.at(&surface([2.0, -1.1, 2.0], up)), [0.0; 3]);
    }

    #[test]
    fn ambient_lights_fade_as_their_program() {
        let ball = |facing| Shape::Sphere {
            place: Vec3::new(2.0, 5.0, 2.0),
            radius: 6.0,
            power: 1.5,
            facing,
        };
        let on = surface([1.0, 2.0, 3.0], [1.0, 2.0, -1.0]);
        let shares = [Facing::Any, Facing::DotNormal, Facing::Smart].map(|f| ball(f).share(&on));
        near(shares, [0.563_027, 0.554_430, 0.622_436]);
        let boxed = |faces| Shape::Box {
            place: Vec3::new(-1.0, 2.0, 3.5),
            axes: [
                Vec3::new(0.4, 0.0, 0.0),
                Vec3::new(0.0, 1.0 / 3.0, 0.0),
                Vec3::new(0.0, 0.0, 0.5),
            ],
            sides: Vec3::new(0.4, 1.0 / 3.0, 0.5),
            faces,
        };
        let [inwards, outwards] = [-1.0, 1.0].map(|x| surface([1.0, 2.0, 3.0], [x, 0.2, -0.1]));
        near(
            [
                boxed(false).share(&inwards),
                boxed(true).share(&inwards),
                boxed(true).share(&outwards),
            ],
            [0.5, 0.741_555, 0.202_698],
        );
    }

    pub(crate) fn table(entries: &[(&str, ConfigValue)]) -> ConfigValue {
        let entries = entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()));
        ConfigValue::Named(entries.collect())
    }

    pub(crate) fn string(value: &str) -> ConfigValue {
        ConfigValue::String(value.to_owned())
    }

    fn at(x: f32) -> ConfigValue {
        table(&[
            ("x", ConfigValue::Float(x)),
            ("y", ConfigValue::Integer(0)),
            ("z", ConfigValue::Integer(0)),
        ])
    }

    fn object(
        kind: &str,
        name: &str,
        x: f32,
        rest: &[(&str, ConfigValue)],
    ) -> (String, ConfigValue) {
        let mut entries = vec![
            ("game_object_type", string(kind)),
            ("full_name", string(name)),
            ("enabled", ConfigValue::Boolean(true)),
            ("position", ConfigValue::Float3([x, 0.0, 0.0])),
            ("rotation", ConfigValue::Float3([0.0; 3])),
            ("scale", ConfigValue::Float3([1.0; 3])),
        ];
        entries.extend_from_slice(rest);
        (name.to_owned(), table(&entries))
    }

    fn ambient_ball(name: &str, radius: f32, intensity: f32) -> (String, ConfigValue) {
        let rest = [
            // Red in the lowest byte.
            ("color", ConfigValue::Integer(0x00FF)),
            ("radius", ConfigValue::Float(radius)),
            ("intensity", ConfigValue::Float(intensity)),
            ("attenuation_power", ConfigValue::Integer(1)),
            ("dot_normal", ConfigValue::Boolean(false)),
            ("smart_attenuation", ConfigValue::Boolean(false)),
            ("geometry", ConfigValue::Integer(0)),
        ];
        object("ambient_light", name, 0.0, &rest)
    }

    fn probe_box(name: &str, x: f32, radius: f32, side: f32) -> (String, ConfigValue) {
        let rest = [
            ("radius", ConfigValue::Float(radius)),
            ("geometry", ConfigValue::Integer(1)),
            ("smart_attenuation", ConfigValue::Boolean(false)),
            ("affect_diffuse", ConfigValue::Boolean(true)),
            ("probe_side_width", ConfigValue::Float(side)),
            ("diffuse_multiplier", ConfigValue::Float(radius)),
            ("texture", string("grey")),
        ];
        object("environment_probe", name, x, &rest)
    }

    /// The other lights' tests share this module's reading of the exe; this one's numbers come from the exe and its
    /// programs alone.
    #[test]
    fn a_light_reaches_as_far_as_the_exe_and_its_programs_have_it() {
        let rows = include_str!("../testdata/light-shapes.tsv").lines();
        for row in rows.filter(|row| !row.starts_with('#')) {
            let fields: Vec<_> = row.split('\t').collect();
            let float = |at: usize| ConfigValue::Float(fields[at].parse().unwrap());
            let flag = |at: usize| ConfigValue::Boolean(fields[at] == "1");
            let three = |at: usize| -> [f32; 3] {
                let numbers = fields[at].split(' ').map(|number| number.parse().unwrap());
                numbers.collect::<Vec<_>>().try_into().unwrap()
            };
            let object = table(&[
                ("geometry", ConfigValue::Integer(fields[2].parse().unwrap())),
                ("rotation", ConfigValue::Float3(three(3))),
                ("scale", ConfigValue::Float3(three(4))),
                ("position", ConfigValue::Float3(three(5))),
                ("radius", float(6)),
                ("probe_side_width", float(7)),
                ("side_width", float(7)),
                ("attenuation_power", float(8)),
                ("dot_normal", flag(9)),
                ("smart_attenuation", flag(10)),
                ("enabled", ConfigValue::Boolean(true)),
                ("affect_diffuse", ConfigValue::Boolean(true)),
                ("diffuse_multiplier", ConfigValue::Integer(1)),
                ("texture", string("grey")),
                ("color", ConfigValue::Integer(0)),
                ("intensity", ConfigValue::Integer(1)),
            ]);
            let on = surface(three(11), three(12));
            let share = match fields[1] {
                "probes" => {
                    assert_eq!(undrawn(&object).unwrap(), None, "{}", fields[0]);
                    let grey = |_: &str| Ok(Some(crate::probes::tests::grey()));
                    let probe = probe(&object, String::new(), &PROGRAMS, 1.0, &mut { grey });
                    probe.unwrap().alpha(&on)
                }
                _ => ambient(&object, &PROGRAMS).unwrap().shape.share(&on),
            };
            let expected: f32 = fields[13].parse().unwrap();
            assert!((share - expected).abs() < 2e-4, "{share} for {row}");
        }
    }

    const PROGRAMS: Programs = Programs {
        point: Diffuse::V026g,
        spot: Diffuse::V026g,
        facing_069: false,
        tiers_069: false,
        sum: Sum::Plain,
    };

    /// One project with an environment, `objects` and the fixtures of `lamps`.
    fn project(objects: Vec<(String, ConfigValue)>, lamps: ConfigValue) -> Result<Lights, Error> {
        let mut all = vec![(
            "environment".to_owned(),
            table(&[
                ("game_object_type", string("environment")),
                (
                    "properties",
                    table(&[
                        ("sun_position_azimut", ConfigValue::Integer(0)),
                        ("sun_angle", ConfigValue::Integer(30)),
                        ("sun_color", ConfigValue::Float3([1.0, 0.5, 0.0])),
                        ("sun_intensity", ConfigValue::Integer(4)),
                        ("use_height_based_ambient", ConfigValue::Boolean(true)),
                        ("height_based_ambient_low_limit", ConfigValue::Integer(-1)),
                        ("height_based_ambient_high_limit", ConfigValue::Integer(1)),
                    ]),
                ),
            ]),
        )];
        all.extend(objects);
        let config = table(&[
            ("client_objects", ConfigValue::Named(all)),
            ("srp_lamps", table(&[("lamps", lamps)])),
        ]);
        parse(&config, &PROGRAMS, |path| {
            Ok((path == "textures/grey_diffuse.dds").then(crate::probes::tests::grey))
        })
    }

    #[test]
    fn the_ambient_light_of_a_point_is_added_up_in_the_games_order() {
        let objects = vec![
            ambient_ball("adds", 10.0, 1.5),
            ambient_ball("near tint", 1.0, 0.5),
            ambient_ball("wide tint", 2.0, 1.0),
            probe_box("small", 0.5, 1.0, 1.0),
            probe_box("large", 0.0, 2.0, 0.5),
        ];
        let lights = project(objects, table(&[])).unwrap();
        let names: Vec<_> = lights
            .sources
            .iter()
            .map(|source| source.name.as_str())
            .collect();
        assert_eq!(
            names,
            ["wide tint", "near tint", "adds", "height ambient", "sun"]
        );
        let sum = lights.ambient(&surface([0.0; 3], [0.0, 1.0, 0.0]));
        // The small probe's edge is half through at its half length: it takes half, the large one the rest.
        let shares = |sum: &AmbientAt| -> Vec<_> {
            let parts = sum.parts.iter();
            parts.map(|own| (own.part, own.share)).collect()
        };
        assert_eq!(
            shares(&sum),
            [
                (Part::Probe(0), 0.5),
                (Part::Probe(1), 0.5),
                (Part::Under, 0.0)
            ]
        );
        // Grey gives 0.25 · 0.96 times each multiplier: 0.36 in all. The wide tint makes it red, the near one half as
        // red; 0.5 red is added; half way up the height takes half.
        near(sum.light, [(0.36 * 0.5 + 0.5) / 2.0, 0.0, 0.0]);
        near(sum.placed, [0.25, 0.0, 0.0]);
        let own: f32 = sum.parts.iter().map(|own| own.light[0]).sum();
        near([own + 0.25, 0.0, 0.0], sum.light);
        let outside = lights.ambient(&surface([0.0, 3.0, 0.0], [0.0, 1.0, 0.0]));
        assert_eq!(shares(&outside), [(Part::Under, 1.0)]);
        assert_eq!(outside.parts[0].light, [0.0; 3]);
        let Light::Adds(sun) = lights.sources[4].at(&surface([0.0; 3], [0.0, 1.0, 0.0])) else {
            panic!("the sun adds");
        };
        // 30 degrees up: half of it, less what is mirrored at that angle: 0.04 + 0.96 / 32.
        near(sun, [2.0 * 0.93, 2.0 * 0.93 * 0.5_f32.powf(2.2), 0.0]);
    }

    #[test]
    fn of_two_probes_of_one_radius_the_larger_lies_below() {
        let sized = |name, radius, half: f32| {
            let (name, probe) = probe_box(name, 0.0, radius, 0.5);
            let ConfigValue::Named(mut entries) = probe else {
                unreachable!()
            };
            entries.retain(|(key, _)| key != "scale");
            let scale = ConfigValue::Float3([half, 1.0, 1.0]);
            entries.push(("scale".to_owned(), scale));
            (name, ConfigValue::Named(entries))
        };
        // The game's chance is up to 0.1 m.
        let objects = vec![
            sized("small", 5.0, 2.0),
            sized("first of two", 5.02, 3.0),
            sized("second of two", 5.0, 3.0),
            sized("large", 4.98, 9.0),
            sized("narrow", 4.0, 20.0),
            sized("wide", 6.0, 1.0),
        ];
        let probes = project(objects, table(&[])).unwrap().probes;
        let names: Vec<_> = probes.iter().map(|probe| probe.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "wide",
                "large",
                "first of two",
                "second of two",
                "small",
                "narrow"
            ]
        );
    }

    #[test]
    fn a_fixture_has_its_lights_and_its_probe_and_the_stand_in_is_left_out() {
        let fixture = |probe: f32| {
            table(&[(
                "lamp001",
                table(&[
                    ("lights", table(&[])),
                    ("probes", table(&[("probe0", at(probe))])),
                    ("stand_ins", table(&[("probe0", at(2.0))])),
                ]),
            )])
        };
        let objects = || {
            vec![
                probe_box("lit", 1.0, 1.0, 0.5),
                probe_box("dark", 2.0, 1.0, 0.5),
            ]
        };
        let lights = project(objects(), fixture(1.0)).unwrap();
        assert_eq!(lights.probes.len(), 1);
        assert_eq!(
            lights.probes[0].fixture,
            Some(Fixture("lamp001".to_owned()))
        );
        assert_eq!(lights.left_out, [("dark".to_owned(), LeftOut::StandIn)]);
        let error = project(objects(), fixture(3.0)).unwrap_err();
        assert!(
            error.0.starts_with("lamp001: not one light at"),
            "{}",
            error.0
        );
    }

    #[test]
    fn what_is_not_known_fails_by_name() {
        let lamp = |kind| {
            object(
                "light",
                "hall/lamp",
                0.0,
                &[
                    ("light_type", ConfigValue::Integer(kind)),
                    ("range", ConfigValue::Integer(5)),
                    ("attenuation_power", ConfigValue::Integer(1)),
                    ("is_cast_shadow", ConfigValue::Boolean(false)),
                    ("shadow_transparency", ConfigValue::Integer(0)),
                ],
            )
        };
        let fails = |object| project(vec![object], table(&[])).unwrap_err().0;
        assert_eq!(fails(lamp(2)), "hall/lamp: a box light (light_type 2)");
        assert_eq!(
            fails(object("searchlight", "yard/a", 0.0, &[])),
            "yard/a: an object of kind searchlight"
        );
        let parallel = project(vec![lamp(4)], table(&[])).unwrap();
        assert_eq!(
            parallel.left_out,
            [("hall/lamp".to_owned(), LeftOut::Parallel)]
        );
    }

    #[test]
    fn the_older_sum_adds_square_roots() {
        assert_eq!(Sum::Plain.of([1.0; 3], [2.0; 3], 0.5), [2.0; 3]);
        // √(2/8) + √(0.5/8) = 0.75
        near(Sum::SquareRoots.of([0.5; 3], [2.0; 3], 1.0), [4.5; 3]);
    }
}
