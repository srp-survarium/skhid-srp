use std::ops::ControlFlow;

use super::ctx::{SearchCtx, fallback_within};
use super::super::{NoWayRetries, apply_own_trap_checked, door_route, no_way_line, path, stranded_leg, traps};
#[cfg(test)]
use super::super::{crossing, why};

/// The search ended: its route is walked, or its no-way is proven for the plays and said in the log.
pub(super) fn run(ctx: &mut SearchCtx<'_>) -> ControlFlow<()> {
    let SearchCtx {
        ref mut bot, me, tactics, tuning, time, side, objective, at, needs_stand, ref hard, ref unshut, avoiding, start_floor, ends,
        there, escaping, ref mut route, unshut_proof, fallback, crossed,
        ..
    } = *ctx;
    #[cfg(test)]
    let grid = ctx.grid;
    // [#2081] The way keeps the clearance from the team's own traps, or there is none (not a way out of a zone); the
    // fallback's way its own reach.
    let within = fallback_within(bot, fallback, at);
    let checked = if escaping {
        traps::OwnTrapRoute::from_plain(route.take())
    } else {
        traps::own_trap_route_checked(bot, me.feet, route.take(), time, tactics, objective, within)
    };
    let (route, own_trap_refused) = apply_own_trap_checked(bot, me, tactics, at, objective, checked, time);
    #[cfg(test)]
    if let Some((from, to)) = ends
        && !escaping
        && !there
    {
        path::request_gap(
            route.is_some(),
            path::Gap::of(grid.position(to).y - grid.position(from).y),
        );
    }
    // [owner-5] A search that found no way: why, for the log (one line per bot, goal and verdict in a match).
    if route.is_none() && !escaping && !there {
        let retried = NoWayRetries {
            stuck_spots: avoiding,
            drop_shuts: unshut.is_some(),
            unshut_proof,
            reach: hard.reach(),
        };
        no_way_line(bot, tactics, (start_floor, ends.map(|(_, to)| to)), at, path::last_end(), retried, (time, side, objective));
    }
    // A goal on no floor near it (`path::goal_floor`), from a start floor,
    // has no way either: no search reaches it.
    let off_floor = start_floor.is_some() && ends.is_none();
    #[cfg(test)]
    if off_floor && route.is_none() && bot.stuck.no_way_is_proof(time) {
        path::off_floor_goals::count();
    }
    // Both ends on floors, from one it may walk on, and no way:
    // proven, for the plays (also with the drops it shut opened again: `unshut_proof`,
    // or `off_floor` where `goal_floor == None` cannot be caused by shut walks).
    if route.is_none()
        && !own_trap_refused
        && (ends.is_some() || off_floor)
        && !escaping
        && !there
        && (bot.stuck.no_way_is_proof(time) || unshut_proof || off_floor)
    {
        bot.routing.no_ways.prove_no_way(at, time);
    }
    #[cfg(test)]
    {
        bot.bench.bench_route = if escaping {
            why::ESCAPE
        } else if crossed && crossing::last_ring() {
            why::RING
        } else if crossed {
            why::CROSS
        } else {
            why::PLAIN
        };
    }
    let route = route.map(|route| if needs_stand { stranded_leg(route, me.feet) } else { route });
    bot.set_route(route.map(|route| (door_route(route, tuning, &tactics.world.grid), at)), time);
    if fallback && bot.routing.route.is_some() {
        traps::mark_fallback(bot, time);
    }
    bot.features.crossing.goal = crossed.then_some(at);
    ControlFlow::Continue(())
}
