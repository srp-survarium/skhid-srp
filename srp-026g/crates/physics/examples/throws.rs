//! The throws of `client-patches/check_physics_tick_026g.py` by this crate alone: that check's `--crate` runs it, to
//! hold a change of `thrown` against the original without an exe.
//!
//!     throws <cases> <answers>

use engine_math::Vec3;
use physics::cast::{Cast, CastEnd, Sweep, cast_convex, cast_triangle_within};
use physics::motion::Motion;
use physics::pair_detector::{Axis, Transform, Triangle, WorldShape};
use physics::ray::{ConvexShape, inverse};
use physics::overlap::Reach;
use physics::thrown::{Make, Scene, Slow, Standing, State, Thing, step, touch};
use physics::bounds::Bounds;

const MARGIN: f32 = 0.04;

struct Words<'a>(&'a [u8]);

impl Words<'_> {
    fn word(&mut self) -> u32 {
        let (word, rest) = self.0.split_first_chunk::<4>().expect("a word more");
        self.0 = rest;
        u32::from_le_bytes(*word)
    }

    fn float(&mut self) -> f32 {
        f32::from_bits(self.word())
    }

    fn three(&mut self) -> [f32; 3] {
        std::array::from_fn(|_| self.float())
    }

    fn place(&mut self) -> Transform {
        Transform { basis: std::array::from_fn(|_| self.three()), origin: self.three() }
    }
}

struct Part {
    standing: Standing<usize>,
    /// Of a box, in the world; of a triangle, in its mesh and without the margin.
    bounds: Bounds,
}

impl Part {
    fn is_near(&self, reach: &Reach) -> bool {
        match self.standing.shape {
            WorldShape::Triangle(_) => reach.in_mesh(&self.standing.place, MARGIN),
            _ => reach.in_world(),
        }
        .meets(&self.bounds)
    }

    /// Whether a ball meets its box on the way. As exact as it has to be: a slanted way's box is asked, not the way.
    fn is_met_by(&self, ball: f32, from: &Transform, to: &Transform) -> bool {
        let seen = match self.standing.shape {
            WorldShape::Triangle(_) => inverse(&self.standing.place),
            _ => Transform { origin: [0.0; 3], basis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] },
        };
        let (from, to) = (world(&seen, from.origin), world(&seen, to.origin));
        // the way by many short pieces, each with its box
        (0..WAY_PIECES).any(|n| {
            let at = |n: u32| -> [f32; 3] {
                std::array::from_fn(|k| from[k] + (to[k] - from[k]) * (n as f32 / WAY_PIECES as f32))
            };
            let (a, b) = (at(n), at(n + 1));
            let piece = Bounds {
                min: std::array::from_fn(|k| a[k].min(b[k]) - ball),
                max: std::array::from_fn(|k| a[k].max(b[k]) + ball),
            };
            piece.meets(&self.bounds)
        })
    }
}

const WAY_PIECES: u32 = 64;

struct Yard {
    parts: Vec<Part>,
    things: Vec<Thing>,
}

impl Yard {
    fn read(words: &mut Words<'_>) -> Yard {
        let mut parts = Vec::new();
        for met in 0..words.word() as usize {
            let (friction, place) = (words.float(), words.place());
            let mut add = |shape: WorldShape, corners: &[[f32; 3]], around: f32| {
                let bounds = Bounds {
                    min: std::array::from_fn(|k| corners.iter().map(|p| p[k]).fold(f32::MAX, f32::min) - around),
                    max: std::array::from_fn(|k| corners.iter().map(|p| p[k]).fold(f32::MIN, f32::max) + around),
                };
                parts.push(Part { standing: Standing { shape, margin: MARGIN, place, friction, met }, bounds });
            };
            match words.word() {
                0 => {
                    let half = words.three();
                    let corners: [_; 8] = std::array::from_fn(|n| {
                        world(&place, std::array::from_fn(|k| if n >> k & 1 == 0 { half[k] } else { -half[k] }))
                    });
                    add(WorldShape::Box { half_extents: half }, &corners, MARGIN + 0.02);
                }
                count => {
                    for _ in 0..count {
                        let corners = [words.three(), words.three(), words.three()];
                        add(WorldShape::Triangle(Triangle(corners)), &corners, 0.0);
                    }
                }
            }
        }
        let things = (0..words.word()).map(|_| thing(words)).collect();
        Yard { parts, things }
    }
}

