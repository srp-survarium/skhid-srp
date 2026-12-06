//! Patch 228's reads and writes in `base_player::movement_speed` (0x2DBB50).
use super::Context;
use crate::{
    movement_bonuses::{Gait, Rolls, SPRINT_MODE, speed_factor},
    raw,
    srp_modifiers::SrpModifier,
};

/// What `base_player::movement_speed` gives `player`'s sprint state now: the sprint's speed ratio
/// through the kit's movement modifiers (list 4, with every node in it and the shared Springs') and
/// through every hook at the function's end (the medical tree's, Oxygen Rush's). The sprint is one
/// state whatever the direction, posture and aim (0x2F0980's mode 3), so this is the part of a
/// state's speed that changes while the state lasts: what else a state's speed takes (its own
/// ratio, the kit's rolls, modifier 20 when aiming) is the kit's for the whole life. None for a
/// player with no profile or kit to read (the function reads them unchecked, 0x2DBC51).
pub(super) fn sprint_speed(player: raw::Player) -> Option<f32> {
    super::medical::kit_modifiers(player)?;
    // SAFETY: a hook's live player with a profile and a kit of its three; the function reads its
    // two speed tables and that kit's modifiers, as at every selection of its animations, and
    // writes nothing of the game's.
    Some(unsafe { raw::engine_movement_speed(0, Some(player), 0, SPRINT_MODE, 0) })
}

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
