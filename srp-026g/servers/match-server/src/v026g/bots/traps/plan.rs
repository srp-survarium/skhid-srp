//! A think of the habit ([`think`]): the gate's facts, the spot, the pass rule ([`on_the_pass`]), the trap in passing.

use mapdata::Vec3;

use super::super::{Bot, SideState};
use super::super::side::{Side, TEAMS};
use super::super::know::Track;
use super::super::plays::PlayKind;
use super::super::think::Due;
use super::super::tuning::TrapTuning;
use super::super::view::PlaceView;
use super::tally;
use super::aim::{press_look, wanted_m};
use super::camper_job::camper_point;
use super::habit::{Facts, Refusal, gate, urgent};
use super::keep_off::{fresh_shut, keep_off, keep_off_open, knows_a_new_trap, take_fields};
use super::spot::{CarrierWays, KeepOut, Search, Wish, carrier_ways_of, choose_counted, lanes_of, may_lie_at_a_solo_point, nearest_lane, presence};
#[cfg(test)]
use super::counts::{camper, defeated, gates, onpass, passes, placing, probe};
#[cfg(test)]
use super::habit::{State, turn};
#[cfg(test)]
use super::spot::{choose, forward_share, homes_of};

/// A bot slower than this is standing, metres a second.
const STANDING_MS: f32 = 0.5;

