use std::ops::ControlFlow;

use super::ctx::{DriveCtx, LIFT_WANTS};
use super::{Decision, Pitch, keep_use_press, key};

/// The reflex's recoil pull, fire and keys, and the play's holds and presses.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, time, intent, over, using, pressed_on_meet, ref mut decision, .. } = *ctx;
    // The pull is the kick's part taken back, in the game's pitch unit: as a rise of the elevation at this pitch (`pitch.rs`).
    decision.turn.1 += Pitch::of_elevation(me.pitch).rise(over.pull);
    if over.fire && !using {
        decision.keys |= key::FIRE;
        decision.keys &= !key::SPRINT;
    } else if over.fire {
        // The shot the reflex counted this tick is not fired: given back.
        bot.reflex.hold_fire(time);
        bot.reflex.gate_using(time);
    }
    let lift_fired = decision.keys & LIFT_WANTS == LIFT_WANTS;
    decision.keys |= over.keys;
    if over.keys & (key::GRENADE | key::RELOAD | key::AIM | key::CROUCH) != 0 {
        decision.keys &= !key::SPRINT;
    }
    decision.keys |= intent.hold | std::mem::take(&mut bot.keying.press);
    keep_use_press(bot, me, me.eye(), pressed_on_meet, decision.keys, time);
    bot.keying.key_tick.after(super::super::key_sources::Stage::Reflex, decision.keys);
    let lift_overridden = decision.keys & LIFT_WANTS == LIFT_WANTS;
    ctx.lift.fired = lift_fired;
    ctx.lift.overridden = lift_overridden;
    ControlFlow::Continue(())
}
