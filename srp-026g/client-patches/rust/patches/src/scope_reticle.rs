//! The motion behind the glass belongs to the world. Draw first-person
//! marks once on the resolved frame, outside bloom, temporal history and
//! motion blur. The plain renderer draws them just before its screen copy.

#![forbid(unsafe_code)]

use crate::vostok::render_stage::{self, MarkPass, Foreground, ForwardId};
use crate::vostok::{Context, Flow, Lock, NoExit, ScopeReticleOnSurfaceExit, ScopeReticleOnTargetExit, reticle as pattern};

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
    Marks(ForwardId, MarkPass),
}

static PASS: Lock<Pass> = Lock::new(Pass::Scene);

impl Pass {
    fn skip(&mut self, pass: Foreground, mark: bool) -> bool {
        let Foreground::Late(stage) = pass else { return mark };
        if let Pass::Marks(expected, _) = *self {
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

fn resolved(ctx: &Context<'_>) -> bool {
    PASS.with(ctx.thread(), |pass| matches!(pass, Pass::Marks(_, MarkPass::Resolved)))
}

pub fn on_target(ctx: &mut Context<'_>) -> Flow<ScopeReticleOnTargetExit> {
    if resolved(ctx) {
        render_stage::select_present(ctx);
        return Flow::Exit(ScopeReticleOnTargetExit::Present);
    }
    Flow::Continue
}

pub fn on_projection(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if resolved(ctx) {
        render_stage::centre_foreground(ctx);
    }
    Flow::Continue
}

fn finish(ctx: &Context<'_>, site: MarkPass) -> Flow<NoExit> {
    let pending = PASS.with(ctx.thread(), |batch| {
        let Pass::Pending(stage) = *batch else { return None };
        *batch = Pass::Marks(stage, site);
        Some(stage)
    });
    if let Some(stage) = pending {
        render_stage::draw_foreground(ctx, site, stage);
        PASS.with(ctx.thread(), |batch| *batch = Pass::Scene);
    }
    Flow::Continue
}

pub fn on_resolved(ctx: &mut Context<'_>) -> Flow<NoExit> {
    finish(ctx, MarkPass::Resolved)
}

pub fn on_plain(ctx: &mut Context<'_>) -> Flow<NoExit> {
    finish(ctx, MarkPass::Plain)
}
