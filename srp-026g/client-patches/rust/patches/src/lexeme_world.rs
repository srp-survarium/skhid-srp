//! Patch 568: a player's tree of lexemes goes into a world and comes out of it (docs/PLAN-RUST-ENGINE.md, part A6): to its
//! bytes and from them, by the one description of them in `crates/world-frame`.

#![forbid(unsafe_code)]

use crate::vostok::Context;
use crate::vostok::lexeme_world;

pub fn on_save(ctx: &mut Context<'_>) {
    lexeme_world::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    lexeme_world::load(ctx);
}
