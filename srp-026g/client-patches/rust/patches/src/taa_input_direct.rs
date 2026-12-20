//! Patch 291: with temporal anti-aliasing the copy_rewrite pass draws straight
//! into the TAA's input (renderer-026g.md 10.1).
//!
//! stage_postprocess::execute draws the frame (generic0, gamma-encoded by
//! copy_image.ps) into $user$present, then, with TAA on, copies $user$present
//! whole into the scratch target, the TAA's input, and the TAA draws over
//! $user$present: a full-screen copy each frame. The pass now draws into
//! RT 32 after ambient lighting (same size, format, viewport and program) and
//! the copy is left out.
//!
//! Keep the existing last-pass gate. The last pass populates present
//! from the raw UNORM scratch. The TAA and its two-sample variant both
//! bind the same scratch as t_current_frame_color (patch 427).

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

/// The pass a frame draws: direct with the TAA on and the last pass running.
fn pass(frame: Option<Postprocess>) -> Pass {
    match frame {
        Some(Postprocess { taa: true, last_pass: true }) => Pass::Direct,
        _ => Pass::Stock,
    }
}

/// `postprocess.rewrite_target`: the pass's target, the TAA's input when direct.
pub fn on_rewrite_target(ctx: &mut Context<'_>) -> Flow<TaaInputDirectOnRewriteTargetExit> {
    let chosen = pass(render_stage::postprocess_at_rewrite(ctx));
    PASS.with(ctx.thread(), |slot| *slot = chosen);
    match chosen {
        Pass::Direct => {
            render_stage::select_taa_input(ctx);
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
    fn direct_only_with_the_taa_and_the_last_pass() {
        assert_eq!(pass(Some(Postprocess { taa: true, last_pass: true })), Pass::Direct);
        assert_eq!(pass(Some(Postprocess { taa: true, last_pass: false })), Pass::Stock);
        assert_eq!(pass(Some(Postprocess { taa: false, last_pass: true })), Pass::Stock);
        assert_eq!(pass(None), Pass::Stock);
    }
}
