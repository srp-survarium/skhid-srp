//! The map's own light, as the faces a ray meets have it: the lamps and the sun by `lights.rs`, and the sky's for the rays
//! that leave the map. It is what bounces; a surface's direct light is the game's, drawn for each pixel.

use crate::bvh::{Bvh, Face};
use crate::lights::{Kind, Light, Lights, Rgb, Sum, Sun, Surface};
use crate::look::{ENDLESS, OFF};
use crate::math::Vec3;
use crate::scene::Error;
use crate::sky::Sky;
use crate::threads::parallel;

/// What a face mirrors seen straight on, as most materials have it: not sent back as diffuse light.
pub const MIRRORS: f32 = 0.04;

/// The sky's light by the direction it is seen in: a square of `side` texels, the upper half's directions in its middle
/// diamond and the lower half's folded out to its corners.
#[derive(Clone, Debug)]
pub struct SkyMap {
    side: usize,
    texels: Vec<Vec3>,
}

impl SkyMap {
    /// Of what `of` says of the directions in each texel, the mean of `PLACES` by `PLACES` places in it.
    pub fn new(side: usize, of: impl Fn(Vec3) -> Rgb) -> Self {
        const PLACES: usize = 4;
        let place = |at: usize, part: usize| {
            (at as f32 + (part as f32 + 0.5) / PLACES as f32) / side as f32 * 2.0 - 1.0
        };
        let along = |x: f32, z: f32| {
            let y = 1.0 - x.abs() - z.abs();
            let [x, z] = if y < 0.0 { folded([x, z]) } else { [x, z] };
            let away = Vec3::new(x, y, z);
            Vec3::from_array(of(away * (1.0 / away.dot(away).sqrt())))
        };
        let texel = |index: usize| {
            (0..PLACES * PLACES).fold(Vec3::default(), |sum, part| {
                let x = place(index % side, part % PLACES);
                let z = place(index / side, part / PLACES);
                sum + along(x, z) * (1.0 / (PLACES * PLACES) as f32)
            })
        };
        Self {
            side,
            texels: (0..side * side).map(texel).collect(),
        }
    }

    pub fn side(&self) -> usize {
        self.side
    }

    pub fn texels(&self) -> &[Vec3] {
        &self.texels
    }

    /// The light that comes against `direction`.
    pub fn along(&self, direction: Vec3) -> Vec3 {
        let size = direction.x.abs() + direction.y.abs() + direction.z.abs();
        let at = [direction.x / size, direction.z / size];
        let at = if direction.y < 0.0 { folded(at) } else { at };
        let texel = |at: f32| (((at * 0.5 + 0.5) * self.side as f32) as usize).min(self.side - 1);
        self.texels[texel(at[1]) * self.side + texel(at[0])]
    }
}

/// The place of the lower half's direction over the diamond's edge, and back.
fn folded([x, z]: [f32; 2]) -> [f32; 2] {
    let side = |of: f32| if of < 0.0 { -1.0 } else { 1.0 };
    [(1.0 - z.abs()) * side(x), (1.0 - x.abs()) * side(z)]
}

/// What shines in a map.
#[derive(Clone, Debug)]
pub struct Shine {
    pub lights: Lights,
    pub sky: SkyMap,
}

impl Shine {
    /// A map's whose faces are up to `highest` metres high. Its lamps that break shine too, as in a new game. A sky that
    /// is another for some of the faces than for the rest is an error.
    pub fn of(lights: Lights, sky: &Sky, highest: f32) -> Result<Self, Error> {
        let same = sky.same_up_to();
        if highest > same {
            return Err(Error(format!(
                "its sky changes with the height over {same:.1} m, and it has faces up to {highest:.1} m"
            )));
        }
        Ok(Self {
            lights,
            // A texel is some 1.5 degrees wide: 256 directions a point are 10 apart.
            sky: SkyMap::new(128, |direction| sky.at(direction, highest)),
        })
    }

    /// A map with no light of its own.
    pub fn none() -> Self {
        Self {
            lights: Lights {
                sources: Vec::new(),
                probes: Vec::new(),
                left_out: Vec::new(),
                sum: Sum::Plain,
            },
            sky: SkyMap::new(1, |_| [0.0; 3]),
        }
    }

