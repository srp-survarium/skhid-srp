//! Patch 569: the trees of the past that a game keeps itself (docs/PLAN-RUST-ENGINE.md, part A6): a player's tree is copied
//! for a world, and a world's tree becomes the player's again and finds whose it is.

#![forbid(unsafe_code)]

use crate::vostok::Context;
use crate::vostok::lexeme_world;

pub fn on_copy(ctx: &mut Context<'_>) {
    lexeme_world::copy(ctx);
}

pub fn on_restore(ctx: &mut Context<'_>) {
    lexeme_world::restore(ctx);
}

pub fn on_bind(ctx: &mut Context<'_>) {
    lexeme_world::bind(ctx);
}
