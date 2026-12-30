//! Patch 498: grenades are Rust (docs/PLAN-RUST-ENGINE.md, part 2l): the pin, the throw, the fuse, a touch that sets one off,
//! what its blast does, and its place in a saved world.

#![forbid(unsafe_code)]

use crate::vostok::{Context, grenades};

/// Its key.
pub fn on_press(ctx: &mut Context<'_>) {
    grenades::press(ctx);
}

/// Its pin goes out.
pub fn on_arm(ctx: &mut Context<'_>) {
    grenades::arm(ctx);
}

/// Its clock stops,
pub fn on_disarm(ctx: &mut Context<'_>) {
    grenades::disarm(ctx);
}

/// and it went off.
pub fn on_spent(ctx: &mut Context<'_>) {
    grenades::spend(ctx);
}

/// It leaves the hand,
pub fn on_fly(ctx: &mut Context<'_>) {
    grenades::fly(ctx);
}

/// and is out of the air again.
pub fn on_land(ctx: &mut Context<'_>) {
    grenades::land(ctx);
}

/// A tick from its pin to its blast.
pub fn on_tick(ctx: &mut Context<'_>) {
    grenades::tick(ctx);
}

/// It touches something,
pub fn on_touch(ctx: &mut Context<'_>) {
    grenades::touch(ctx);
}

/// and goes off by that.
pub fn on_touch_over(ctx: &mut Context<'_>) {
    grenades::touch_is_over(ctx);
}

/// Whom its blast hurts.
pub fn on_blast(ctx: &mut Context<'_>) {
    grenades::explode(ctx);
}

/// Where the hand has one.
pub fn on_held(ctx: &mut Context<'_>) {
    grenades::hold(ctx);
}

/// A set comes into a world.
pub fn on_world(ctx: &mut Context<'_>) {
    grenades::come(ctx);
}

/// Who had it died.
pub fn on_holder_died(ctx: &mut Context<'_>) {
    grenades::lose_holder(ctx);
}

/// It is as it was made.
pub fn on_clear(ctx: &mut Context<'_>) {
    grenades::clear(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    grenades::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    grenades::load(ctx);
}
