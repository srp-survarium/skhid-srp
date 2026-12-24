//! The batteries in a step's physics world, and the boxes by which its rays find them (patch 604).

use super::context::Context;
use super::hook::Thread;
use super::world::read;
use crate::raw;

/// The groups of a battery's body, no other body's (docs/notes/collision_world.md 3).
const BATTERY: u16 = 0xA18;

/// A step in which bullets move, before the first of them does.
pub struct Flight<'t> {
    physics: raw::BulletPhysicsWorld,
    _thread: &'t Thread,
}

impl<'t> Flight<'t> {
    /// At `bullet_manager.tick`. None if no bullet moves in the step: they do on the 50 ms grid alone.
    pub fn at(ctx: &'t Context<'_>) -> Option<Flight<'t>> {
        use raw::site::bullet_manager_tick as site;
        // SAFETY: the tick's live manager and its argument on the stack; the manager's vector of
        // bullets and its physics world live with it.
        unsafe {
            let manager = site::manager(ctx)?;
            let flying = manager.bullets_begin().zip(manager.bullets_end()).is_some_and(|(begin, end)| begin != end);
            let moves = read(site::frame(ctx)?.on_grid()) != 0 && flying;
            moves.then_some(Flight { physics: manager.physics()?, _thread: ctx.thread() })
        }
    }

    /// The batteries that lie or fall in the world.
    pub fn batteries(&self) -> impl Iterator<Item = Battery<'_>> {
        // SAFETY: the physics world's own Bullet world, alive with it, and its array of the bodies that
        // are not static: `count` pointers from `bodies`.
        let (bodies, count) = unsafe {
            match self.physics.collision_world() {
                Some(world) => (world.bodies(), read(world.body_count()) as usize),
                None => (None, 0),
            }
        };
        bodies.into_iter().flat_map(move |bodies| {
            (0..count).filter_map(move |at| {
                // SAFETY: `at` is under the array's count; a body in the world is alive and has its
                // broadphase proxy.
                unsafe {
                    let body = bodies.at(at).body()?;
                    (read(body.broadphase()?.group()) == BATTERY).then_some(Battery { body, flight: self })
                }
            })
        })
    }
}

/// A battery's body in the world of a flight.
pub struct Battery<'f> {
    body: raw::BtRigidBody,
    flight: &'f Flight<'f>,
}

impl Battery<'_> {
    /// Its box is where it is, as the battery's own tick does it later in the step (0x301140's call of
    /// the world's vtable +20h).
    pub fn follow(&self) {
        // SAFETY: a live body of the flight's live physics world, on the simulation's thread. The call
        // changes the body's node in the tree and drops its pairs, never the array of bodies.
        unsafe { raw::engine_physics_update(Some(self.flight.physics), Some(self.body)) }
    }
}
