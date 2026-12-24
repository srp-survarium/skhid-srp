//! Patch 504: a container of an anomaly is Rust (docs/PLAN-RUST-ENGINE.md, part 2i): who can search it, how long that takes,
//! whose the artefact in it is then, and its place in a saved world.

#![forbid(unsafe_code)]

use crate::vostok::{Context, artefact_container};

pub fn on_can_use(ctx: &mut Context<'_>) {
    artefact_container::can_use(ctx);
}

pub fn on_use_info(ctx: &mut Context<'_>) {
    artefact_container::use_info(ctx);
}

pub fn on_update_use(ctx: &mut Context<'_>) {
    artefact_container::update_use(ctx);
}

pub fn on_set_artefact(ctx: &mut Context<'_>) {
    artefact_container::set_artefact(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    artefact_container::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    artefact_container::load(ctx);
}