/// A think: whether this bot starts to put a trap down. `others_standing`: the traps the other sides of its crew have standing
/// (`SideStates::others_standing_traps`); with its own side's, what the crew's limit counts.
pub(crate) fn think(bot: &mut Bot, due: &Due, state: &mut SideState, others_standing: usize, notes: &mut Vec<super::super::Note>) {
    let t = &due.tuning.traps;
    let me = due.me;
    // [A292] The notes of its ticks since the last think (presses, looks ended), at their own times.
    for (time, text) in std::mem::take(&mut bot.features.traps.notes) {
        notes.push(tally::note(bot.place, time, text));
    }
    // Its trap let go of in the ticks since: promised to the team at once,
    // the field built again, the bot keeping off it from this think on.
    if let Some((at, released)) = bot.features.traps.placed.take() {
        state.knowledge.trapping.traps.promise(bot.place, at, released);
        state.refresh_traps(&due.tactics.world.grid, t.ring_m, Some(t.keep_off));
    }
    // [#2081] A trap the team's field has and this bot's does not: taken at this think when the bot is its placer or sees its
    // placer now (the game draws an armed trap for every team, 0x247EF0; a mate who watches the placer sees it put down); every
    // other bot takes the team's field at the commander tick.
    if knows_a_new_trap(bot, due, state) {
        take_fields(bot, state, &due.tactics.world.grid, t.ring_m, Some(t.keep_off));
    }
    fresh_shut(bot, due, t.ring_m);
    keep_off_open(bot, due, t);
    #[cfg(test)]
    let pre = passes::route_near(bot, due, state);
    keep_off(bot, due);
    #[cfg(test)]
    passes::observe(bot, due, state, pre);
    #[cfg(test)]
    if !matches!(bot.features.traps.habit.state(), State::Idle)
        && let Some(c) = bot.features.traps.look_ctx.as_mut()
    {
        c.truth_last_m = placing::truth(due.view, me.side, me.feet);
    }
    if let Err(refusal) = bot.features.traps.habit.may_plan(t) {
        bot.features.traps.tally.may_not(refusal);
        return;
    }
    bot.features.traps.tally.think();
    // [A324] A bot the team sent to a camper's point (`camper_job`): no trap elsewhere on its way; at the point, the job's gate (an
    // enemy seen, not one known near: the camper himself is known there) and no chance roll.
    let job = t.camper_job.and_then(|j| camper_point(&state.knowledge, bot.place).map(|c| (c.at, j)));
    // [bot traps T1] A bot not sent whose walk passes an open camper point of the team (its place held, or kept past the hold):
    // the point is its wished spot. The trap there is the team's: no skill share and no chance roll; [D1] a task play does not
    // refuse it (only a trap on the point then), an enemy within `PASS_ENEMY_M` does.
    let passing = if job.is_none() { passed_points(bot, me, t, &state.knowledge) } else { Vec::new() };
    let task_waived = !passing.is_empty() && bot.playing.assignment.as_ref().is_some_and(|a| urgent(a.kind));
    #[cfg(test)]
    if !passing.is_empty() {
        camper::count(me.side, camper::PASS_WISHED);
    }
    // [fix-team 5 T8 `skill.tactics.traps`] Traps on the enemy's lanes only on the lives its skill gives them; the camper job's
    // trap is the team's (not scaled).
    if job.is_none()
        && passing.is_empty()
        && let Some(tactics) = due.tuning.skill.tactics
        && !crate::v026g::bots::signals::life_uses(
            bot.life.life_key,
            crate::v026g::bots::tuning::Tactic::Traps,
            tactics.share(crate::v026g::bots::tuning::Tactic::Traps, bot.tactics_skill),
        )
    {
        bot.features.traps.tally.may_not(Refusal::Skill);
        return;
    }
    if let Some((at, j)) = job
        && me.feet.distance_xz(at) > j.within_m + t.reach_m + 1.0
    {
        #[cfg(test)]
        camper::count(me.side, camper::THINK_WALKING);
        return;
    }
    if job.is_none() && lays_none_here(bot, me) {
        return;
    }
    #[cfg(test)]
    let waiting = bot.features.traps.pass_wait.is_some();
    let facts = Facts {
        now: due.now,
        play: bot.playing.assignment.as_ref().map(|a| a.kind).filter(|_| !task_waived),
        at_post: waits_at_post(bot, due),
        carrying: !due.view.objective().free_for_a_job(me),
        health: super::super::pools::own_health(bot.features.stock.pools, me.health),
        enemy: if job.is_some() {
            !bot.memory.all_seen(due.now, due.view.clock).is_empty()
        } else if !passing.is_empty() {
            enemy_within(bot, me.feet, due.now, due.view.clock, PASS_ENEMY_M)
        } else {
            enemy_near(bot, due)
        },
        last_hit: bot.hits.fight_hit_ms,
        reloading: reloads(bot, due.now),
        jump_ahead: false,
        crew_standing: others_standing + state.knowledge.trapping.traps.standing_count(),
    };
    // The cheap gate first; the route is read only once it passes.
    #[cfg(test)]
    gates::count(gates::THINKS);
    if let Err(refusal) = gate(&facts, t) {
        let near = (refusal == Refusal::Enemy).then(|| enemy_near_kind(bot, due)).flatten();
        bot.features.traps.tally.refused(refusal, near);
        // [A324] A sent bot's "enemy seen" at its point: whom it saw (its camper among them, or only others), from what pose,
        // the nearest how far; summed on its job for the job's note, and counted.
        if refusal == Refusal::Enemy
            && job.is_some()
            && let Some(point) = state.knowledge.trapping.camper_traps.iter_mut().find(
                |c| matches!(c.state, super::super::know::CamperTrapState::Sent { placer, .. } if placer == bot.place),
            )
        {
            let seen = bot.memory.all_seen(due.now, due.view.clock);
            let camper = seen.iter().any(|s| s.track().who == point.shooter);
            let nearest = seen.iter().map(|s| s.track().at.distance_xz(me.feet)).fold(f32::INFINITY, f32::min);
            point.seen.add(camper, me.crouched(), nearest);
            #[cfg(test)]
            camper::seen(me.side, camper, me.crouched(), nearest);
        }
        #[cfg(test)]
        {
            gates::count(gates::of(refusal));
            if waiting {
                onpass::count(me.side, onpass::LOST_GATE);
            }
            if job.is_some() {
                camper::count(me.side, camper::THINK_GATE);
                camper::gate(me.side, gates::of(refusal) - gates::of(Refusal::Play(PlayKind::Collect)));
            }
        }
        return;
    }
    if job.is_none() && passing.is_empty() && bot.rng.unit() >= t.chance {
        bot.features.traps.tally.chance();
        #[cfg(test)]
        {
            gates::count(gates::CHANCE);
            if waiting {
                onpass::count(me.side, onpass::LOST_CHANCE);
            }
        }
        return;
    }
    let (ahead, jump) = route_ahead(bot, me, t);
    if jump {
        bot.features.traps.tally.jump();
        #[cfg(test)]
        {
            gates::count(gates::JUMP);
            if waiting {
                onpass::count(me.side, onpass::LOST_JUMP);
            }
        }
        return;
    }
    let mates: Vec<(Vec3, [f32; 2])> = due
        .view
        .team(me.side)
        .filter(|p| p.place != me.place)
        .map(|p| (p.feet, p.velocity))
        .collect();
    let staying = is_staying(bot, me);
    let in_spawn = |at: Vec3| due.tactics.in_spawn_area(at, None) || may_lie_at_a_solo_point(&due.tactics.spawns, at);
    // Where the head ray will meet the floor at the look it presses with, from the eye of the pose it has now
    // (a crouched holder lands 0.3 m nearer than a walker): none, and no trap, where no look reaches that far.
    let crouched = bot.playing.intent.crouch;
    let press = Some((crouched, wanted_m(t, t.press_landing_m)));
    let reach_m = match press {
        None => t.reach_m,
        Some((crouched, wanted)) => match press_look(crouched, wanted, 0.0) {
            Some(look) => look.run_m,
            None => {
                bot.features.traps.tally.no_look();
                #[cfg(test)]
                {
                    gates::count(gates::NO_LOOK);
                    if job.is_some() {
                        camper::count(me.side, camper::THINK_NO_LOOK);
                    }
                }
                return;
            }
        },
    };
    let own: Vec<Vec3> = state
        .knowledge
        .trapping.traps
        .standing()
        .map(|trap| trap.at)
        .collect();
    let promised: Vec<Vec3> = state
        .knowledge
        .trapping.traps
        .standing()
        .filter(|trap| matches!(trap.phase, super::super::trap_know::Phase::Promised { .. }))
        .map(|trap| trap.at)
        .collect();
    let containers = due.view.containers.iter().map(|c| c.at).chain(due.tactics.world.map.containers.iter().map(|c| c.position));
    let spawners: Vec<Vec3> = due
        .tactics
        .world
        .map
        .battery_spawners
        .iter()
        .map(|sp| sp.item)
        .collect();
    let keep_outs: Vec<KeepOut> = containers
        .map(KeepOut::container)
        .chain(spawners.iter().copied().map(KeepOut::spawner))
        .chain(TEAMS.into_iter().filter_map(|team| due.view.put_by(team)).map(|put| KeepOut::base(put.base())))
        .chain(due.view.hunt_places().into_iter().map(KeepOut::artefact))
        .collect();
    let side = bot.map_side;
    let make_ways = || carrier_ways_of(due.tactics, due.view, me.side, side, &spawners);
    let carrier_ways = CarrierWays::later(&make_ways);
    // [A324] A sent bot's point is the one wished spot (the calm habit wishes none: a camper's place is the job's); [bot traps
    // T1] a passing bot's, the open points its walk passes.
    let job_spots: Vec<Vec3> = if job.is_some() { job.map(|(at, _)| at).into_iter().collect() } else { passing.clone() };
    let wish = job
        .map(|(_, j)| j)
        .or_else(|| t.camper_job.filter(|_| !passing.is_empty()))
        .map(|j| Wish { spots: &job_spots, within_m: j.within_m, friend_m: j.friend_m });
    let search = Search {
        t,
        reach_m,
        press,
        grid: &due.tactics.world.grid,
        now: due.now,
        view_yaw: me.yaw,
        feet: me.feet,
        staying,
        ahead: &ahead,
        mates: &mates,
        lanes: lanes_of(state),
        own: &own,
        promised: &promised,
        keep_outs: &keep_outs,
        carrier_ways: Some(&carrier_ways),
        in_spawn: &in_spawn,
        wish,
        homes: None,
    };
    let mut refused = [0; tally::Candidate::ALL.len()];
    let chosen = choose_counted(&search, &mut refused);
    bot.features.traps.tally.searched(&refused, chosen.is_some());
    // [A145] A spot of a killed holder ahead on the route that no candidate here is on yet: wait for the body to reach it.
    if let Some(wish) = wish {
        #[cfg(test)]
        defeated::count_team(me.side, defeated::THINKS);
        if !chosen.is_some_and(|c| c.wished) && wish.spots.iter().any(|at| me.feet.distance_xz(*at) > wish.within_m + reach_m + 1.0) {
            #[cfg(test)]
            defeated::count_team(me.side, defeated::WAITED);
            bot.features.traps.tally.waited_wish();
            #[cfg(test)]
            if job.is_some() {
                camper::count(me.side, camper::THINK_WAITED);
            }
            return;
        }
    }
    let wished = chosen.is_some_and(|c| c.wished);
    #[cfg(test)]
    if waiting {
        if chosen.is_none() {
            onpass::count(me.side, onpass::LOST_NO_SPOT);
        }
        if bot.features.traps.pass_wait.is_some_and(|(_, since)| due.now.saturating_sub(since) >= PASS_WAIT_MS) {
            onpass::count(me.side, onpass::LOST_STALE);
        }
    }
    let lanes = lanes_of(state);
    let here = chosen.map(|c| presence(lanes, c.spot, due.now));
    // Place on the pass: a cell ahead on the route that is richer in enemy lanes than this spot is waited for.
    if !staying && !wished {
        let pass = t.on_the_pass;
        let last = (pass.route_ahead_m as usize).min(ahead.len().saturating_sub(1));
        let cells: Vec<(usize, f32)> = (PASS_FIRST_M..=last)
            .step_by(PASS_STRIDE_M)
            .map(|k| (k, presence(lanes, ahead[k], due.now)))
            .collect();
        #[cfg(test)]
        onpass::count(me.side, onpass::WEIGHED);
        if let Pass::Wait(i) = on_the_pass(here, &cells.iter().map(|c| c.1).collect::<Vec<_>>(), pass.gain) {
            #[cfg(test)]
            {
                onpass::count(me.side, onpass::WAIT);
                if waiting {
                    onpass::count(me.side, onpass::WAITED_AGAIN);
                }
            }
            bot.features.traps.pass_wait = Some((ahead[cells[i].0], due.now));
            bot.features.traps.tally.waited_pass();
            return;
        }
    }
    #[cfg(test)]
    gates::count(if chosen.is_some() { gates::PLANNED } else { gates::NO_SPOT });
    #[cfg(test)]
    if job.is_some() {
        camper::count(
            me.side,
            match chosen {
                Some(c) if c.wished => camper::THINK_PLANNED,
                Some(_) => camper::THINK_PLANNED_ELSE,
                None => camper::THINK_NO_SPOT,
            },
        );
    }
    // [A324] A sent bot puts its trap only by its point; [bot traps T1] so does a passing bot on a task play.
    if let Some(chosen) = chosen.filter(|c| (job.is_none() && !task_waived) || c.wished) {
        #[cfg(test)]
        if chosen.wished {
            defeated::count_team(me.side, defeated::PLACED);
            let point = camper_point(&state.knowledge, bot.place).or_else(|| {
                state.knowledge.trapping.camper_traps.iter().filter(|c| passing.contains(&c.at)).min_by(|a, b| {
                    a.at.distance_xz(chosen.spot).total_cmp(&b.at.distance_xz(chosen.spot))
                })
            });
            if let Some(point) = point {
                camper::planned(bot.place, due.now, point.shooter);
            }
            if job.is_none() {
                camper::count(me.side, camper::PASS_PLANNED);
            }
        }
        #[cfg(test)]
        {
            let on_pass = bot
                .features
                .traps
                .pass_wait
                .is_some_and(|(at, since)| due.now.saturating_sub(since) < PASS_WAIT_MS && at.distance_xz(chosen.spot) < PASS_NEAR_M);
            onpass::placed(me.side, on_pass, here.unwrap_or(0.0));
        }
        let on_pass = bot.features.traps.pass_wait.is_some();
        bot.features.traps.pass_wait = None;
        bot.features.traps.habit.plan(chosen.yaw, chosen.spot, due.now);
        bot.features.traps.tally.planned();
        #[cfg(test)]
        {
            let truth = placing::truth(due.view, me.side, me.feet);
            let track = bot
                .memory
                .tracks()
                .iter()
                .map(|k| (k.at.distance_xz(me.feet), due.now.saturating_sub(k.time), k.who))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            bot.features.traps.look_ctx = Some(placing::Ctx {
                place: bot.place,
                side: me.side,
                planned: due.now,
                last: due.now,
                truth_plan_m: truth,
                truth_last_m: truth,
                track,
                heard: None,
                // [halt probe] (a) The same choice from where the feet will be when the view has turned onto the chosen look.
                predicted: {
                    let s = probe::turn_in_s(turn(me.yaw, chosen.yaw).abs(), &due.tuning.feel, bot.skill, t.tolerance_rad);
                    let feet = Vec3::new(me.feet.x + me.velocity[0] * s, me.feet.y, me.feet.z + me.velocity[1] * s);
                    Some((choose(&Search { feet, ..search }).is_some(), (s * 1000.0) as u32))
                },
                halt: None,
                turned: None,
                halted_ms: 0,
            });
        }
        // [A309] The bench's record of the plan for its press line.
        #[cfg(test)]
        {
            let source = if chosen.wished {
                "camper"
            } else if on_pass {
                "pass"
            } else {
                "lane"
            };
            let homes: Vec<Vec3> = due.tactics.spawns.of_side(bot.map_side).map(|s| s.position).collect();
            let (way, to_home) = if homes.is_empty() {
                ("unknown", 0.0)
            } else {
                let n = homes.len() as f32;
                let home = Vec3::new(homes.iter().map(|h| h.x).sum::<f32>() / n, me.feet.y, homes.iter().map(|h| h.z).sum::<f32>() / n);
                let (dx, dz) = (home.x - me.feet.x, home.z - me.feet.z);
                let d = dx.hypot(dz).max(1e-3);
                let v = me.velocity;
                let speed = v[0].hypot(v[1]);
                let way = if speed < 0.5 {
                    "still"
                } else {
                    match (v[0] * dx + v[1] * dz) / (speed * d) {
                        c if c > 0.5 => "home",
                        c if c < -0.5 => "out",
                        _ => "across",
                    }
                };
                (way, d)
            };
            let share = homes_of(&due.tactics.spawns, bot.map_side).map_or(-1.0, |(own, enemy)| forward_share(own, enemy, chosen.spot));
            bot.features.traps.planned_by = Some((source, way, to_home, share));
        }
        let play = bot.playing.assignment.as_ref().map(|a| a.kind);
        let near = nearest_lane(lanes_of(state), chosen.spot);
        notes.push(tally::note(
            bot.place,
            due.now,
            format!(
                "{}plans a trap at ({:.1}, {:.1}, {:.1}) in play {play:?}: score {:.2}, enemy lane presence {:.2}{}{}{}",
                tally::PREFIX,
                chosen.spot.x,
                chosen.spot.y,
                chosen.spot.z,
                chosen.score,
                here.unwrap_or(0.0),
                match near {
                    Some((who, m)) => format!(" (nearest lane cell of player {who}, {m:.1} m)"),
                    None => String::new(),
                },
                if chosen.wished { ", on its camper job's point" } else { "" },
                if on_pass { ", after a wait on its route" } else if staying { ", standing" } else { ", walking" },
            ),
        ));
        if bot.logs.tracing {
            bot.logs.traced.push(serde_json::json!({
                "t": due.now, "bot": bot.place, "trap_plan": chosen.spot.to_array(),
                "score": chosen.score, "defeated": chosen.wished,
            }));
        }
    }
}

