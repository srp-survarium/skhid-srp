//! Patch 499: booby traps are Rust (docs/PLAN-RUST-ENGINE.md, part 2l): where one may stand and its laying, whom it takes, its
//! disarming by hand and by a hit, its blast, and its place in a saved world. A gun's stock disarms one as a bullet does (the
//! owner, 2026-11-15; docs/notes/trap-stock-hit.md, patch 151 before).

#![forbid(unsafe_code)]

use crate::vostok::{Context, trap};

/// The key a set is on.
pub fn on_press(ctx: &mut Context<'_>) {
    trap::press(ctx);
}

/// Where one of it would stand.
pub fn on_spot(ctx: &mut Context<'_>) {
    trap::show(ctx);
}

/// It is laid.
pub fn on_laid(ctx: &mut Context<'_>) {
    trap::lay(ctx);
}

/// A step of the world while it lies.
pub fn on_tick(ctx: &mut Context<'_>) {
    trap::tick(ctx);
}

/// Who steps into it.
pub fn on_entered(ctx: &mut Context<'_>) {
    trap::enter(ctx);
}

/// A tick of its disarming,
pub fn on_use(ctx: &mut Context<'_>) {
    trap::disarm(ctx);
}

/// who can do that,
pub fn on_can_use(ctx: &mut Context<'_>) {
    trap::can_use(ctx);
}

/// and what the game tells them.
pub fn on_use_info(ctx: &mut Context<'_>) {
    trap::use_info(ctx);
}

/// A bullet or a gun's stock hits it,
pub fn on_hit(ctx: &mut Context<'_>) {
    trap::hit(ctx);
}

/// or a blast.
pub fn on_struck(ctx: &mut Context<'_>) {
    trap::strike(ctx);
}

/// It goes off.
pub fn on_explode(ctx: &mut Context<'_>) {
    trap::explode(ctx);
}

/// A set comes into a world.
pub fn on_world(ctx: &mut Context<'_>) {
    trap::come(ctx);
}

/// One is as it was made,
pub fn on_clear(ctx: &mut Context<'_>) {
    trap::clear(ctx);
}

/// or all of a set.
pub fn on_clear_set(ctx: &mut Context<'_>) {
    trap::clear_set(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    trap::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    trap::load(ctx);
}

/// All of a loaded world is there.
pub fn on_resolve(ctx: &mut Context<'_>) {
    trap::resolve(ctx);
}
