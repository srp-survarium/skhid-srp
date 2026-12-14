use std::ops::ControlFlow;

use super::ctx::DriveCtx;
use super::{Decision, RouteEnd, apply_leg_relay, crossing, path};

/// The route's next legs, tested before the body walks them: one that fails is laid again, or the route is cut or ended.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, tactics, time, plan, .. } = *ctx;
    if plan.is_none() {
        return ControlFlow::Continue(());
    }
    // [no-way crossing] A crossing past its shut landings: its end (its route done or another), the health then.
    let route_goal = bot.routing.route.as_ref().map(|&(_, at)| at);
    if let Some(line) = crossing::past_shuts_ended(&mut bot.features.crossing, route_goal, me.health, me.feet, time) {
        bot.logs.nav_log.push(super::super::nav_log::Kind::Route, time, line);
    }
    // [pull unknown] The legs the route kept straight with no walk test: tested before the body walks them (the one it is
    // on and the next), from the poll's walk budget. One failing ahead cuts the route back to its foot: the body walks on
    // along the verified legs while a plan from it is made (`Bot::leg_cut`: a search due at once, the cut route kept
    // meanwhile). One failing under the body ends the route; the body plans again from where it is, and stands meanwhile
    // (no step on toward the leg's lip).
    let leg_check = bot.routing.route.as_mut().map(|(route, _)| route.verify_ahead(&mut |a, b| tactics.world.grid.pull_walk_verdict(a, b)));
    // [pull unknown] A failing leg laid again in place from the search's own floors of it (`Route::relaid_leg`): the route
    // goes on, no search. Only when it cannot be (no floors kept, no way between them) — or when it repeats a recent relay
    // on the same leg — the handling below.
    let relaid = match leg_check {
        Some(path::LegCheck::FailsAhead { leg, from, to, .. }) | Some(path::LegCheck::FailsUnderBody { leg, from, to }) => {
            let under_body = matches!(leg_check, Some(path::LegCheck::FailsUnderBody { .. }));
            let grid = &tactics.world.grid;
            let laid = bot.routing.route.as_ref().and_then(|(route, _)| route.relaid_leg(leg, grid, me.feet, &|a, b| grid.pull_walk_verdict(a, b)));
            apply_leg_relay(bot, me.feet, from, to, under_body, laid, time)
        }
        _ => false,
    };
    match leg_check.filter(|_| !relaid) {
        Some(path::LegCheck::FailsAhead { from, to, start, .. }) => {
            if let Some((route, _)) = bot.routing.route.as_mut() {
                route.cut_before(start);
            }
            bot.routing.leg_cut = Some(time);
            let line = format!(
                "nav: route leg {} -> {} unwalked by the client's walk (ahead): route cut back to its foot, walked on while it plans again from {}",
                super::super::nav_log::at(from),
                super::super::nav_log::at(to),
                super::super::nav_log::at(me.feet)
            );
            bot.logs.nav_log.push(super::super::nav_log::Kind::Route, time, line);
        }
        Some(path::LegCheck::FailsUnderBody { from, to, .. }) => {
            let line = format!(
                "nav: route leg {} -> {} unwalked by the client's walk (the body on it): planned again from {}",
                super::super::nav_log::at(from),
                super::super::nav_log::at(to),
                super::super::nav_log::at(me.feet)
            );
            bot.logs.nav_log.push(super::super::nav_log::Kind::Route, time, line);
            bot.end_route(RouteEnd::LegUnwalked, time);
        }
        Some(path::LegCheck::Clear) | None => {}
    }
    ControlFlow::Continue(())
}
