mod answer;
mod cross;
mod ctx;
mod filters;
mod lane_room;
mod last_resort;
mod leave;
mod plain;
mod settle;
mod threat_detour;
mod trap_fallback;

use std::ops::ControlFlow;

use super::ctx::{DriveCtx, RoutePlan};
use super::{Decision, REPLAN_MOVED_M, RouteEnd, path, route_start};
#[cfg(test)]
use super::{in_flight_counts, search};

/// One step of a granted search ([`SEARCH_STAGES`]); it breaks where the search has its outcome and the stages after it are not
/// to run.
type SearchStage = fn(&mut ctx::SearchCtx<'_>) -> ControlFlow<()>;

/// A granted search's stages, one a file, in the order they run: the order is behaviour (each spends the same grant's floors, and
/// the last search's end is the proof of a no-way).
const SEARCH_STAGES: &[SearchStage] = &[
    filters::run,
    lane_room::run,
    plain::run,
    last_resort::run,
    trap_fallback::run,
    threat_detour::run,
    cross::run,
    leave::run,
    settle::run,
];

/// The route search, one stage of the drive: the answer of a search that went on over several polls, or why none starts this tick,
/// or a search granted this poll ([`SEARCH_STAGES`]), and the route it gives.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx {
        ref mut bot, ref me, view, tactics, tuning, time, ref mut searching, ref mut lanes, here, intent, zone_out, ref mut plan,
        ..
    } = *ctx;
    let Some(plan) = plan else {
        return ControlFlow::Continue(());
    };
    let RoutePlan { at, replan, in_flight, no_way, .. } = *plan;
    // The answer of its search that went on over several polls, if
    // it is for this goal (it walks the way so far meanwhile).
    let found = bot
        .features.crossing.found
        .take()
        .filter(|f| f.goal.distance_xz(at) <= REPLAN_MOVED_M);
    // Its own search under way: for this goal, else no longer
    // wanted.
    let waiting = match searching.own_under_way(bot.team, bot.place) {
        Some(goal) => {
            let still = goal.distance_xz(at) <= REPLAN_MOVED_M;
            if !still {
                bot.routing.dropped.dropped(time, goal, at);
                searching.drop_own(bot.team);
            }
            still
        }
        None => false,
    };
    // Given up in its pocket, its goal outside it: no search (the grid
    // has no way, and the next goal is no different): the bot stays, the
    // escape's tries are spent (`escape.rs`, `stuck::SelfKill` at the end).
    let shut_in = bot
        .stuck
        .escape
        .as_ref()
        .is_some_and(|escape| escape.trapped().gave_up)
        && {
            let grid = &tactics.world.grid;
            let from = here.and_then(|n| grid.pocket_of(n));
            from.is_some()
                && from != path::goal_floor(grid, at).and_then(|g| grid.pocket_of(g))
        };
    // The bench's count of the given-up episodes: the tick a bot becomes shut in.
    #[cfg(test)]
    {
        if shut_in && !bot.bench.bench_shut_in {
            search::asks::count(search::asks::Ask::Episodes);
        }
        bot.bench.bench_shut_in = shut_in;
    }
    // Why it has no route, if it has none after this.
    let mut no_route = path::NoRoute::Searched;
    let found = answer::within_lane_cap(bot, tactics, tuning, time, found);
    // Standing on no floor, over the nearest floor by more than `OFF_ROUTE_HEIGHT_M` (a prop or pipe 1.5-2.5 m
    // above the floor `locate` found), or under it by more than a walked leg allows ([`route_start`]): prepend
    // `me.feet` so the drop leg off the edge stays on the route.
    let route_from = route_start(&tactics.world.grid, here, me.feet, bot.motor.feel.off_walk_below_m);
    let needs_stand = route_from.stands();
    if let Some(found) = found {
        answer::walk(bot, me, tactics, tuning, time, intent, needs_stand, found);
    } else if replan && (no_way || shut_in) {
        #[cfg(test)]
        if shut_in {
            search::asks::count(search::asks::Ask::Skipped);
        }
        bot.end_route(RouteEnd::NoWay, time);
        no_route = if shut_in {
            path::NoRoute::ShutIn
        } else {
            path::NoRoute::NoWay
        };
    } else if replan && in_flight {
        // [N1] In the air (a fall, a drift's drop, a jump): no search from there; the route it has meanwhile.
        #[cfg(test)]
        in_flight_counts::held_tick();
        no_route = path::NoRoute::Searching;
    } else if waiting || (replan && !searching.may_start(bot.team)) {
        #[cfg(test)]
        if !waiting {
            search::queue::add(bot.team, search::queue::STARVED, 1);
            searching.starved(bot.team);
            bot.bench.bench_starved_polls += 1;
        }
        // Its search goes on, or none left to this poll: the old
        // route meanwhile.
        no_route = if waiting {
            path::NoRoute::Searching
        } else {
            path::NoRoute::Starved
        };
    } else if let Some(grant) = replan.then(|| searching.grant(bot.team, bot.place)).flatten() {
        let mut search =
            ctx::SearchCtx::open(bot, me, view, tactics, tuning, time, lanes, here, intent, zone_out, *plan, route_from, grant);
        for stage in SEARCH_STAGES {
            if stage(&mut search).is_break() {
                break;
            }
        }
        no_route = search.no_route;
    }
    plan.no_route = no_route;
    ControlFlow::Continue(())
}
