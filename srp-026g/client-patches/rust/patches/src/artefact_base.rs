//! Patch 502: what every artefact does alike is Rust (docs/PLAN-RUST-ENGINE.md, part 2i): it grows in a container, is taken
//! and given back, is pressed with the others of its kind, cools down, and has its place in a saved world. What a kind
//! gives is the kind's own.

#![forbid(unsafe_code)]

use crate::vostok::{Context, artefact_base};

pub fn on_tick(ctx: &mut Context<'_>) {
    artefact_base::tick(ctx);
}

pub fn on_press(ctx: &mut Context<'_>) {
    artefact_base::press(ctx);
}

pub fn on_taken(ctx: &mut Context<'_>) {
    artefact_base::taken(ctx);
}

pub fn on_removed(ctx: &mut Context<'_>) {
    artefact_base::removed(ctx);
}

pub fn on_grow(ctx: &mut Context<'_>) {
    artefact_base::grow(ctx);
}

pub fn on_effect_time(ctx: &mut Context<'_>) {
    artefact_base::effect_time(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    artefact_base::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    artefact_base::load(ctx);
}

pub fn on_shown(ctx: &mut Context<'_>) {
    artefact_base::shown(ctx);
}

/// A world takes one in: the Spring,
pub fn on_join_spring(ctx: &mut Context<'_>) {
    artefact_base::join_spring(ctx);
}

/// the Lifebone,
pub fn on_join_lifebone(ctx: &mut Context<'_>) {
    artefact_base::join_lifebone(ctx);
}

/// the Onyx,
pub fn on_join_onyx(ctx: &mut Context<'_>) {
    artefact_base::join_onyx(ctx);
}

/// the Rattle and the Sponge.
pub fn on_join_rattle(ctx: &mut Context<'_>) {
    artefact_base::join_rattle(ctx);
}