/// The first cell of the route ahead the pass rule looks at, and the metres between the cells it looks at.
const PASS_FIRST_M: usize = 3;

const PASS_STRIDE_M: usize = 2;

/// A wait for a richer cell is good for this long, ms, and the spot placed counts as on the pass within this of it, metres.
#[cfg(test)]
const PASS_WAIT_MS: u32 = 20_000;

#[cfg(test)]
const PASS_NEAR_M: f32 = 4.0;

/// What the pass rule says at a think.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pass {
    /// Place the spot at the feet (or none, if there is none).
    Here,
    /// Wait: the cell `.0` of the cells looked at is richer.
    Wait(usize),
}

/// The pass rule (`TrapTuning::on_the_pass`): `here` the lane presence of the spot at the feet (none: no spot), `ahead`
/// that of the cells along the route; wait for the richest cell ahead when it exceeds `here` by `gain` (and, with no spot
/// at the feet, when it is above `gain` itself).
pub(super) fn on_the_pass(here: Option<f32>, ahead: &[f32], gain: f32) -> Pass {
    let Some((i, best)) = ahead
        .iter()
        .copied()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1))
    else {
        return Pass::Here;
    };
    if best > here.unwrap_or(0.0) + gain {
        Pass::Wait(i)
    } else {
        Pass::Here
    }
}

