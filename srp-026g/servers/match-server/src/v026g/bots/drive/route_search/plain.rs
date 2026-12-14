use std::ops::ControlFlow;

use super::ctx::SearchCtx;
use super::super::super::search::Grant;
use super::super::{REPLAN_MOVED_M, crossing, lane_draw, path, stuck};

/// The way out of a floor it may not stay on, or the plain search: round the stuck spots and the traps it noticed, else through
/// them; without the lane's room where that gives no way within its cap.
pub(super) fn run(ctx: &mut SearchCtx<'_>) -> ControlFlow<()> {
    let SearchCtx {
        ref mut bot, me, view, tactics, tuning, time, zone_out, grid, side, objective, at, grant: Grant { ref mut floors, .. },
        ref hard, ref mut filter, avoiding, ends, there, escaping, ref lane_room, ref mut plain_filter,
        ..
    } = *ctx;
    // Left under way past this poll's floors: whether round the
    // spots, and the search.
    let mut left = None;
    let mut route = if escaping {
        // [A390] By any way when its pool falls (`crossing::escape_borne`): the landings it gave up open again.
        let body = crossing::CrossBody::of(tuning, view, me, bot.features.stock.pools, &bot.features.crossing.armour);
        let spent = bot.stuck.spent_landings();
        let (route, line) = ends.map_or((None, None), |(from, _)| {
            crossing::escape_borne(tactics, from, Some(at), time, side, objective, hard, &body, &spent)
        });
        if let Some((line, note)) = line {
            bot.logs.nav_log.push_as(super::super::super::nav_log::Kind::Route, time, line, note);
        }
        // [bot traps] No way out from a floor it may not stand on: no goal is reached from there, the drive's proof of its
        // no-way (`unreachable::after_drive`).
        if route.is_none() && ends.is_some() {
            path::mark_no_exit();
        }
        // [zones] Out of the same zones toward the same goal
        // twice lately: the way there keeps going into them;
        // the goal is given up for the play to choose again.
        if let Some((from, _)) = ends
            && route.is_some()
            && zone_out.is_none()
            && !tactics.hazards.set_of(from).is_none()
            && bot
                .stuck
                .zone_escape(time, tactics.hazards.set_of(from), at)
        {
            bot.routing.no_ways.prove_no_way(at, time);
        }
        route
    } else if there {
        None
    } else if !bot.features.traps.field.is_empty()
        && bot.features.traps.fallback_first.take().is_some_and(|goal| goal.distance_xz(at) <= REPLAN_MOVED_M)
    {
        // [shut links] A search over several polls for this goal ended with no way with trap links shut: the narrow
        // fallback's search, below, at once (`traps::BotState::fallback_first`).
        None
    } else if let Some((from, to)) = ends {
        match tactics.start_route(from, to, time, side, objective, filter, floors) {
            Ok(None) if avoiding => {
                match tactics.start_route(
                    from,
                    to,
                    time,
                    side,
                    objective,
                    hard,
                    floors,
                ) {
                    Ok(route) => route,
                    Err(planning) => {
                        left = Some((false, planning));
                        None
                    }
                }
            }
            // Round them only where that is not much longer
            // (`stuck::worth_round`), else through them.
            Ok(Some(round))
                if avoiding
                    && stuck::may_be_long(
                        round.length(),
                        grid.position(from),
                        grid.position(to),
                    ) =>
            {
                let through = tactics.start_route(
                    from,
                    to,
                    time,
                    side,
                    objective,
                    hard,
                    floors,
                );
                match through {
                    Ok(Some(through))
                        if !stuck::worth_round(round.length(), through.length()) =>
                    {
                        Some(through)
                    }
                    _ => Some(round),
                }
            }
            Ok(route) => route,
            Err(planning) => {
                left = Some((avoiding, planning));
                None
            }
        }
    } else {
        None
    };
    // [lane draw] No way in L2's room (a region link the body's reach refuses), or its route over the cap (the band
    // on L1's cost, or more jumps than L1's leap links): the plain search, and L1 for the walk.
    let over_cap = lane_room
        .as_ref()
        .zip(route.as_ref())
        .filter(|(room, way)| room.cap.over(way.length(), lane_draw::route_leaps(way, &tactics.world.grid)));
    if let Some((room, way)) = over_cap {
        let line = lane_draw::over_cap_line(at, way.length(), lane_draw::route_leaps(way, &tactics.world.grid), room.cap);
        bot.logs.nav_log.push(super::super::super::nav_log::Kind::Lane, time, line);
    }
    let mut lane_dropped = false;
    if let (Some(plain), Some((from, to))) = (plain_filter.take(), ends)
        && (route.is_none() || over_cap.is_some())
        && left.is_none()
    {
        bot.features.lane.drop_lane();
        lane_dropped = true;
        *filter = plain;
        match tactics.start_route(from, to, time, side, objective, filter, floors) {
            Ok(found) => route = found,
            Err(planning) => left = Some((true, planning)),
        }
    }
    ctx.route = route;
    ctx.left = left;
    ctx.lane_dropped = lane_dropped;
    ControlFlow::Continue(())
}
