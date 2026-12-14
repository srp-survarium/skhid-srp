use std::ops::ControlFlow;

use super::ctx::DriveCtx;
use super::{Decision, apart, key, motor, side_step, traps};

/// A step away from a teammate inside the body.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, view, tactics, tuning, time, intent, over, using, tight, jump_line, ref mut decision, .. } = *ctx;
    // [spacing.apart] A teammate inside the body (no collision between teammates): a step away from him, over the ground the fight's own test finds clear. Not while the reflex
    // strafes or fires, nor while a use is held, nor with a side key already down.
    #[cfg(test)]
    {
        bot.bench.bench_apart = 0;
    }
    // Whether the side step was taken this tick (the queue's abreast order waits only where the two do not part sideways).
    let mut stepped = false;
    {
        let away = apart::key_away(me, view, tuning.spacing.apart_m.get());
        if away.key != 0 {
            let held_off = tight
                || intent.hold != 0
                || over.strafe != 0
                || over.fire
                || using
                || bot.reflex.throwing_or_smoking()
                || decision.keys & (key::LEFT | key::RIGHT) != 0;
            if jump_line && !held_off {
                motor::straight_jumps::add(motor::straight_jumps::Slot::ApartAdded);
            }
            if !held_off && bot.motor.steering.precise.holds_line() {
                super::super::precise::counts::add(super::super::precise::counts::Slot::Apart);
            }
            let held_off = held_off || bot.motor.steering.precise.holds_line();
            let keys = decision.keys | away.key;
            let to = me.feet + side_step(keys, away.key, me.yaw, tactics.clear_step_sees_lip);
            // [#2081] No step apart onto an own or noticed enemy trap (`traps::step_keeps_clear`).
            let own = bot.features.traps.field.clone();
            let noticed = bot.features.traps.react.field().clone();
            let ground = !held_off && tactics.clear_step_seeing(me.feet, to, time, bot.side, intent.objective, false);
            let own_clear = traps::step_keeps_clear(&own, me.feet, to);
            let noticed_clear = traps::step_keeps_clear(&noticed, me.feet, to);
            if ground && !own_clear {
                traps::own_trap_note(bot, time, format!("a step apart refused: it ends nearer an own trap than {:.2} m", own.reach().max(traps::FIELD_M)));
            }
            let clear = ground && own_clear && noticed_clear;
            if clear {
                decision.keys = keys;
            }
            // The other side, when this one is refused: in the bench for the count of the refused steps whose other side was clear.
            #[cfg(test)]
            let other_clear = !held_off && !clear && {
                let other = away.other_key();
                let other_to = me.feet + side_step(decision.keys | other, other, me.yaw, tactics.clear_step_sees_lip);
                tactics.clear_step_seeing(me.feet, other_to, time, bot.side, intent.objective, false)
                    && traps::step_keeps_clear(&own, me.feet, other_to)
                    && traps::step_keeps_clear(&noticed, me.feet, other_to)
            };
            stepped = clear;
            #[cfg(test)]
            if stepped {
                bot.bench.bench_keys_from = 2;
            }
            #[cfg(test)]
            {
                // A refused step (2) whose other side is clear is 5: the bot is against a wall on the side away from him, not in a corridor.
                bot.bench.bench_apart = if held_off { 3 } else if clear { 1 } else if other_clear { 5 } else { 2 };
            }
        }
    }
    bot.keying.key_tick.after(super::super::key_sources::Stage::Apart, decision.keys);
    ctx.stepped = stepped;
    ControlFlow::Continue(())
}
