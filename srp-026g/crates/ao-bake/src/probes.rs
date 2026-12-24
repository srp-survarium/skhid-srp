//! A map's environment probes as 0.26g draws them (docs/notes/baked-light.md): what each one's cube gives a surface, and
//! how much of a point it holds. `environment_probe_lighting.ps`, and on 0.11e's weathers `v011w/environment_probe.h`.

use std::f32::consts::PI;
use std::sync::LazyLock;

use crate::lights::{Fixture, Rgb, Surface, smoothstep};
use crate::math::Vec3;

#[derive(Clone, Debug, PartialEq)]
pub struct Probe {
    /// The object's `full_name`.
    pub name: String,
    pub place: Vec3,
    /// The wider probe is drawn first, the next one over it (0x1B6B54). The game adds 0 to 0.1 m by the probe's address
    /// in memory (0x1C36F0), so which of two probes of one radius lies on top is chance there ([`Probe::over`]).
    pub radius: f32,
    pub volume: Volume,
    pub gather: Gather,
    /// The breakable fixture it is drawn with: once that is broken, its stand-in is drawn ([`LeftOut::StandIn`]).
    ///
    /// [`LeftOut::StandIn`]: crate::lights::LeftOut::StandIn
    pub fixture: Option<Fixture>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Volume {
    /// Drawn as a ball of 180 triangles of this radius (0x180BE6: three arguments lie on the stack there, so [esp+54h] is
    /// the [esp+48h] of before them, the outer radius). `side`: the width of its fade, inside it.
    Sphere { radius: f32, side: f32 },
    Box {
        /// Its axes over their half lengths squared: a point's place along them is their products.
        axes: [Vec3; 3],
        half: Vec3,
        /// The width of its edge, inside it.
        side: f32,
        /// `smart_attenuation`: the edge goes by the surface's normal too.
        smart: bool,
    },
}

impl Probe {
    /// The order two probes are drawn in, the one that lies below first: the wider; of two of one radius, to the 0.1 m of
    /// the game's chance, the one that is really larger (#4636). Two of one size too keep their order in the project's file.
    pub fn over(&self, other: &Self) -> std::cmp::Ordering {
        let key = |probe: &Self| {
            let cubic = match probe.volume {
                Volume::Sphere { radius, .. } => 4.0 / 3.0 * std::f32::consts::PI * radius.powi(3),
                Volume::Box { half, .. } => 8.0 * half.x * half.y * half.z,
            };
            [(probe.radius * 10.0).round(), (cubic * 100.0).round()]
        };
        let ([radius, cubic], [others, other]) = (key(self), key(other));
        (others.total_cmp(&radius)).then(other.total_cmp(&cubic))
    }
}

/// How a probe's light is taken from its cube. The picture was made by the game itself or its editor.
#[derive(Clone, Debug, PartialEq)]
pub enum Gather {
    /// 0.26g: one look into the cube of the light from every side (`_diffuse.dds`).
    Irradiance { cube: Cube, multiplier: f32 },
    /// 0.11e: the mean of eight looks into the picture's coarsest level.
    Cone { cube: Cube, multiplier: f32 },
}

/// A [`Gather`] of a cube's file and a multiplier.
pub(crate) type GatherOf = fn(&[u8], f32) -> Result<Gather, String>;

/// A block's sixteen texels, rows from the top.
type Block = fn(&[u8]) -> [[f32; 4]; 16];

/// One mip level of a cube map.
#[derive(Clone, Debug, PartialEq)]
pub struct Cube {
    side: usize,
    /// Face by face (+x, -x, +y, -y, +z, -z), rows from the top.
    texels: Vec<[f32; 4]>,
}

impl Probe {
    /// How much of a point it takes when it is drawn, 0 to 1.
    pub fn alpha(&self, surface: &Surface) -> f32 {
        self.volume
            .alpha(surface.point - self.place, surface.normal)
    }

