//! The tick's stages that count what the step did to the bodies: kills and deaths, raids, pairs, holders, attacks, carriers.

use super::*;
use super::tick::{Tick, attacking, holder, play_of};

/// The step's kills and deaths, by the play and the team.
pub(super) fn scores(m: &mut MatchBench, t: &mut Tick) {
    let MatchBench {
        ref seats, ref bots, ref game, ref mut push,
        by: ByPlay { ref mut by_play, ref mut by_team, ref mut deaths_by, .. },
        collects: Collects {
            ref mut collect_crowd_deaths, ref mut collect_held_deaths, ref mut collect_held_crowd_deaths,
            ref mut collect_held_dist, ref mut collect_held_seen, ref mut collect_crowd_spots, ..
        },
        holders: Holders { ref mut holder_deaths, .. },
        lives: Lives { ref mut bot_deaths, ref mut bot_ticks, ref mut detour_ticks, ref mut detour_deaths, .. },
        ..
    } = *m;
    let push = push.as_mut().unwrap();
    let Tick { ref stats_before, .. } = *t;
    for (place, (now, before)) in game.stats.iter().zip(stats_before).enumerate() {
        push.stats(place, seats[place].crew, now.0 - before.0, now.1 - before.1);
        let detour = threat::rounded_within(place, game.tick, 15_000);
        if bots.bots[place].is_some() && game.bodies[place].alive {
            *bot_ticks += 1;
            *detour_ticks += u64::from(detour);
        }
        if now.1 > before.1 {
            *bot_deaths += now.1 - before.1;
            if detour {
                *detour_deaths += now.1 - before.1;
            }
        }
        let side = &mut by_team[seats[place].crew.index()];
        if now.0 > before.0 {
            by_play.entry(play_of(bots, place)).or_default()[2] += now.0 - before.0;
            if attacking(bots, place) {
                side[3] += u64::from(now.0 - before.0);
            }
        }
        if now.1 > before.1 {
            by_play.entry(play_of(bots, place)).or_default()[3] += now.1 - before.1;
            *deaths_by
                .entry(format!("{}/{}", play_of(bots, place), seats[place].crew.index()))
                .or_default() += now.1 - before.1;
            let lying = bots.bots[place]
                .as_ref()
                .and_then(|b| b.playing.assignment.as_ref())
                .and_then(|a| match (a.kind, a.target) {
                    (
                        super::super::plays::PlayKind::Collect,
                        super::super::plays::TargetRef::Battery(battery),
                    ) => match game.batteries.get(battery) {
                        Some(&Lying::Free(at, _)) => Some(at),
                        _ => None,
                    },
                    _ => None,
                });
            let crowded = lying.is_some_and(|at| {
                let side = game.bodies[place].side;
                game.bodies
                    .iter()
                    .filter(|b| {
                        b.alive && b.side != side && b.feet.distance_xz(at) < 25.0
                    })
                    .count()
                    >= 4
            });
            if crowded {
                collect_crowd_deaths[seats[place].crew.index()] +=
                    now.1 - before.1;
            }
            let held = lying.is_some_and(|at| {
                bots.bots[place].as_ref().is_some_and(|b| {
                    b.memory
                        .tracks()
                        .iter()
                        .filter(|t| t.at.distance_xz(at) < 25.0)
                        .count()
                        >= 4
                })
            });
            if held && let Some(at) = lying {
                let team = seats[place].crew.index();
                let n = now.1 - before.1;
                let off = game.bodies[place].feet.distance_xz(at);
                collect_held_dist[usize::from(off > 3.0) + usize::from(off > 10.0)] +=
                    n;
                let seen = bots.bots[place].as_ref().is_some_and(|b| {
                    b.memory.tracks().iter().any(|t| t.sight_since.is_some())
                });
                collect_held_seen[usize::from(!seen)] += n;
                collect_held_deaths[team] += now.1 - before.1;
                if crowded {
                    collect_held_crowd_deaths[team] += now.1 - before.1;
                }
            }
            if crowded && let Some(at) = lying {
                let seen = bots.bots[place].as_ref().is_some_and(|b| {
                    b.memory.tracks().iter().any(|t| t.sight_since.is_some())
                });
                let off = game.bodies[place].feet.distance_xz(at);
                collect_crowd_spots.push([
                    at.x.round() as i32,
                    at.z.round() as i32,
                    off.round() as i32,
                    i32::from(held),
                    i32::from(seen),
                    seats[place].crew.index() as i32,
                ]);
            }
            if attacking(bots, place) {
                side[4] += u64::from(now.1 - before.1);
            }
            if holder(bots, place) {
                holder_deaths[seats[place].crew.index()] += now.1 - before.1;
            }
        }
    }
}

/// The step's shots and thefts to the tallies that follow them.
pub(super) fn raids(m: &mut MatchBench, t: &mut Tick) {
    let MatchBench { ref bots, ref mut game, ref mut fight, ref mut lone, ref mut raids, ref mut routes, ref mut push, .. } = *m;
    let (routes, push) = (routes.as_mut().unwrap(), push.as_mut().unwrap());
    for fact in std::mem::take(&mut game.shot_facts) {
        if let Some(lone) = lone {
            lone.shot(&fact);
        }
        fight.shot(fact);
    }
    fight.sample(game, game.tick);
    let thieves = std::mem::take(&mut game.thieves);
    raids.bodies(game, &thieves, game.tick);
    routes.tick(game, bots, game.tick);
    push.tick(bots);
    super::super::route_twins::tick(game.tick, |place| game.bodies.get(place).map(|b| (b.feet, b.alive)));
    t.thieves = thieves;
}

