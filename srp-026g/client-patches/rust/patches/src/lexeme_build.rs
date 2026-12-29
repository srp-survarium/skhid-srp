//! Patch 564: what game code says is to play becomes a tree (docs/PLAN-RUST-ENGINE.md, part A5), by the rules of
//! `crates/animation`.

#![forbid(unsafe_code)]

use crate::vostok::Context;
use crate::vostok::lexeme_build;

pub fn on_convert(ctx: &mut Context<'_>) {
    lexeme_build::convert(ctx);
}

pub fn on_lay_out(ctx: &mut Context<'_>) {
    lexeme_build::lay_out(ctx);
}

pub fn on_release(ctx: &mut Context<'_>) {
    lexeme_build::release(ctx);
}
