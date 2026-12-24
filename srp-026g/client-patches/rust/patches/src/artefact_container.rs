//! Patch 504: a container of an anomaly is Rust (docs/PLAN-RUST-ENGINE.md, part 2i): who can search it, how long that takes,
//! and whose the artefact in it is then. Its anomaly (patch 512) puts one in it and saves it.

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
