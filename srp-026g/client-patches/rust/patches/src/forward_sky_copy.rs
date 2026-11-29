//! Patch 224: the sky's forward stage copies the scene only when it draws
//! something (renderer-026g.md 9.2).
//!
//! stage_forward::execute copies generic0 into generic1 (CopyResource,
//! 0x1ABAAD) before it draws its forward models, which read the copy: a
//! full-screen copy of the scene each frame. The sky's stage (slot 13) does
//! it also when it lists no model: then it draws nothing, and nothing reads
//! generic1 before the next copy of generic0 into it (the reflections' stage,
//! slot 14, copies first when it draws, and draws nothing otherwise; the
//! opaque forward stage, slot 15, always copies). That copy is skipped; the
//! picture is the same.

#![forbid(unsafe_code)]

use crate::vostok::render_stage::{self, ForwardStage};
use crate::vostok::{Context, Flow, ForwardSkyCopyOnCopyExit};

/// Whether the stage's copy is needed: always for the opaque stage (its
/// copy feeds the stages after it), for the sky's only for models.
fn copies(stage: ForwardStage, empty: bool) -> bool {
    match stage {
        ForwardStage::Opaque => true,
        ForwardStage::Sky => !empty,
    }
}

/// `forward.copy`: the sky's stage with no model skips its copy.
pub fn on_copy(ctx: &mut Context<'_>) -> Flow<ForwardSkyCopyOnCopyExit> {
    match render_stage::forward_copy(ctx) {
        Some((stage, empty)) if !copies(stage, empty) => {
            render_stage::skip_forward_copy(ctx);
            Flow::Exit(ForwardSkyCopyOnCopyExit::Skipped)
        }
        _ => Flow::Continue,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_empty_sky_stage_skips_its_copy() {
        assert!(!copies(ForwardStage::Sky, true));
        assert!(copies(ForwardStage::Sky, false));
        assert!(copies(ForwardStage::Opaque, true));
        assert!(copies(ForwardStage::Opaque, false));
    }
}
