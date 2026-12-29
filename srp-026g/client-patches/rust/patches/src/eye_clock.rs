//! Patch 437. Recover the full time step for the eye pass alone.
//!
//! The renderer caps its delta before multiplying by the scene's time
//! scale. The eye pass caps that product again. Each site has both sides
//! of one cap. Give the shader the product of the two ratios through its
//! previously unused elapsed_time. Leave adaptation_factor alone, even for
//! an older shader. See renderer-026g.md section 10 and eye_adaptation.ps.

#![forbid(unsafe_code)]

use crate::vostok::{Context, Flow, Lock, NoExit, render_stage};

#[derive(Clone, Copy)]
struct TimeScale(f32);

impl TimeScale {
    const UNCHANGED: Self = Self(1.0);

    fn between(whole: f32, kept: f32) -> Self {
        if kept > 0.0 && whole > kept && whole.is_finite() {
            let ratio = whole / kept;
            if ratio.is_finite() {
                return Self(ratio);
            }
        }
        Self::UNCHANGED
    }
}

// One renderer thread. Every invocation of renderer::render writes this
// before either path can run the stages, including frames after a skipped
// eye pass. Repeated views of the same frame can all read it.
static FRAME: Lock<TimeScale> = Lock::new(TimeScale::UNCHANGED);

pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let scale = TimeScale::between(ctx.xmm_f32(0), ctx.xmm_f32(1));
    FRAME.with(ctx.thread(), |current| *current = scale);
    Flow::Continue
}

pub fn on_elapsed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let eye = TimeScale::between(render_stage::eye_frame_seconds(ctx), ctx.xmm_f32(0));
    let frame = FRAME.with(ctx.thread(), |current| *current);
    let scale = eye.0 * frame.0;
    ctx.set_xmm_f32(0, if scale.is_finite() { scale } else { 1.0 });
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_caps_preserve_scene_speed() {
        for fps in [5, 15, 20, 30, 60, 120, 144, 240] {
            for speed in [0.0, 0.3, 0.5, 1.0, 2.0] {
                let dt = 1.0 / fps as f32;
                let frame = dt.min(1.0 / 15.0);
                let scene = frame * speed;
                let eye = scene.min(1.0 / 30.0);
                let recovered = eye * TimeScale::between(scene, eye).0 * TimeScale::between(dt, frame).0;
                assert!((recovered - dt * speed).abs() < 1e-7);
            }
        }
    }

    #[test]
    fn no_division_by_a_stopped_clock() {
        for (dt, kept) in [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (f32::NAN, 1.0), (f32::INFINITY, 0.1)] {
            assert_eq!(TimeScale::between(dt, kept).0, 1.0);
        }
    }
}
