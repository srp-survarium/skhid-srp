//! Patch 228's reads and writes in `base_player::movement_speed` (0x2DBB50).
use super::Context;
use crate::{
    kit_marks::{USE_ARTEFACT, UseArtefact},
    movement_bonuses::{Gait, crouch_factor},
    raw,
};

/// `movement.ratios`: the desired ratio (XMM0) and the minimal one (the frame's) of a crouch
/// state times the kit's crouch-walk factor.
pub fn crouch_speed(ctx: &mut Context<'_>) {
    use raw::site::movement_ratios as site;
    // SAFETY: movement_speed's live player and its own frame (EBP), whose arguments 0x2F0980 read
    // and whose first slot holds the minimal ratio from 0x2DBB89 until the function returns.
    let factor = unsafe {
        let (Some(player), Some(frame)) = (site::player(ctx), site::frame(ctx)) else { return };
        let gait = Gait::parse(site::direction(ctx), *frame.posture(), *frame.mode());
        if gait != Some(Gait::Crouch) {
            return;
        }
        let Some(modifiers) = super::medical::kit_modifiers(player) else { return };
        let marks = UseArtefact::parse(raw::engine_apply_modifier(Some(modifiers), USE_ARTEFACT, 0.0, 1.0));
        let factor = crouch_factor(gait, marks);
        *frame.minimal() *= factor;
        factor
    };
    ctx.set_xmm_f32(0, ctx.xmm_f32(0) * factor);
}

/// `movement.aimed`: XMM0 becomes the speed with modifiers 4 and 20 (the frame's), which the
/// native's lower-of then keeps.
pub fn aimed(ctx: &mut Context<'_>) {
    use raw::site::movement_aimed as site;
    // SAFETY: movement_speed's own frame (EBP); its fourth argument's slot holds apply_modifiers'
    // result from 0x2DBC35 on the aiming branch, the only one through the site.
    let Some(speed) = (unsafe { site::frame(ctx).map(|frame| *frame.aimed()) }) else { return };
    ctx.set_xmm_f32(0, speed);
}
