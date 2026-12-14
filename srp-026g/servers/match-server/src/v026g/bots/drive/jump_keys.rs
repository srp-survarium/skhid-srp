use std::ops::ControlFlow;

use super::ctx::{DriveCtx, LiftKeys, LIFT_WANTS};
use super::{
    Decision, JumpBy, RiserStep, RouteEnd, goal_is_on_landing, jumping, key, motor, riser_counts, riser_gait,
    trap_react,
};

/// Lining up, the quick slots, the tick's jump (the route's, a hop, a trap, a riser), and the jump key held.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, tactics, tuning, time, walking_aimed, lift, ref mut decision, .. } = *ctx;
    let LiftKeys { face: lift_face, asked: lift_asked, stepped: lift_stepped, guarded: lift_guarded, paced: lift_paced, fired: lift_fired, overridden: lift_overridden } = lift;
    // Lining up for a jump of its route, and in it: standing (a crouched
    // body seldom jumps: 9 route jumps of 12 pressed crouched did in the
    // owner's matches, 6 unstick jumps of 23, against 149 of 159 standing;
    // `player_bots_stuck.md` §8.9), and no sprint.
    // A sprint jump is run up to at a sprint (`Feel::band_jump_gate`), and a forecast press's sprint walk-in too (`Motor::lined_keys`).
    decision.keys = bot.motor.lined_keys(decision.keys);
    bot.keying.key_tick.after(super::super::key_sources::Stage::LiningUp, decision.keys);
    if decision.keys & key::QUICK[0] != 0 {
        bot.features.stock.medkits_used = bot.features.stock.medkits_used.saturating_add(1);
    }
    for (quick, bit) in key::QUICK.into_iter().enumerate() {
        if decision.keys & bit != 0 {
            bot.features.stock.pantry.pressed(quick, time);
        }
    }
    let by = bot.motor.jumped().map(|by| match by {
        JumpBy::Route => "route",
        JumpBy::Hop => "hop",
    });
    // [trap_react] A noticed trap on the route, a little ahead: the same jump.
    // [2d] A carried route jump's clip: no other jump goes out (`jump_carry`); the trap's jump waits for it.
    let by = if bot.motor.route_jump.carrying {
        None
    } else {
        by.or_else(|| (bot.control.reacts() && trap_react::jump_due(bot, me, time, &tuning.traps.react)).then_some("trap"))
    };
    // [C2 riser] A route's walk up a 0.76-0.80 m riser (`WalkGait::SprintOrJump`): sprint into it, else a walking jump at it.
    let by = match riser_gait(bot, me, &mut decision.keys, time, Some(&tactics.world.grid), tuning) {
        Some(RiserStep::Press(line)) if by.is_none() && !bot.motor.route_jump.carrying => {
            // [S6] The riser's press and why it is pressed, not sprinted into, for the log.
            bot.logs.nav_log.push(super::super::nav_log::Kind::Jump, time, line);
            Some("riser")
        }
        // [fix-move, owner-16 row 2] Neither the sprint nor a press it can make: its top is shut to this body's searches until its
        // next think and the route is planned again from here (a way round, or this riser again once the sprint is the body's),
        // as a sprint link the client refuses now is ([A386] `Walked::JumpRefused`); the refusal goes to the log.
        Some(RiserStep::Refused { top, line }) if by.is_none() && !bot.motor.route_jump.carrying && bot.control.reacts() => {
            let hold_ms = tuning.think.think_ms.1;
            let route_goal = bot.routing.route.as_ref().map(|&(_, at)| at);
            bot.logs.nav_log.push(super::super::nav_log::Kind::Route, time, line);
            bot.stuck.refused_jump(time, top, hold_ms);
            if let Some(at) = route_goal
                && goal_is_on_landing(top, at)
            {
                bot.routing.no_way = Some((at, time + hold_ms));
                #[cfg(test)]
                {
                    bot.bench.bench_no_way_why = "riser refused";
                }
                log::debug!(
                    "player {} at {} ms: RiserStep::Refused with goal {:?} on riser top {:?}: holding no_way for {} ms",
                    me.place,
                    time,
                    at.to_array(),
                    top.to_array(),
                    hold_ms
                );
            }
            bot.end_route(RouteEnd::JumpRefused, time);
            riser_counts::note(5);
            by
        }
        _ => by,
    };
    bot.keying.key_tick.after(super::super::key_sources::Stage::Riser, decision.keys);
    if lift_face {
        let stage = if walking_aimed {
            motor::lifts::Keys::AimedWalk
        } else if !lift_asked {
            motor::lifts::Keys::MotorOff
        } else if !lift_stepped {
            motor::lifts::Keys::SideStep
        } else if !lift_guarded {
            motor::lifts::Keys::LipGuard
        } else if !lift_paced {
            motor::lifts::Keys::PaceOrStance
        } else if !lift_fired {
            motor::lifts::Keys::Fire
        } else if !lift_overridden {
            motor::lifts::Keys::OverrideKeys
        } else if decision.keys & LIFT_WANTS != LIFT_WANTS {
            motor::lifts::Keys::Lining
        } else {
            motor::lifts::Keys::Held
        };
        motor::lifts::keys(stage);
    }
    decision.keys = jumping(bot, decision.keys, by, me.feet, time);
    bot.keying.key_tick.after(super::super::key_sources::Stage::Jump, decision.keys);
    ControlFlow::Continue(())
}
