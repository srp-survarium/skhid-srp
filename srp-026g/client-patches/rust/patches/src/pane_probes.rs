//! Patch 445. A forward pane lit by the probes the ambient stage blends
//! at it, each by the weight that stage gives it. No simulation state.
//!
//! The ambient stage draws the frame's visible probes largest first, each
//! over the light so far by its weight at the pixel (renderer-026g.md 5.3).
//! The forward pass gives a surface one probe at full weight, the smallest
//! whose box meets the surface's: for a surface as wide as a building, a
//! probe of some corner of it. For a blended pane the probe pass is drawn
//! once for each visible probe that reaches the surface, with that probe's
//! volume and those of the probes after it in the stage's order; the pane's
//! program weighs them (shaders/sm_4_0/vostok_glass.h).
//!
//! A program's constant table holds 32 used constants (0x3BB800), so a
//! volume is one matrix; and a constant is written only while its program is
//! bound, so what the pane's programs need of other stages (the G-buffer's
//! gloss multiplier, the 0.11 fog's distance) reaches them as bindings.
#![forbid(unsafe_code)]

use core::f32::math::sqrt;

use crate::vostok::pane_probes::{self as stage, Selection};
use crate::vostok::{Context, Flow, Lock, NoExit, PaneProbesOnSelectExit};

/// The volumes a probe pass sends: its own probe's and the later probes'.
pub(crate) const VOLUMES: usize = 8;
/// The probes of one surface. With more, the largest are left out.
pub(crate) const REACH: usize = 16;

/// Where a probe lights, as its program in the ambient stage weighs it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Volume {
    None,
    /// `rows` take a world point to the probe's cube; `inner` is the inner
    /// box's share of each side.
    Cube { rows: [[f32; 4]; 3], inner: [f32; 3] },
    /// `drawn` is the radius of the sphere the stage draws, `inner` and
    /// `range` the ends of the program's fade.
    Sphere { centre: [f32; 3], drawn: f32, inner: f32, range: f32 },
}

impl Volume {
    /// A box probe from its two transforms (row vectors: three half sides,
    /// then the centre).
    pub(crate) fn cube(outer: [f32; 16], inner: [f32; 16]) -> Self {
        let side = |m: &[f32; 16], axis: usize| [m[axis * 4], m[axis * 4 + 1], m[axis * 4 + 2]];
        let centre = [outer[12], outer[13], outer[14]];
        let mut rows = [[0.0; 4]; 3];
        let mut share = [0.0; 3];
        for axis in 0..3 {
            let half = side(&outer, axis);
            let square = dot(half, half);
            let row = half.map(|x| x / square);
            rows[axis] = [row[0], row[1], row[2], -dot(row, centre)];
            share[axis] = sqrt(dot(side(&inner, axis), side(&inner, axis)) / square);
        }
        Self::Cube { rows, inner: share }
    }

    /// A sphere probe: the stage draws a sphere of `inner_radius` and its
    /// program fades from that less 0.05 to 0.98 of `radius` (0x180F05,
    /// 0x180F19).
    pub(crate) fn sphere(centre: [f32; 3], radius: f32, inner_radius: f32) -> Self {
        Self::Sphere { centre, drawn: inner_radius, inner: inner_radius - 0.05, range: 0.98 * radius }
    }

    /// The matrix the pane's program reads (vostok_glass.h), by rows.
    pub(crate) fn constants(self) -> [[f32; 4]; 4] {
        match self {
            Self::None => [[0.0; 4]; 4],
            Self::Cube { rows, inner } => [rows[0], rows[1], rows[2], [inner[0], inner[1], inner[2], 1.0]],
            Self::Sphere { centre, drawn, inner, range } => {
                [[centre[0], centre[1], centre[2], drawn], [inner, range, 0.0, 0.0], [0.0; 4], [0.0, 0.0, 0.0, 2.0]]
            }
        }
    }

    /// A sphere holding everything the volume lights.
    fn bound(self) -> Option<([f32; 3], f32)> {
        match self {
            Self::None => None,
            Self::Cube { rows, .. } => {
                // A row is a half side over its squared length.
                let lengths = rows.map(|row| 1.0 / dot([row[0], row[1], row[2]], [row[0], row[1], row[2]]));
                let centre = [0, 1, 2].map(|i| -(0..3).map(|axis| rows[axis][3] * rows[axis][i] * lengths[axis]).sum::<f32>());
                Some((centre, sqrt(lengths[0] + lengths[1] + lengths[2])))
            }
            Self::Sphere { centre, drawn, .. } => Some((centre, drawn)),
        }
    }

