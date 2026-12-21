use std::ops::ControlFlow;

use super::ctx::DriveCtx;
use super::{Decision, Go, Pace, AVOID_ARRIVE_M, carrier_strike};

/// Out of an enemy carrier's strike.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, view, tactics, time, reacts, held, ref mut intent, ref mut over, ref mut aim, .. } = *ctx;
    // [patch 143] An enemy carrier it sees within his strike's reach (`carrier_strike.rs`): out of it, whatever the play
    // wants; the reflex still aims and fires at him. A grenade's blast (below) comes first. The battery in his hands is
    // what it sees of him.
    if reacts && !held {
        let carriers = bot.memory.all_seen(time, view.clock).into_iter().filter_map(|track| {
            let him = view.place(track.who())?;
            (him.team != me.team && him.carrying.is_some()).then_some((track.who(), track.at()))
        });
        let reach = carrier_strike::reach_m(carrier_strike::melee_distance_m(), tactics.world.grid.body().radius);
        let keep = carrier_strike::keep_off(me.feet, carriers, reach);
        if let Some((_, to)) = keep {
            bot.measured.carrier_keep.ticks += 1;
            bot.measured.carrier_keep.began += u32::from(!bot.walking.carrier_keeping);
            if tactics.fine_goal(to, time, bot.map_side) {
                if bot.reflex.cancel_unpressed_throw("carrier_strike") {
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
            } else {
                bot.measured.carrier_keep.no_way += 1;
            }
        }
        bot.walking.carrier_keeping = keep.is_some();
    } else {
        bot.walking.carrier_keeping = false;
    }
    ControlFlow::Continue(())
}
