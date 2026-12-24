//! Patch 476: what is in the physics world is kept by `crates/physics` (docs/PLAN-RUST-ENGINE.md, part 1f), in place of
//! Bullet's collision and dynamics worlds: their sweep of the axes, their pairs, their two trees of boxes and their lists.
//! What a question finds comes in the order it joined.

#![forbid(unsafe_code)]

use crate::vostok::contents::{Sensor, moved_at};
use crate::vostok::controller::SteppedController;
use crate::vostok::physics_world::TickedWorld;
use crate::vostok::shapes::{QueriedObject, QueriedWorld};
use crate::vostok::{
    Context, Flow, NoExit, OrigCountTrianglesForWorldContentsOnCount as OriginalCount,
    OrigMakePhysicsForWorldContentsOnMake as OriginalMake, OrigPutInForWorldContentsOnPutIn as OriginalPutIn,
    OrigPutInWalkerForWorldContentsOnPutInWalker as OriginalPutInWalker,
    OrigTakeOutForWorldContentsOnTakeOut as OriginalTakeOut,
    OrigTakeOutWalkerForWorldContentsOnTakeOutWalker as OriginalTakeOutWalker,
    OrigUnmakePhysicsForWorldContentsOnUnmake as OriginalUnmake,
    OrigUpdateBoxForWorldContentsOnUpdateBox as OriginalUpdateBox,
    OrigWakeAroundForWorldContentsOnWakeAround as OriginalWakeAround, WorldContentsOnMovedExit,
    WorldContentsOnSensorAsksAnewExit,
};

pub fn on_make(_original: &OriginalMake, world: &mut TickedWorld<'_>) {
    world.make();
}

pub fn on_unmake(_original: &OriginalUnmake, world: &mut TickedWorld<'_>) {
    world.unmake();
}

/// Of the group and the mask the game reads the low halves.
pub fn on_put_in(
    _original: &OriginalPutIn,
    world: &mut QueriedWorld<'_>,
    object: &mut QueriedObject<'_>,
    group: u32,
    mask: u32,
) {
    world.put_in(object, group as u16, mask as u16);
}

pub fn on_take_out(_original: &OriginalTakeOut, world: &mut QueriedWorld<'_>, object: &mut QueriedObject<'_>) {
    world.take_out(object);
}

pub fn on_put_in_walker(
    _original: &OriginalPutInWalker,
    world: &mut QueriedWorld<'_>,
    walker: &mut SteppedController<'_>,
) {
    world.put_in_walker(walker);
}

pub fn on_take_out_walker(
    _original: &OriginalTakeOutWalker,
    world: &mut QueriedWorld<'_>,
    walker: &mut SteppedController<'_>,
) {
    world.take_out_walker(walker);
}

/// Something was put in or moved.
pub fn on_update_box(_original: &OriginalUpdateBox, world: &mut TickedWorld<'_>, object: &mut QueriedObject<'_>) {
    world.update_box(object);
}

/// A controller was put in its place.
pub fn on_moved(ctx: &mut Context<'_>) -> Flow<WorldContentsOnMovedExit> {
    let (mut world, object) = moved_at(ctx);
    world.moved(&object);
    Flow::Exit(WorldContentsOnMovedExit::Done)
}

/// Something leaves, and what lay on it is to fall.
pub fn on_wake_around(_original: &OriginalWakeAround, world: &mut TickedWorld<'_>, object: &mut QueriedObject<'_>) {
    world.wake_around(object);
}

pub fn on_count(_original: &OriginalCount, world: &mut TickedWorld<'_>) -> u32 {
    world.count_triangles()
}

/// An anomaly, a trap or a mode's zone asks who is in it.
pub fn on_sensor_asks(ctx: &mut Context<'_>) -> Flow<NoExit> {
    Sensor::asking(ctx).look();
    Flow::Continue
}

/// It asks after a world was loaded.
pub fn on_sensor_asks_anew(ctx: &mut Context<'_>) -> Flow<WorldContentsOnSensorAsksAnewExit> {
    let found = Sensor::asking_anew(ctx).look();
    Sensor::counted(ctx, found);
    Flow::Exit(WorldContentsOnSensorAsksAnewExit::Counted)
}