/// A match of lone players' own counts, after the step's shots were given to them ([`raids`]).
pub(super) fn lone_players(m: &mut MatchBench, _: &mut Tick) {
    let MatchBench { ref bots, ref game, ref mut lone, .. } = *m;
    if let Some(lone) = lone {
        lone.tick(game, bots);
    }
}

/// The harm count of the pair rules: ticks a pair's two bodies are alive more than 60 m apart.
pub(super) fn pairs(m: &mut MatchBench, _: &mut Tick) {
    let MatchBench { ref bots, ref game, lives: Lives { ref mut pair_apart, ref mut pair_apart_settling, .. }, .. } = *m;
    for bot in bots.bots.iter().flatten() {
        if let Some(mate) = bot.playing.partner.filter(|&p| bot.place < p) {
            let (a, b) = (&game.bodies[bot.place], &game.bodies[mate]);
            let apart = a.alive && b.alive && a.feet.distance_xz(b.feet) > 60.0;
            *pair_apart += u64::from(apart);
            *pair_apart_settling += u64::from(apart && game.tick.saturating_sub(a.spawned.max(b.spawned)) < 20_000);
        }
    }
}

/// Once a second, the bodies on a floor and those on an upper level.
pub(super) fn storeys(m: &mut MatchBench, _: &mut Tick) {
    let MatchBench { ref bots, ref game, lives: Lives { ref mut on_floor_s, ref mut upper_s, .. }, .. } = *m;
    if game.tick % 1000 < TICK_MS {
        let grid = &game.world.grid;
        for bot in bots.bots.iter().flatten() {
            let body = &game.bodies[bot.place];
            if let Some(node) = body.alive.then(|| grid.locate(body.feet, 0.6)).flatten() {
                let team = two_teams::index(bot.side);
                on_floor_s[team] += 1;
                upper_s[team] += u32::from(super::super::upper::storey_under(grid, node).is_some());
            }
        }
    }
}

pub(super) fn perches(m: &mut MatchBench, _: &mut Tick) {
    let MatchBench { ref bots, ref game, .. } = *m;
    for bot in bots.bots.iter().flatten() {
        let body = &game.bodies[bot.place];
        super::super::plays::goals::perch_watch(
            bot.place,
            body.feet,
            body.alive,
            bot.playing.assignment.as_ref().map(|a| a.kind),
        );
    }
}

/// The container holders at their posts, the thefts from them, and a need of one with none.
pub(super) fn holders(m: &mut MatchBench, t: &mut Tick) {
    let MatchBench {
        ref seats, ref bots, ref game, clock, ref mut events,
        holders: Holders { ref mut holder_ticks, ref mut holder_post_ticks, ref mut holder_thefts, ref mut unheld_ticks, .. },
        ..
    } = *m;
    let Tick { ref thieves, .. } = *t;
    let mut holding = [false; 2];
    for bot in bots.bots.iter().flatten() {
        let body = &game.bodies[bot.place];
        if !body.alive || !holder(bots, bot.place) {
            continue;
        }
        let team = two_teams::index(bot.side);
        holding[team] = true;
        holder_ticks[team] += 1;
        let home = game.containers.iter().find(|c| team_of(c.0) == team);
        if home.is_some_and(|c| body.feet.distance_xz(c.1) <= 22.0) {
            holder_post_ticks[team] += 1;
        }
    }
    for &place in thieves {
        let robbed = 1 - team_of(seats[place].side);
        holder_thefts[robbed] += u32::from(holding[robbed]);
        events.theft(clock, place, robbed, holding[robbed]);
    }
    events.looks(clock, game, bots);
    events.traps(game);
    events.concedes();
    for (team, &held) in holding.iter().enumerate() {
        let home = game.batteries.iter().any(|b| {
            matches!(*b, Lying::Home(id)
                if game.containers.get(usize::from(id))
                    .is_some_and(|c| team_of(c.0) == team))
        });
        if !held && home && bots.sides.of(two_teams::SIDES[team]).knowledge.stolen.thefts_match > 0 {
            unheld_ticks[team] += 1;
        }
    }
}

/// The steals by play, and the bots on an attack.
pub(super) fn attacks(m: &mut MatchBench, t: &mut Tick) {
    let MatchBench { ref seats, ref bots, ref game, by: ByPlay { ref mut by_play, ref mut by_team, .. }, .. } = *m;
    let Tick { ref thieves, .. } = *t;
    for &place in thieves {
        by_play.entry(play_of(bots, place)).or_default()[4] += 1;
        by_team[seats[place].crew.index()][5] += 1;
    }
    let mut on_attack = [0u64; 2];
    for bot in bots.bots.iter().flatten() {
        if game.bodies[bot.place].alive && attacking(bots, bot.place) {
            on_attack[two_teams::index(bot.side)] += 1;
        }
    }
    for (side, n) in by_team.iter_mut().zip(on_attack) {
        side[1] += n;
        if n >= 2 {
            side[2] += n;
        }
    }
}

/// The step's carriers killed.
pub(super) fn carriers(m: &mut MatchBench, _: &mut Tick) {
    let MatchBench {
        ref bots, ref game,
        by: ByPlay { ref mut carrier_kills, ref mut carrier_kills_read, ref mut carriers_killed, ref mut carrier_deaths, .. },
        ..
    } = *m;
    let new_carrier_kills = game.carrier_kills[*carrier_kills_read..].to_vec();
    *carrier_kills_read = game.carrier_kills.len();
    for (shooter, carrier) in new_carrier_kills {
        *carrier_kills.entry(play_of(bots, shooter)).or_default() += 1;
        carriers_killed[game.bodies[carrier].crew.index()] += 1;
        carrier_deaths.add(game.bodies[shooter].side, &game.bodies[carrier]);
    }
}