    /// The game's ambient light on each of some faces, for [`on`](Self::on): on the side the sun shines on, with no shade
    /// taken. `None` where it changes nothing the sun and the lamps give: their sum is plain, or there is no sun.
    pub fn around(&self, faces: &[&Face], threads: usize) -> Option<Vec<Vec3>> {
        const RUN: usize = 1 << 12;
        let suns = self.lights.sources.iter();
        let sun = suns
            .filter(|_| self.lights.sum == Sum::SquareRoots)
            .find_map(|source| match &source.kind {
                Kind::Sun(sun) => Some(sun),
                _ => None,
            })?;
        let runs = parallel(threads, faces.len().div_ceil(RUN), |run| -> Vec<Vec3> {
            let faces = &faces[run * RUN..faces.len().min((run + 1) * RUN)];
            faces
                .iter()
                .map(|face| self.around_one(sun, face))
                .collect()
        });
        Some(runs.concat())
    }

    /// Its root goes into the sum, so this is the square of the root's mean over places `APART` at most, `ROWS` of them.
    fn around_one(&self, sun: &Sun, face: &Face) -> Vec3 {
        const APART: f32 = 2.0;
        const ROWS: f32 = 6.0;
        let [a, b, c] = face.corners;
        let length = |edge: Vec3| edge.dot(edge).sqrt();
        let normal = (b - a).cross(c - a);
        // One with no size is met by no ray.
        if length(normal) == 0.0 {
            return Vec3::default();
        }
        let normal = normal * (-normal.dot(sun.direction).signum() / length(normal));
        let longest = [b - a, c - b, a - c]
            .map(length)
            .into_iter()
            .fold(0.0, f32::max);
        let rows = (longest / APART).ceil().min(ROWS) as usize;
        // The middles of rows * rows triangles like it.
        let middles = (0..rows).flat_map(|row| {
            (0..2 * (rows - row) - 1).map(move |place| {
                let third = (1 + place % 2) as f32 / 3.0;
                [row as f32 + third, (place / 2) as f32 + third].map(|at| at / rows as f32)
            })
        });
        let roots = middles.fold([0.0; 3], |sum, [up, along]| {
            let surface = Surface {
                point: a + (b - a) * up + (c - a) * along,
                normal,
                f0: MIRRORS,
            };
            let light = self.lights.ambient(&surface).light;
            std::array::from_fn(|i| sum[i] + light[i].sqrt())
        });
        Vec3::from_array(roots.map(|root| (root / (rows * rows) as f32).powi(2)))
    }

