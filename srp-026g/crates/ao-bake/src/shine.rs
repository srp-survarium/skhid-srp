//! The map's own light, as the faces a ray meets have it: the lamps, the sun and the ambient lights that add by `lights.rs`,
//! and the sky's for the rays that leave the map. It is what bounces; a surface's direct light is the game's, drawn for each
//! pixel, and what the ambient lights that add put on it stays with it (`join.rs`).

use crate::bvh::{Bvh, Face, Ray};
use crate::lights::{Kind, Light, Lights, Rgb, Sum, Sun, Surface};
use crate::look::{ENDLESS, OFF};
use crate::math::Vec3;
use crate::scene::Error;
use crate::sky::Sky;
use crate::threads::parallel;
use crate::verify::{Model, Read};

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

/// The shade the finished bake has that this light lies over, on the faces a ray meets.
pub struct Shade {
    pub bake: Model,
    /// The faces' records in it.
    pub records: Vec<u32>,
}

impl Shade {
    /// What a pixel at the place `at` of a face reads, on its back or its front. `None`: the game's program finds nothing and
    /// takes no shade.
    fn read(&self, face: usize, back: bool, at: Vec3) -> Option<Read> {
        self.bake.read(self.records[face], back, at)
    }
}

/// What the light lies over.
pub struct Over {
    pub shade: Shade,
    /// The game's ambient light on each face, on the side the sun shines on, with no shade taken. `None` where it changes
    /// nothing the sun and the lamps give: their sum is plain, or there is no sun.
    pub around: Option<Vec<Vec3>>,
}

/// What shines in a map.
pub struct Shine {
    pub lights: Lights,
    pub sky: SkyMap,
    /// `None`: nothing gives shade.
    pub over: Option<Over>,
}

impl Shine {
    /// A map's with these `faces`, the scene's and the models' own, up to `highest` metres high. Its lamps that break shine
    /// too, as in a new game. A sky that is another for some of the faces than for the rest is an error.
    pub fn of(
        lights: Lights,
        sky: &Sky,
        highest: f32,
        faces: &[&Face],
        threads: usize,
        shade: Shade,
    ) -> Result<Self, Error> {
        let same = sky.same_up_to();
        if highest > same {
            return Err(Error(format!(
                "its sky changes with the height over {same:.1} m, and it has faces up to {highest:.1} m"
            )));
        }
        Ok(Self {
            over: Some(Over::new(&lights, faces, threads, shade)),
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
            over: None,
        }
    }

    /// The light on the face of number `face` at `at`, on its `back` or its front, the side of `normal`: the lamps', the
    /// sun's, and that of the ambient lights that add, with the share the faces near it leave open; what those give back
    /// comes by the next ray. The rest of the game's ambient light there is not in it, but what the sun makes of it: 0.11e's
    /// sum adds the square roots, so a sunlit place has more than the sun's light and the ambient light together.
    pub fn on(
        &self,
        bvh: &Bvh,
        face: usize,
        back: bool,
        at: Vec3,
        normal: Vec3,
        index: u32,
    ) -> Vec3 {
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
                let (from, reach) = (at + normal * OFF, shadow.reach.min(ENDLESS));
                bvh.any(from, shadow.toward, reach, Ray::Light(index))
            });
            let light = Vec3::from_array(light) * shadow.map_or(1.0, |shadow| shadow.passes);
            if matches!(lamp.kind, Kind::Sun(_)) {
                sun = sun + light;
            } else {
                rest = rest + light;
            }
        }
        let placed = Vec3::from_array(self.lights.placed(&surface));
        let sunlit = sun != Vec3::default();
        let over = self.over.as_ref();
        let around = (over.and_then(|over| over.around.as_ref())).filter(|_| sunlit);
        if around.is_none() && placed == Vec3::default() {
            return rest + sun;
        }
        let read = over.and_then(|over| over.shade.read(face, back, at));
        let placed = placed * read.map_or(1.0, |read| read.open);
        let Some(around) = around else {
            return rest + sun + placed;
        };
        let around = read.map_or(around[face], |read| {
            around[face].times(Vec3::from_array(read.tint)) * read.received
        });
        let all = (rest + around).array();
        Vec3::from_array(self.lights.sum.of(all, sun.array(), 1.0)) - around + placed
    }
}

