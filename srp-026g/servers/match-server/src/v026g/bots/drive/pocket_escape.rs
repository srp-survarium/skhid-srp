use std::ops::ControlFlow;

use super::ctx::DriveCtx;
use super::{Decision, body_reach, escape};
#[cfg(any(test, feature = "jump-test"))]
use super::RouteEnd;

/// Out of a pocket with the goal outside it: the escape's landing is the goal meanwhile.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, tactics, time, intent, reacts, goal, .. } = *ctx;
    // [pockets] On a pocket's floor with its goal out of the pocket (no
    // link of the grid leads out of one), its ways out are tried, each a
    // route with a jump onto the rim (`escape.rs`); the try's landing is its
    // goal meanwhile. Cologne CG-3: a bot stood in pit A aiming all match.
    let goal = if intent.straight || !reacts {
        goal
    } else {
        let grid = &tactics.world.grid;
        #[cfg(any(test, feature = "jump-test"))]
        let had_route = bot.routing.route.is_some();
        let escaping_before = bot.stuck.escape.is_some();
        let reach = body_reach(bot, me, time);
        let may_jump = bot.may_leap() && bot.hits.hurt.may_jump(time);
        let out = escape::tick(
            &mut bot.stuck.escape,
            &mut bot.routing.route,
            grid,
            &tactics.escapes,
            escape::Body {
                place: bot.place,
                side: me.side,
                feet: me.feet,
                may_jump,
                grounded: bot.reckoning.footing == super::super::motor::Footing::Ground,
                reach,
            },
            goal.unwrap_or(me.feet),
            time,
        );
        // [S6] A carrier's escape begun: the exits its walk reaches, for the log.
        if let (false, false, Some(state)) = (escaping_before, reach.sprints(), bot.stuck.escape.as_ref()) {
            let line = super::super::nav_log::carrier_escape_line(me.feet, state.exits_count());
            bot.logs.nav_log.push(super::super::nav_log::Kind::Route, time, line);
        }
        #[cfg(any(test, feature = "jump-test"))]
        if had_route && bot.routing.route.is_none() {
            bot.route_ended(RouteEnd::EscapeStep, time);
        }
        if bot.logs.tracing {
            for event in &out.events {
                bot.logs.traced.push(escape::trace(time, bot.place, grid, event));
            }
        }
        bench!(bot.bench.in_pocket(out.goal.is_some()));
        out.goal.or(goal)
    };
    ctx.goal = goal;
    ControlFlow::Continue(())
}