/// Whether an enemy is seen now, sensed lately, or known near.
/// [bot traps T1, D1] A passing bot lays the team's trap on a camper point only with no enemy within this, metres (seen or
/// known): the trap-job design's decision D1.
pub(super) const PASS_ENEMY_M: f32 = 15.0;

/// [bot traps T1] Whether an enemy seen or known is within `m` of `feet`.
fn enemy_within(bot: &Bot, feet: Vec3, now: u32, clock: u32, m: f32) -> bool {
    bot.memory.all_seen(now, clock).iter().any(|s| s.track().at.distance_xz(feet) < m)
        || bot.memory.tracks().iter().any(|track| track.at.distance_xz(feet) < m)
}

/// [bot traps T1] The team's open camper points (no trap on them, no bot sent) that the bot's route ahead passes: within the
/// job's at-the-point distance (`within_m` + the trap's `reach_m` + 1 m, as a sent bot's) of a point of the route's next
/// `route_ahead_m`, a storey at most apart. A distance test of at most 13 route points against the team's few points; no search.
pub(super) fn passed_points(bot: &Bot, me: &PlaceView, t: &TrapTuning, knowledge: &super::super::know::TeamKnowledge) -> Vec<Vec3> {
    use super::super::know::CamperTrapState;
    let Some(j) = t.camper_job else {
        return Vec::new();
    };
    let open: Vec<Vec3> = knowledge.trapping.camper_traps.iter().filter(|c| c.state == CamperTrapState::Open).map(|c| c.at).collect();
    if open.is_empty() {
        return Vec::new();
    }
    let (ahead, _) = route_ahead(bot, me, t);
    let near = j.within_m + t.reach_m + 1.0;
    open.into_iter().filter(|at| ahead.iter().any(|p| p.distance_xz(*at) <= near && (p.y - at.y).abs() < 2.0)).collect()
}

