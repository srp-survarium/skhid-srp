//! Patch 224: a forward stage copies the scene only where a reader may be
//! (renderer-026g.md 9.2).
//!
//! stage_forward::execute copies generic0 into generic1 (CopyResource,
//! 0x1ABAAD) before it draws: a full-screen copy of the scene, twice a frame
//! (the sky's stage, slot 13, and the opaque one, slot 15), whatever they
//! draw. What reads generic1 is the water (drawn by the reflections' stage,
//! slot 14, after its own copy) and the passes that write the whole of it
//! first (the OLTA resolve, slot 19; the post-process).
//!
//! - The sky's stage with no model draws nothing, and the next reader copies
//!   first.
//! - The opaque stage's list has no water (its execute takes it out,
//!   0x1ABA1E..0x1ABA39), and nothing drawn between its copy and the OLTA
//!   resolve reads generic1. One effect there names it: the rain's technique
//!   0 (rain.ps, t_frame_color), which stage_rain::execute does not apply
//!   (it draws technique 1, the sprite drops). The copy is kept where that
//!   stage draws, in an environment with use_rain, and skipped elsewhere.
//!
//! The picture is the same.

#![forbid(unsafe_code)]

use crate::vostok::render_stage::{self, ForwardStage};
use crate::vostok::{Context, Flow, ForwardCopyOnCopyExit};

/// Whether the stage copies: the sky's for its models, the opaque one
/// where the rain stage draws.
fn copies(stage: ForwardStage) -> bool {
    match stage {
        ForwardStage::Opaque { rain } => rain,
        ForwardStage::Sky { empty } => !empty,
    }
}

/// `forward.copy`: a stage whose copy nothing can read skips it.
pub fn on_copy(ctx: &mut Context<'_>) -> Flow<ForwardCopyOnCopyExit> {
    match render_stage::forward_copy(ctx) {
        Some(stage) if !copies(stage) => {
            render_stage::skip_forward_copy(ctx);
            Flow::Exit(ForwardCopyOnCopyExit::Skipped)
        }
        _ => Flow::Continue,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stage_copies_only_where_a_reader_may_be() {
        assert!(!copies(ForwardStage::Sky { empty: true }));
        assert!(copies(ForwardStage::Sky { empty: false }));
        assert!(!copies(ForwardStage::Opaque { rain: false }));
        assert!(copies(ForwardStage::Opaque { rain: true }));
    }
}
