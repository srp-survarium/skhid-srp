use std::ops::ControlFlow;

use super::ctx::{SearchCtx, fallback_within};
use super::super::{Pending, door_route, path, stranded_leg, traps};
#[cfg(test)]
use super::super::why;

/// A search past this poll's floors is left under way, the crossing's or the plain one's; the bot walks the way it has so far.
pub(super) fn run(ctx: &mut SearchCtx<'_>) -> ControlFlow<()> {
    let SearchCtx {
        ref mut bot, me, tactics, tuning, time, side, objective, at, needs_stand, ref mut grant, ref mut hard, ref mut unshut,
        ref mut filter, ends, ref lane_room, ref mut left, lane_dropped, unshut_proof, unshut_ran, left_was_unshut, fallback,
        ref mut second, ref cross_body, ref mut no_route,
        ..
    } = *ctx;
    if let (Some((planning, second)), Some(ends)) = (second.take(), ends) {
        // It goes on at the next polls; the plain route (a long
        // one) meanwhile, else the old one.
        if let Some(plain) = traps::own_trap_route(bot, me.feet, second.plain.clone(), time, tactics, objective) {
            #[cfg(test)]
            {
                bot.bench.bench_route = why::PLAIN;
            }
            let plain = if needs_stand { stranded_leg(plain, me.feet) } else { plain };
            bot.set_route(Some((door_route(plain, tuning, &tactics.world.grid), at)), time);
            bot.features.crossing.goal = None;
        }
        *no_route = path::NoRoute::Searching;
        grant.leave_under_way(Pending {
            place: bot.place,
            goal: at,
            time,
            side,
            objective,
            ends,
            filter: hard.clone(),
            hazards: tactics.hazards.version(),
            planning,
            body: cross_body.clone(),
            second: Some(second),
            unshut: None,
            was_unshut: unshut_proof,
            falls_closed: Vec::new(),
        });
        ControlFlow::Break(())
    } else if let (Some((round, planning)), Some(ends)) = (left.take(), ends) {
        // It goes on at the next polls (`Bots::go_on_searching`).
        // Meanwhile the way so far, as Detour's partial paths:
        // toward the goal, not standing (else the old route).
        let filter = std::mem::take(if round { filter } else { hard });
        let within = fallback_within(bot, fallback, at);
        if let Some(partial) =
            traps::own_trap_route_within(bot, me.feet, tactics.partial_route(&planning, ends, time, side, objective, &filter), time, tactics, objective, within)
        {
            #[cfg(test)]
            {
                bot.bench.bench_route = why::PLAIN;
            }
            let partial = if needs_stand { stranded_leg(partial, me.feet) } else { partial };
            bot.set_route(Some((door_route(partial, tuning, &tactics.world.grid), at)), time);
            if within.is_some() {
                traps::mark_fallback(bot, time);
            }
            #[cfg(test)]
            {
                bot.bench.bench_on_partial = true;
            }
        }
        let pending_unshut = if unshut_ran || (lane_room.is_some() && !lane_dropped) {
            None
        } else {
            unshut.take()
        };
        *no_route = path::NoRoute::Searching;
        grant.leave_under_way(Pending {
            place: bot.place,
            goal: at,
            time,
            side,
            objective,
            ends,
            filter,
            hazards: tactics.hazards.version(),
            planning,
            body: cross_body.clone(),
            second: None,
            unshut: pending_unshut,
            was_unshut: left_was_unshut || unshut_proof,
            falls_closed: Vec::new(),
        });
        ControlFlow::Break(())
    } else {
        ControlFlow::Continue(())
    }
}
