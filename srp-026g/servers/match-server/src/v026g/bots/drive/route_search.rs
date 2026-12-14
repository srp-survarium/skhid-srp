use std::ops::ControlFlow;

use super::ctx::{DriveCtx, RoutePlan};
use super::{
    Arc, Bot, Decision, NoWayRetries, Pending, RouteEnd, NO_WAY_KEEP_MS, REPLAN_MOVED_M, apply_own_trap_checked,
    body_reach, corridor_keeps_plain_exposure, crossing, door_route, drive_hard_filter, end_pincer, lane_draw,
    log_dead_drops_kept, long_kept, no_way_line, path, plays, route_start, route_trap_ends, stranded_leg, stuck,
    threat, traps, unshut_route_filter,
};
#[cfg(test)]
use super::{in_flight_counts, known_enemies, search, why};

/// The route search, one stage: the answer of a search that went on over several polls, or a search granted this poll (round the
/// stuck spots, a drawn lane, the last resorts, round a held lane, a crossing), and the route it gives.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx {
        ref mut bot, ref me, view, tactics, tuning, time, ref mut searching, ref mut lanes, here, intent, zone_out, ref mut plan,
        ..
    } = *ctx;
    let Some(plan) = plan else {
        return ControlFlow::Continue(());
    };
    let RoutePlan { at, crossing, aborted, shut, threat_ahead, replan, in_flight, no_way, .. } = *plan;
    #[cfg(test)]
    let ahead = plan.ahead;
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
                bot.dropped.dropped(time, goal, at);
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
        if shut_in && !bot.bench_shut_in {
            search::asks::count(search::asks::Ask::Episodes);
        }
        bot.bench_shut_in = shut_in;
    }
    // Why it has no route, if it has none after this.
    let mut no_route = path::NoRoute::Searched;
    // [lane draw] A search kept to a drawn lane's room that ended over the lane's cap (the band on L1's cost, or more jumps
    // than L1's leap links): not walked; L1 for the walk, planned at the next tick.
    let found = match (found, tuning.spacing.lane_draw) {
        (Some(crossing::Found { goal, route: Some(way), crossed, was_unshut, trap_links_shut }), Some(set)) => {
            let jumps = lane_draw::route_leaps(&way, &tactics.world.grid);
            match bot.features.lane.over_cap(goal, way.length(), jumps, set.away_m.get()) {
                Some(cap) => {
                    bot.nav_log.push(super::super::nav_log::Kind::Lane, time, lane_draw::over_cap_line(goal, way.length(), jumps, cap));
                    bot.features.lane.drop_lane();
                    bot.end_route(RouteEnd::Replanned, time);
                    None
                }
                None => Some(crossing::Found { goal, route: Some(way), crossed, was_unshut, trap_links_shut }),
            }
        }
        (found, _) => found,
    };
    // Standing on no floor, over the nearest floor by more than `OFF_ROUTE_HEIGHT_M` (a prop or pipe 1.5-2.5 m
    // above the floor `locate` found), or under it by more than a walked leg allows ([`route_start`]): prepend
    // `me.feet` so the drop leg off the edge stays on the route.
    let route_from = route_start(&tactics.world.grid, here, me.feet, bot.motor.feel.off_walk_below_m);
    let needs_stand = route_from.stands();
    if let Some(crossing::Found { goal, route, crossed, was_unshut, trap_links_shut }) = found {
        // [#2081] The way keeps the clearance from the team's own traps, or there is none; a fallback search's way is held
        // to its own reach (`traps::FALLBACK_REACH_M`).
        let fallback = bot.features.traps.fallback_pending.take().is_some_and(|g| g.distance_xz(goal) <= REPLAN_MOVED_M);
        let within = fallback.then_some(traps::FALLBACK_REACH_M);
        let checked = traps::own_trap_route_checked(bot, me.feet, route, time, tactics, intent.objective, within);
        let (route, own_trap_refused) = apply_own_trap_checked(bot, me, tactics, goal, intent.objective, checked, time);
        bot.features.crossing.goal = crossed.then_some(goal);
        // Both ends were on floors, from one it may walk on: proven, unless the body's own shut drops are what
        // shut the way (`Stuck::no_way_is_proof`) and the search did not finish on the unshut filter (`was_unshut`).
        // [shut links] Nor while the own traps' links shut some link to it: the route check takes some such legs at the
        // guard's contact, which the narrow fallback's search finds; a search in one poll runs it after the plain one, so
        // the next search for this goal is the fallback's at once.
        if route.is_none() && trap_links_shut {
            bot.features.traps.fallback_first = Some(goal);
        }
        if route.is_none() && !own_trap_refused && !trap_links_shut && (bot.stuck.no_way_is_proof(time) || was_unshut) {
            bot.no_way_to.retain(|&(old, until)| {
                time < until && old.distance_xz(goal) > REPLAN_MOVED_M
            });
            bot.no_way_to.push((goal, time + NO_WAY_KEEP_MS));
        }
        #[cfg(test)]
        {
            bot.bench_route = match (crossed, bot.bench_found_ring) {
                (true, true) => why::RING,
                (true, false) => why::CROSS,
                _ => why::PLAIN,
            };
        }
        let route = route.map(|route| if needs_stand { stranded_leg(route, me.feet) } else { route });
        bot.set_route(route.map(|route| (door_route(route, tuning, &tactics.world.grid), goal)), time);
        if fallback {
            traps::mark_fallback(bot, time);
        }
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
            bot.bench_starved_polls += 1;
        }
        // Its search goes on, or none left to this poll: the old
        // route meanwhile.
        no_route = if waiting {
            path::NoRoute::Searching
        } else {
            path::NoRoute::Starved
        };
    } else if let Some(mut grant) = replan.then(|| searching.grant(bot.team, bot.place)).flatten() {
        // A search granted (`Searching`, the one owner of the drive's
        // budget): the floors it may spend, booked when it drops.
        #[cfg(test)]
        {
            search::queue::add(bot.team, search::queue::GRANTED, 1);
            if bot.bench_starved_polls > 0 {
                search::queue::add(bot.team, search::queue::WAITED_POLLS, u64::from(bot.bench_starved_polls));
                search::queue::add(bot.team, search::queue::WAITED, 1);
                bot.bench_starved_polls = 0;
            }
        }
        // The bench's tag of this search (and of its resumed part).
        #[cfg(test)]
        let _tag = {
            let job = bot.assignment.as_ref().is_some_and(|a| matches!(a.target, plays::TargetRef::ThreatSpot(_)));
            let tag = if threat_ahead {
                path::tag::REPLAN
            } else if job {
                path::tag::JOB
            } else {
                path::tag::OTHER
            };
            bot.features.threat.search_tag = tag;
            path::tag::Scope::new(tag)
        };
        // A search starts: its route is planned against the cover of
        // now (A3 asks again only when the cover changes after this).
        if threat_ahead {
            threat::count(threat::Count::ReplanAsked);
            #[cfg(test)]
            if let Some((exposed_m, left_m)) = ahead {
                bot.features.threat.asked = Some(threat::Asked { exposed_m, left_m, born: bot.route_born, time });
            }
        }
        bot.features.threat.planned_with = Some(bot.threat.clone());
        let grid = &tactics.world.grid;
        #[cfg(test)]
        {
            let in_pocket = here.is_some_and(|node| grid.in_pocket(node));
            search::asks::searched(&mut bot.bench_asked, time, in_pocket);
        }
        let side = bot.side;
        let objective = intent.objective;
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
        let mut hard = hard_of(landings)
            .shutting_walks(walks)
            .biasing_failing(bot.stuck.failing_landings());
        let unshut = unshut_route_filter(bot, time, &hard, unshut_landings, hard_of);
        let filter = traps::soften(
            bot,
            hard.clone().avoiding(bot.stuck.avoided_for(time, at).collect()),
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
                super::super::tactics::islands::count(super::super::tactics::islands::PLANS);
            }
            (refused || island) && !(crossing && (island || tactics.hazards.only_fixed_at(from)))
        });
        let (floors, overdraft) = (&mut grant.floors, &mut grant.overdraft);
        // [lane draw] The walk's lane (`lane_draw`): drawn on the regions for a new walk, or held for the walk; L2's
        // room is where the floors' search keeps to (one search either way), the plain search's when there is none. A
        // replan for danger (a held shooter's lane ahead, a zone shut ahead, a crossing given up) is the plain search.
        // Not Roam's walks (its own human-route draw) nor a carrier's (a race home).
        // [Fable D fix 1] Only on the intent of the play given last (`Bot::intent_is_current`): never a lane, a hold or a pairing
        // for the play before's goal.
        let lane_set = tuning.spacing.lane_draw.filter(|_| {
            me.carrying.is_none()
                && bot.assignment.as_ref().is_none_or(|a| a.kind != plays::PlayKind::Roam)
                && bot.intent_is_current()
        });
        // [pincer] A replan for danger ends its pincer: it goes in alone, the plain search (`pincer`).
        if (aborted || shut || threat_ahead)
            && let Some(p) = bot.features.lane.pincer().filter(|p| p.phase != super::super::pincer::Phase::In)
        {
            end_pincer(bot, lanes, time, &super::super::pincer::lines::alone(p.mate, "a replan for danger"));
        }
        let lane_plan = lane_set.map(|_| bot.features.lane.replan(at, aborted || shut || threat_ahead));
        let lane_room = match (lane_set.as_ref(), lane_plan, ends) {
            (Some(set), Some(plan), Some(ends)) if !escaping && !there && !needs_stand => {
                let start = grid.position(ends.0);
                let open = |r: u32| tactics.region_allowed_from(r, time, side, objective, start) && filter.region_open(r);
                let play = bot.assignment.as_ref().map(|a| a.kind);
                let objective = bot.assignment.as_ref().map(|a| {
                    lanes
                        .swing_of(bot.place)
                        .filter(|obj| match obj {
                            super::super::pincer::Objective::Strike(_) => {
                                matches!(a.kind, plays::PlayKind::Trade | plays::PlayKind::Flank)
                            }
                            super::super::pincer::Objective::Push(_) => matches!(
                                a.kind,
                                plays::PlayKind::Raid | plays::PlayKind::Collect | plays::PlayKind::CoverHuman
                            ),
                            _ => false,
                        })
                        .unwrap_or_else(|| super::super::pincer::Objective::of(a.target, at))
                });
                let walk = lane_draw::Walk { ends, goal: at, time, open: &open, play, objective };
                match plan {
                    lane_draw::Replan::Draw => lane_draw::draw(bot, me, view, tactics, tuning, set, walk, lanes),
                    lane_draw::Replan::Held(Some(shut)) => {
                        let room = lane_draw::held_room(tactics, &shut, set.band.get(), &walk);
                        match &room {
                            Some(room) => bot.features.lane.capped(room.cap),
                            None => bot.features.lane.drop_lane(),
                        }
                        room
                    }
                    lane_draw::Replan::Held(None) => None,
                }
            }
            _ => None,
        };
        let plain_filter = lane_room.is_some().then(|| filter.clone());
        let mut filter = match &lane_room {
            Some(room) => filter.keeping_to(room.regions.clone(), tactics.region_lookup()),
            None => filter,
        };
        // Left under way past this poll's floors: whether round the
        // spots, and the search.
        let mut left = None;
        let mut route = if escaping {
            // [A390] By any way when its pool falls (`crossing::escape_borne`): the landings it gave up open again.
            let body = crossing::CrossBody::of(tuning, view, me, bot.features.stock.pools, &bot.features.crossing.armour);
            let spent = bot.stuck.spent_landings();
            let (route, line) = ends.map_or((None, None), |(from, _)| {
                crossing::escape_borne(tactics, from, Some(at), time, side, objective, &hard, &body, &spent)
            });
            if let Some((line, note)) = line {
                bot.nav_log.push_as(super::super::nav_log::Kind::Route, time, line, note);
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
                bot.no_way_to.retain(|&(goal, until)| {
                    time < until && goal.distance_xz(at) > REPLAN_MOVED_M
                });
                bot.no_way_to.push((at, time + NO_WAY_KEEP_MS));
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
            match tactics.start_route(from, to, time, side, objective, &filter, floors) {
                Ok(None) if avoiding => {
                    match tactics.start_route(
                        from,
                        to,
                        time,
                        side,
                        objective,
                        &hard,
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
                        &hard,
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
            bot.nav_log.push(super::super::nav_log::Kind::Lane, time, line);
        }
        let mut lane_dropped = false;
        if let (Some(plain), Some((from, to))) = (plain_filter, ends)
            && (route.is_none() || over_cap.is_some())
            && left.is_none()
        {
            bot.features.lane.drop_lane();
            lane_dropped = true;
            filter = plain;
            match tactics.start_route(from, to, time, side, objective, &filter, floors) {
                Ok(found) => route = found,
                Err(planning) => left = Some((true, planning)),
            }
        }
        // [unstick.drop_shut_last_resort] A275: no way with the drops it shut, so they are its only way: it takes one
        // again (a shut is a preference, as the stuck spots are), and no way without them either is proof for the
        // plays. Off: it stands until the shut ends, the search no proof (Chemical Plant's walkway beams, 45 s).
        let mut unshut_proof = false;
        let mut unshut_ran = false;
        let mut left_was_unshut = false;
        // [traps.keep_off] #2081: no second search with narrower trap discs: its way passed an own trap nearer than the
        // clearance keep_off holds the route to, which dropped it at the next think while the body walked it, onto the
        // trap (the bench's own catches). A way is kept only at the one clearance (`traps::own_trap_route`).
        #[cfg(test)]
        if ends.is_some() && !escaping && !there {
            traps::keep_off_counts::count(traps::keep_off_counts::SEARCHES);
        }
        if route.is_none()
            && left.is_none()
            && !escaping
            && !there
            && let (Some(unshut), Some((from, to))) = (unshut.as_ref(), ends)
        {
            unshut_ran = true;
            let found = tactics.start_route(from, to, time, side, objective, unshut, floors);
            #[cfg(test)]
            stuck::drop_shuts::count(match found {
                Ok(Some(_)) => stuck::drop_shuts::UNSHUT_FOUND,
                Ok(None) => stuck::drop_shuts::UNSHUT_NONE,
                Err(_) => stuck::drop_shuts::UNSHUT_LEFT,
            });
            match found {
                Ok(Some(way)) => route = Some(way),
                Ok(None) => unshut_proof = true,
                // Past this poll's floors (a way off its top to a far goal): it goes on at the next polls, without
                // the drops it shut (`Bots::go_on_searching`), as any long search does.
                Err(planning) => {
                    hard = unshut.clone();
                    left = Some((false, planning));
                    left_was_unshut = true;
                }
            }
        }
        // [#2081] No way with the team's own traps' floors shut to the clearance: once more with them shut only to the
        // guard's contact (`traps::FALLBACK_REACH_M`); its route is marked so the route check and keep_off hold it there, and
        // a search left under way carries the mark to its answer (the bench's batt s4: a carrier 2.24 m from its own trap, the
        // only way out of where it stood within 1.47 m of it, stood 140 s). The motor's guard keeps the body off the trap.
        let mut fallback = false;
        if route.is_none()
            && left.is_none()
            && !escaping
            && !there
            && !bot.features.traps.field.is_empty()
            && let Some((from, to)) = ends
        {
            let narrow = traps::fallback_field(bot, grid);
            let landings: Vec<stuck::Shut> = bot.stuck.shut_landings_from(time, me.feet, true).collect();
            let fb = route_trap_ends(traps::filter_within(bot, &narrow, landings, here), me.feet, Some(to), grid)
                .with_reach(body_reach(bot, me, time))
                .shutting_walks(bot.stuck.shut_walks(time))
                .biasing_failing(bot.stuck.failing_landings());
            match tactics.start_route(from, to, time, side, objective, &fb, floors) {
                Ok(Some(way)) => {
                    route = Some(way);
                    fallback = true;
                }
                Ok(None) => {}
                Err(planning) => {
                    hard = fb;
                    left = Some((false, planning));
                    bot.features.traps.fallback_pending = Some(at);
                }
            }
        }
        let fallback_within = |bot: &Bot| {
            (fallback || bot.features.traps.fallback_pending.is_some_and(|g| g.distance_xz(at) <= REPLAN_MOVED_M)).then_some(traps::FALLBACK_REACH_M)
        };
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
            && !bot.threat.is_empty()
            && let Some(plain) = route.as_ref()
        {
            let seen = threat::exposure(plain, bot.motor.heights(), |p| bot.threat.exposed_at(grid, p), &[me.feet, at]);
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
                let free = threat::free_regions(&bot.threat, tactics, n0, n1);
                let start = grid.position(n0);
                let room = threat::costed_corridor(
                    grid,
                    regions,
                    regions.of(n0),
                    regions.of(n1),
                    &bot.threat,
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
                        &bot.threat,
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
                    let avoid = soft.weighing_threat(bot.threat.clone(), start, grid.position(n1), tuning.threat.lane_cost);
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
                    let way = tactics.start_route(n0, n1, time, side, objective, &avoid, &mut mine);
                    overdraft.spend(floors, cap - mine);
                    let mut kept_m = seen.metres;
                    match way {
                        Ok(Some(round)) if stuck::worth_round(round.length(), plain.length()) => {
                            let less = threat::exposure(&round, bot.motor.heights(), |p| bot.threat.exposed_at(grid, p), &[me.feet, at]);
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
            route = detour;
        }
        // No way, or a long one past zones on all match: a crossing's
        // search (`crossing.rs`).
        let mut crossed = false;
        let mut second = None;
        // [zone price] The body its crossings are weighed for: the battery's class's spend (`CrossBody::of`).
        // Strictly for `Collect` battery crossings (`intent.zone_ok`), attach intensity-weighted pricing so
        // motor routing and cost evaluation agree with `collect::routed_crossing_on`.
        let mut cross_body = crossing::CrossBody::of(tuning, view, me, bot.features.stock.pools, &bot.features.crossing.armour);
        if intent.zone_ok {
            cross_body = cross_body.with_battery_hurt(super::super::hazards::HurtTest::of(&tuning.hazard, tactics.world.grid.body().radius));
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
                past_shuts = crossing::wanted_past_shuts(tactics, route.as_ref(), from, to, time, side, objective, &hard, held_off);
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
                tactics, from, to, time, side, objective, &cross_body, &hard, floors,
            )
            {
                Ok(crossing_route) => {
                    #[cfg(test)]
                    if past_shuts && crossing_route.is_some() {
                        crossing::past_shuts::count(crossing::past_shuts::FOUND);
                    }
                    let (kept, line);
                    (route, crossed, kept, line) = crossing::choose(
                        tactics,
                        from,
                        route,
                        crossing_route,
                        &cross_body,
                        time,
                        side,
                        objective,
                        &hard,
                    );
                    if kept {
                        bot.features.crossing.long_kept = Some((at, time + crossing::LONG_RETRY_MS));
                    }
                    if let Some(line) = line {
                        bot.nav_log.push(super::super::nav_log::Kind::Route, time, line);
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
                        bot.nav_log.push(super::super::nav_log::Kind::Route, time, line);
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
        if let (Some((planning, second)), Some(ends)) = (second, ends) {
            // It goes on at the next polls; the plain route (a long
            // one) meanwhile, else the old one.
            if let Some(plain) = traps::own_trap_route(bot, me.feet, second.plain.clone(), time, tactics, objective) {
                #[cfg(test)]
                {
                    bot.bench_route = why::PLAIN;
                }
                let plain = if needs_stand { stranded_leg(plain, me.feet) } else { plain };
                bot.set_route(Some((door_route(plain, tuning, &tactics.world.grid), at)), time);
                bot.features.crossing.goal = None;
            }
            no_route = path::NoRoute::Searching;
            grant.leave_under_way(Pending {
                place: bot.place,
                goal: at,
                time,
                side,
                objective,
                ends,
                filter: hard.clone(),
                hazards: tactics.hazards.version(),
                planning,
                body: cross_body.clone(),
                second: Some(second),
                unshut: None,
                was_unshut: unshut_proof,
                falls_closed: Vec::new(),
            });
        } else if let (Some((round, planning)), Some(ends)) = (left, ends) {
            // It goes on at the next polls (`Bots::go_on_searching`).
            // Meanwhile the way so far, as Detour's partial paths:
            // toward the goal, not standing (else the old route).
            let filter = if round { filter } else { hard };
            let within = fallback_within(bot);
            if let Some(partial) =
                traps::own_trap_route_within(bot, me.feet, tactics.partial_route(&planning, ends, time, side, objective, &filter), time, tactics, objective, within)
            {
                #[cfg(test)]
                {
                    bot.bench_route = why::PLAIN;
                }
                let partial = if needs_stand { stranded_leg(partial, me.feet) } else { partial };
                bot.set_route(Some((door_route(partial, tuning, &tactics.world.grid), at)), time);
                if within.is_some() {
                    traps::mark_fallback(bot, time);
                }
                #[cfg(test)]
                {
                    bot.bench_on_partial = true;
                }
            }
            let pending_unshut = if unshut_ran || (lane_room.is_some() && !lane_dropped) {
                None
            } else {
                unshut
            };
            no_route = path::NoRoute::Searching;
            grant.leave_under_way(Pending {
                place: bot.place,
                goal: at,
                time,
                side,
                objective,
                ends,
                filter,
                hazards: tactics.hazards.version(),
                planning,
                body: cross_body.clone(),
                second: None,
                unshut: pending_unshut,
                was_unshut: left_was_unshut || unshut_proof,
                falls_closed: Vec::new(),
            });
        } else {
            // [#2081] The way keeps the clearance from the team's own traps, or there is none (not a way out of a zone); the
            // fallback's way its own reach.
            let within = fallback_within(bot);
            let checked = if escaping {
                traps::OwnTrapRoute::from_plain(route)
            } else {
                traps::own_trap_route_checked(bot, me.feet, route, time, tactics, objective, within)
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
                bot.no_way_to.retain(|&(goal, until)| {
                    time < until && goal.distance_xz(at) > REPLAN_MOVED_M
                });
                bot.no_way_to.push((at, time + NO_WAY_KEEP_MS));
            }
            #[cfg(test)]
            {
                bot.bench_route = if escaping {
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
            if fallback && bot.route.is_some() {
                traps::mark_fallback(bot, time);
            }
            bot.features.crossing.goal = crossed.then_some(at);
        }
    }
    plan.no_route = no_route;
    ControlFlow::Continue(())
}