    /// Its light on a surface. Leaves and grass also get the light of their other side; that is left out.
    pub fn light(&self, surface: &Surface) -> Rgb {
        self.gather
            .light(surface.normal)
            .map(|value| value * (1.0 - surface.f0))
    }
}

impl Volume {
    fn alpha(&self, away: Vec3, normal: Vec3) -> f32 {
        match *self {
            Self::Sphere { radius, side } => {
                if !drawn_in(away * (1.0 / radius)) {
                    return 0.0;
                }
                // 0x180EEF, 0x180F11
                1.0 - smoothstep(radius - side - 0.05, radius * 0.98, away.dot(away).sqrt())
            }
            Self::Box {
                axes,
                half,
                side,
                smart,
            } => {
                let local = axes.map(|axis| away.dot(axis));
                let outer = half.array();
                // The lengths of a matrix scaled to them (0x290417): never below 0.
                let inner = outer.map(|half| (half - side).abs());
                let alpha: f32 = (0..3)
                    .map(|i| 1.0 - smoothstep(inner[i], outer[i], outer[i] * local[i].abs()))
                    .product();
                if !smart {
                    return alpha;
                }
                let normal = Vec3::from_array(axes.map(|axis| normal.dot(axis)));
                let normal = (normal * (1.0 / normal.dot(normal).sqrt())).array();
                let (mut towards, mut from) = (0.0, 0.0);
                for i in 0..3 {
                    let reach = outer[i] * local[i].abs();
                    // As the program has it: 1 less the inner half length in metres, on both sides of the box.
                    let edge = 1.0 - inner[i];
                    if reach - edge > 0.0 {
                        towards += (-normal[i]).clamp(0.0, 1.0);
                    }
                    if -reach - edge > 0.0 {
                        from += normal[i].clamp(0.0, 1.0);
                    }
                }
                let away = towards - from;
                let smart = away + (1.0 - away) * alpha;
                ((alpha + (smart - alpha) * alpha.powf(0.75)) * smart).clamp(0.0, 1.0)
            }
        }
    }
}

/// Whether a point lies in the ball a sphere's light is drawn in, of radius 1: the exe's mesh (0x91C5D0, 92 points). The
/// passes light what lies before its back and behind its front, wherever the eye is (0x18A310, 0x1CEC90).
fn drawn_in(point: Vec3) -> bool {
    static SIDES: LazyLock<Vec<(Vec3, f32)>> = LazyLock::new(ball);
    let square = point.dot(point);
    square <= 0.97 * 0.97
        || square <= 1.0 && SIDES.iter().all(|(normal, far)| point.dot(*normal) <= *far)
}

/// The planes of the ball: an icosahedron with a point up, each of its faces cut into nine.
fn ball() -> Vec<(Vec3, f32)> {
    let unit = |v: Vec3| v * (1.0 / v.dot(v).sqrt());
    let ring = |turn: usize, up: f32| {
        let (z, x) = (2.0 * PI * turn as f32 / 10.0).sin_cos();
        unit(Vec3::new(2.0 * x, up, 2.0 * z))
    };
    let top = Vec3::new(0.0, 1.0, 0.0);
    // The point of a face that is alone at its height comes first.
    let faces = (0..5).flat_map(|i| {
        let (upper, lower) = (
            |i: usize| ring(2 * i, 1.0),
            |i: usize| ring(2 * i + 1, -1.0),
        );
        [
            [top, upper(i), upper(i + 1)],
            [lower(i), upper(i), upper(i + 1)],
            [upper(i + 1), lower(i), lower(i + 1)],
            [top * -1.0, lower(i), lower(i + 1)],
        ]
    });
    let mut planes = Vec::new();
    for [a, b, c] in faces {
        let angle = a.dot(b).acos();
        let between = |from: Vec3, to: Vec3, third: f32| {
            let part = third / 3.0 * angle;
            (from * (angle - part).sin() + to * part.sin()) * (1.0 / angle.sin())
        };
        let (ab, ac, bc) = (
            [between(a, b, 1.0), between(a, b, 2.0)],
            [between(a, c, 1.0), between(a, c, 2.0)],
            [between(b, c, 1.0), between(b, c, 2.0)],
        );
        let middle = unit(ab[1] + ac[1]);
        for [p, q, r] in [
            [a, ab[0], ac[0]],
            [ab[0], ab[1], middle],
            [ab[0], middle, ac[0]],
            [ac[0], middle, ac[1]],
            [ab[1], b, bc[0]],
            [ab[1], bc[0], middle],
            [middle, bc[0], bc[1]],
            [middle, bc[1], ac[1]],
            [ac[1], bc[1], c],
        ] {
            let normal = unit((q - p).cross(r - p));
            let far = normal.dot(p);
            planes.push(if far < 0.0 {
                (normal * -1.0, -far)
            } else {
                (normal, far)
            });
        }
    }
    planes
}

/// The looks of 0.11e's cone (`v011w/environment_probe.h`).
const CONE: [[f32; 2]; 8] = [
    [0.068099, -0.029749],
    [-0.333219, -0.031481],
    [0.484993, -0.106742],
    [0.140918, 0.672336],
    [0.005538, -0.785597],
    [-0.633421, 0.527250],
    [-0.744960, -0.458875],
    [0.870996, 0.392627],
];

impl Gather {
    pub(crate) fn irradiance(file: &[u8], multiplier: f32) -> Result<Self, String> {
        let cube = Cube::read(file, |_, _| 0)?;
        Ok(Self::Irradiance { cube, multiplier })
    }

