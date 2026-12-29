use std::ops::ControlFlow;

use super::ctx::DriveCtx;
use super::{Decision, Step, choose_step, side_step, traps, weave};

/// The fight's side step, where the ground that side is clear.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, tactics, time, intent, over, using, aiming_still, walking_aimed, ref mut decision, .. } = *ctx;
    // The side step, where the ground that side is clear for a stride:
    // standing, or weaving a walk to or from the target.
    bench!(bot.bench.steps_begun());
    // [#2081] On a fallback route by a team trap the body walks tight: no side step, no weave (`traps::walks_tight`).
    let tight = traps::walks_tight(bot, me.feet);
    #[cfg(test)]
    if tight {
        traps::own_trap_counts::bump(traps::own_trap_counts::TIGHT_TICKS);
    }
    let stepped = if tight {
        None
    } else if aiming_still {
        Some(decision.keys | over.strafe)
    } else if walking_aimed {
        weave(decision.keys, over.strafe)
    } else {
        None
    };
    let jump_line = bot.motor.on_jump_line();
    if jump_line && over.strafe != 0 && stepped.is_some() {
        bench!(super::motor::straight_jumps::add(super::motor::straight_jumps::Slot::WeaveAdded));
    }
    // [S5] On or onto a thin top no side key either: a step sideways is off it.
    if stepped.is_some() && bot.motor.steering.precise.holds_line() {
        super::super::precise::counts::add(super::super::precise::counts::Slot::SideStep);
    }
    let stepped = stepped.filter(|_| !bot.motor.steering.precise.holds_line());
    if let Some(keys) = stepped.filter(|_| over.strafe != 0 && !using) {
        let (side, objective) = (bot.map_side, intent.objective);
        // [#2081] No side step onto an own or noticed enemy trap (`traps::step_keeps_clear`).
        let own = bot.features.traps.field.clone();
        let noticed = bot.features.traps.react.field().clone();
        let refused_own = std::cell::Cell::new(false);
        let ask = |keys: u32, strafe: u32| {
            let to = me.feet + side_step(keys, strafe, me.yaw, tactics.clear_step_sees_lip);
            let ground = tactics.clear_step_seeing(me.feet, to, time, side, objective, false);
            let own_clear = traps::step_keeps_clear(&own, me.feet, to);
            let noticed_clear = traps::step_keeps_clear(&noticed, me.feet, to);
            if ground && !own_clear {
                refused_own.set(true);
            }
            ground && own_clear && noticed_clear
        };
        let step = choose_step(keys, over.strafe, over.strafe_away, tactics.clear_step_sees_lip, false, ask);
        // It asks of the other side too, with the same `ask`: a trap it meets there is noted below, as the bench counts it.
        bench!(super::bench_hooks::side_stepped(&mut bot.bench, me, tactics, step, aiming_still, keys, &over, ask));
        if refused_own.get() {
            traps::own_trap_note(bot, time, format!("a side step refused: it ends nearer an own trap than {:.2} m", own.reach().max(traps::FIELD_M)));
        }
        if let Step::Own(keys) | Step::Slid(keys) = step {
            decision.keys = keys;
            bench!(bot.bench.keys_of_side_step());
        }
    }
    bot.keying.key_tick.after(super::super::key_sources::Stage::SideStep, decision.keys);
    ctx.tight = tight;
    ctx.jump_line = jump_line;
    ControlFlow::Continue(())
}
