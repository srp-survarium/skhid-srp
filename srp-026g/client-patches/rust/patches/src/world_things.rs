//! Patch 477: the shapes, bodies and sensors of the physics world are made, changed and ended by `crates/physics`
//! (docs/PLAN-RUST-ENGINE.md, part 1g), in place of Bullet's constructors and what those call. The objects stay where the
//! game's own code looks for them, with every number it reads; what only Bullet read is ours or gone.

#![forbid(unsafe_code)]

use crate::vostok::shapes::{QueriedPoint, QueriedShape};
use crate::vostok::{Context, bodies, making};

pub fn on_make_box(ctx: &mut Context<'_>) {
    making::make_box(ctx);
}

pub fn on_make_cylinder(ctx: &mut Context<'_>) {
    making::make_cylinder(ctx);
}

pub fn on_make_capsule(ctx: &mut Context<'_>) {
    making::make_capsule(ctx);
}

pub fn on_cylinder_radius(cylinder: &mut QueriedShape<'_>) -> f32 {
    cylinder.radius()
}

pub fn on_scale_shape(shape: &mut QueriedShape<'_>, scaling: &mut QueriedPoint<'_>) {
    shape.scale(scaling.read());
}

pub fn on_scale_ball(ball: &mut QueriedShape<'_>, scaling: &mut QueriedPoint<'_>) {
    ball.scale(scaling.read());
}

/// The game frees a shape's memory itself, and there is nothing else to one that is not a compound or a mesh.
pub fn on_end_convex(_shape: &mut QueriedShape<'_>, _flags: u32) {}

pub fn on_end_box(_shape: &mut QueriedShape<'_>, _flags: u32) {}

pub fn on_make_compound(ctx: &mut Context<'_>) {
    making::make_compound(ctx);
}

pub fn on_add_child(ctx: &mut Context<'_>) {
    making::add_child(ctx);
}

pub fn on_move_child(ctx: &mut Context<'_>) {
    making::move_child(ctx);
}

pub fn on_remove_child(ctx: &mut Context<'_>) {
    making::remove_child(ctx);
}

pub fn on_scale_compound(compound: &mut QueriedShape<'_>, scaling: &mut QueriedPoint<'_>) {
    compound.scale(scaling.read());
}

pub fn on_end_compound(compound: &mut QueriedShape<'_>, _flags: u32) {
    making::end_compound(compound);
}

pub fn on_make_mesh(ctx: &mut Context<'_>) {
    making::make_mesh(ctx);
}

pub fn on_make_mesh_tree(ctx: &mut Context<'_>) {
    making::make_mesh_tree(ctx);
}

pub fn on_end_mesh(ctx: &mut Context<'_>) {
    making::end_mesh(ctx);
}

pub fn on_weigh_shape(ctx: &mut Context<'_>) {
    bodies::weigh(ctx);
}

pub fn on_weigh_compound(compound: &mut QueriedShape<'_>, mass: f32, inertia: &mut QueriedPoint<'_>) {
    inertia.write(compound.inertia(mass));
}

pub fn on_make_object(ctx: &mut Context<'_>) {
    bodies::make_object(ctx);
}

pub fn on_make_body(ctx: &mut Context<'_>) {
    bodies::make_body(ctx);
}

pub fn on_body_turned(ctx: &mut Context<'_>) {
    bodies::turned(ctx);
}

pub fn on_spin_body(ctx: &mut Context<'_>) {
    bodies::spin(ctx);
}

pub fn on_push_body(ctx: &mut Context<'_>) {
    bodies::push(ctx);
}

/// No constraint array. Leave the allocation to the deleting destructor. Bodies made at 0x71550 and 0x357242
/// are aligned by [0xA7AAF0]. Only its paired free [0xA7AAF4] recovers the original block from the header.
pub fn on_end_body(_ctx: &mut Context<'_>) {}

pub fn on_make_sensor(ctx: &mut Context<'_>) {
    bodies::make_sensor(ctx);
}

/// Our sensor borrows its results and has no pair cache. The same allocation rule as a body's applies.
pub fn on_end_sensor(_ctx: &mut Context<'_>) {}
