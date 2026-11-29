//! Patch 228's reads and writes in `base_player::movement_speed` (0x2DBB50).
use super::Context;
use crate::{
    movement_bonuses::{Gait, Rolls, speed_factor},
    raw,
    srp_modifiers::SrpModifier,
};

/// `movement.ratios`: the desired ratio (XMM0) and the minimal one (the frame's) of a crouch or a
/// backward state times the kit's factor.
pub fn ratios(ctx: &mut Context<'_>) {
    use raw::site::movement_ratios as site;
    // SAFETY: movement_speed's live player and its own frame (EBP), whose arguments 0x2F0980 read
    // and whose first slot holds the minimal ratio from 0x2DBB89 until the function returns.
    let (Some(player), Some(frame)) = (unsafe { site::player(ctx) }, unsafe { site::frame(ctx) }) else { return };
    // SAFETY: as above.
    let gait = unsafe { Gait::parse(site::direction(ctx), *frame.posture(), *frame.mode()) };
    if !matches!(gait, Some(Gait::Move(..))) {
        return;
    }
    let of = |kind| super::srp_modifiers::of(ctx.thread(), player, kind);
    let factor = speed_factor(gait, Rolls { crouch: of(SrpModifier::CrouchSpeed), backpedal: of(SrpModifier::BackpedalSpeed) });
    // SAFETY: as above.
    unsafe { *frame.minimal() *= factor };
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
