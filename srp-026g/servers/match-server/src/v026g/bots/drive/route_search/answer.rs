use super::super::ctx::DriveTick;
use super::super::on_foot::{has_found, or_over_a_leap};
use super::super::{
    Bot, Intent, MatchView, REPLAN_MOVED_M, RouteEnd, Tactics, Tuning, apply_own_trap_checked, body, crossing, door_route, lane_draw,
    stranded_leg, traps,
};

/// [lane draw] A search kept to a drawn lane's room that ended over the lane's cap (the band on L1's cost, or more jumps
/// than L1's leap links): not walked; L1 for the walk, planned at the next tick.
pub(super) fn within_lane_cap(
    bot: &mut Bot,
    tactics: &Tactics,
    tuning: &Tuning,
    time: u32,
    found: Option<crossing::Found>,
) -> Option<crossing::Found> {
    match (found, tuning.spacing.lane_draw) {
        (Some(crossing::Found { goal, route: Some(way), crossed, was_unshut, trap_links_shut }), Some(set)) => {
            let jumps = lane_draw::route_leaps(&way, &tactics.world.grid);
            match bot.features.lane.over_cap(goal, way.length(), jumps, set.away_m.get()) {
                Some(cap) => {
                    bot.logs.nav_log.push(super::super::super::nav_log::Kind::Lane, time, lane_draw::over_cap_line(goal, way.length(), jumps, cap));
                    bot.features.lane.drop_lane();
                    bot.end_route(RouteEnd::Replanned, time);
                    None
                }
                None => Some(crossing::Found { goal, route: Some(way), crossed, was_unshut, trap_links_shut }),
            }
        }
        (found, _) => found,
    }
}

/// The answer of its search that went on over several polls: its route is walked, or its no-way may be proven.
pub(super) fn walk(
    bot: &mut Bot,
    tick: DriveTick<'_>,
    view: &MatchView,
    press: &body::PressMatch,
    intent: Intent,
    needs_stand: bool,
    found: crossing::Found,
) {
    let DriveTick { me, tactics, tuning, time } = tick;
    let crossing::Found { goal, route, crossed, was_unshut, trap_links_shut } = found;
    // [#2081] The way keeps the clearance from the team's own traps, or there is none; a fallback search's way is held
    // to its own reach (`traps::FALLBACK_REACH_M`).
    let fallback = bot.features.traps.fallback_pending.take().is_some_and(|g| g.distance_xz(goal) <= REPLAN_MOVED_M);
    let within = fallback.then_some(traps::FALLBACK_REACH_M);
    let route = if crossed { route } else { or_over_a_leap(bot, tick, intent.objective, route) };
    let checked = traps::own_trap_route_checked(bot, me.feet, route, time, tactics, intent.objective, within);
    let (route, own_trap_refused) = apply_own_trap_checked(bot, tick, view, goal, intent.objective, checked);
    bot.features.crossing.goal = crossed.then_some(goal);
    // Both ends were on floors, from one it may walk on: proven, unless the body's own shut drops are what
    // shut the way (`Stuck::no_way_is_proof`) and the search did not finish on the unshut filter (`was_unshut`).
    // [shut links] Nor while the own traps' links shut some link to it: the route check takes some such legs at the
    // guard's contact, which the narrow fallback's search finds; a search in one poll runs it after the plain one, so
    // the next search for this goal is the fallback's at once.
    if route.is_none() && trap_links_shut {
        bot.features.traps.fallback_first = Some(goal);
    }
    // [zone errand] Nor while zones shut its goal's floor for the moment only.
    let proof = bot.stuck.no_way_is_proof(time) || was_unshut;
    if route.is_none() && !own_trap_refused && !trap_links_shut && proof && !tactics.shut_for_now(goal, me.feet, time) {
        bot.routing.no_ways.prove_no_way(goal, time);
    }
    bench!(bot.bench.answered(crossed));
    has_found(bot, route.as_ref(), press);
    let route = route.map(|route| if needs_stand { stranded_leg(route, me.feet) } else { route });
    bot.set_route(route.map(|route| (door_route(route, tuning, &tactics.world.grid), goal)), time);
    if fallback {
        traps::mark_fallback(bot, time);
    }
}
