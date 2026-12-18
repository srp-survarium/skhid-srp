use std::ops::ControlFlow;

use super::ctx::{DriveCtx, RoutePlan};
use super::{Arc, Decision, RouteEnd, IN_FLIGHT_HOLD_MS, REPLAN_MOVED_M, body, crossing, motor, path, stuck, threat};
#[cfg(test)]
use super::in_flight_counts;

/// Whether the walk is planned again this tick, and why: the goal moved, a crossing given up, a zone shut ahead, a lane held ahead.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, view, tactics, tuning, time, ref mut route_prog, intent, ref mut plan, .. } = *ctx;
    let Some(plan) = plan else {
        return ControlFlow::Continue(());
    };
    let RoutePlan { at, replan, no_route, .. } = *plan;
    // [zones] A zone ahead on its route that is on when it gets
    // there (one that came on, or it is late): planned again.
    // On a crossing to this goal (`crossing.rs`): its zones' floors
    // are walked.
    let mut crossing = bot
        .features.crossing.goal
        .is_some_and(|goal| goal.distance_xz(at) <= REPLAN_MOVED_M);
    // One that would now leave too little health: stopped, and the
    // escape walks it out (`crossing::still_borne`).
    let mut aborted = false;
    if crossing
        && !replan
        && time >= bot.stuck.zone_checked + stuck::ZONE_CHECK_MS
        && let Some((route, _)) = bot.routing.route.as_mut()
    {
        let (walked, _) = route_prog.of(route, me.feet);
        let mut body = crossing::CrossBody::of(tuning, view, me, bot.features.stock.pools, &bot.features.crossing.armour);
        if intent.zone_ok {
            body = body.with_battery_hurt(super::super::hazards::HurtTest::of(&tuning.hazard, tactics.world.grid.body().radius));
        }
        if !crossing::still_borne(tactics, route, walked, &body) {
            // The log's line: the rest's price against the body (decision-neutral).
            let rest = crossing::hurt_for(tactics, route, walked, route.length(), &body);
            let line = crossing::priced_line("crossing given up", "its rest leaves too little", rest, &body, route.length() - walked);
            bot.logs.nav_log.push(super::super::nav_log::Kind::Route, time, line);
            crossing::count(crossing::Count::Aborted);
            bot.features.crossing.goal = None;
            bot.end_route(RouteEnd::CrossingAborted, time);
            crossing = false;
            aborted = true;
        }
    }
    let replan = replan || aborted;
    let shut = !replan && time >= bot.stuck.zone_checked + stuck::ZONE_CHECK_MS && {
        bot.stuck.zone_checked = time;
        bot.routing.route.as_mut().is_some_and(|(route, _)| {
            tactics.route_shut_ahead(route, me.feet, time, crossing, bot.routing.zone_walk.map(|walk| walk.route))
        })
    };
    if shut {
        // [A395a] The log's line for a walk out whose held route went on across the zone (`route_shut_ahead`).
        if bot.routing.zone_walk.is_some_and(|walk| walk.route == super::super::tactics::WalkRoute::Held)
            && let Some(exit) = tactics.zone_exit(me.feet, time)
        {
            let line = super::super::nav_log::walk_route_shut_line(me.feet, exit.reach());
            bot.logs.nav_log.push(super::super::nav_log::Kind::WalkOut, time, line);
        }
        bot.end_route(RouteEnd::ZoneShut, time);
    }
    let replan = replan || shut;
    // [K1 A3] The team's cover changed since its route was planned
    // (a lane held or cast after it set off): planned again when more
    // than `threat::EXPOSED_M` of its way ahead is in the lanes now.
    // Looked at once a change.
    // `planned_with` moves only when a search runs (the K1 block
    // below), so a replan starved by the poll's budget is asked again
    // the next tick; a way found clear is not looked at again until
    // the cover changes.
    let changed = |was: &Option<Arc<threat::Covered>>| was.as_ref().is_none_or(|was| !Arc::ptr_eq(was, &bot.dangers.threat));
    // The bench's judgment of an A3 replan: its next route against the
    // way ahead it replaced (a new way or the same, less exposed, out
    // of the lanes), once the new route is in place.
    #[cfg(test)]
    if let Some(asked) = bot.features.threat.asked {
        let grid = &tactics.world.grid;
        let (covered, heights) = (&bot.dangers.threat, bot.motor.heights());
        if bot.routing.route_born != asked.born
            && let Some((route, _)) = bot.routing.route.as_mut()
        {
            let (walked, _) = route_prog.of(route, me.feet);
            let now_m = threat::exposure_from(route, walked, heights, |p| covered.exposed_at(grid, p), &[me.feet, at]).metres;
            let left_m = route.length() - walked;
            threat::judged(asked, now_m, left_m);
            bot.features.threat.asked = None;
        } else if time >= asked.time + threat::JUDGE_MS {
            threat::count(threat::Count::ReplanNoRoute);
            bot.features.threat.asked = None;
        }
    }
    // [A342c] A new cue asks for one look, A3's switch off.
    let cue_due = std::mem::take(&mut bot.features.threat.cue_due) && tuning.threat.replan_on_cue;
    let threat_ahead = !replan
        && cue_due
        && !bot.dangers.threat.is_empty()
        && changed(&bot.features.threat.planned_with)
        && changed(&bot.features.threat.clear_with)
        && {
            let grid = &tactics.world.grid;
            let (covered, heights) = (&bot.dangers.threat, bot.motor.heights());
            let exposed = bot.routing.route.as_mut().is_some_and(|(route, _)| {
                let (walked, _) = route_prog.of(route, me.feet);
                let m = threat::exposure_from(route, walked, heights, |p| covered.exposed_at(grid, p), &[me.feet, at]).metres;
                bench!(bot.bench.way_exposed(m, route.length() - walked));
                m > threat::EXPOSED_M
            });
            if !exposed {
                threat::count(threat::Count::ReplanClear);
                bot.features.threat.clear_with = Some(bot.dangers.threat.clone());
            }
            exposed
        };
    bench!(bot.bench.replanned(replan, threat_ahead, shut, aborted, bot.routing.route.is_none()));
    let replan = replan || threat_ahead;
    // [N1] A search from mid-air plans from the floor the body is over, or from none ("its start on no floor"), and its
    // "no way" is proof for the plays: the 887 final round's no-way knock-ons after a fall or a drift (S095, S338 searched
    // in the air). While the reckoned body is in its own flight and a search is due, none is started, for at most
    // IN_FLIGHT_HOLD_MS a flight, with a line once a flight.
    // [N1b] The flight is the reckoning's own (`bot.footing`: a jump arc or a gravity fall under way), not the kept
    // controller's "left the ground" alone: in the spot suite on d0a561773, 215 of N1's 312 holds had the stand-in body
    // on the ground (no flight, the feet's height unchanged), 69.7 of the 94.8 s held, and the bench counted every held
    // tick of a bot with no route as stood. A search due with only the kept controller airborne goes ahead, with a line.
    let flying = bot.reckoning.footing == motor::Footing::Air;
    if !flying {
        bot.routing.in_flight_since = None;
    }
    let in_flight = replan
        && flying
        && match bot.routing.in_flight_since {
            Some(since) => time.wrapping_sub(since) < IN_FLIGHT_HOLD_MS,
            None => {
                bot.routing.in_flight_since = Some(time);
                bench!(in_flight_counts::hold());
                bot.logs.nav_log.push(super::super::nav_log::Kind::Fall, time, super::super::nav_log::in_flight_line(me.feet, at, IN_FLIGHT_HOLD_MS));
                true
            }
        };
    if replan && !flying && bot.reckoning.reckoned_kept.as_ref().is_some_and(body::KeptBody::airborne) {
        bench!(in_flight_counts::kept_only());
        bot.logs.nav_log.push_once(
            super::super::nav_log::Kind::InAir,
            u64::from(time / IN_FLIGHT_HOLD_MS),
            time,
            super::super::nav_log::kept_only_air_line(me.feet, at),
        );
    }
    // A goal with no way lately: not searched again every tick. One held off for a jump onto its floor holds off the goals on
    // that floor's level alone: a container's stand on the ground is searched while its top is not (the goal's point says
    // neither: a container's is near both).
    let level = |p| path::goal_floor(&tactics.world.grid, p).map(|floor| tactics.world.grid.position(floor).y);
    let on_its_level = |goal, at| level(goal).zip(level(at)).is_none_or(|(a, b)| (a - b).abs() < stuck::LANDING_SHUT_UP_M);
    let no_way = bot.routing.no_ways.held().is_some_and(|(goal, until)| {
        time < until
            && goal.distance_xz(at) <= REPLAN_MOVED_M
            && (goal.y - at.y).abs() <= super::super::plays::goals::NO_WAY_UP_M
            && (!bot.routing.no_ways.held_for_a_jump() || on_its_level(goal, at))
    });
    *plan = RoutePlan {
        at,
        crossing,
        aborted,
        shut,
        threat_ahead,
        replan,
        in_flight,
        no_way,
        no_route,
    };
    ControlFlow::Continue(())
}
