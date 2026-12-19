//! Keep reticle light out of the image that feeds bloom. The scene and
//! glass go through their normal passes. Draw the marks once on the same
//! frame, after bloom and before tone mapping, or before the plain copy.
//! Keep the mark on a steady projection through the temporal sample cycle.
//!
//! With the frame warp on (`SKHID_FRAME_WARP=on`), the first person's forward
//! surfaces (the glass and the marks) are drawn once more after that, into
//! the warp's cover, which makes them first person where they hide the world
//! (frame_warp::glass; docs/notes/frame-warp.md, "Aimed optics"). Off, this
//! draws as without the warp.

#![forbid(unsafe_code)]

use crate::frame_warp::glass;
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

/// What the late foreground pass met of the first person's forward surfaces.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Met {
    /// Glass alone (the frame warp's: only noted with the warp on).
    Glass,
    /// A mark among them: its redraw is due.
    Marks,
}

/// A single render thread walks the stages in order. Never hold the
/// lock across the native call: it enters on_surface for both groups.
#[derive(Clone, Copy)]
enum Pass {
    Scene,
    Pending(ForwardId, Met),
    Marks(ForwardId, Marks),
    /// The frame warp's glass pass: every surface of the late pass into its
    /// cover.
    Glass(ForwardId),
    Drawn(Marks),
}

static PASS: Lock<Pass> = Lock::new(Pass::Scene);

/// What on_surface does with a surface.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Surface {
    Skip,
    Draw,
    /// Draw it into the frame warp's cover.
    Cover,
}