    /// The light of the lamps and the sun on a face at `at`, on the side of `normal`. `around`, the face's own by
    /// [`around`](Self::around), is not in it, but what the two make of it: 0.11e's sum adds the square roots, so a
    /// sunlit place has more than the sun's light and the ambient light together.
    pub fn on(&self, bvh: &Bvh, at: Vec3, normal: Vec3, around: Option<Vec3>) -> Vec3 {
        let surface = Surface {
            point: at,
            normal,
            f0: MIRRORS,
        };
        let (mut rest, mut sun) = (Vec3::default(), Vec3::default());
        for lamp in &self.lights.sources {
            let (Kind::Point(_) | Kind::Spot(_) | Kind::Sun(_), Light::Adds(light)) =
                (&lamp.kind, lamp.at(&surface))
            else {
                continue;
            };
            let shadow = lamp.shadow(at).filter(|shadow| {
                bvh.any(at + normal * OFF, shadow.toward, shadow.reach.min(ENDLESS))
            });
            let light = Vec3::from_array(light) * shadow.map_or(1.0, |shadow| shadow.passes);
            if matches!(lamp.kind, Kind::Sun(_)) {
                sun = sun + light;
            } else {
                rest = rest + light;
            }
        }
        let Some(around) = around else {
            return rest + sun;
        };
        let all = (rest + around).array();
        Vec3::from_array(self.lights.sum.of(all, sun.array(), 1.0)) - around
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bake::directions;
    use crate::bvh::{Sides, Skin};
    use crate::eyes::Eyes;
    use crate::lights::{Ambient, Diffuse, Effect, Facing, Shape, Source};
    use crate::look::{Plain, Point, Way};
    use crate::paint::Gives;

    /// A floor, and a roof over it with a hole that the sun shines straight down through.
    fn hall() -> Vec<Face> {
        let level = |low: [f32; 2], high: [f32; 2], y: f32| {
            let corner =
                |at: [usize; 2]| Vec3::new([low, high][at[0]][0], y, [low, high][at[1]][1]);
            let [a, b, c, d] = [[0, 0], [1, 0], [1, 1], [0, 1]].map(corner);
            [[a, b, c], [a, c, d]].map(|corners| Face {
                corners,
                skin: Skin::Solid,
                sides: Sides::Both,
            })
        };
        [
            level([0.0, 0.0], [8.0, 8.0], 0.0),
            level([0.0, 0.0], [8.0, 2.0], 3.0),
            level([0.0, 6.0], [8.0, 8.0], 3.0),
            level([0.0, 2.0], [2.0, 6.0], 3.0),
            level([6.0, 2.0], [8.0, 6.0], 3.0),
        ]
        .concat()
    }

    fn lit(ambient: Rgb, sum: Sum) -> Shine {
        let source = |kind| Source {
            name: String::new(),
            kind,
            fixture: None,
        };
        let ambient = Kind::Ambient(Ambient {
            effect: Effect::Adds(ambient),
            shape: Shape::Sphere {
                place: Vec3::default(),
                radius: 100.0,
                power: 0.0,
                facing: Facing::Any,
            },
        });
        let sun = Kind::Sun(Sun {
            direction: Vec3::new(0.0, -1.0, 0.0),
            light: [4.0, 2.0, 1.0],
            diffuse: Diffuse::ByEye,
            shadows: true,
        });
        let mut shine = Shine::none();
        shine.lights.sources = vec![source(ambient), source(sun)];
        shine.lights.sum = sum;
        shine
    }

    #[test]
    fn the_ambient_light_is_in_what_the_sun_gives_and_not_counted_itself() {
        const AMBIENT: Rgb = [0.5, 1.5, 0.1];
        let faces = hall();
        let bvh = Bvh::build(&faces, Vec::new());
        let gives = vec![
            Gives {
                back: 0.5,
                through: 0.0,
                tint: Vec3::new(1.0, 1.0, 1.0),
            };
            faces.len()
        ];
        let close = |a: Rgb, b: Rgb| {
            for (a, b) in a.into_iter().zip(b) {
                assert!((a - b).abs() < 1e-3 * b.abs().max(1.0), "{a} {b}");
            }
        };
        let of = |shine: &Shine| shine.around(&faces.iter().collect::<Vec<_>>(), 1);
        let up = Vec3::new(0.0, 1.0, 0.0);
        let sun = [3.84, 1.92, 0.96];

        let shine = lit(AMBIENT, Sum::SquareRoots);
        let around = of(&shine).unwrap();
        close(around[0].array(), AMBIENT);
        // In the sun the game's own sum less the ambient light, which the next faces and the sky bring; none in the shade.
        let on = |at: Vec3| shine.on(&bvh, at, up, Some(around[0])).array();
        let own = Sum::SquareRoots.of(AMBIENT, sun, 1.0);
        close(
            on(Vec3::new(4.0, 0.0, 4.0)),
            std::array::from_fn(|i| own[i] - AMBIENT[i]),
        );
        close(on(Vec3::new(1.0, 0.0, 1.0)), [0.0; 3]);
        assert!(of(&lit(AMBIENT, Sum::Plain)).is_none());

        // Under the roof, looking down: all that comes, over three faces, has started in the sun, so it is more by as much
        // as a sunlit place's is.
        let way = Way {
            directions: directions(256),
            over: 0.0,
            full: 1.0,
            reach: 2.0,
            eyes: false,
            bounces: 0,
            lamps: 3,
        };
        let point = Point {
            at: Vec3::new(1.0, 2.99, 4.0),
            skip: 0.0,
            normal: up * -1.0,
            way: 0,
            face: up * -1.0,
            model: 0,
        };
        let comes = |shine: &Shine| {
            let around = of(shine);
            let plain = Plain {
                bvh: &bvh,
                through: &vec![false; faces.len()],
                eyes: &Eyes::nowhere(),
                gives: &gives,
                shine,
                around: around.as_deref(),
            };
            plain.look(&point, &way).shine.array()
        };
        let (with, without) = (comes(&shine), comes(&lit([0.0; 3], Sum::SquareRoots)));
        assert!(without.iter().all(|light| *light > 0.01), "{without:?}");
        close(
            std::array::from_fn(|i| with[i] / without[i]),
            std::array::from_fn(|i| (own[i] - AMBIENT[i]) / sun[i]),
        );
    }

    #[test]
    fn the_sky_is_read_where_it_was_written() {
        let sky = SkyMap::new(64, |direction| direction.array());
        for at in 0..500 {
            let turn = at as f32 * 2.4;
            let y = (at as f32 + 0.5) / 250.0 - 1.0;
            let across = (1.0 - y * y).sqrt();
            let direction = Vec3::new(across * turn.cos(), y, across * turn.sin());
            let read = sky.along(direction);
            // A mean of directions is shorter than they are.
            let cosine = read.dot(direction) / read.dot(read).sqrt();
            assert!(cosine > 0.998, "{direction:?} {read:?}");
        }
    }
}