    /// The level is the one before the last of a whole chain, as far as the file goes.
    pub(crate) fn cone(file: &[u8], multiplier: f32) -> Result<Self, String> {
        let cube = Cube::read(file, |side, levels| {
            (side.ilog2().max(1) - 1).min(levels - 1)
        })?;
        Ok(Self::Cone { cube, multiplier })
    }

    fn light(&self, normal: Vec3) -> Rgb {
        match self {
            Self::Irradiance { cube, multiplier } => {
                let [r, g, b, a] = cube.at(normal);
                [r, g, b].map(|value| value * value / (a * a) * 0.25 * multiplier)
            }
            Self::Cone { cube, multiplier } => {
                let mut sum = [0.0; 3];
                for [third, second] in CONE {
                    let look = Vec3::new(
                        Vec3::new(1.0, second, third).dot(normal),
                        Vec3::new(third, 1.0, second).dot(normal),
                        Vec3::new(second, third, 1.0).dot(normal),
                    );
                    let [r, g, b, a] = cube.at(look);
                    for (sum, value) in sum.iter_mut().zip([r, g, b]) {
                        *sum += (value / a).powf(2.2) / CONE.len() as f32;
                    }
                }
                sum.map(|value| (value * multiplier).min(10.0))
            }
        }
    }
}

impl Cube {
    /// The level `level` picks by the side of the largest and the number of levels.
    fn read(file: &[u8], level: impl Fn(usize, u32) -> u32) -> Result<Self, String> {
        let word = |at: usize| {
            let bytes = file.get(at..at + 4).ok_or("a header cut short")?;
            Ok::<_, String>(u32::from_le_bytes(bytes.try_into().unwrap()))
        };
        let (height, side, levels) = (word(12)?, word(16)? as usize, word(28)?.max(1));
        // DDSCAPS2_CUBEMAP and its six faces
        if word(112)? & 0xFE00 != 0xFE00 || height as usize != side || side == 0 {
            return Err("not a cube".to_owned());
        }
        let (size, block): (usize, Block) = match &file[84..88] {
            b"DXT1" => (8, bc1),
            b"DXT5" => (16, bc3),
            other => return Err(format!("format {}", String::from_utf8_lossy(other))),
        };
        let across = |level: u32| (side >> level).max(1);
        let bytes = |level: u32| across(level).div_ceil(4).pow(2) * size;
        let face: usize = (0..levels).map(bytes).sum();
        let level = level(side, levels);
        let skipped: usize = (0..level).map(bytes).sum();
        let side = across(level);
        let mut texels = vec![[0.0; 4]; 6 * side * side];
        for (i, face_texels) in texels.chunks_mut(side * side).enumerate() {
            let start = 128 + i * face + skipped;
            let blocks = file
                .get(start..start + bytes(level))
                .ok_or("a file cut short")?;
            for (place, data) in blocks.chunks(size).enumerate() {
                let (left, top) = (place % side.div_ceil(4) * 4, place / side.div_ceil(4) * 4);
                for (at, texel) in block(data).into_iter().enumerate() {
                    let (x, y) = (left + at % 4, top + at / 4);
                    if x < side && y < side {
                        face_texels[y * side + x] = texel;
                    }
                }
            }
        }
        Ok(Self { side, texels })
    }

