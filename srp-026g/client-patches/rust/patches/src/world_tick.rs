//! Patch 474: a tick of the physics world, by `crates/physics` in place of Bullet's dynamics world
//! (docs/PLAN-RUST-ENGINE.md, part 1d): bullet_physics_world::tick 0x75550 whole. What is thrown or dropped flies and
//! lies (`physics::thrown`), every player and bot takes their step (patch 473), two enemies who walked into each other
//! go back, and who asked for a thing's contacts is told of them.

#![forbid(unsafe_code)]

use engine_math::Vec3;
use physics::cast::{Cast, Sweep, compose};
use physics::controller::in_each_other;
use physics::pair_detector::{self, Transform, WorldShape};
use physics::ray::ConvexShape;
use physics::thrown::{self, Met as Touched, Reach, Scene, Standing, Thing, Touch};

use crate::convex_cast;
use crate::vostok::OrigTickPhysicsForWorldTickOnTick as Original;
use crate::vostok::convex_cast::TakesSweep;
use crate::vostok::physics_world::{Moving, Other, TickedWorld, seconds};
use crate::vostok::shapes::{Candidate, Child, Met, QueriedObject, QueriedWorld, Shape, Spot};

/// The match asks its physics world for a tick of `elapsed` milliseconds.
pub fn on_tick(_original: &Original, world: &mut TickedWorld<'_>, elapsed: u32, value: u32) {
    world.note(value);
    let walkers = world.walkers();
    let mut things = Things { world, everything: world.everything() };
    thrown::step(&mut things, elapsed);
    let dt = seconds(elapsed);
    if dt > 0.0 {
        for walker in walkers.iter() {
            walker.step(world, dt);
        }
    }
    for (at, one) in walkers.iter().enumerate() {
        for other in walkers.iter().skip(at + 1) {
            let met = !one.is_with(other)
                && in_each_other(one.feet(), other.feet())
                && !in_each_other(one.stood(), other.stood());
            if met {
                one.put_back();
                other.put_back();
            }
        }
    }
    things.tell_of_contacts();
}

/// What is thrown or dropped in a world.
struct Things<'a, 't> {
    world: &'a TickedWorld<'t>,
    everything: QueriedWorld<'t>,
}

impl Things<'_, '_> {
    fn tell_of_contacts(&self) {
        // a listener may take a thing out of the world: the count is asked again for each
        let mut which = 0;
        while which < self.count() {
            let thing = self.world.moving(which);
            if self.world.is_listened_to(&thing)
                && let Some(Touch { met, at, normal }) = thrown::touch(self, which)
            {
                let other = match met {
                    Touched::Standing(met) => Other::Standing(met),
                    Touched::Thing(other) => Other::Moving(self.world.moving(other)),
                };
                self.world.tell(&thing, &other, at, -normal);
            }
            which += 1;
        }
    }
}

impl<'t> Scene for Things<'_, 't> {
    type Stands = Met<'t>;

    fn count(&self) -> usize {
        self.world.moving_count()
    }

    fn body(&self, which: usize) -> Option<Thing> {
        self.world.moving(which).read()
    }

    fn put(&mut self, which: usize, body: &Thing) {
        self.world.moving(which).write(body);
    }

    fn touch_each_other(&self, one: usize, other: usize) -> bool {
        self.world.moving(one).is_stopped_by_moving(&self.world.moving(other))
    }

    fn standing(&self, which: usize, within: &Reach, mut visit: impl FnMut(&Standing<Met<'t>>)) {
        let thing = self.world.moving(which);
        let near = within.in_world();
        self.everything.walk(|bounds| near.meets(bounds), |found| {
            let object = found.object();
            if object.stands() && thing.is_stopped_by(found) {
                let around = Around { object: &object, friction: object.friction() };
                around.stand(&object.shape(), &object.place(), None, within, &mut visit);
            }
        });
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
        let way = convex_cast::Way { cast, around: ConvexShape::Sphere { margin: ball }, from: *from, to: *to };
        let mut ball = Ball { thing: self.world.moving(which), takes, first: None };
        way.through(&self.everything, &mut ball);
        ball.first
    }
}

/// An object a thing is near.
struct Around<'a, 't> {
    object: &'a QueriedObject<'t>,
    friction: f32,
}

impl<'t> Around<'_, 't> {
    /// Goes through the parts of a shape within reach: the whole object's, or a compound's `child`.
    fn stand(
        &self,
        shape: &Shape<'t>,
        place: &Transform,
        child: Option<Child<'t>>,
        within: &Reach,
        visit: &mut impl FnMut(&Standing<Met<'t>>),
    ) {
        let mut part = |shape: WorldShape, margin: f32, triangle: Option<(u32, u32)>| {
            let met = self.object.met(&Spot { child, triangle });
            visit(&Standing { shape, margin, place: *place, friction: self.friction, met });
        };
        match shape {
            Shape::Primitive(primitive) => {
                let side = primitive.side();
                part(side.shape, side.margin, None);
            }
            Shape::Mesh(mesh) => mesh.within(&within.in_mesh(place, mesh.margin()), |of, triangle| {
                part(mesh.triangle(of, triangle).into(), mesh.margin(), Some((of, triangle)));
            }),
            Shape::Compound(compound) => {
                let seen = within.in_compound(place);
                compound.walk(|bounds| seen.meets(bounds), |child| {
                    self.stand(&child.shape(), &compose(place, &child.place), Some(child), within, visit);
                });
            }
        }
    }
}

/// The ball swept along a thing's way (btClosestNotMeConvexResultCallback, 0x9C6B0 and 0x9C740).
struct Ball<'t, F> {
    thing: Moving<'t>,
    takes: F,
    first: Option<f32>,
}

impl<'t, F: Fn(Vec3) -> bool> TakesSweep<'t> for Ball<'t, F> {
    fn closest(&self) -> f32 {
        self.first.unwrap_or(1.0)
    }

    fn wants(&self, found: &Candidate<'t>) -> bool {
        self.thing.is_stopped_by(found)
    }

    fn add(
        &mut self,
        _: &mut QueriedObject<'t>,
        _: &Spot<'t>,
        normal: pair_detector::Vec3,
        _: pair_detector::Vec3,
        fraction: f32,
    ) {
        if (self.takes)(Vec3::from_array(normal)) {
            self.first = Some(fraction);
        }
    }
}
