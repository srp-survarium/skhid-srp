use std::ops::ControlFlow;

use super::ctx::SearchCtx;
use super::super::on_foot::links_off_foot;
use super::super::{body_reach, drive_hard_filter, log_dead_drops_kept, path, stuck, traps, unshut_route_filter};

/// What the searches keep out, hard and soft; the floors they go from and to, and whether the bot has to leave its own first.
pub(super) fn run(ctx: &mut SearchCtx<'_>) -> ControlFlow<()> {
    let SearchCtx { ref mut bot, me, view, tactics, time, press, here, grid, side, objective, at, crossing, route_from, needs_stand, .. } = *ctx;
    let on_foot = bot.goes_on_foot();
    bot.routing.strayed |= !on_foot;
    // Round the spots it got stuck at, if there is a way; else
    // through them (a second search only when there are any).
    // The landings of jumps it gave up: shut to all its searches
    // (a fact about this body, not a preference like the spots).
    log_dead_drops_kept(bot, me.feet, time, true);
    let landings: Vec<stuck::Shut> =
        bot.stuck.shut_landings_from(time, me.feet, true).collect();
    // [unstick.drop_shut_last_resort] A275: the landings less the drops it shut, for a search that finds no way
    // with them (below); only while it holds a drop shut.
    let unshut_landings = bot.stuck.last_resort(&landings);
    // [shut links] The goal's floor: with the feet, the ends the route check judges a trap link by.
    let trap_goal = path::goal_floor(grid, at);
    // [S6] A carrier's body ([`body_reach`]).
    let hard_of = |landings| drive_hard_filter(bot, landings, here, me.feet, trap_goal, grid).with_reach(body_reach(bot, me, time));
    // [held fail-fast] The walk steps it was held at and the match's dead walks, shut one way; the last resort lifts
    // soft/dead walk steps with the dead links' landings, while keeping `GiveUp`-shut walk steps closed during their TTL.
    let walks = bot.stuck.shut_walks(time);
    // A slowed carrier goes round what is too much for him; where nothing else leads on, the last resort tries it. So does a man on foot who
    // may leap; another keeps to his feet to the last.
    let too_much = if on_foot {
        Some(links_off_foot(press, grid))
    } else {
        me.carried.slows_much().then(|| press.strenuous_links.get_or_init(|| path::strenuous_links(grid).into()).clone())
    };
    let keeps_off = too_much.clone().filter(|_| !bot.may_leap());
    let hard = hard_of(landings)
        .shutting_walks(walks)
        .shutting_strenuous_links(too_much)
        .biasing_failing(bot.stuck.failing_landings());
    let unshut = unshut_route_filter(bot, time, &hard, keeps_off, unshut_landings, hard_of);
    let filter = traps::soften(
        bot,
        hard.clone().avoiding(bot.stuck.avoided_for(time, at).chain(view.lying_foes(bot.side)).collect()),
        here,
    );
    let avoiding = filter.has_soft();
    // On no floor (the top of an object, 2.5 m or more above the floors), or in a hole under the floor
    // beside it: plans from the floor it drops to (`ThinkTuning::stranded_start`), its first leg the drop off
    // the edge ([`route_start`]).
    let start_floor = route_from.floor();
    let ends = start_floor.zip(trap_goal);
    // Already on the goal's floor (the nearest to a goal on none):
    // as near as it gets, nothing to search. A stranded body is not on it yet.
    let there = !needs_stand && ends.is_some_and(|(from, to)| from == to);
    // On a floor it may not walk on (in a fire it stepped
    // into, a zone about to come on): out first, the way that
    // leads on to the goal when it is out in time
    // (`Tactics::escape`); the goal is planned from there. Even
    // on the goal's floor: no standing in a fire.
    // Not off a floor of the zones its crossing walks.
    // [hazard.leave_islands] Off a dry island too: no route leads off it but over the zones' ring
    // (`Tactics::on_island`); a crossing walks on over it.
    let escaping = ends.is_some_and(|(from, _)| {
        let island = tactics.on_island(from);
        let refused = !tactics.allowed(from, time, side, objective);
        #[cfg(test)]
        if island && !refused && !crossing {
            super::super::super::tactics::islands::count(super::super::super::tactics::islands::PLANS);
        }
        (refused || island) && !(crossing && (island || tactics.hazards.only_fixed_at(from)))
    });
    ctx.hard = hard;
    ctx.unshut = unshut;
    ctx.filter = filter;
    ctx.avoiding = avoiding;
    ctx.start_floor = start_floor;
    ctx.ends = ends;
    ctx.there = there;
    ctx.escaping = escaping;
    ControlFlow::Continue(())
}