    /// The mix of the four texels around a direction, over a face's edge too; at a corner, where three meet, their mean
    /// is the fourth.
    fn at(&self, direction: Vec3) -> [f32; 4] {
        let (face, [u, v]) = face(direction);
        let side = self.side as f32;
        let [x, y] = [u, v].map(|along| (along + 1.0) / 2.0 * side - 0.5);
        let (left, top) = (x.floor(), y.floor());
        let out = |at: f32| at < 0.0 || at >= side;
        let taps = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]].map(|[right, down]| {
            let (column, row) = (left + right, top + down);
            let share = (1.0 - (x - column).abs()) * (1.0 - (y - row).abs());
            (
                share,
                !(out(column) && out(row)),
                self.texel(face, column, row),
            )
        });
        let corner: f32 = taps.iter().filter(|tap| !tap.1).map(|tap| tap.0).sum();
        std::array::from_fn(|i| {
            taps.iter()
                .filter(|tap| tap.1)
                .map(|(share, _, texel)| (share + corner / 3.0) * texel[i])
                .sum()
        })
    }

    /// A texel, or beside its face the one of the next face.
    fn texel(&self, face: usize, column: f32, row: f32) -> [f32; 4] {
        let side = self.side as f32;
        let [u, v] = [column, row].map(|at| (at + 0.5) / side * 2.0 - 1.0);
        let (face, [u, v]) = self::face(direction(face, u, v));
        let [column, row] =
            [u, v].map(|at| (((at + 1.0) / 2.0 * side) as usize).min(self.side - 1));
        self.texels[(face * self.side + row) * self.side + column]
    }
}

/// The face a direction meets and the place there, right and down from -1 to 1 (Direct3D's layout).
fn face(direction: Vec3) -> (usize, [f32; 2]) {
    let Vec3 { x, y, z } = direction;
    let (face, far, u, v) = if x.abs() >= y.abs() && x.abs() >= z.abs() {
        if x > 0.0 {
            (0, x, -z, -y)
        } else {
            (1, -x, z, -y)
        }
    } else if y.abs() >= z.abs() {
        if y > 0.0 {
            (2, y, x, z)
        } else {
            (3, -y, x, -z)
        }
    } else if z > 0.0 {
        (4, z, x, -y)
    } else {
        (5, -z, -x, -y)
    };
    (face, [u / far, v / far])
}

fn direction(face: usize, u: f32, v: f32) -> Vec3 {
    let [x, y, z] = match face {
        0 => [1.0, -v, -u],
        1 => [-1.0, -v, u],
        2 => [u, 1.0, v],
        3 => [u, -1.0, -v],
        4 => [u, -v, 1.0],
        _ => [-u, -v, -1.0],
    };
    Vec3::new(x, y, z)
}

