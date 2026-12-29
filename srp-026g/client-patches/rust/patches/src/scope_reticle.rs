//! Keep reticle light out of the image that feeds bloom. Draw the marks
//! once on the same frame, after bloom and before tone mapping, or before
//! the plain copy. The Walther keeps its ordinary late pass.

#![forbid(unsafe_code)]

use crate::vostok::render_stage::{self, BeforeBlend, Foreground, ForwardId};
use crate::vostok::{Context, Flow, Lock, NoExit, ScopeReticleOnSurfaceExit, reticle as pattern};

/// Material keys in the aimed models, before the material cook adds
/// the resources/material_instances/ prefix and .material extension.
fn stock_mark(name: &[u8]) -> bool {
    matches!(
        name,
        b"weapons/modules_069/collimator_glowing_dot_red"
            | b"weapons/loc2/collimator_glowing_dot_red"
            | b"weapons/modules/scopes/scope_aimgrid"
            | b"weapons/loc2/scope_reddot"
    )
}

/// A single render thread walks the stages in order. Never hold the
/// lock across the native call: it enters on_surface for both groups.
#[derive(Clone, Copy)]
enum Pass {
    Scene,
    Pending(ForwardId),
    Marks(ForwardId),
}

static PASS: Lock<Pass> = Lock::new(Pass::Scene);

impl Pass {
    fn skip(&mut self, pass: Foreground, mark: bool) -> bool {
        let Foreground::Late(stage) = pass else { return mark };
        if let Pass::Marks(expected) = *self {
            return stage != expected || !mark;
        }
        if mark {
            *self = Pass::Pending(stage);
        }
        mark
    }
}

pub fn on_surface(ctx: &mut Context<'_>) -> Flow<ScopeReticleOnSurfaceExit> {
    let Some((pass, name)) = render_stage::foreground(ctx) else { return Flow::Continue };
    let mark = match name {
        // Both Walther surfaces blend twice into the same scene target.
        // Keep the ordinary late draw, projection and bloom contribution.
        Some(b"weapons/attach/walther_comp2/walther_comp2_emissive" | b"weapons/attach/walther_comp2/walther_comp2_glass")
            if matches!(pass, Foreground::Early) =>
        {
            return Flow::Exit(ScopeReticleOnSurfaceExit::Skipped);
        }
        Some(b"weapons/reticles_069/reticle") if !pattern::submitted(ctx) => {
            return Flow::Exit(ScopeReticleOnSurfaceExit::Skipped);
        }
        Some(b"weapons/reticles_069/reticle") => true,
        _ => name.is_some_and(stock_mark),
    };
    if PASS.with(ctx.thread(), |batch| batch.skip(pass, mark)) {
        Flow::Exit(ScopeReticleOnSurfaceExit::Skipped)
    } else {
        Flow::Continue
    }
}

fn finish(ctx: &Context<'_>, site: BeforeBlend) -> Flow<NoExit> {
    let pending = PASS.with(ctx.thread(), |batch| {
        let Pass::Pending(stage) = core::mem::replace(batch, Pass::Scene) else { return None };
        *batch = Pass::Marks(stage);
        Some(stage)
    });
    if let Some(stage) = pending {
        if matches!(site, BeforeBlend::AfterBloom) {
            crate::night_vision::before_marks(ctx);
        }
        render_stage::draw_foreground(ctx, site, stage);
        PASS.with(ctx.thread(), |batch| *batch = Pass::Scene);
    }
    Flow::Continue
}

pub fn on_after_bloom(ctx: &mut Context<'_>) -> Flow<NoExit> {
    finish(ctx, BeforeBlend::AfterBloom)
}

pub fn on_plain(ctx: &mut Context<'_>) -> Flow<NoExit> {
    finish(ctx, BeforeBlend::Plain)
}
