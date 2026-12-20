//! Patch 291: with temporal anti-aliasing the copy_rewrite pass draws straight
//! into the TAA's input (renderer-026g.md 10.1).
//!
//! stage_postprocess::execute draws the frame (generic0, gamma-encoded by
//! copy_image.ps) into $user$present, then, with TAA on, copies $user$present
//! whole into $user$albedo, the TAA's input, and the TAA draws over
//! $user$present: a full-screen copy each frame. The pass now draws into
//! $user$albedo itself (same size and format, same viewport and program) and
//! the copy is left out.
//!
//! Equal-size frames retain the original rule (direct only if the final
//! pass runs). Patch 347 now writes a depth code in resolved alpha. For
//! temporal upscaling the TAA must always read the scene-size albedo, even
//! without that final pass. Present and history are both window size.

#![forbid(unsafe_code)]

use crate::vostok::render_stage::{self, Postprocess};
use crate::vostok::{Context, Flow, Lock};
use crate::vostok::{TaaInputDirectOnRewriteTargetExit, TaaInputDirectOnTaaInputCopyExit};

/// The frame's copy_rewrite pass, from its target's choice to the TAA's copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pass {
    /// Into $user$present, copied to the TAA's input when the TAA is on.
    Stock,
    /// Into the TAA's input: its copy is left out.
    Direct,
}

/// The pass of the frame being drawn (the render thread's).
static PASS: Lock<Pass> = Lock::new(Pass::Stock);

/// A reduced TAA frame always draws the scene into albedo. Its resolve
/// writes all four present channels, and its last pass has separate scratch.
/// Only equal-size frames can use the original CopyResource fallback.
fn pass(frame: Option<Postprocess>, upscale: bool) -> Pass {
    match frame {
        Some(Postprocess { taa: true, last_pass }) if last_pass || upscale => Pass::Direct,
        _ => Pass::Stock,
    }
}

/// `postprocess.rewrite_target`: the pass's target, the TAA's input when direct.
pub fn on_rewrite_target(ctx: &mut Context<'_>) -> Flow<TaaInputDirectOnRewriteTargetExit> {
    let chosen = pass(render_stage::postprocess_at_rewrite(ctx), crate::hud_options::upscaling(ctx.thread()));
    PASS.with(ctx.thread(), |slot| *slot = chosen);
    match chosen {
        Pass::Direct => {
            render_stage::rewrite_into_taa_input(ctx);
            Flow::Exit(TaaInputDirectOnRewriteTargetExit::Chosen)
        }
        Pass::Stock => Flow::Continue,
    }
}

/// `postprocess.taa_input_copy`: no copy after a direct pass.
pub fn on_taa_input_copy(ctx: &mut Context<'_>) -> Flow<TaaInputDirectOnTaaInputCopyExit> {
    match PASS.with(ctx.thread(), |slot| core::mem::replace(slot, Pass::Stock)) {
        Pass::Direct => Flow::Exit(TaaInputDirectOnTaaInputCopyExit::Skipped),
        Pass::Stock => Flow::Continue,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduced_frames_never_copy_between_different_extents() {
        for last_pass in [true, false] {
            assert_eq!(pass(Some(Postprocess { taa: true, last_pass }), true), Pass::Direct);
            assert_eq!(pass(Some(Postprocess { taa: false, last_pass }), true), Pass::Stock);
        }
    }

    #[test]
    fn direct_only_with_the_taa_and_the_last_pass() {
        assert_eq!(pass(Some(Postprocess { taa: true, last_pass: true }), false), Pass::Direct);
        assert_eq!(pass(Some(Postprocess { taa: true, last_pass: false }), false), Pass::Stock);
        assert_eq!(pass(Some(Postprocess { taa: false, last_pass: true }), false), Pass::Stock);
        assert_eq!(pass(None, false), Pass::Stock);
    }
}
