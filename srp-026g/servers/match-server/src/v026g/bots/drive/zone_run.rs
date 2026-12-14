use std::ops::ControlFlow;

use super::ctx::{DriveCtx, aim_from};
use super::{Decision, EscapeWhy, Gates, LegsWhy, Pace, Vec3, resolve_escape_and_traps, traps};

/// Off a floor a zone hurts on now, at the legs' top speed; an escape lets go of what slows it.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, tactics, time, here, reacts, trap, react, eye, aim, ref mut intent, ref mut over, .. } = *ctx;
    let aim_at = |p: Vec3| aim_from(eye, p);
    // [zones] On a floor a zone hurts on now, the legs escape (`HazardTuning::run_out`, `Pace::Escape(EscapeWhy::Zone)`): the walk out is at the legs' top speed, the
    // sprint on any route, and the fight goes on (`escape_legs`). The zones kill by a pool that runs out in 4-5 s; a player runs out of a toxic cloud.
    let zone_legs_free = over.legs.is_none_or(|l| matches!(l.why, LegsWhy::Stand));
    if reacts {
        let hurt = here.is_some_and(|node| {
            tactics.hazards.on_at(node, time) || tactics.hazards.hits_feet(&tactics.world.grid, node, me.feet, time)
        });
        if !Gates::keeps_zone_take_stance(&intent) && Gates::runs_out(intent.pace, hurt, zone_legs_free) {
            intent.pace = Pace::Escape(EscapeWhy::Zone);
            intent.crouch = false;
            #[cfg(test)]
            super::super::hazards::damage_zone_fixes::asked_by(bot.team, || super::super::hazards::damage_zone_fixes::count(super::super::hazards::damage_zone_fixes::Ev::RunOut));
        }
    }
    // [Pace::Escape] Out of somewhere first: what of the reflex's wish slows the legs is let go, by the reason (`escape_legs`),
    // and trap/trap_react looks, presses (`AIM`/`FIRE`/`USE`/quick-slot) and crouch are skipped so sprint is never lost.
    let view_held = bot.reflex.view_held();
    let trap_look_aim = trap.and_then(|t| t.look).map(|look| match look {
        traps::LookAt::Point(point) => aim_at(point),
        traps::LookAt::Angles { yaw, pitch } => (yaw, pitch),
    });
    let react_look_aim = react.and_then(|r| r.look).map(aim_at);
    let resolved = resolve_escape_and_traps(
        intent.pace,
        over,
        &mut bot.keying.press,
        &mut intent.crouch,
        aim,
        view_held,
        trap.map_or(0, |t| t.key),
        trap.and_then(|t| t.crouch),
        trap_look_aim,
        react.map_or(0, |r| r.keys),
        react_look_aim,
    );
    if resolved.hold_fire {
        bot.reflex.hold_fire(time);
    }
    if resolved.clear_aim {
        bot.reflex.clear_aim();
    }
    if resolved.clear_track {
        bot.motor.view.track = None;
    } else if matches!(intent.pace, Pace::Escape(EscapeWhy::Grenade)) && view_held && resolved.aim.is_some() {
        log::debug!("bot {} keeping pinned throw aim during EscapeWhy::Grenade", bot.place);
    }
    let aim = resolved.aim;
    ctx.zone_legs_free = zone_legs_free;
    ctx.aim = aim;
    ControlFlow::Continue(())
}
