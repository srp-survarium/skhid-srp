use std::ops::ControlFlow;

use super::ctx::{DriveCtx, RoutePlan};
use super::{Decision, RouteEnd, REPLAN_MOVED_M, can_there_step, replan_moved_m};
#[cfg(test)]
use super::why;

/// A goal in a line or a step away, or none: the motor's decision at once. Else the walk's [`RoutePlan`] begins.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx {
        ref mut bot, ref me, tactics, time, here, intent, goal, keeps_route, aim, pose, ref mut aiming_still, ref mut decision,
        ref mut plan,
        ..
    } = *ctx;
    match goal {
        // A step or two in a line the play vouches for: by keys, no route.
        Some(at) if intent.straight => {
            bot.end_route(RouteEnd::Straight, time);
            *decision = bot.motor.step_to(&pose, at, aim);
        }
        Some(asked) => {
            let at = asked;
            // Its goal moved while it walks a crossing's zone (a route leg's
            // next point, a play's new goal): the crossing is walked on till
            // it is off the zone's floors, then it plans to the new goal. An
            // escape from inside took the nearest way out instead: on
            // Mamayev Kurgan's batteries one led down a 4 m drop into a zone
            // of 0.25 a second (`crossing.rs`).
            let at = match bot.features.crossing.goal {
                Some(crossed)
                    if crossed.distance_xz(at) > REPLAN_MOVED_M
                        && bot.routing.route.is_some()
                        && here.is_some_and(|node| tactics.hazards.only_fixed_at(node)) =>
                {
                    crossed
                }
                _ => at,
            };
            #[cfg(test)]
            if at != asked {
                bot.bench.bench_why |= why::WALK_ON;
            }
            // [pull unknown] A route cut back before a leg that failed ahead (`Bot::leg_cut`): planned again now, walked meanwhile.
            let replan_m = replan_moved_m(me.feet.distance_xz(at));
            let replan = bot.routing.leg_cut.is_some()
                || bot
                    .routing.route
                    .as_ref()
                    .is_none_or(|(_, planned)| planned.distance_xz(at) > replan_m);
            if replan
                && let Some(stop_m) = can_there_step(&intent, at, me.feet, bot.motor.feel.arrive_m, tactics, time, bot.side)
            {
                log::trace!(
                    "player {} at {} ms: same-floor micro-step to {:?} ({:.2} m > {:.2} m)",
                    me.place,
                    time,
                    at.to_array(),
                    me.feet.distance_xz(at),
                    stop_m
                );
                bot.end_route(RouteEnd::Straight, time);
                bot.routing.no_ways.release_hold();
                *decision = bot.motor.step_to(&pose, at, aim);
            } else {
                *plan = Some(RoutePlan::to(at, replan));
            }
        }
        None => {
            if !keeps_route {
                bot.end_route(RouteEnd::NoGoal, time);
            }
            *decision = match aim {
                Some(aim) => {
                    *aiming_still = true;
                    bot.motor.aim_still(&pose, aim)
                }
                None => bot.motor.stand(&pose, &mut bot.rng),
            };
        }
    }
    ControlFlow::Continue(())
}
