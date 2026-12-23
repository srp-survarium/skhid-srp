use std::ops::ControlFlow;

use super::ctx::DriveCtx;
use super::{BlastAround, Decision, Go, Pace, AVOID_ARRIVE_M, grenade_threat};

/// Out of a grenade's blast.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, view, tactics, tuning, time, reacts, ref mut intent, ref mut over, ref mut aim, .. } = *ctx;
    // [grenade_avoid] A grenade it knows of that lands or lies within its
    // reach: out of the blast first, whatever the play wants (the reflex
    // still aims and fires); `grenade_threat.rs`. The state is read while a
    // grenade is listed or it is not unaware of the last one.
    if reacts
        && (!view.grenades.is_empty()
            || !matches!(bot.features.avoid.state, grenade_threat::GrenadeThreat::Unaware { .. }))
    {
        let around = BlastAround {
            tactics,
            veil: view.smoke.veil(view.clock, &tuning.smoke),
            stuck: &bot.stuck,
            traps: &bot.features.traps,
            side: bot.map_side,
            time,
            objective: intent.objective,
        };
        let tick = grenade_threat::Tick {
            now: time,
            me,
            grenades: &view.grenades,
            bodies: &view.places,
        };
        let action = bot.features.avoid.tick(tick, &tuning.avoid, &mut bot.rng, &around);
        // One trace line for each decision of the avoidance (noticed, set out, no way out, refused).
        if let Some(decision) = bot.features.avoid.decided.take()
            && bot.logs.tracing
        {
            let mut line = decision.trace();
            line["t"] = time.into();
            line["bot"] = bot.place.into();
            bot.logs.traced.push(line);
        }
        if let grenade_threat::Action::Go(to) = action {
            if bot.reflex.cancel_unpressed_throw("grenade_threat") {
                *aim = None;
                over.look_at = None;
                bot.motor.view.track = None;
                bot.motor.view.turn_time = None;
            }
            intent.go = Go::To {
                at: to,
                within_m: AVOID_ARRIVE_M,
            };
            intent.crouch = false;
            intent.pace = Pace::Run;
            intent.objective = false;
            intent.straight = false;
        }
    }
    ControlFlow::Continue(())
}
