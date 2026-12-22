use std::ops::ControlFlow;

use super::ctx::{DriveCtx, RoutePlan};
use super::super::legs::LegGate;
use super::super::view::PlaceView;
use super::{
    Decision, HoldWhy, NodeId, PressFlyer, RouteEnd, Vec3, Walked, OFF_ROUTE_M, body, contact,
    escape, exact_end_radius, goal_is_on_landing, goals_floor_is_landing, motor, path,
};
#[cfg(test)]
use super::failed_landing_counts;

/// [keep off] Whether the body `me` with `legs` jumps as its mates do, so that a jump it finds no press for is the link's fault. The
/// forecast flies this very body: a carrier walks slower and so does one with a hurt leg, and where the landing is one press wide that
/// alone may leave it none where the others have one.
pub(super) fn jumps_as_the_others(me: &PlaceView, legs: LegGate) -> bool {
    me.carrying.is_none() && legs == LegGate::Free
}

/// The route walked by the motor, and how that walk ended; with no route, the body stands.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx {
        ref mut bot, ref me, tactics, tuning, time, ref mut press, here, intent, aim, pose, plan, ref mut aiming_still,
        ref mut walking_aimed,
        ..
    } = *ctx;
    let Some(RoutePlan { at, no_route, .. }) = plan else {
        return ControlFlow::Continue(());
    };
    let decision = match bot.routing.route.as_mut() {
        Some((route, route_at)) => {
            // `route_at` is the goal's `at`, copied unchanged where
            // the route was planned, so the two compare exactly (a
            // replan that snapped it to a floor would turn this off).
            // Syncs exact spots (`within_m == 0`) and tighter goals (`within_m < arrive_m`) so
            // `Motor::end_arrival` agrees with `Arrival::of`.
            bot.motor.steering.exact_end = exact_end_radius(&intent, *route_at, bot.motor.feel.arrive_m);
            let side = bot.map_side;
            let objective = intent.objective;
            // A body on a zone's floors walks its way out over them: the lines it tests may cross the refused
            // floors of their first stretch, within the way out and no further (`Feel::zone_lines`); else no
            // point of the route out is one it walks to, and `unclear_aim` stood it there. One test of "on
            // refused floors" for the walk: `Hazards::allowed`, the refusal `clear_line_for` goes by. With the
            // capsule's marking (A395a) the walk out of a zone starts only on the floors the client's zone lists a
            // standing body on; on the margin's band the body leaves the band, its lines over no hurt floor.
            let leaving = tactics.zone_exit(me.feet, time);
            match (bot.routing.zone_walk, leaving) {
                (None, Some(exit)) => {
                    bot.routing.zone_walk = Some(super::super::ZoneWalk { since: time, route: super::super::tactics::WalkRoute::Held, hurt_ticks: 0 });
                    let next = route.points().get(route.segment() + 1).map(|w| w.at);
                    let reach = exit.reach();
                    match exit {
                        super::super::tactics::ZoneExit::Out { .. } => {
                            // [owner-5 A395a] The walk-out's own line: the start floor dry or being hit (the
                            // client's contact test), the route's goal and next waypoint.
                            let hit = here.map(|node| {
                                let feet = tactics.hazards.hits_feet(&tactics.world.grid, node, me.feet, time);
                                // [A395a] The capsule at the feet touches a zone on a floor the band marks clear
                                // (half a cell off its centre): the walk out is the feet's.
                                if feet && tactics.hazards.band_exit(node, time) {
                                    let line = super::super::nav_log::feet_touch_line(me.feet);
                                    bot.logs.nav_log.push(super::super::nav_log::Kind::WalkOut, time, line);
                                }
                                feet
                            });
                            let line = super::super::nav_log::walkout_line(me.feet, hit, *route_at, next, reach);
                            bot.logs.nav_log.push(super::super::nav_log::Kind::WalkOut, time, line);
                            bot.routing.zone_note = Some(format!(
                                "walks out over the floors of a zone from {:?}: lines tested over them up to {reach:.1} m",
                                me.feet.to_array()
                            ));
                        }
                        super::super::tactics::ZoneExit::Band { .. } => {
                            let line = super::super::nav_log::band_exit_line(me.feet, *route_at, next, reach);
                            bot.logs.nav_log.push(super::super::nav_log::Kind::WalkOut, time, line);
                            bot.routing.zone_note = Some(format!(
                                "leaves the band of a zone from {:?}: lines tested over its floors up to {reach:.1} m",
                                me.feet.to_array()
                            ));
                        }
                    }
                }
                (Some(super::super::ZoneWalk { since, hurt_ticks, .. }), None) => {
                    bot.routing.zone_walk = None;
                    bot.routing.zone_note = Some(format!(
                        "is off the zone floors at {:?} after {} ms, {hurt_ticks} ticks on floors a zone hurts",
                        me.feet.to_array(),
                        time.wrapping_sub(since)
                    ));
                }
                _ => {}
            }
            // [A395a] The walk's ticks on floors a zone on hurts (the client's contact test); the first one logged.
            if let Some(walk) = bot.routing.zone_walk.as_mut()
                && here.is_some_and(|node| {
                    tactics.hazards.hits_feet(&tactics.world.grid, node, me.feet, time)
                })
            {
                walk.hurt_ticks += 1;
                if walk.hurt_ticks == 1 {
                    let line = super::super::nav_log::walk_hurt_line(me.feet, time.wrapping_sub(walk.since), walk.route);
                    bot.logs.nav_log.push(super::super::nav_log::Kind::WalkOut, time, line);
                }
            }
            let clear = |p: Vec3| match leaving {
                Some(exit) => tactics.clear_line_leaving(me.feet, p, time, side, objective, exit),
                None => tactics.clear_line_for(me.feet, p, time, side, objective),
            };
            // On a lip's floors the walk keeps to the route's line: a line to a point further on cuts the
            // corner it turns at over the rim.
            let grid = &tactics.world.grid;
            let cap = bot.motor.feel.lip_look_ahead_m.get();
            let floor = (cap > 0.0).then_some(here).flatten();
            bot.motor.steering.ahead_cap = (cap > 0.0 && floor.is_some_and(|node| grid.near_lip(node) || grid.is_lip(node))).then_some(cap);
            // [S5, feel.precise_tops] On or onto a held thin top (the grid's line tops): the walk steers on its line and
            // nothing steps sideways (`precise.rs`).
            bot.motor.steering.precise = match route.points().get(route.segment() + 1) {
                Some(next) => {
                    let line_of = |node: NodeId| grid.line_top(node).and_then(super::super::precise::Line::of);
                    let here_line = here.and_then(line_of);
                    let bounds = super::super::precise::Bounds { step: grid.body().step, run: bot.motor.feel.look_ahead_m };
                    super::super::precise::Precise::of(here_line, me.feet, line_of(next.node), next.at, bot.motor.steering.precise_kept, bounds)
                }
                None => super::super::precise::Precise::Off,
            };
            bot.motor.steering.precise_kept = bot.motor.steering.precise.kept(bot.motor.steering.precise_kept);
            match bot.motor.steering.precise {
                super::super::precise::Precise::Steer { line, .. } => {
                    super::super::precise::counts::add(super::super::precise::counts::Slot::Steer);
                    if line.height_at(me.feet) - me.feet.y >= super::super::precise::BELOW_TOP_M {
                        super::super::precise::counts::add(super::super::precise::counts::Slot::BelowTop);
                    }
                }
                super::super::precise::Precise::Guard => super::super::precise::counts::add(super::super::precise::counts::Slot::Guard),
                super::super::precise::Precise::Off => {}
            }
            bench!(bot.bench.walked(aim.is_some()));
            let walks_the_route = aim.is_none();
            // [press forecast] The body model the motor asks when to press a route jump (`motor::PressFlyer`).
            // On a pocket escape's final try (`left == 1`), bypass the forecast for a pocket-only blind-jump last resort.
            let pocket_last_resort = bot
                .stuck
                .escape
                .as_ref()
                .is_some_and(super::super::escape::Escape::last_resort);
            let mut flyer = PressFlyer {
                body: bot.reckoning.reckoned.map(|(at, _)| at),
                world: bot
                    .reckoning.reckoned
                    .filter(|_| !pocket_last_resort && tactics.world.grid.has_client_walker())
                    .map(|(_, level)| body::PressWorld {
                        kin: &tuning.kin,
                        level,
                        grid: &tactics.world.grid,
                    }),
                press,
            };
            let (decision, walked) = match aim {
                Some(aim) => {
                    *walking_aimed = true;
                    bot.motor.walk_aiming_with(route, &pose, OFF_ROUTE_M, clear, aim, Some(&mut flyer))
                }
                None => bot.motor.walk_with(route, &pose, OFF_ROUTE_M, clear, None, Some(&mut flyer)),
            };
            bench!(bot.bench.lane_used(bot.motor.steering.lane_use));
            // [T1] A try its line-up hold spent (one line a try).
            if let Some(line) = bot.motor.take_line_hold_line() {
                bot.logs.nav_log.push(super::super::nav_log::Kind::Press, time, line);
            }
            // [item 10] A held sprint's walk that ended: where the held steps left the body (decision-neutral).
            if let Some(line) = bot.motor.take_held_line() {
                bot.logs.nav_log.push(super::super::nav_log::Kind::Jump, time, line);
            }
            // [fix-lip] A hop kept off the route's drop.
            if let Some(line) = bot.motor.take_hop_line() {
                bot.logs.nav_log.push(super::super::nav_log::Kind::Jump, time, line);
            }
            // [press forecast] A forecast press made, or a try it spent, with its reason (decision-neutral).
            if let Some(line) = bot.motor.take_cast_line() {
                bot.logs.nav_log.push(super::super::nav_log::Kind::Press, time, line);
            }
            // [due hold] A flown gap press due by its lead that another term held, and where it was pressed (logging only).
            if let Some(line) = bot.motor.take_due_line() {
                bot.logs.nav_log.push(super::super::nav_log::Kind::Press, time, line);
            }
            // [T3] A route end under the feet, not arrived at: walked on (once a route end).
            if let Some((end, over)) = bot.motor.take_over_end() {
                let line = super::super::nav_log::over_end_line(end, over, me.feet);
                bot.logs.nav_log.push_once(super::super::nav_log::Kind::Arrival, super::super::nav_log::key(("over end", end.x.to_bits(), end.y.to_bits(), end.z.to_bits())), time, line);
            }
            // [walk lane] On a Walk link walked on its side line (once a link).
            if let Some((from, to, lane)) = route.lane_walk_on() {
                let line = super::super::nav_log::lane_walk_line(from, to, lane, me.feet);
                bot.logs.nav_log.push_once(super::super::nav_log::Kind::Route, super::super::nav_log::key(("lane walk", from.x.to_bits(), from.z.to_bits(), to.x.to_bits(), to.z.to_bits())), time, line);
            }
            // Pressing against something while walking the route: counted, nothing is decided from it.
            let counted = bot.walking.contact.tick(time, walks_the_route && walked == Walked::OnTheWay, decision.keys, me.speed());
            contact::contacts::count(counted, me.feet);
            if walked == Walked::OnTheWay {
                bot.routing.off_spin.note_walk(me.feet, time.saturating_sub(bot.routing.route_set_ms));
            } else {
                // Fallen off it: the spot it fell from (`Stuck::fell`).
                if let Walked::Off(off) = walked
                    && off.is_infinite()
                    && let Some(from) = route.fell_from(pose.feet)
                {
                    bot.stuck.fell(time, from);
                }
                // A jump it could not make: its take-off, likewise
                // (not an escape's: a pocket's rim is no way).
                if let Walked::JumpFailed(take_off) = walked
                    && !bot
                        .stuck
                        .escape
                        .as_ref()
                        .is_some_and(escape::Escape::trying)
                {
                    // The jump's landing, from the route: shut to its
                    // searches (`Stuck::failed_jump`).
                    let landing = route
                        .points()
                        .iter()
                        .enumerate()
                        .find(|&(k, point)| {
                            k >= 1
                                && point.jump.is_some()
                                && route.points()[k - 1].at.distance_xz(take_off) < 0.3
                        })
                        .map(|(_, point)| point.at);
                    bot.stuck.failed_jump(time, take_off, landing);
                    if let Some(landing) = landing {
                        if tuning.unstick.keeps_off(bot.side) {
                            bot.stuck.keep_failed_jump(&tactics.world.grid, take_off, landing);
                            if bot.motor.no_press_lands(take_off) && jumps_as_the_others(me, bot.hits.hurt.leg_damage.at(time)) {
                                bot.stuck.tell_link_at_fault(take_off, landing);
                            }
                        }
                        let failed = super::super::dead_links::FailedLink {
                            kind: super::super::dead_links::FailedKind::Jump,
                            take_off,
                            landing,
                        };
                        let siblings = super::super::dead_links::ledge_siblings(&tactics.world.grid, &failed);
                        bot.stuck.shut_jump_siblings(time, &siblings);
                    }
                    // [unreached take-off] Given up from a floor that is not the take-off's, nor one the client's walk takes
                    // onto it (`stuck::Footing`): the walk onto it failed too, for this body.
                    if super::super::stuck::take_off_unreached(&tactics.world.grid, me.feet, take_off) {
                        bot.stuck.unreached_take_off(time, take_off);
                        let line = super::super::nav_log::unreached_take_off_line(take_off, me.feet, super::super::stuck::JUMP_SHUT_MS);
                        bot.logs.nav_log.push(super::super::nav_log::Kind::Jump, time, line);
                    }
                    // [T2] The route's goal on the failed jump's landing: the search never shuts a goal's own floor (only
                    // the floors it enters from), so it planned the same route over the same gap every tick and the kept
                    // tries failed it at once, keys 0 to the end (the 887 final round's level_04 ledges S169, S260, S262,
                    // S086, S093, S037: silent from "try 3 spent" to 60 s). Given up as no way for this body while the
                    // landing is shut, and for the plays as any proven no way, so a play chooses again.
                    // [T2b] The goal itself (`at`), not the route's end: a route that ends short of its goal (a search's
                    // partial way, a stranded start's leg) can end on the landing while the goal is far, and the search to
                    // that goal does shut the landing. B-batt-m7-s3's bot 15 gave up goals 15-50 m off its landing this way
                    // (four times, 105-174 s), and its plays ended on "no way to its goal". The goal's floor it is, as the
                    // search's: the goal's own point may lie off it ([`goals_floor_is_landing`]).
                    let goal_on_landing = landing.is_some_and(|landing| goals_floor_is_landing(&tactics.world.grid, landing, at));
                    #[cfg(test)]
                    if landing.is_some_and(|landing| {
                        let end = route.end();
                        landing.distance_xz(end) < super::super::stuck::LANDING_SHUT_M && (landing.y - end.y).abs() < super::super::stuck::LANDING_SHUT_UP_M
                    }) {
                        failed_landing_counts::end_on_landing(goal_on_landing);
                    }
                    let kept = tuning.unstick.keeps_off(bot.side);
                    let line = super::super::nav_log::failed_jump_line(take_off, landing, me.feet, super::super::stuck::JUMP_SHUT_MS, kept, goal_on_landing);
                    let link = landing.unwrap_or(take_off);
                    let key = super::super::nav_log::key(("failed jump", take_off.x.to_bits(), take_off.z.to_bits(), link.x.to_bits(), link.z.to_bits(), time / super::super::stuck::JUMP_SHUT_MS));
                    bot.logs.nav_log.push_once(super::super::nav_log::Kind::Jump, key, time, line);
                    if goal_on_landing {
                        bot.routing.no_ways.hold(at, time, super::super::stuck::JUMP_SHUT_MS, HoldWhy::JumpFailed);
                        bot.routing.no_ways.prove_no_way(at, time);
                        let verdict = format!(
                            "its route's jump from {} failed {} tries with the goal on its landing (a goal's floor is never shut): given up for {:.0} s",
                            super::super::nav_log::at(take_off),
                            motor::JUMP_TRIES,
                            super::super::stuck::JUMP_SHUT_MS as f32 / 1000.0
                        );
                        let line = super::super::nav_log::route_line(Some(me.feet), at, &verdict);
                        bot.logs.nav_log.push_once(super::super::nav_log::Kind::Route, super::super::nav_log::key(("goal on failed landing", key)), time, line);
                    }
                }
                // [A386] A sprint link the client refuses now, with no walking press: its landing is shut to this body's
                // searches until its next think (`Stuck::refused_jump`), so the route is planned without it while the
                // refusal lasts; nothing is failed.
                if let Walked::JumpRefused(take_off) = walked
                    && let Some(landing) = route
                        .points()
                        .iter()
                        .enumerate()
                        .find(|&(k, point)| k >= 1 && point.jump.is_some() && route.points()[k - 1].at.distance_xz(take_off) < 0.3)
                        .map(|(_, point)| point.at)
                {
                    let hold_ms = tuning.think.think_ms.1;
                    bot.stuck.refused_jump(time, landing, hold_ms);
                    if goal_is_on_landing(landing, at) {
                        bot.routing.no_ways.hold(at, time, hold_ms, HoldWhy::JumpRefused);
                        log::debug!(
                            "player {} at {} ms: JumpRefused with goal {:?} on landing {:?}: holding no_way for {} ms",
                            me.place,
                            time,
                            at.to_array(),
                            landing.to_array(),
                            hold_ms
                        );
                    }
                }
                if matches!(walked, Walked::Off(_))
                    && bot.routing.off_spin.record_off(me.feet, time.saturating_sub(bot.routing.route_set_ms))
                {
                    let hold_ms = tuning.think.think_ms.1;
                    bot.routing.no_ways.hold(at, time, hold_ms, HoldWhy::OffSpin);
                    log::debug!(
                        "player {} at {} ms: repeated immediate RouteEnd::Off at {:?} for goal {:?}: holding no_way for {} ms",
                        me.place,
                        time,
                        me.feet.to_array(),
                        at.to_array(),
                        hold_ms
                    );
                }
                bot.end_route(
                    match walked {
                        Walked::Arrived => RouteEnd::Arrived,
                        Walked::Off(_) => RouteEnd::Off,
                        Walked::JumpRefused(_) => RouteEnd::JumpRefused,
                        _ => RouteEnd::JumpFailed,
                    },
                    time,
                );
                path::no_route(bot.side, path::NoRoute::Ended);
            }
            // [press forecast] A world ended a press's hold showing the body up on the landing where the reckoning had it
            // down (`Motor::take_held_up`): the route is planned again from the body, as for a world `REPLAN_ERROR_M` off.
            if let Some(up) = bot.motor.take_held_up()
                && walked == Walked::OnTheWay
            {
                // [S3] No `nav: ` on this line: the decision digest hashes it.
                bot.logs.nav_log.push_as(
                    super::super::nav_log::Kind::Press,
                    time,
                    format!("press forecast: a world showed the held body up on the landing at ({:.2}, {:.2}, {:.2}): plans again", up.x, up.y, up.z),
                    super::super::NoteKind::Decision,
                );
                bot.end_route(RouteEnd::ReckoningError, time);
            }
            decision
        }
        None => {
            path::no_route(bot.side, no_route);
            match aim {
                Some(aim) => {
                    *aiming_still = true;
                    bot.motor.aim_still(&pose, aim)
                }
                None => bot.motor.stand(&pose, &mut bot.rng),
            }
        }
    };
    ctx.decision = decision;
    ControlFlow::Continue(())
}