    pub(crate) fn reaches(self, centre: [f32; 3], radius: f32) -> bool {
        self.bound().is_some_and(|(own, reach)| {
            let apart = [own[0] - centre[0], own[1] - centre[1], own[2] - centre[2]];
            dot(apart, apart) <= (reach + radius) * (reach + radius)
        })
    }
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The volumes of the pass of probe `own` among a surface's probes in the
/// stage's order: its own, then the later ones'. Past seven later probes
/// the last seven count, the smallest.
pub(crate) fn pass(probes: &[Volume], own: usize) -> [Volume; VOLUMES] {
    let later = &probes[own + 1..];
    let later = &later[later.len().saturating_sub(VOLUMES - 1)..];
    let mut volumes = [Volume::None; VOLUMES];
    volumes[0] = probes[own];
    volumes[1..=later.len()].copy_from_slice(later);
    volumes
}

/// What the probe pass being drawn sends.
#[derive(Clone, Copy)]
enum Pass {
    /// The game's own pass: one probe, no volumes.
    Stock,
    Blended([Volume; VOLUMES]),
}

static PASS: Lock<Pass> = Lock::new(Pass::Stock);

pub fn on_constructed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    stage::register(ctx);
    Flow::Continue
}

pub fn on_bound(_: &mut Context<'_>) -> Flow<NoExit> {
    stage::bind();
    Flow::Continue
}

pub fn on_select(ctx: &mut Context<'_>) -> Flow<PaneProbesOnSelectExit> {
    let Some(selection) = Selection::at(ctx) else { return Flow::Continue };
    let thread = ctx.thread();
    let (volumes, count) = selection.volumes();
    for own in 0..count {
        // render_model_probe_lighting re-enters on_draw. Never hold the lock across it.
        PASS.with(thread, |slot| *slot = Pass::Blended(pass(&volumes[..count], own)));
        selection.draw(own);
    }
    PASS.with(thread, |slot| *slot = Pass::Stock);
    Flow::Exit(PaneProbesOnSelectExit::Drawn)
}

pub fn on_draw(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Pass::Blended(volumes) = PASS.with(ctx.thread(), |slot| *slot) {
        stage::send(ctx, volumes.map(Volume::constants));
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNIT: [f32; 16] = [2.0, 0.0, 0.0, 0.0, 0.0, 4.0, 0.0, 0.0, 0.0, 0.0, 8.0, 0.0, 10.0, 20.0, 30.0, 1.0];

    #[test]
    fn a_cube_takes_its_faces_to_one_and_keeps_the_inner_share() {
        let mut inner = UNIT;
        (inner[0], inner[5], inner[10]) = (1.5, 3.5, 7.5);
        let Volume::Cube { rows, inner } = Volume::cube(UNIT, inner) else { panic!() };
        let at = |p: [f32; 3], row: [f32; 4]| row[0] * p[0] + row[1] * p[1] + row[2] * p[2] + row[3];
        assert_eq!([at([12.0, 20.0, 30.0], rows[0]), at([10.0, 16.0, 30.0], rows[1]), at([10.0, 20.0, 30.0], rows[2])], [1.0, -1.0, 0.0]);
        assert_eq!(inner, [0.75, 0.875, 0.9375]);
    }

    #[test]
    fn a_volume_reaches_what_its_bound_touches() {
        let cube = Volume::cube(UNIT, UNIT);
        let reach = sqrt(4.0 + 16.0 + 64.0);
        assert!(cube.reaches([10.0 + reach + 0.9, 20.0, 30.0], 1.0));
        assert!(!cube.reaches([10.0 + reach + 1.1, 20.0, 30.0], 1.0));
        let sphere = Volume::sphere([0.0; 3], 10.0, 9.5);
        assert!(sphere.reaches([10.4, 0.0, 0.0], 1.0) && !sphere.reaches([10.6, 0.0, 0.0], 1.0));
        assert_eq!(sphere.constants(), [[0.0, 0.0, 0.0, 9.5], [9.45, 9.8, 0.0, 0.0], [0.0; 4], [0.0, 0.0, 0.0, 2.0]]);
    }

    #[test]
    fn a_pass_sends_its_probe_then_the_later_ones() {
        let probes: [Volume; 10] = core::array::from_fn(|i| Volume::sphere([i as f32; 3], 10.0, 9.0));
        let last = pass(&probes, 8);
        assert_eq!((last[0], last[1], last[2]), (probes[8], probes[9], Volume::None));
        let first = pass(&probes, 0);
        assert_eq!((first[0], first[1], first[7]), (probes[0], probes[3], probes[9]));
    }
}
