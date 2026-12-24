//! Patch 476: what is in the physics world is kept by `crates/physics` (docs/PLAN-RUST-ENGINE.md, part 1f), in place of
//! Bullet's collision and dynamics worlds: their sweep of the axes, their pairs, their two trees of boxes and their lists.
//! What a question finds comes in the order it joined.

#![forbid(unsafe_code)]

use crate::vostok::contents::{self, Sensor, moved_at};
use crate::vostok::controller::SteppedController;
use crate::vostok::physics_world::TickedWorld;
use crate::vostok::shapes::{QueriedObject, QueriedWorld};
use crate::vostok::{Context, Flow, NoExit};

pub fn on_make(world: &mut TickedWorld<'_>) {
    world.make();
}

pub fn on_unmake(world: &mut TickedWorld<'_>) {
    world.unmake();
}

/// Something came: the world reaches at least as far as what stays in it.
pub fn on_bounds(ctx: &mut Context<'_>) {
    contents::bounds(ctx);
}

/// Of the group and the mask the game reads the low halves.
pub fn on_put_in(
    world: &mut QueriedWorld<'_>,
    object: &mut QueriedObject<'_>,
    group: u32,
    mask: u32,
) {
    world.put_in(object, group as u16, mask as u16);
}

pub fn on_take_out(world: &mut QueriedWorld<'_>, object: &mut QueriedObject<'_>) {
    world.take_out(object);
}

pub fn on_put_in_walker(
    world: &mut QueriedWorld<'_>,
    walker: &mut SteppedController<'_>,
) {
    world.put_in_walker(walker);
}

pub fn on_take_out_walker(
    world: &mut QueriedWorld<'_>,
    walker: &mut SteppedController<'_>,
) {
    world.take_out_walker(walker);
}

/// Something was put in or moved.
pub fn on_update_box(world: &mut TickedWorld<'_>, object: &mut QueriedObject<'_>) {
    world.update_box(object);
}

/// A controller was put in its place.
pub fn on_moved(ctx: &mut Context<'_>) {
    let (mut world, object) = moved_at(ctx);
    world.moved(&object);
}

/// Something leaves, and what lay on it is to fall.
pub fn on_wake_around(world: &mut TickedWorld<'_>, object: &mut QueriedObject<'_>) {
    world.wake_around(object);
}

pub fn on_count(world: &mut TickedWorld<'_>) -> u32 {
    world.count_triangles()
}

/// An anomaly, a trap or a mode's zone asks who is in it.
pub fn on_sensor_asks(ctx: &mut Context<'_>) -> Flow<NoExit> {
    Sensor::asking(ctx).look();
    Flow::Continue
}

/// It asks after a world was loaded.
pub fn on_sensor_asks_anew(ctx: &mut Context<'_>) {
    let found = Sensor::asking_anew(ctx).look();
    Sensor::counted(ctx, found);
}
