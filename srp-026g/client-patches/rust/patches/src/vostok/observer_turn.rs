//! Native input and snapshot boundaries for the third-person body turn.
use super::carry_runtime::{self, Key};
use super::world::{Player, read};
use super::Context;
use super::types::GameTime;
use crate::raw;
use srp_validate::world::turn::TurnRecord;

pub fn applied(ctx: &Context<'_>) -> Option<(Key, GameTime, f32)> {
    use raw::site::sights_press as site;
    // SAFETY: apply_new_input's EDI and EBP supply the live player and input time.
    let (p, time) = unsafe { (site::player(ctx)?, GameTime(read(site::time(ctx)?.time()))) };
    let player = Player::of(ctx, Some(p))?;
    if !player.alive() { return None }
    // SAFETY: the applied input is the player's native packed yaw/pitch.
    let bits = unsafe { read(p.input_rotation()) } as u16;
    let exponent = u32::from((bits >> 10) & 31);
    let fraction = u32::from(bits & 1023);
    let magnitude = match exponent {
        31 => return None,
        0 => fraction as f32 / 16_777_216.0,
        _ => f32::from_bits(((exponent + 112) << 23) | (fraction << 13)),
    };
    Some((player.carry_key()?, time, if bits & 0x8000 == 0 { magnitude } else { -magnitude }))
}

/// mt_draw resolves world clips through game_world::animation_resolver, the
/// same delegate the hit model supplies. Follow the selector's actual branches
/// (0x1F265B..0x1F26A2) so a followed player also gets the correct view.
pub fn draws_world_clips(player: &Player<'_>) -> bool {
    // SAFETY: this is mt_draw's live client-derived player and its retained
    // camera handler. The console flag is the executable's static.
    unsafe {
        if read(player.this.default_animation_view()) != 0 { return false }
        let Some(handler) = player.this.camera_handler() else { return true };
        read(raw::image::console_flags().default_camera_animations()) == 0 &&
            !matches!(read(handler.mode()), 0 | 4)
    }
}

/// Blend the standing pose out as the controller moves or takes off.
/// All quantities belong to the same restored native simulation state.
pub fn standing_weight(player: &Player<'_>) -> f32 {
    // SAFETY: the live player owns both controller wrappers for this hook.
    let Some(c) = (unsafe { player.this.character_controller().and_then(|w| w.controller()) }) else { return 0.0 };
    // SAFETY: these bounded scalar/float3 fields are on this live controller.
    let (crouch, jump, up, velocity) = unsafe {
        (read(c.effective_crouch()), read(c.jump_flag()), super::world::floats::<3>(c.support_normal())[1],
         super::world::floats::<3>(c.velocity()))
    };
    if crouch != 0 || jump != 0 || up < 0.642_787_6 { return 0.0 }
    (1.0 - velocity.iter().map(|v| v*v).sum::<f32>() / 0.25).clamp(0.0, 1.0)
}

pub fn load(ctx: &Context<'_>, restore: impl FnOnce(Option<TurnRecord<'_>>)) {
    // SAFETY: ESI is the bounded player reader immediately before the carry.
    let Some(reader) = (unsafe { raw::site::carry_load::reader(ctx) }) else { return };
    let Some(at) = carry_runtime::offset_of(reader) else { return };
    // SAFETY: offset_of checked the cursor against this reader. The callback
    // consumes the borrowed bytes synchronously and never calls the engine.
    let rest = unsafe {
        let cursor = reader.cursor();
        if cursor.is_null() { restore(None); return }
        core::slice::from_raw_parts(cursor, (read(reader.size()) - at) as usize)
    };
    let record = TurnRecord::prefix(rest);
    restore(record.map(|(r, _)| r));
    if let Some((_, size)) = record {
        // SAFETY: prefix checked the complete record in this reader.
        unsafe { reader.set_cursor(reader.cursor().add(size)) };
    }
}
