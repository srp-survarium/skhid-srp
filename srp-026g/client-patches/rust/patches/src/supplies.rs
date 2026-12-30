//! Patch 517: what a player carries is Rust (docs/PLAN-RUST-ENGINE.md, part 2o): the items in the slots of a kit, what
//! comes into them of what the player owns and what goes back, their keys, their weight, and what a world saves of them.

#![forbid(unsafe_code)]

use crate::vostok::{Context, supplies};

/// Whose it is from now on,
pub fn on_give(ctx: &mut Context<'_>) {
    supplies::give(ctx);
}

/// and the world that it is in.
pub fn on_join(ctx: &mut Context<'_>) {
    supplies::join(ctx);
}

/// An item comes into a slot,
pub fn on_set(ctx: &mut Context<'_>) {
    supplies::set(ctx);
}

/// and goes out of it.
pub fn on_remove(ctx: &mut Context<'_>) {
    supplies::remove(ctx);
}

/// An artefact is put on.
pub fn on_take_artefact(ctx: &mut Context<'_>) {
    supplies::take_artefact(ctx);
}

/// What all of it weighs.
pub fn on_weigh(ctx: &mut Context<'_>) {
    supplies::weigh(ctx);
}

/// The key of a slot.
pub fn on_press(ctx: &mut Context<'_>) {
    supplies::press(ctx);
}

/// The slot of one of the keys at hand,
pub fn on_at_hand(ctx: &mut Context<'_>) {
    supplies::at_hand(ctx);
}

/// and of what is thrown.
pub fn on_to_throw(ctx: &mut Context<'_>) {
    supplies::to_throw(ctx);
}

/// The battery goes out of the hands.
pub fn on_put_down(ctx: &mut Context<'_>) {
    supplies::put_down(ctx);
}

/// Its player dies.
pub fn on_holder_dies(ctx: &mut Context<'_>) {
    supplies::holder_dies(ctx);
}

/// A round begins again.
pub fn on_reset(ctx: &mut Context<'_>) {
    supplies::reset(ctx);
}

/// They come into the world with a kit,
pub fn on_fill_kit(ctx: &mut Context<'_>) {
    supplies::fill_kit(ctx);
}

/// and leave it.
pub fn on_empty_kit(ctx: &mut Context<'_>) {
    supplies::empty_kit(ctx);
}

/// A world saves it
pub fn on_save(ctx: &mut Context<'_>) {
    supplies::save(ctx);
}

/// and has it.
pub fn on_load(ctx: &mut Context<'_>) {
    supplies::load(ctx);
}
