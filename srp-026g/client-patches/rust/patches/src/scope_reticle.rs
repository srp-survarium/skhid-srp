//! Keep reticle light out of the image that feeds bloom. Draw the marks
//! once on the same frame, after bloom and before tone mapping, or before
//! the plain copy. Keep the mark on a steady projection through the
//! temporal sample cycle. The Walther keeps its ordinary late pass.

#![forbid(unsafe_code)]

use crate::vostok::render_stage::{self, BeforeBlend, Foreground, ForwardId, MarkView};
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

/// Two 13-bit fields fit alongside the TAA phase and flags. Each
/// describes a circle in the current view, including the error from
/// quantizing its centre. Both axes have an exact screen centre.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Footprint(u32);

impl Footprint {
    fn project(view: MarkView) -> Option<Self> {
        let [x, y, z, radius] = view.sphere;
        let m = view.view_projection;
        let clip = |i: usize| x * m[i] + y * m[i + 4] + z * m[i + 8] + m[i + 12];
        let w = clip(3);
        let [fx, fy] = view.focal;
        if w <= radius || radius <= 0.0 || fx <= 0.0 || fy <= 0.0 {
            return None;
        }
        let u = (1.0 + clip(0) / w) * 0.5;
        let v = (1.0 - clip(1) / w) * 0.5;
        let r = 0.5 * fy * radius / (w - radius);
        if !r.is_finite() || !(-r..=1.0 + r).contains(&u) || !(-r..=1.0 + r).contains(&v) {
            return None;
        }
        let bin = |t: f32| ((t * 32.0 + 0.5) as u32).min(31);
        let (a, b) = (bin(u), bin(v));
        let padding = (u - a as f32 / 32.0).abs() * fy / fx + (v - b as f32 / 32.0).abs();
        let size = 1 + (((r + padding) * 48.0) as u32).min(6);
        Some(Self(a | b << 5 | size << 10))
    }
}

#[derive(Clone, Copy)]
enum Marks {
    Empty,
    One(Footprint),
    Both(Footprint, Footprint),
}

impl Marks {
    fn include(self, mark: Footprint) -> Self {
        match self {
            Self::Empty => Self::One(mark),
            Self::One(first) if first != mark => Self::Both(first, mark),
            _ => self,
        }
    }

    fn bits(self) -> u32 {
        match self {
            Self::Empty => 0,
            Self::One(a) => a.0 << 3,
            Self::Both(a, b) => (a.0 << 3) | (b.0 << 18),
        }
    }
}

/// A single render thread walks the stages in order. Never hold the
/// lock across the native call: it enters on_surface for both groups.
#[derive(Clone, Copy)]
enum Pass {
    Scene,
    Pending(ForwardId),
    Marks(ForwardId, Marks),
    Drawn(Marks),
}

static PASS: Lock<Pass> = Lock::new(Pass::Scene);

impl Pass {
    fn skip(&mut self, ctx: &Context<'_>, pass: Foreground, mark: bool) -> bool {
        let Foreground::Late(stage) = pass else { return mark };
        if let Pass::Marks(expected, marks) = self {
            if stage != *expected || !mark {
                return true;
            }
            if let Some(footprint) = render_stage::mark_view(ctx).and_then(Footprint::project) {
                *marks = marks.include(footprint);
            }
            return false;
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
    if PASS.with(ctx.thread(), |batch| batch.skip(ctx, pass, mark)) {
        Flow::Exit(ScopeReticleOnSurfaceExit::Skipped)
    } else {
        Flow::Continue
    }
}

/// Only the marks-only pass gets a steady projection. All normal foreground
/// callers retain the renderer's sample offsets, including the housing and glass.
pub fn on_projection(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if PASS.with(ctx.thread(), |pass| matches!(pass, Pass::Marks(..))) {
        render_stage::centre_foreground(ctx);
    }
    Flow::Continue
}

fn finish(ctx: &Context<'_>, site: BeforeBlend) -> Flow<NoExit> {
    let pending = PASS.with(ctx.thread(), |batch| {
        let Pass::Pending(stage) = core::mem::replace(batch, Pass::Scene) else { return None };
        *batch = Pass::Marks(stage, Marks::Empty);
        Some(stage)
    });
    if let Some(stage) = pending {
        render_stage::draw_foreground(ctx, site, stage);
        PASS.with(ctx.thread(), |batch| {
            if let Pass::Marks(_, marks) = *batch {
                *batch = match site {
                    BeforeBlend::AfterBloom => Pass::Drawn(marks),
                    BeforeBlend::Plain => Pass::Scene,
                };
            }
        });
    }
    Flow::Continue
}

/// Called on the same thread, after the colour pass. A frame without
/// the resolve drops its marks at the next postprocess join.
pub fn take_marks(ctx: &Context<'_>) -> u32 {
    PASS.with(ctx.thread(), |batch| {
        let Pass::Drawn(marks) = *batch else { return 0 };
        *batch = Pass::Scene;
        marks.bits()
    })
}

pub fn on_after_bloom(ctx: &mut Context<'_>) -> Flow<NoExit> {
    finish(ctx, BeforeBlend::AfterBloom)
}

pub fn on_plain(ctx: &mut Context<'_>) -> Flow<NoExit> {
    finish(ctx, BeforeBlend::Plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_bounds_fit_beside_phase_and_flags() {
        let project = |x, y, z| Footprint::project(MarkView {
            sphere: [x, y, z, 0.01],
            view_projection: [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 1., 0., 0., 0., 0.],
            focal: [1., 1.],
        });
        assert!(project(0., 0., -1.).is_none());
        let dot = project(0., 0., 1.).unwrap();
        let other = project(0.25, 0.5, 1.).unwrap();
        let pair = Marks::Empty.include(dot).include(dot).include(other);
        assert_eq!(pair.bits(), ((16 | 16 << 5 | 1 << 10) << 3) | ((20 | 8 << 5 | 1 << 10) << 18));
        assert_eq!(pair.bits() & (7 | 3 << 16), 0);
    }
}