fn enemy_near(bot: &Bot, due: &Due) -> bool {
    enemy_near_at(bot, due.me.feet, due.now, due.view.clock, &due.tuning.traps)
}

/// [`enemy_near`] for a bot at `feet` at `now` (the view's clock `clock`): the gate's own check, at a think or a tick.
pub(crate) fn enemy_near_at(bot: &Bot, feet: Vec3, now: u32, clock: u32, t: &TrapTuning) -> bool {
    let quiet = (t.enemy_quiet_s * 1000.0) as u32;
    !bot.memory.all_seen(now, clock).is_empty()
        || bot.memory.tracks().iter().any(|track| sensed_lately(t, track, feet, now, quiet) || track.at.distance_xz(feet) < t.enemy_near_m)
}

/// The gate's "sensed lately": within `enemy_quiet_s` and within `sensed_near.within_m` (A292 S2).
pub(super) fn sensed_lately(t: &TrapTuning, track: &Track, feet: Vec3, now: u32, quiet: u32) -> bool {
    now < track.time + quiet && track.at.distance_xz(feet) < t.sensed_near.within_m
}

/// [A292] Which part of [`enemy_near`] holds, the first of seen / sensed lately / known near (for the counts only).
fn enemy_near_kind(bot: &Bot, due: &Due) -> Option<tally::EnemyNear> {
    let t = &due.tuning.traps;
    let quiet = (t.enemy_quiet_s * 1000.0) as u32;
    let tracks = bot.memory.tracks();
    if !bot.memory.all_seen(due.now, due.view.clock).is_empty() {
        Some(tally::EnemyNear::Seen)
    } else if tracks.iter().any(|track| sensed_lately(t, track, due.me.feet, due.now, quiet)) {
        Some(tally::EnemyNear::Sensed)
    } else if tracks.iter().any(|track| track.at.distance_xz(due.me.feet) < t.enemy_near_m) {
        Some(tally::EnemyNear::Known)
    } else {
        None
    }
}

