//! The parts of a map that a mission switches (docs/notes/door_body.md): static bodies that come into the physics
//! world with the map, the same in every game, and stay there. A part answers to everything that meets it, or to
//! nothing. Its bodies are found by the box round them, until the caller has as many as it asks for; what a part is
//! and when it answers is the caller's.
//!
//! [`MapParts::set`] is one operation of three, none of which holds without the others: the bodies' groups and masks,
//! every controller's kept sweeps, and the pairs of every body that moves. It acts when a body does not answer as it
//! is to, so a load, a rollback and a game that comes in late need no case of their own. Call it in the step, before
//! walkers and bullets move.

use super::artefact_hunt::HuntWorld;
use super::collection::BoundedVec;
use super::world::{PhysicsWorld, read};
use crate::raw;

/// The box round a body of a part, in the game's frame, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footprint {
    pub middle: [f32; 3],
    pub size: [f32; 3],
}

impl Footprint {
    /// How far a body's box may be from this one, in its middle and in each of its sizes: the broadphase holds it a
    /// little larger than the shape.
    const NEAR_M: f32 = 0.12;

    /// How far a body's box is from this one: the most by which its middle or a size differs; none if that is too far
    /// for it to be this one.
    fn apart(&self, middle: [f32; 3], size: [f32; 3]) -> Option<f32> {
        let ours = self.middle.iter().chain(&self.size);
        let most = ours.zip(middle.iter().chain(&size)).fold(0.0_f32, |most, (one, other)| most.max((one - other).abs()));
        (most <= Self::NEAR_M).then_some(most)
    }
}

/// A body of a part: the object by its address, which is only ever compared, and its groups and mask as the map put it
/// in.
#[derive(Clone, Copy)]
struct Body {
    object: u32,
    part: u8,
    group: u16,
    mask: u16,
}

/// The most bodies the parts of a map have: two for each of five poses of two leaves of sixteen doors.
const MOST: usize = 320;

/// Where nothing is (metres): a body's box is put there and back to have its pairs made anew.
const FAR_M: f32 = 1e4;

/// The bodies of a map's parts in the world that is played.
pub struct MapParts {
    bodies: BoundedVec<Body, MOST>,
}

impl Default for MapParts {
    fn default() -> MapParts {
        MapParts::new()
    }
}

impl MapParts {
    pub const fn new() -> MapParts {
        MapParts { bodies: BoundedVec::new() }
    }

    /// Finds the static bodies of `physics` whose box is one of `footprints`, each with its part's number, and keeps
    /// them beside those found before. Returns how many it has. A body's groups are taken as they are when it is first
    /// found: nothing may have switched it before.
    pub fn find<const N: usize>(&mut self, physics: &PhysicsWorld<'_>, footprints: &BoundedVec<(u8, Footprint), N>) -> usize {
        physics.for_each_object(|object| {
            // a body that is already kept may be switched off by now: its groups are not read again
            if self.bodies.iter().any(|body| body.object == object.raw().address()) {
                return;
            }
            let (middle, size) = (object.aabb.centre().coordinates(), object.aabb.size());
            // the poses of a leaf lie close: the nearest is the one
            let nearest = footprints
                .iter()
                .filter_map(|&(part, footprint)| Some((footprint.apart(middle, size)?, part)))
                .min_by(|(one, _), (other, _)| one.total_cmp(other));
            let Some((_, part)) = nearest else { return };
            let raw = object.raw();
            // SAFETY: an object of the live world, in its broadphase (for_each_object's).
            unsafe {
                if read(raw.flags()) & STATIC_OBJECT == 0 {
                    return;
                }
                let Some(handle) = raw.broadphase() else { return };
                let body = Body { object: raw.address(), part, group: read(handle.group()), mask: read(handle.mask()) };
                // a map of more is refused by the count its caller expects
                let _ = self.bodies.push(body);
            }
        });
        self.bodies.len()
    }

    /// Makes each part answer to what meets it, or to nothing, as `answers` says by its number.
    pub fn set(&self, world: &HuntWorld<'_>, physics: &PhysicsWorld<'_>, answers: impl Fn(u8) -> bool) {
        let mut moved = false;
        physics.for_each_object(|object| {
            let raw = object.raw();
            let Some(body) = self.bodies.iter().find(|body| body.object == raw.address()) else { return };
            let (group, mask) = if answers(body.part) { (body.group, body.mask) } else { (0, 0) };
            // SAFETY: an object of the live world and its broadphase handle, on the simulation's thread, outside
            // the walkers' and bullets' steps: the next of them asks these words anew.
            unsafe {
                let Some(handle) = raw.broadphase() else { return };
                if (read(handle.group()), read(handle.mask())) != (group, mask) {
                    handle.group().write(group);
                    handle.mask().write(mask);
                    moved = true;
                }
            }
        });
        if moved {
            forget_sweeps(world);
            pair_anew(physics);
        }
    }
}

/// m_collisionFlags' CF_STATIC_OBJECT.
const STATIC_OBJECT: u32 = 1;

/// Every controller's kept sweeps go, of every place's every kit: they tell of the world as it was, a man who comes
/// back asks them again, and nothing else throws them away.
fn forget_sweeps(world: &HuntWorld<'_>) {
    let core = world.core();
    // SAFETY: the live core's places vector, bounded by its end; each place's three kit players are kept when its
    // player leaves; a controller's caches are its own, and its step is not running.
    unsafe {
        let Some((first, end)) = core.places().zip(core.places_end()) else { return };
        for place in 0..end.index_from(first).unwrap_or(0) {
            let entry = first.at(place);
            let kits = [entry.kit0(), entry.kit1(), entry.kit2()];
            for controller in kits.into_iter().flatten().filter_map(|player| player.controller()?.controller()) {
                let caches = [
                    controller.sweep_cache_1(),
                    controller.sweep_cache_2(),
                    controller.sweep_cache_3(),
                    controller.sweep_cache_4(),
                    controller.sweep_cache_5(),
                    controller.sweep_cache_6(),
                    controller.sweep_cache_7(),
                    controller.sweep_cache_8(),
                    controller.sweep_cache_9(),
                ];
                for cache in caches {
                    // each cache is its head and then its tail
                    cache.cast::<[u32; 2]>().write([0, 0]);
                }
            }
        }
    }
}

/// The pairs of every body that moves are made as in a game where it comes in now: its box put far away, which drops
/// them, then where it is, which asks the groups again.
fn pair_anew(physics: &PhysicsWorld<'_>) {
    let world = physics.raw();
    let far = [FAR_M; 4];
    // SAFETY: the live physics world, its broadphase, dispatcher and array of the bodies that are not static,
    // `count` pointers from `bodies`; a body in the world is alive and has its handle. The calls change the handle's
    // box, the tree's node and the pairs, never the array.
    unsafe {
        let Some(((collision, broadphase), dispatcher)) =
            world.collision_world().zip(world.broadphase()).zip(world.dispatcher())
        else {
            return;
        };
        let Some(bodies) = collision.bodies() else { return };
        for at in 0..read(collision.body_count()) as usize {
            let Some(body) = bodies.at(at).body() else { continue };
            let Some(handle) = body.broadphase() else { continue };
            raw::engine_broadphase_set_box(Some(broadphase), Some(handle), far.as_ptr(), far.as_ptr(), Some(dispatcher));
            raw::engine_physics_update(Some(world), Some(body));
        }
    }
}