fn world(place: &Transform, p: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|r| (0..3).map(|k| place.basis[r][k] * p[k]).sum::<f32>() + place.origin[r])
}

fn thing(words: &mut Words<'_>) -> Thing {
    let implicit = words.three();
    let margin = words.float();
    let shape = match words.word() {
        0 => ConvexShape::Capsule { implicit, scaling: [1.0; 3], margin, up: Axis::Y },
        _ => ConvexShape::Box { implicit, margin },
    };
    let (inverse_mass, friction) = (words.float(), words.float());
    let slow = Slow { linear: words.float(), angular: words.float() };
    let (ball, far) = (words.float(), words.float());
    let tires = (words.word() == 0).then_some(slow);
    let (inverse_inertia, weight) = (Vec3::from_array(words.three()), Vec3::from_array(words.three()));
    Thing {
        make: Make { shape, inverse_mass, inverse_inertia, friction, weight, ball, far, tires },
        place: words.place(),
        motion: Motion { linear: words.three(), angular: words.three() },
        state: State::Awake { slow_for: 0.0 },
    }
}

impl Scene for Yard {
    type Stands = usize;

    fn count(&self) -> usize {
        self.things.len()
    }

    fn body(&self, which: usize) -> Option<Thing> {
        Some(self.things[which])
    }

    fn put(&mut self, which: usize, body: &Thing) {
        self.things[which] = *body;
    }

    fn touch_each_other(&self, _: usize, _: usize) -> bool {
        true
    }

    fn standing(&self, _: usize, within: &Reach, visit: impl FnMut(&Standing<usize>)) {
        self.parts.iter().filter(|part| part.is_near(within)).map(|part| &part.standing).for_each(visit);
    }

    fn sweep(&self, which: usize, ball: f32, from: &Transform, to: &Transform, takes: impl Fn(Vec3) -> bool) -> Option<f32> {
        let cast = Cast { shape: WorldShape::Sphere, margin: ball, sweep: Sweep::between(from, to) };
        let mut first = 1.0;
        for Part { standing, .. } in self.parts.iter().filter(|part| part.is_met_by(ball, from, to)) {
            let end = match &standing.shape {
                WorldShape::Triangle(t) => cast_triangle_within(&cast, t, standing.margin, &standing.place, 0.0, 1.0, first),
                shape => cast_convex(&cast, shape, standing.margin, &standing.place, 0.0, first),
            };
            if let CastEnd::Hit { fraction, normal, .. } = end
                && takes(Vec3::from_array(normal))
            {
                first = fraction;
            }
        }
        for (_, other) in self.things.iter().enumerate().filter(|&(at, _)| at != which) {
            let (shape, margin) = other.make.shape.solid();
            if let CastEnd::Hit { fraction, normal, .. } = cast_convex(&cast, &shape, margin, &other.place, 0.0, first)
                && takes(Vec3::from_array(normal))
            {
                first = fraction;
            }
        }
        (first < 1.0).then_some(first)
    }
}

fn main() {
    let [_, cases, answers] = &std::env::args().collect::<Vec<_>>()[..] else { panic!("throws <cases> <answers>") };
    let read = std::fs::read(cases).expect("the cases");
    let mut words = Words(&read);
    let (count, ticks) = (words.word(), words.word());
    let mut out = Vec::new();
    for _ in 0..count {
        let lengths: Vec<u32> = (0..ticks).map(|_| words.word()).collect();
        let mut yard = Yard::read(&mut words);
        for ms in lengths {
            step(&mut yard, ms);
            for (which, body) in yard.things.iter().enumerate() {
                let floats = body.place.basis.iter().flatten().chain(&body.place.origin);
                let floats = floats.chain(&body.motion.linear).chain(&body.motion.angular);
                out.extend(floats.flat_map(|f| f.to_le_bytes()));
                out.extend(u32::from(body.state == State::Asleep).to_le_bytes());
                out.extend(u32::from(touch(&yard, which).is_some()).to_le_bytes());
            }
        }
    }
    std::fs::write(answers, out).expect("the answers");
}
