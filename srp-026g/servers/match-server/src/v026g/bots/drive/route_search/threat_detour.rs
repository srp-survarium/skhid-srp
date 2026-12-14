use std::ops::ControlFlow;

use super::ctx::SearchCtx;
use super::super::super::search::Grant;
use super::super::super::tactics::Access;
use super::super::{Arc, corridor_keeps_plain_exposure, stuck, threat, traps};
#[cfg(test)]
use super::super::{known_enemies, path};

/// The way round the lanes held by enemy shooters, in place of a route long exposed to them, where it is not much longer.
pub(super) fn run(ctx: &mut SearchCtx<'_>) -> ControlFlow<()> {
    let SearchCtx {
        ref bot, me, tactics, tuning, time, grid, side, objective, at, grant: Grant { ref mut floors, ref mut overdraft, .. },
        ref hard, ends, there, escaping, ref mut route, ref left,
        ..
    } = *ctx;
    // A held shooter's lane (K1, `threat.rs`): a route that runs
    // through it for long gets a local detour round the lane
    // (searched from 13 m before it to 13 m after it, spliced in)
    // where that is not much longer; else the plain route is kept
    // and walked fast (`threat.sprint` below). A route that
    // crosses no lane is the plain route and costs no search; one
    // past this poll's floors is not looked at.
    let mut detour = None;
    if !escaping
        && !there
        && left.is_none()
        && bot.control.reacts()
        && !bot.dangers.threat.is_empty()
        && let Some(plain) = route.as_ref()
    {
        let seen = threat::exposure(plain, bot.motor.heights(), |p| bot.dangers.threat.exposed_at(grid, p), &[me.feet, at]);
        threat::checked(&seen);
        if seen.metres > threat::EXPOSED_M
            && let Some((n0, n1)) = ends
            && n0 != n1
        {
            // [K1 A2] The way weighed round his lanes on the whole
            // route (the regions' search, a covered region's walk
            // costing `lane_cost` more), the floors searched in that
            // room only: kept when not much longer than the plain
            // route and less exposed.
            let regions = tactics.regions();
            let free = threat::free_regions(&bot.dangers.threat, tactics, n0, n1);
            let start = grid.position(n0);
            let room = threat::costed_corridor(
                grid,
                regions,
                regions.of(n0),
                regions.of(n1),
                &bot.dangers.threat,
                &free,
                tuning.threat.lane_cost,
                |r| tactics.region_allowed_from(r, time, side, objective, start),
            );
            if let Some(room) = room {
                if corridor_keeps_plain_exposure(
                    grid,
                    regions,
                    plain,
                    bot.motor.heights(),
                    &seen,
                    &bot.dangers.threat,
                    &free,
                    &room,
                ) {
                    log::trace!(
                        "k1 whole_route skipped: corridor keeps plain route's exposed regions (bot {})",
                        bot.place
                    );
                    threat::searched(threat::Searched::TooLong);
                    threat::spent(0, seen.metres, seen.metres);
                } else {
                // The plain route's soft rules (the stuck spots, the
                // traps it noticed), kept to the room; the fine search
                // weighs the lanes and the soft rules as costs.
                let soft = traps::soften(
                    bot,
                    hard.clone().avoiding(bot.stuck.avoided_for(time, at).collect()),
                    Some(n0),
                )
                .keeping_to(Arc::new(room), tactics.region_lookup());
                let avoid = soft.weighing_threat(bot.dangers.threat.clone(), start, grid.position(n1), tuning.threat.lane_cost);
                // Its own floors (`whole_route_floors`), not what the
                // poll's other searches left: with the remainder it ran
                // out in 29 of 30 searches at about 1,900 floors (p1-bench,
                // 2026-10-29). Booked to the poll all the same (the grant's
                // floors, then past them: `Overdraft`), so the searches after
                // it in this poll wait.
                let cap = tuning.threat.whole_route_floors as usize;
                let mut mine = cap;
                #[cfg(test)]
                let _k1 = path::tag::Scope::new(path::tag::K1);
                let way = tactics.start_route(n0, n1, Access { time, side, objective }, &avoid, &mut mine);
                overdraft.spend(floors, cap - mine);
                let mut kept_m = seen.metres;
                match way {
                    Ok(Some(round)) if stuck::worth_round(round.length(), plain.length()) => {
                        let less = threat::exposure(&round, bot.motor.heights(), |p| bot.dangers.threat.exposed_at(grid, p), &[me.feet, at]);
                        if less.metres < seen.metres {
                            threat::searched(threat::Searched::Round);
                            #[cfg(test)]
                            {
                                use threat::detour_path_tally as dp;
                                let known = known_enemies(bot, time, dp::KNOWN_MS);
                                let h = bot.motor.heights();
                                let (pm, rm) = (plain.length(), round.length());
                                let near = (dp::near_m(plain, h, 0.0, pm, &known), dp::near_m(&round, h, 0.0, rm, &known));
                                dp::record(bot.team, pm, rm, near.0, near.1);
                            }
                            threat::rounded(bot.place, time, round.length() - plain.length());
                            kept_m = less.metres;
                            detour = Some(round);
                        } else {
                            // No less exposed than the way through: counted with the long ones.
                            threat::searched(threat::Searched::TooLong);
                        }
                    }
                    Ok(Some(_)) => threat::searched(threat::Searched::TooLong),
                    Ok(None) => threat::searched(threat::Searched::NoWay),
                    Err(_) => threat::searched(threat::Searched::Budget),
                }
                threat::spent(cap - mine, seen.metres, kept_m);
                }
            } else {
                threat::searched(threat::Searched::NoWay);
            }
        }
    }
    if detour.is_some() {
        *route = detour;
    }
    ControlFlow::Continue(())
}
