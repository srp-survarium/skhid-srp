//! Patch 575: the track a map's object goes along, by the rules of `crates/animation`.

#![forbid(unsafe_code)]

use crate::vostok::{Context, tracks};

pub fn on_made(ctx: &mut Context<'_>) {
    tracks::made(ctx);
}

/// The game makes six curves without a key here. Ours come with the config.
pub fn on_empty(_ctx: &mut Context<'_>) {}

pub fn on_load(ctx: &mut Context<'_>) {
    tracks::load(ctx);
}

pub fn on_starts(ctx: &mut Context<'_>) {
    tracks::starts(ctx);
}

pub fn on_ends(ctx: &mut Context<'_>) {
    tracks::ends(ctx);
}

pub fn on_at(ctx: &mut Context<'_>) {
    tracks::at(ctx);
}

pub fn on_gone(ctx: &mut Context<'_>) {
    tracks::gone(ctx);
}
