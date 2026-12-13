//! Patch 273: the recoil animations stay on in a sprint and a jump.
//!
//! weapon_core::selected_animations (0x2E10B0) adds the recoil expression
//! (0x2E1210: recoil_horiz, recoil_vert and camerashake_v2, additive) to the
//! player's animations in the crouch and stand states, but not while the
//! stand state sprints or jumps. These animations have no weight
//! interpolator (the instant one), so the mixer drops them in the tick a
//! sprint or a jump starts and adds them whole in the tick it ends. At rest
//! they still pose the eye (bone Item, player+44Ch, the camera and the
//! bullets' line): 0.44 degrees down and 0.11 to the side, so the view
//! jumped by that in one frame at every sprint press and release. Neither
//! state can fire (fire_pred 0x2E3CB0 refuses a jump and a sprint's
//! transition), so keeping them adds no recoil kick there.
//! The three clips have no event channel and no root motion, so they move
//! nobody; a tree in a sprint or jump holds them as a tree leaving one did.
#![forbid(unsafe_code)]

use crate::vostok::weapon_animations::StandMove;
use crate::vostok::{Context, Flow, SprintRecoilOnRecoilTestExit};

pub fn on_recoil_test(ctx: &mut Context<'_>) -> Flow<SprintRecoilOnRecoilTestExit> {
    match StandMove::at_recoil_test(ctx) {
        Some(StandMove::Sprint | StandMove::Jump) => Flow::Exit(SprintRecoilOnRecoilTestExit::Recoil),
        Some(StandMove::OnSite | StandMove::Run) | None => Flow::Continue,
    }
}
