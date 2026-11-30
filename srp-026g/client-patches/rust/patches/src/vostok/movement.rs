//! Patch 228's reads and writes in `base_player::movement_speed` (0x2DBB50).
use super::{Context, Lock, config::{ConfigTable, ConfigValue}};
use crate::{
    controller_motion::Speeds,
    movement_bonuses::{Gait, Rolls, speed_factor},
    raw,
    srp_modifiers::SrpModifier,
};

// The match and the lobby request the same gameplay/players/default.player.
// Copy its profile before the cook releases the config. A stock resource
// replaces it with None. No pointer to a resource escapes the load callback.
static CONTROLLER_SPEEDS: Lock<Option<Speeds>> = Lock::new(None);

fn load_row(table: &ConfigTable<'_>, key: &core::ffi::CStr) -> Option<[f32; 9]> {
    let entries = table.required(key).ok()?.entries().ok()?;
    let mut row = [0.0; 9];
    if entries.len() != row.len() { return None; }
    for (cell, entry) in row.iter_mut().zip(entries.iter()) {
        *cell = entry.ok()?.number().ok()?;
    }
    Some(row)
}

fn parse_speeds(config: ConfigTable<'_>) -> Option<Speeds> {
    let profile = config.get(c"controller_069").ok()??.table().ok()?;
    let mut rows = [[[0.0; 9]; 3]; 5];
    for (row, gait) in rows.iter_mut().zip([c"walk", c"walk_aimed", c"crouch", c"crouch_aimed", c"sprint"]) {
        let gait = profile.required(gait).ok()?.table().ok()?;
        *row = [load_row(&gait, c"default")?, load_row(&gait, c"desired")?, load_row(&gait, c"minimal")?];
    }
    Speeds::from_rows(rows)
}

pub fn load_controller_speeds(ctx: &Context<'_>) {
    // SAFETY: EAX is base_load's relocated movement_speed table, borrowed
    // until the native parser returns. Parsing copies only its numbers.
    let config = unsafe { raw::site::controller_speeds::config(ctx).and_then(|c| ConfigValue::read(c).ok()) };
    let speeds = config.and_then(|c| c.table().ok()).and_then(parse_speeds);
    CONTROLLER_SPEEDS.with(ctx.thread(), |slot| *slot = speeds);
}

/// `movement.ratios`: the desired ratio (XMM0) and the minimal one (the frame's) of a crouch or a
/// backward state times the kit's factor.
pub fn ratios(ctx: &mut Context<'_>) {
    use raw::site::movement_ratios as site;
    // SAFETY: movement_speed's live player and its own frame (EBP), whose arguments 0x2F0980 read
    // and whose first slot holds the minimal ratio from 0x2DBB89 until the function returns.
    let (Some(player), Some(frame)) = (unsafe { site::player(ctx) }, unsafe { site::frame(ctx) }) else { return };
    // SAFETY: as above.
    let (posture, motion, aimed) = unsafe { (*frame.posture(), *frame.mode(), *frame.requested_aim() != 0) };
    // SAFETY: EDI is the clip index passed to both native speed lookups.
    let direction = unsafe { site::direction(ctx) };
    let speed = CONTROLLER_SPEEDS.with(ctx.thread(), |profile|
        profile.as_ref()?.select(posture, motion, direction, aimed));
    if let Some(speed) = speed {
        // SAFETY: native owns the two raw ratio results at this instruction;
        // equipment and stamina modifiers run on them through the usual path.
        unsafe { *frame.minimal() = speed.minimum };
        ctx.set_xmm_f32(0, speed.desired);
    }
    let gait = Gait::parse(direction, posture, motion);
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
