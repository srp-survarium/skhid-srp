//! Patch 566: a player is given another mix, and what plays goes over to it (docs/PLAN-RUST-ENGINE.md, part A5b), by the
//! rules of `crates/animation/src/transition.rs`.

#![forbid(unsafe_code)]

use crate::vostok::Context;
use crate::vostok::lexemes::target;

pub fn on_set(ctx: &mut Context<'_>) {
    target::set(ctx);
}

pub fn on_set_at(ctx: &mut Context<'_>) {
    target::set_at(ctx);
}