/// The points of the route ahead, a metre apart, and whether a jump lies
/// within `jump_ahead_m`.
pub(super) fn route_ahead(bot: &Bot, me: &PlaceView, t: &TrapTuning) -> (Vec<Vec3>, bool) {
    let Some((route, _)) = bot.routing.route.as_ref() else {
        return (Vec::new(), false);
    };
    // A copy: the motor's own progress along the route is not touched.
    let mut route = route.clone();
    let (s, _) = route.progress(me.feet);
    let jump = route
        .next_jump(s)
        .is_some_and(|(_, distance)| distance < t.jump_ahead_m);
    let n = t.route_ahead_m.max(0.0) as usize;
    let points = (0..=n)
        .map(|k| route.point_at((s + k as f32).min(route.length())))
        .collect();
    (points, jump)
}

/// Whether the bot's reload still runs at `now`.
fn reloads(bot: &Bot, now: u32) -> bool {
    bot.reflex.reload_state().is_some_and(|(_, until)| now < until)
}

/// Whether a bot on no job lays no trap where it is, however good the spot: a job's play whose job is over (placed, let go, its time
/// out) lays none on the rest of its way; and a player alone lays its traps on the ways others use, never beside a place it stays at,
/// for that would guard its stay (the camper job's trap is on another's way too).
fn lays_none_here(bot: &mut Bot, me: &PlaceView) -> bool {
    if bot.playing.assignment.as_ref().is_some_and(|a| a.kind == PlayKind::TrapSpot) {
        #[cfg(test)]
        camper::count(me.side, camper::THINK_JOB_OVER);
        return true;
    }
    let guards = matches!(bot.side, Side::Lone(_)) && is_staying(bot, me);
    if guards {
        bot.features.traps.tally.stays();
    }
    guards
}

/// Whether the bot waits at its play's post (`plays::Running::at_post`).
fn waits_at_post(bot: &Bot, due: &Due) -> bool {
    let target = bot.playing.assignment.as_ref().map(|a| a.target);
    target.zip(bot.playing.running.as_ref()).is_some_and(|(target, running)| running.at_post(target, due.me, due.view))
}

/// Whether the bot stays where it is: its play holds it and it is slow. Its spot then need not lie off the route.
pub(super) fn is_staying(bot: &Bot, me: &PlaceView) -> bool {
    matches!(bot.playing.intent.go, super::super::plays::Go::Stay) && me.speed() < STANDING_MS
}
