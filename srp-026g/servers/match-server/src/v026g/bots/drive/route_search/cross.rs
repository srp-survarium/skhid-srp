use std::ops::ControlFlow;

use super::ctx::SearchCtx;
use super::super::super::search::Grant;
use super::super::super::tactics::Access;
use super::super::{crossing, long_kept, path};

/// The search for a crossing of zones that stay on, where there is no way or only a long one.
pub(super) fn run(ctx: &mut SearchCtx<'_>) -> ControlFlow<()> {
    let SearchCtx {
        ref mut bot, me, view, tactics, tuning, time, intent, side, objective, at, grant: Grant { ref mut floors, .. }, ref hard,
        ends, there, escaping, ref mut route, ref left,
        ..
    } = *ctx;
    let access = Access { time, side, objective };
    // No way, or a long one past zones on all match: a crossing's
    // search (`crossing.rs`).
    let mut crossed = false;
    let mut second = None;
    // [zone price] The body its crossings are weighed for: the battery's class's spend (`CrossBody::of`).
    // Strictly for `Collect` battery crossings (`intent.zone_ok`), attach intensity-weighted pricing so
    // motor routing and cost evaluation agree with `collect::routed_crossing_on`.
    let mut cross_body = crossing::CrossBody::of(tuning, view, me, bot.features.stock.pools, &bot.features.crossing.armour);
    if intent.zone_ok {
        cross_body = cross_body.with_battery_hurt(super::super::super::hazards::HurtTest::of(&tuning.hazard, tactics.world.grid.body().radius));
    }
    // [no-way crossing] Asked for a no-way its shut landings may make (`crossing::wanted_past_shuts`).
    let mut past_shuts = false;
    if left.is_none()
        && !escaping
        && !there
        && !(route.is_some() && long_kept(bot.features.crossing.long_kept, at, time))
        && let Some((from, to)) = ends
        && (crossing::wanted(
            tactics,
            route.as_ref(),
            from,
            to,
            side,
            objective,
            &cross_body,
        ) || {
            let held_off = crossing::past_shuts_held_off(&bot.features.crossing, time);
            past_shuts = crossing::wanted_past_shuts(tactics, route.as_ref(), from, to, access, hard, held_off);
            past_shuts
        })
    {
        #[cfg(test)]
        if past_shuts {
            crossing::past_shuts::count(crossing::past_shuts::ASKED);
        }
        // [bot traps] The plain search's end stays the proof of a no-way: a crossing found and refused is not it.
        let plain_ends = path::ends_kept();
        match crossing::start(
            tactics, from, to, access, &cross_body, hard, floors,
        )
        {
            Ok(crossing_route) => {
                #[cfg(test)]
                if past_shuts && crossing_route.is_some() {
                    crossing::past_shuts::count(crossing::past_shuts::FOUND);
                }
                let (kept, line);
                (*route, crossed, kept, line) = crossing::choose(
                    tactics,
                    from,
                    route.take(),
                    crossing_route,
                    &cross_body,
                    access,
                    hard,
                );
                if kept {
                    bot.features.crossing.long_kept = Some((at, time + crossing::LONG_RETRY_MS));
                }
                if let Some(line) = line {
                    bot.logs.nav_log.push(super::super::super::nav_log::Kind::Route, time, line);
                }
                if past_shuts && route.is_none() {
                    crossing::past_shuts_took_nothing(&mut bot.features.crossing, time);
                }
                if past_shuts && let Some(taken) = route.as_ref() {
                    let held = hard.landings().len();
                    let line = crossing::past_shuts_taken(
                        &mut bot.features.crossing,
                        taken,
                        at,
                        cross_body.health(),
                        me.feet,
                        held,
                        time,
                    );
                    bot.logs.nav_log.push(super::super::super::nav_log::Kind::Route, time, line);
                }
            }
            Err(planning) => {
                let plain = route.take();
                second = Some((
                    planning,
                    crossing::Second {
                        plain,
                        body: cross_body.clone(),
                        past_shuts,
                        plain_ends,
                    },
                ));
            }
        }
        plain_ends.put_back();
    }
    ctx.crossed = crossed;
    ctx.second = second;
    ctx.cross_body = cross_body;
    ControlFlow::Continue(())
}
