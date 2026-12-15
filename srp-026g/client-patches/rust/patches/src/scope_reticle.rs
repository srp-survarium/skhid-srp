//! A first-person reticle is drawn in slot 13 or 15 and again in slot 22.
//! Distortion (slot 19) can move only the earlier copy. Leave the reticle
//! to slot 22, preserving the lens, other forward surfaces and emission.

#![forbid(unsafe_code)]

use crate::vostok::{Context, Flow, ScopeReticleOnSurfaceExit, render_stage};

/// Material keys in the aimed models, before the material cook adds
/// the resources/material_instances/ prefix and .material extension.
fn reticle(name: &[u8]) -> bool {
    matches!(
        name,
        b"weapons/reticles_069/reticle"
            | b"weapons/modules_069/collimator_glowing_dot_red"
            | b"weapons/loc2/collimator_glowing_dot_red"
            | b"weapons/modules/scopes/scope_aimgrid"
            | b"weapons/loc2/scope_reddot"
    )
}

pub fn on_surface(ctx: &mut Context<'_>) -> Flow<ScopeReticleOnSurfaceExit> {
    if render_stage::early_foreground_material(ctx).is_some_and(reticle) {
        Flow::Exit(ScopeReticleOnSurfaceExit::Skipped)
    } else {
        Flow::Continue
    }
}
