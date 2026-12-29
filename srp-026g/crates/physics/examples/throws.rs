//! The throws of `client-patches/check_physics_tick_026g.py` by this crate alone: that check's `--crate` runs it, to
//! hold a change of `thrown` against the original without an exe.
//!
//!     throws <cases> <answers>

use engine_math::Vec3;
use physics::bounds::{Bounds, Ray};
use physics::cast::{Cast, CastEnd, Sweep, box_about_the_way, cast_convex, cast_triangle_within, sweep_in_mesh};
use physics::mesh_tree::MeshTree;
use physics::motion::Motion;
use physics::pair_detector::{Axis, Transform, Triangle, WorldShape};
use physics::ray::ConvexShape;
use physics::overlap::Reach;
use physics::thrown::{Make, Scene, Slow, Standing, State, Thing, step, touch};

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

/// Keep the same whole-object bounds and triangle order as the game. Sampling along a ray
/// or trying a mesh in file order can change a hit at a triangle edge.
enum Fixed {
    Box { half_extents: [f32; 3] },
    Mesh { triangles: Vec<Triangle>, tree: MeshTree },
}

struct Object {
    shape: Fixed,
    place: Transform,
    friction: f32,
    bounds: Bounds,
}

impl Object {
    fn read(words: &mut Words<'_>) -> Self {
        let (friction, place) = (words.float(), words.place());
        let (shape, bounds) = match words.word() {
            0 => {
                let half_extents = words.three();
                let shape = ConvexShape::Box { implicit: half_extents, margin: MARGIN };
                (Fixed::Box { half_extents }, Reach::of(shape, place).in_world())
            }
            count => {
                let triangles: Vec<_> = (0..count).map(|_| Triangle([words.three(), words.three(), words.three()])).collect();
                let corners = triangles.iter().flat_map(|triangle| triangle.0);
                let local = corners.map(|at| Bounds { min: at, max: at }).reduce(|a, b| a.with(&b)).expect("a mesh");
                let tree = MeshTree::new(&local, triangles.iter().copied());
                let Bounds { min, max } = local.of_what_stands_at(&place, MARGIN);
                let bounds = Bounds { min: min.map(|v| v - 0.02), max: max.map(|v| v + 0.02) };
                (Fixed::Mesh { triangles, tree }, bounds)
            }
        };
        Self { shape, place, friction, bounds }
    }
}

struct Yard {
    objects: Vec<Object>,
    things: Vec<Thing>,
    starts: Vec<Bounds>,
}

impl Yard {
    fn read(words: &mut Words<'_>) -> Yard {
        let objects = (0..words.word()).map(|_| Object::read(words)).collect();
        let things: Vec<_> = (0..words.word()).map(|_| thing(words)).collect();
        let starts = things.iter().map(|body| Reach::of(body.make.shape, body.place).in_world()).collect();
        Yard { objects, things, starts }
    }

    fn advance(&mut self, ms: u32) {
        for (bounds, body) in self.starts.iter_mut().zip(&self.things) {
            *bounds = Reach::of(body.make.shape, body.place).in_world();
        }
        step(self, ms);
    }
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

    fn same_mesh(one: usize, other: usize) -> bool {
        one == other
    }

    fn standing(&self, _: usize, within: &Reach, mut visit: impl FnMut(&Standing<usize>)) {
        let near = within.in_world();
        for (met, object) in self.objects.iter().enumerate().filter(|(_, object)| near.meets(&object.bounds)) {
            let (place, friction) = (object.place, object.friction);
            let mut found = |shape| visit(&Standing { shape, margin: MARGIN, place, friction, met });
            match &object.shape {
                Fixed::Box { half_extents } => found(WorldShape::Box { half_extents: *half_extents }),
                Fixed::Mesh { triangles, tree } => tree.within(&within.in_mesh(&place, MARGIN), |at| {
                    found(WorldShape::Triangle(triangles[at as usize]));
                }),
            }
        }
    }

    fn sweep(
        &self,
        which: usize,
        ball: f32,
        from: &Transform,
        to: &Transform,
        takes: impl Fn(Vec3) -> bool,
    ) -> Option<f32> {
        let cast = Cast { shape: WorldShape::Sphere, margin: ball, sweep: Sweep::between(from, to) };
        let outline = ConvexShape::Sphere { margin: ball };
        let around = box_about_the_way(&cast, &outline);
        let ray = Ray::swept_through_world(from.origin, to.origin);
        let mut first = 1.0;
        let offer = |first: &mut f32, end| {
            if let CastEnd::Hit { fraction, normal, .. } = end
                && takes(Vec3::from_array(normal))
            {
                *first = fraction;
            }
        };
        for object in &self.objects {
            if !ray.meets(&object.bounds.reached_by(&around)) {
                continue;
            }
            match &object.shape {
                Fixed::Box { half_extents } => {
                    let shape = WorldShape::Box { half_extents: *half_extents };
                    let end = cast_convex(&cast, &shape, MARGIN, &object.place, 0.0, first);
                    offer(&mut first, end);
                }
                Fixed::Mesh { triangles, tree } => {
                    let local = sweep_in_mesh(from, to, &outline, &object.place);
                    let before = first;
                    tree.on_the_way((local.from, local.to), &local.around, |at| {
                        let triangle = &triangles[at as usize];
                        let end = cast_triangle_within(&cast, triangle, MARGIN, &object.place, 0.0, before, first);
                        offer(&mut first, end);
                    });
                }
            }
        }
        for (at, other) in self.things.iter().enumerate() {
            if at != which && ray.meets(&self.starts[at].reached_by(&around)) {
                let (shape, margin) = other.make.shape.solid();
                let end = cast_convex(&cast, &shape, margin, &other.place, 0.0, first);
                offer(&mut first, end);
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
            yard.advance(ms);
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
