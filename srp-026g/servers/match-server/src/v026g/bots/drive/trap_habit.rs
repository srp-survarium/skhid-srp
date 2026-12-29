use std::ops::ControlFlow;

use super::ctx::DriveCtx;
use super::{Decision, Go, Pace, trap_react, traps};

/// The bear-trap habit and the reaction to a noticed trap: the legs theirs while they look, press or shoot.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, view, tactics, tuning, time, over, using, ref mut intent, .. } = *ctx;
    // [traps] The bear-trap habit: when nothing calls the bot away (no
    // target, no shot, no use), the view goes down at the floor point and the
    // trap's key is pressed one tick and let go the next. A tick it does
    // nothing leaves everything as it was.
    let calm = over.look_at.is_none()
        && !over.fire
        && over.legs.is_none()
        && !using
        && bot.reflex.target().is_none();
    let reacts = bot.control.reacts();
    // [traps.look_over_heard] The trap look's own calm: a glance or a heard-only aim gives way to it (`traps::trap_calm`).
    let (trap_calm, over_heard) = traps::trap_calm(
        traps::CalmFacts {
            over: &over,
            target: bot.reflex.target().is_some(),
            threat: bot.reflex.gates().bits & super::super::reflex::gate::THREAT != 0,
            using,
            // Read only while the habit looks or presses: idle, the trap look takes nothing.
            enemy_near: bot.features.traps.habit.state() != traps::State::Idle
                && traps::enemy_near_at(bot, me.feet, time, view.clock, &tuning.traps),
            feet: me.feet,
            now: time,
        },
        &tuning.traps,
    );
    let trap = if reacts {
        traps::drive(bot, me, time, trap_calm, intent.crouch, &tuning.traps, Some(tactics.trap_mesh()), &tactics.spawns, over_heard)
    } else {
        None
    };
    // [trap_react] A noticed trap, shot: the view at its centre, the aim
    // held and the fire key pressed a tick per shot, the legs still.
    let react = if reacts { trap_react::drive(bot, me, view, time, calm, &tuning.traps.react) } else { None };
    // [sprint link] The legs are the trap reaction's, not the play's (`sprint_link_pace`).
    let trap_reacting = react.is_some();
    // The legs: the reflex's when it takes them (a push, breaking sight,
    // a re-peek, the weapon's range, in after a grenade), else the play's.
    if let Some(react) = react {
        intent.go = match react.go {
            Some(at) => {
                intent.pace = Pace::Walk;
                intent.straight = false;
                intent.objective = false;
                Go::To { at, within_m: 0.3 }
            }
            None => Go::Stay,
        };
        intent.crouch |= react.crouch;
    }
    // [traps, A292 S4a] Just after its trap's press the legs stay until the next think re-plans round it (`traps.after_press`);
    // [halt look] a walking placer halts for its look and press, its route kept (`traps.halt_look`).
    let trap_legs = trap.map_or(traps::TrapLegs::Walk, |trap| trap.legs);
    if trap_legs.stay() {
        intent.go = Go::Stay;
    }
    ctx.reacts = reacts;
    ctx.trap = trap;
    ctx.react = react;
    ctx.trap_reacting = trap_reacting;
    ctx.trap_legs = trap_legs;
    ControlFlow::Continue(())
}