impl Over {
    pub(crate) fn new(lights: &Lights, faces: &[&Face], threads: usize, shade: Shade) -> Self {
        Self {
            shade,
            around: Self::around(lights, faces, threads),
        }
    }

    fn around(lights: &Lights, faces: &[&Face], threads: usize) -> Option<Vec<Vec3>> {
        const RUN: usize = 1 << 12;
        let mut sources = lights.sources.iter();
        let sun = sources.find_map(|source| match &source.kind {
            Kind::Sun(sun) if lights.sum == Sum::SquareRoots => Some(sun),
            _ => None,
        })?;
        let runs = parallel(threads, faces.len().div_ceil(RUN), |run| -> Vec<Vec3> {
            let faces = &faces[run * RUN..faces.len().min((run + 1) * RUN)];
            faces
                .iter()
                .map(|face| Self::light_on(lights, sun, face))
                .collect()
        });
        Some(runs.concat())
    }

    /// Its root goes into the sum, so this is the square of the root's mean over places `APART` at most, `ROWS` of them.
    fn light_on(lights: &Lights, sun: &Sun, face: &Face) -> Vec3 {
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
            let light = lights.ambient(&surface).light;
            std::array::from_fn(|i| sum[i] + light[i].sqrt())
        });
        Vec3::from_array(roots.map(|root| (root / (rows * rows) as f32).powi(2)))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::bake::directions;
    use crate::bvh::{Holes, Sides, Skin};
    use crate::card::{Scene, tests::CARD};
    use crate::eyes::Eyes;
    use crate::lights::{Ambient, Diffuse, Effect, Facing, Shape, Skylight, Source};
    use crate::look::{Plain, Point, Way};
    use crate::paint::Gives;
    use crate::texels::{hemisphere, records};
    use crate::verify::tests::{baked, surface};

    const UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);

    /// A level rectangle, drawn from both sides: its back is the upper one.
    fn level(low: [f32; 2], high: [f32; 2], y: f32) -> [Face; 2] {
        let corner = |at: [usize; 2]| Vec3::new([low, high][at[0]][0], y, [low, high][at[1]][1]);
        let [a, b, c, d] = [[0, 0], [1, 0], [1, 1], [0, 1]].map(corner);
        [[a, b, c], [a, c, d]].map(|corners| Face {
            corners,
            skin: Skin::Solid,
            sides: Sides::Both,
        })
    }

    /// The same light from every side, that lies under the probes.
    pub fn under(light: Rgb) -> Kind {
        Kind::Skylight(Skylight {
            light,
            lower: -2.0,
            upper: -1.0,
            power: 1.0,
            faces: [[1.0; 3]; 6],
            sun: [0.0; 3],
            sun_direction: UP * -1.0,
        })
    }

    /// The same light from every side, that an ambient light adds.
    pub fn added(light: Rgb) -> Kind {
        Kind::Ambient(Ambient {
            effect: Effect::Adds(light),
            shape: Shape::Sphere {
                place: Vec3::default(),
                radius: 100.0,
                power: 0.0,
                facing: Facing::Any,
            },
        })
    }

    fn lit(ambient: Kind, sun: Vec3, light: Rgb, sum: Sum) -> Shine {
        let source = |kind| Source {
            name: String::new(),
            kind,
            fixture: None,
        };
        let sun = Kind::Sun(Sun {
            direction: sun,
            light,
            diffuse: Diffuse::ByEye,
            shadows: true,
        });
        let mut shine = Shine::none();
        shine.lights.sources = vec![source(ambient), source(sun)];
        shine.lights.sum = sum;
        shine
    }

    /// Gives it the ambient light on the faces, with the shade of their bake at this spacing and these distances.
    fn around(
        mut shine: Shine,
        faces: &[Face],
        gives: &[Gives],
        spacing: f32,
        distances: [f32; 2],
    ) -> Shine {
        let name = format!("around-{distances:?}");
        let placed = [surface(0, 0, 0, faces.len(), true)];
        let lists = [(faces, gives), (&[][..], &[][..])];
        let bake = baked(&name, &placed, lists, spacing, distances, &[true]);
        let shade = Shade {
            records: records(&placed, &bake),
            bake,
        };
        let all: Vec<&Face> = faces.iter().collect();
        shine.over = Some(Over::new(&shine.lights, &all, 1, shade));
        shine
    }

    fn close(a: Rgb, b: Rgb, by: f32) {
        for (a, b) in a.into_iter().zip(b) {
            assert!((a - b).abs() < by * b.abs(), "{a} {b}");
        }
    }

    /// The game's own sum of the sun and this ambient light, less the ambient light.
    fn own(ambient: Rgb, sun: Rgb) -> Rgb {
        let sum = Sum::SquareRoots.of(ambient, sun, 1.0);
        std::array::from_fn(|i| sum[i] - ambient[i])
    }

    /// A floor, and a roof over it with a hole that the sun shines straight down through.
    #[test]
    fn the_ambient_light_is_in_what_the_sun_gives_and_not_counted_itself() {
        const AMBIENT: Rgb = [0.5, 1.5, 0.1];
        let faces = [
            level([0.0, 0.0], [8.0, 8.0], 0.0),
            level([0.0, 0.0], [8.0, 2.0], 3.0),
            level([0.0, 6.0], [8.0, 8.0], 3.0),
            level([0.0, 2.0], [2.0, 6.0], 3.0),
            level([6.0, 2.0], [8.0, 6.0], 3.0),
        ]
        .concat();
        let bvh = Bvh::build(&faces, Holes::default());
        let give = Gives {
            back: 0.5,
            through: 0.0,
            tint: Vec3::new(1.0, 1.0, 1.0),
        };
        let gives = vec![give; faces.len()];
        let lit = |ambient, sum| lit(under(ambient), UP * -1.0, [4.0, 2.0, 1.0], sum);
        // Nothing stands so near that it gives shade.
        let around = |shine| around(shine, &faces, &gives, 0.125, [0.01, 0.02]);
        let sun = [3.84, 1.92, 0.96];

        let shine = around(lit(AMBIENT, Sum::SquareRoots));
        let light = |shine: &Shine| shine.over.as_ref().unwrap().around.clone();
        close(light(&shine).unwrap()[0].array(), AMBIENT, 1e-3);
        // In the sun the game's own sum less the ambient light, which the next faces and the sky bring; none in the shade.
        let on = |x: f32, z: f32| (shine.on(&bvh, 0, true, Vec3::new(x, 0.0, z), UP, 0)).array();
        close(on(4.0, 3.9), own(AMBIENT, sun), 1e-3);
        assert_eq!(on(1.0, 0.5), [0.0; 3]);
        assert!(light(&around(lit(AMBIENT, Sum::Plain))).is_none());

        // Under the roof, looking down: all that comes, over three faces, has started in the sun, so it is more by as much
        // as a sunlit place's is.
        let way = Way {
            directions: directions(256),
            over: 0.0,
            full: 1.0,
            reach: 2.0,
            eyes: Vec::new(),
            about: Vec::new(),
            contact: 0.0,
            bounces: 0,
            lamps: 3,
        };
        let point = Point {
            at: Vec3::new(1.0, 2.99, 4.0),
            skip: 0.0,
            normal: UP * -1.0,
            way: 0,
            face: UP * -1.0,
            model: 0,
        };
        let comes = |shine: &Shine| {
            let plain = Plain {
                bvh: &bvh,
                through: &vec![false; faces.len()],
                eyes: &Eyes::nowhere(),
                gives: &gives,
                shine,
            };
            plain.look(&point, &way).shine.array()
        };
        let (with, without) = (comes(&shine), comes(&lit([0.0; 3], Sum::SquareRoots)));
        assert!(without.iter().all(|light| *light > 0.01), "{without:?}");
        let more = own(AMBIENT, sun);
        close(
            std::array::from_fn(|i| with[i] / without[i]),
            std::array::from_fn(|i| more[i] / sun[i]),
            1e-3,
        );
    }

    /// A floor of two tiles beside a red wall, the sun on both. In the corner half of the ambient light comes, and a little that
    /// is red: that is in the game's sum. Where an ambient light adds it, the open half is given back too.
    #[test]
    fn a_sunlit_corner_gives_back_the_games_own_sum_with_its_shade() {
        const AMBIENT: Rgb = [1.0, 1.5, 2.0];
        const DISTANCES: [f32; 2] = [1.0, 2.0];
        let v = Vec3::new;
        let wall = [
            [v(0.0, 0.0, 0.0), v(0.0, 3.0, 0.0), v(0.0, 3.0, 2.0)],
            [v(0.0, 0.0, 0.0), v(0.0, 3.0, 2.0), v(0.0, 0.0, 2.0)],
        ]
        .map(|corners| Face {
            corners,
            skin: Skin::Solid,
            sides: Sides::Front,
        });
        let faces = [level([0.0, 0.0], [8.0, 2.0], 0.0), wall].concat();
        let give = |back: f32, tint: Vec3| Gives {
            back,
            through: 0.0,
            tint,
        };
        let floor = give(0.5, v(1.0, 1.0, 1.0));
        let red = give(0.2, v(2.2, 0.7, 0.4));
        let gives = [floor, floor, red, red];
        let [shine, placed] = [under(AMBIENT), added(AMBIENT)].map(|ambient| {
            let sun = [0.01, 0.02, 0.03];
            let shine = lit(ambient, v(-0.6, -0.8, 0.0), sun, Sum::SquareRoots);
            around(shine, &faces, &gives, 0.05, DISTANCES)
        });
        let bvh = Bvh::build(&faces, Holes::default());
        let eyes = Eyes::nowhere();
        let looks = |shine: &Shine, point: &Point, way: &Way| {
            let plain = Plain {
                bvh: &bvh,
                through: &[false; 4],
                eyes: &eyes,
                gives: &gives,
                shine,
            };
            plain.look(point, way)
        };
        let way = |directions: Vec<Vec3>, bounces, lamps| Way {
            directions,
            over: 0.0,
            full: DISTANCES[0],
            reach: DISTANCES[1],
            eyes: Vec::new(),
            about: Vec::new(),
            contact: 0.0,
            bounces,
            lamps,
        };
        // What the bake's points see, and one ray.
        let ways = [
            way(hemisphere(1024), 1, 0),
            way(vec![v(0.0, 0.0, 1.0)], 0, 1),
        ];
        let point = |at: Vec3, normal: Vec3, way: u32| Point {
            at,
            skip: 0.0,
            normal,
            way,
            face: normal,
            model: 0,
        };
        let cards = [&shine, &placed].map(|shine| {
            Scene::new(
                &CARD,
                &faces,
                &gives,
                &Holes::default(),
                &[],
                &eyes,
                shine,
                &ways,
                1,
            )
            .unwrap()
        });
        for (x, share, less) in [
            (0.07, 0.5..0.6, 1.3),
            (0.5, 0.6..0.85, 1.1),
            (7.0, 0.99..1.01, 1.0),
        ] {
            let place = v(x, 0.0, 1.1);
            let comes = looks(&shine, &point(place + UP * 0.002, UP, 0), &ways[0]);
            assert!(share.contains(&comes.light), "{x}: {}", comes.light);
            let shaded = Vec3::from_array(AMBIENT).times(comes.colour).array();
            let sun = [0.01, 0.02, 0.03].map(|light: f32| light * 0.8 * (1.0 - MIRRORS));
            let should = own(shaded, sun);
            // With no shade taken a corner would give back so many times too much.
            let whole = own(AMBIENT, sun);
            assert!(
                whole[1] / should[1] >= less - 1e-3,
                "{x}: {whole:?} {should:?}"
            );

            let eye = point(v(2.0, 2.0, 1.0), v(0.0, 0.0, 0.0), 1);
            let to = place - eye.at;
            let to = to * (1.0 / to.dot(to).sqrt());
            let eye = point(eye.at, to, 1);
            let open = std::array::from_fn(|i| should[i] + AMBIENT[i] * comes.open);
            // The open share is read between points 20 cm apart.
            let cases = [(&shine, should, 0.01), (&placed, open, 0.05)];
            for ((shine, should, by), card) in cases.into_iter().zip(&cards) {
                for view in [looks(shine, &eye, &ways[1]), card.look(&[eye])[0]] {
                    let should = should.map(|light| light * floor.back);
                    close(view.shine.array(), should, by);
                }
            }
        }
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