/// A block's colours, rows from the top; `three`: a first colour not over the second leaves the last for clear black.
fn colours(block: &[u8], three: bool) -> [[f32; 4]; 16] {
    let ends = [0, 2].map(|at| u16::from_le_bytes([block[at], block[at + 1]]));
    let [first, second] = ends.map(|end| {
        [(end >> 11, 31.0), (end >> 5 & 63, 63.0), (end & 31, 31.0)]
            .map(|(part, full)| f32::from(part) / full)
    });
    let mix = |share: f32| {
        let [r, g, b]: Rgb = std::array::from_fn(|i| first[i] + (second[i] - first[i]) * share);
        [r, g, b, 1.0]
    };
    let table = if three && ends[0] <= ends[1] {
        [mix(0.0), mix(1.0), mix(0.5), [0.0; 4]]
    } else {
        [mix(0.0), mix(1.0), mix(1.0 / 3.0), mix(2.0 / 3.0)]
    };
    let picks = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
    std::array::from_fn(|texel| table[(picks >> (2 * texel) & 3) as usize])
}

pub(crate) fn bc1(block: &[u8]) -> [[f32; 4]; 16] {
    colours(block, true)
}

pub(crate) fn bc3(block: &[u8]) -> [[f32; 4]; 16] {
    let [first, second] = [block[0], block[1]].map(|end| f32::from(end) / 255.0);
    let mix = |share: f32| first + (second - first) * share;
    let table: [f32; 8] = std::array::from_fn(|pick| match pick {
        0 => first,
        1 => second,
        _ if block[0] > block[1] => mix((pick - 1) as f32 / 7.0),
        6 => 0.0,
        7 => 1.0,
        _ => mix((pick - 1) as f32 / 5.0),
    });
    let mut picks = [0; 8];
    picks[..6].copy_from_slice(&block[2..8]);
    let picks = u64::from_le_bytes(picks);
    let mut texels = colours(&block[8..], false);
    for (texel, value) in texels.iter_mut().enumerate() {
        value[3] = table[(picks >> (3 * texel) & 7) as usize];
    }
    texels
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A DXT5 cube of one 4 by 4 level, each face of one colour (565) and alpha.
    fn cube(faces: [(u16, u8); 6]) -> Vec<u8> {
        let mut file = vec![0; 128];
        for (at, value) in [(12, 4_u32), (16, 4), (28, 1), (112, 0xFE00)] {
            file[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        file[84..88].copy_from_slice(b"DXT5");
        for (colour, alpha) in faces {
            file.extend([alpha, alpha, 0, 0, 0, 0, 0, 0]);
            file.extend(colour.to_le_bytes());
            file.extend([0; 6]);
        }
        file
    }

    /// White from every side.
    pub(crate) fn grey() -> Vec<u8> {
        cube([(0xFFFF, 255); 6])
    }

    /// Red, green, blue, yellow, cyan, white, the last three brighter by their alpha.
    fn coloured() -> Vec<u8> {
        cube([
            (0xF800, 255),
            (0x07E0, 255),
            (0x001F, 255),
            (0xFFE0, 153),
            (0x07FF, 204),
            (0xFFFF, 102),
        ])
    }

    fn surface(point: [f32; 3], normal: [f32; 3]) -> Surface {
        let normal = Vec3::from_array(normal);
        Surface {
            point: Vec3::from_array(point),
            normal: normal * (1.0 / normal.dot(normal).sqrt()),
            f0: 0.04,
        }
    }

    fn room(smart: bool, gather: Gather) -> Probe {
        Probe {
            name: String::new(),
            place: Vec3::new(-1.0, 2.0, 3.5),
            radius: 1.0,
            volume: Volume::Box {
                axes: [
                    Vec3::new(0.4, 0.0, 0.0),
                    Vec3::new(0.0, 1.0 / 3.0, 0.0),
                    Vec3::new(0.0, 0.0, 0.5),
                ],
                half: Vec3::new(2.5, 3.0, 2.0),
                side: 1.0,
                smart,
            },
            gather,
            fixture: None,
        }
    }

    fn near(values: &[f32], expected: &[f32]) {
        for (value, expected) in values.iter().zip(expected) {
            assert!(
                (value - expected).abs() < 1e-4 * expected.max(1.0),
                "{values:?}, not {expected}"
            );
        }
    }

    // The numbers are what the game's own programs write for these inputs, their code run step by step on the processor.

    #[test]
    fn a_probe_lights_as_its_program() {
        let gather = || Gather::irradiance(&coloured(), 2.0).unwrap();
        let [inwards, outwards] = [-1.0, 1.0].map(|x| surface([1.0, 2.0, 3.0], [x, 0.2, -0.1]));
        let (plain, smart) = (room(false, gather()), room(true, gather()));
        near(&plain.light(&inwards), &[0.0, 0.48, 0.0]);
        near(&plain.light(&outwards), &[0.48, 0.0, 0.0]);
        near(
            &[
                plain.alpha(&inwards),
                smart.alpha(&inwards),
                smart.alpha(&outwards),
            ],
            &[0.5, 0.754_853, 0.233_986],
        );
    }

    #[test]
    fn an_older_probe_lights_as_its_program() {
        let probe = room(false, Gather::cone(&coloured(), 2.0).unwrap());
        let light = probe.light(&surface([1.0, 2.0, 3.0], [1.0, 2.0, -1.0]));
        near(&light, &[2.395_876, 1.915_876, 3.287_298]);
        let light = probe.light(&surface([1.0, 2.0, 3.0], [-0.3, -0.2, 0.8]));
        near(&light, &[0.002_908, 3.029_141, 2.684_897]);
    }

    #[test]
    fn a_ball_ends_at_the_mesh_it_is_drawn_as() {
        let up = Vec3::new(0.0, 1.0, 0.0);
        let ball = Volume::Sphere {
            radius: 1.01,
            side: 0.01,
        };
        near(&[ball.alpha(Vec3::new(0.0, 0.0, -0.965), up)], &[0.680_944]);
        // The Radar Station's `environment_probe(11)`: its fade is drawn, 0.5 m of it.
        let soft = Volume::Sphere {
            radius: 5.7,
            side: 0.5,
        };
        let along = |distance: f32| soft.alpha(Vec3::new(0.0, distance, 0.0), up);
        near(
            &[along(5.1), along(5.4), along(5.55)],
            &[1.0, 0.390_699, 0.019_327],
        );
        assert_eq!(ball.alpha(Vec3::default(), up), 1.0);
        assert_eq!(super::ball().len(), 180);
        // Two of the mesh's points (the second in the middle of a face of the icosahedron), and the middle of three.
        assert!(drawn_in(Vec3::new(0.6729, 0.7397, 0.0) * 0.999));
        assert!(drawn_in(Vec3::new(0.4795, 0.8054, 0.3484) * 0.999));
        let middle = Vec3::new(0.3607 + 0.6729 + 0.4795, 0.9327 + 0.7397 + 0.8054, 0.3484);
        let middle = middle * (1.0 / middle.dot(middle).sqrt());
        assert!(drawn_in(middle * 0.965) && !drawn_in(middle * 0.98));
    }

    #[test]
    fn a_cube_is_read_over_its_edges() {
        let cube = Cube::read(&coloured(), |_, _| 0).unwrap();
        assert_eq!(cube.at(Vec3::new(1.0, 0.1, -0.2)), [1.0, 0.0, 0.0, 1.0]);
        // Half red, half blue on the edge between them; a third of each where three meet.
        near(&cube.at(Vec3::new(1.0, 1.0, 0.0)), &[0.5, 0.0, 0.5, 1.0]);
        near(
            &cube.at(Vec3::new(1.0, 1.0, 1.0)),
            &[1.0 / 3.0, 1.0 / 3.0, 2.0 / 3.0, 2.8 / 3.0],
        );
        let mut cut = coloured();
        cut.pop();
        assert_eq!(Cube::read(&cut, |_, _| 0).unwrap_err(), "a file cut short");
    }
}