impl Pass {
    /// A surface of a foreground pass (`mark` one of the marks): what to do
    /// with it. `footprint`: a mark's in the marks-only pass; `glass`: whether
    /// the warp wants the late pass's glass noted.
    fn surface(&mut self, pass: Foreground, mark: bool, footprint: impl FnOnce() -> Option<Footprint>,
               glass: impl FnOnce() -> bool) -> Surface {
        let Foreground::Late(stage) = pass else { return if mark { Surface::Skip } else { Surface::Draw } };
        match *self {
            Pass::Marks(expected, marks) => {
                if stage != expected || !mark {
                    return Surface::Skip;
                }
                if let Some(footprint) = footprint() {
                    *self = Pass::Marks(expected, marks.include(footprint));
                }
                Surface::Draw
            }
            Pass::Glass(expected) => if stage == expected { Surface::Cover } else { Surface::Skip },
            Pass::Scene | Pass::Pending(..) | Pass::Drawn(_) if mark => {
                *self = Pass::Pending(stage, Met::Marks);
                Surface::Skip
            }
            Pass::Pending(..) => Surface::Draw,
            Pass::Scene | Pass::Drawn(_) => {
                if glass() {
                    *self = Pass::Pending(stage, Met::Glass);
                }
                Surface::Draw
            }
        }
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
    let thread = ctx.thread();
    let (surface, first) = PASS.with(thread, |batch| {
        let was = *batch;
        let footprint = || render_stage::mark_view(ctx).and_then(Footprint::project);
        let surface = batch.surface(pass, mark, footprint, || glass::wanted(thread));
        // the frame's first mark or glass of the late pass
        let first = matches!(was, Pass::Scene | Pass::Drawn(_)) && matches!(*batch, Pass::Pending(..));
        (surface, first)
    });
    if first && glass::wanted(thread) {
        glass::met(thread);
    }
    match surface {
        Surface::Skip => Flow::Exit(ScopeReticleOnSurfaceExit::Skipped),
        Surface::Draw => Flow::Continue,
        Surface::Cover => {
            glass::into_cover(thread);
            Flow::Continue
        }
    }
}

/// Only the marks-only pass (and the warp's glass pass after it) gets a
/// steady projection. All normal foreground callers retain the renderer's
/// sample offsets, including the housing and glass.
pub fn on_projection(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if PASS.with(ctx.thread(), |pass| matches!(pass, Pass::Marks(..) | Pass::Glass(..))) {
        render_stage::centre_foreground(ctx);
    }
    Flow::Continue
}

fn finish(ctx: &Context<'_>, site: BeforeBlend) -> Flow<NoExit> {
    let thread = ctx.thread();
    let pending = PASS.with(thread, |batch| {
        let Pass::Pending(stage, met) = core::mem::replace(batch, Pass::Scene) else { return None };
        if met == Met::Marks {
            *batch = Pass::Marks(stage, Marks::Empty);
        }
        Some((stage, met))
    });
    let Some((stage, met)) = pending else { return Flow::Continue };
    if met == Met::Marks {
        render_stage::draw_foreground(ctx, site, stage);
        PASS.with(thread, |batch| {
            if let Pass::Marks(_, marks) = *batch {
                *batch = match site {
                    BeforeBlend::AfterBloom => Pass::Drawn(marks),
                    BeforeBlend::Plain => Pass::Scene,
                };
            }
        });
    }
    if glass::wanted(thread) {
        let after = PASS.with(thread, |batch| match *batch {
            Pass::Drawn(marks) => Some(marks),
            _ => None,
        });
        glass::cover(thread, || {
            PASS.with(thread, |batch| *batch = Pass::Glass(stage));
            render_stage::draw_foreground(ctx, site, stage);
            PASS.with(thread, |batch| *batch = after.map_or(Pass::Scene, Pass::Drawn));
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

    const STAGE: ForwardId = ForwardId::test(15);
    const LATE: Foreground = Foreground::Late(STAGE);

    /// Off (no glass wanted), the late pass skips each mark and asks for its
    /// redraw, draws the rest, and leaves the frame's state alone for them;
    /// the early pass skips the marks; the redraw draws marks alone, of its
    /// own stage.
    #[test]
    fn without_the_warp_the_marks_are_drawn_once_after_bloom() {
        let off = || false;
        let mut pass = Pass::Scene;
        assert!(pass.surface(Foreground::Early, true, || None, off) == Surface::Skip);
        assert!(pass.surface(Foreground::Early, false, || None, off) == Surface::Draw);
        assert!(pass.surface(LATE, false, || None, off) == Surface::Draw);
        assert!(matches!(pass, Pass::Scene), "glass alone asks nothing without the warp");
        assert!(pass.surface(LATE, true, || None, off) == Surface::Skip);
        assert!(pass.surface(LATE, false, || None, off) == Surface::Draw);
        assert!(matches!(pass, Pass::Pending(stage, Met::Marks) if stage == STAGE));
        let mut redraw = Pass::Marks(STAGE, Marks::Empty);
        assert!(redraw.surface(LATE, false, || None, off) == Surface::Skip);
        assert!(redraw.surface(Foreground::Late(ForwardId::test(13)), true, || None, off) == Surface::Skip);
        assert!(redraw.surface(LATE, true, || Some(Footprint(1)), off) == Surface::Draw);
        assert!(matches!(redraw, Pass::Marks(_, Marks::One(Footprint(1)))));
    }

    /// On, the late pass's first glass is noted (drawn as before), a mark
    /// after it still asks for its redraw, and the glass pass covers every
    /// surface of its stage, marks too.
    #[test]
    fn with_the_warp_the_glass_is_noted_and_covered() {
        let on = || true;
        let mut pass = Pass::Scene;
        assert!(pass.surface(LATE, false, || None, on) == Surface::Draw);
        assert!(matches!(pass, Pass::Pending(_, Met::Glass)));
        assert!(pass.surface(LATE, true, || None, on) == Surface::Skip);
        assert!(matches!(pass, Pass::Pending(_, Met::Marks)));
        let mut cover = Pass::Glass(STAGE);
        assert!(cover.surface(LATE, false, || None, on) == Surface::Cover);
        assert!(cover.surface(LATE, true, || None, on) == Surface::Cover);
        assert!(cover.surface(Foreground::Late(ForwardId::test(13)), true, || None, on) == Surface::Skip);
        assert!(cover.surface(Foreground::Early, true, || None, on) == Surface::Skip);
    }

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
