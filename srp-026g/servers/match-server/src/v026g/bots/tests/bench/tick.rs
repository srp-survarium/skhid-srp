//! A tick of the stand-in game: the game's own step, then everything that watches it, in this order.

use super::*;

/// What a tick's stages hand on.
pub(super) struct Tick {
    /// The statistics before the step.
    pub(super) stats_before: Vec<(u32, u32, u32)>,
    /// The bodies that stole a battery in the step ([`super::tick_scores::raids`]).
    pub(super) thieves: Vec<Place>,
}

/// A stage of the tick.
type Stage = fn(&mut MatchBench<'_>, &mut Tick);

/// The stages of a tick, in their order. The order is the bench's: what a stage draws, gives the bots or prints comes after
/// what the stages before it did.
const TICK: &[Stage] = &[
    step,
    trap_catches,
    camper_start,
    holder_spot,
    fields,
    anomaly_energy,
    zones,
    tallies,
    human_traps,
    super::tick_scores::scores,
    super::tick_scores::raids,
    super::tick_scores::lone_players,
    super::tick_scores::pairs,
    super::tick_scores::storeys,
    super::tick_scores::perches,
    humans,
    super::tick_scores::holders,
    super::tick_scores::attacks,
    super::tick_scores::carriers,
    super::tick_bots::bots,
];

pub(super) fn tick(m: &mut MatchBench) {
    let mut t = Tick { stats_before: m.game.stats.clone(), thieves: Vec::new() };
    for stage in TICK {
        stage(m, &mut t);
    }
}

/// The map of a match that starts without it (`SRP_BENCH_MAP_LATE_MS`), at its time.
pub(super) fn give_late_map(m: &mut MatchBench) {
    let MatchBench { ref mut bots, ref mut late_map, clock, .. } = *m;
    if late_map.as_ref().is_some_and(|(late_ms, _)| clock >= *late_ms)
        && let Some((_, base)) = late_map.take()
    {
        eprintln!("  the map came late, at {clock} ms: {}", bots.tactics_ready(base));
    }
}

/// The bots' weapons and mirrors to their bodies, and the game's step.
fn step(m: &mut MatchBench, _: &mut Tick) {
    let MatchBench { ref bots, ref mut game, ref mut events, .. } = *m;
    for bot in bots.bots.iter().flatten() {
        game.bodies[bot.place].why_now = bot.bench.why;
        // [A277] The bot's kit now: its body's weapon is filled from it, as the client fills the bot's profile
        // (`Game::kits`).
        game.kits[bot.place] = bot.reflex.arms();
        // [counts only] The mirror of the kick the bot made for the tick about to be played (`kick_gap`).
        let next = game.tick + TICK_MS;
        game.bodies[bot.place].mirror = bot.bench.mirror.iter().find(|m| m.0 == next).map(|m| m.1);
    }
    game.step();
    events.team_hits(game, bots);
    events.fast_fails(game, bots);
}

/// [#2081 v6] At the stand-in's catch itself: the victim bot's believed feet (the own-trap guard's last look) against
/// its true feet, from the trap, for an own-team catch.
fn trap_catches(m: &mut MatchBench, _: &mut Tick) {
    let MatchBench { ref bots, ref game, zones: Zones { ref mut catches_read, .. }, .. } = *m;
    for event in &game.traps.events[(*catches_read).min(game.traps.events.len())..] {
        if let standin_traps::Event::Caught { tick, placer, victim, kind, placed, .. } = *event
            && kind != Kill::Enemy
            && let Some(trap) = game.traps.list.iter().find(|t| t.placer == placer && t.placed == placed)
        {
            let truth = game.bodies[victim].feet.distance_xz(trap.at);
            let believed = bots.bots.get(victim).and_then(|b| b.as_ref()).and_then(|b| b.features.traps.guard_seen);
            let believed = believed.map_or("unknown".to_string(), |(when, feet)| format!("{:.2} m ({} ms before)", feet.distance_xz(trap.at), tick.saturating_sub(when)));
            let fallback = bots.bots.get(victim).and_then(|b| b.as_ref()).is_some_and(crate::v026g::bots::traps::on_fallback);
            eprintln!("  trap catch feet: {kind:?} t {tick} victim {victim} believed {believed}, true {truth:.2} m, on a fallback route {fallback}");
        }
    }
    *catches_read = game.traps.events.len();
}

/// [A239] A live stand-in camper (`SRP_BENCH_CAMPER_MOVE=live` with `SRP_BENCH_CAMPER_START=spot`) starts his next life
/// on the spot he chose while dead (`BenchCamper::start_after_death`), not always his first; [A239b] with
/// `SRP_BENCH_CAMPER_ARRIVE=live`, after the respawn and a live camper's walk (`BenchCamper::walk_after_death`).
fn camper_start(m: &mut MatchBench, _: &mut Tick) {
    let MatchBench { ref mut bots, ref mut game, camper_start_spot, .. } = *m;
    if camper_start_spot
        && let Some(camper) = bots.bench_camper.as_mut()
        && let Some((spawned, died)) = game.bodies.get(camper.place()).filter(|b| !b.alive).map(|b| (b.spawned, b.dead_at))
    {
        let side = bots.bots.get(camper.place()).and_then(|b| b.as_ref()).and_then(|b| b.map_side);
        let chosen = bots.tactics.as_ref().zip(side).and_then(|(tactics, side)| camper.start_after_death(tactics, side, spawned));
        let walk_ms = camper.walk_after_death(died);
        if let Some(start) = game.placed_start.as_mut() {
            start.at = chosen.unwrap_or(start.at);
            start.walk_ms = walk_ms;
        }
    }
}

/// The spot of a hold the stand-in camper has just begun in Catch the Artifact, looked for here and not in his think: the search for it
/// is the bench's, not the cost of a bot's poll.
fn holder_spot(m: &mut MatchBench, _: &mut Tick) {
    let MatchBench { ref mut bots, clock, .. } = *m;
    if let Some(camper) = bots.bench_camper.as_mut()
        && let Some(tactics) = bots.tactics.as_ref()
    {
        camper.find_spot(tactics, clock);
    }
}

/// The anomaly fields of the generator (`SRP_BENCH_LIVE_FIELDS`): their lives, and the world that lists them.
fn fields(m: &mut MatchBench, _: &mut Tick) {
    let MatchBench { ref mut bots, ref mut game, .. } = *m;
    if game.fields.on() {
        let world = game.world.clone();
        game.fields.tick(game.tick, &world);
        if let Some(listed) = game.fields.world_due(game.tick) {
            bots.fields_given(&listed, game.tick);
            game.fields.sample_shut(world.grid.len());
        }
    }
}

/// [anomaly batteries] `SRP_BENCH_ANOMALY_ENERGY=1`: the bodies moving in an energy core's zones raise its energy.
fn anomaly_energy(m: &mut MatchBench, _: &mut Tick) {
    let MatchBench { ref mut bots, ref game, zones: Zones { anomaly_energy, ref inside, .. }, .. } = *m;
    if anomaly_energy && let Some(tactics) = bots.tactics.as_mut() {
        let mut actions: Vec<(usize, f32)> = Vec::new();
        if let Some(anomalies) = tactics.hazards.anomalies() {
            for body in game.bodies.iter().filter(|b| b.alive && b.step_m > 1e-4) {
                let Some(node) = game.world.grid.locate(body.feet, 1.0) else {
                    continue;
                };
                let mut cores: Vec<usize> = Vec::new();
                for zone in inside.zones_at(node) {
                    if let Some(core) = anomalies.energy_core(zone.zone)
                        && !cores.contains(&core.index())
                    {
                        cores.push(core.index());
                        let rise = core.rise();
                        let sprint = body.keys & crate::v026g::drive::key::SPRINT != 0;
                        actions.push((core.index(), if sprint { rise.sprint } else { rise.run }));
                    }
                }
            }
        }
        if let Some(anomalies) = tactics.hazards.anomalies_mut() {
            for (core, per_s) in actions {
                anomalies.on_player_action(core, per_s, TICK_MS as f32 / 1000.0);
            }
        }
    }
}

/// The damage zones' hits, and the batteries taken from floors of zones on all match.
fn zones(m: &mut MatchBench, _: &mut Tick) {
    let MatchBench {
        ref bots, ref mut game,
        zones: Zones { zone_damage, ref inside, ref mut zone_takes, ref mut zone_spots, .. },
        ..
    } = *m;
    if let Some(tactics) = bots.tactics.as_ref() {
        if zone_damage || game.fields.on() {
            game.zone_tick(inside, &tactics.hazards, zone_damage);
        }
        for at in std::mem::take(&mut game.took_from) {
            let fixed = tactics
                .world
                .grid
                .locate(at, 1.5)
                .is_some_and(|node| tactics.hazards.fixed_at(node));
            if fixed {
                *zone_takes += 1;
                if !zone_spots.iter().any(|s| (*s - at).length() < 1.0) {
                    zone_spots.push(at);
                }
            }
        }
    }
}

fn tallies(m: &mut MatchBench, t: &mut Tick) {
    let MatchBench { ref mut bots, ref mut game, ref mut events, ref mut carry, ref mut blocks, ref mut hits, ref mut owner, .. } = *m;
    let Tick { ref stats_before, .. } = *t;
    carry.deaths(stats_before, game, bots);
    BlockTally::gate_tally(bots);
    blocks.tick(game, bots, events);
    owner.tick(game, bots);
    hits.tick(game, bots, events);
}

/// The stand-in human's traps laid in the last step: with `SRP_BENCH_HUMAN_TRAPS_KNOWN=on` his team knows them from now on (off: it learns
/// them as a live team learns a human mate's, once seen; A168). [G61] Either way he knows them himself, as a live placer does.
fn human_traps(m: &mut MatchBench, _: &mut Tick) {
    let MatchBench { ref mut bots, ref mut trap_habit, .. } = *m;
    if let Some(habit) = trap_habit {
        let known = bench_settings().var("SRP_BENCH_HUMAN_TRAPS_KNOWN").as_deref() == Ok("on");
        for laid in std::mem::take(&mut habit.laid) {
            if known {
                bots.bench_team_knows_trap(Scope::whole(laid.side), laid.place, laid.at, laid.tick);
            } else {
                bots.bench_placer_knows_trap(laid.place, laid.at, laid.tick);
            }
        }
    }
}

/// The stand-in human's own tally, his smokes and his traps.
fn humans(m: &mut MatchBench, t: &mut Tick) {
    let MatchBench { ref mut bots, ref mut game, ref mut human, ref mut smoke_habit, ref mut trap_habit, .. } = *m;
    let Tick { ref thieves, .. } = *t;
    if let Some(human) = human {
        human.tick(game, thieves);
    }
    if let Some(habit) = smoke_habit {
        let (place, now) = (habit.place(), game.tick);
        let fresh: Vec<bool> = (0..game.bodies.len())
            .map(|enemy| {
                bots.bots[place].as_ref().is_some_and(|me| {
                    me.memory.tracks().iter().any(|t| {
                        t.who == enemy && super::super::fairness::Basis::of(t, now) == super::super::fairness::Basis::Fresh
                    })
                })
            })
            .collect();
        habit.tick(game, &mut bots.tracker, now, |enemy| fresh[enemy]);
    }
    if let Some(habit) = trap_habit {
        let now = game.tick;
        habit.tick(game, now);
    }
}

/// The play of `place`'s bot.
pub(super) fn play_of(bots: &Bots, place: Place) -> String {
    bots.bots[place]
        .as_ref()
        .and_then(|b| b.playing.assignment.as_ref())
        .map_or("none".to_owned(), |a| format!("{:?}", a.kind))
}

/// Whether `place`'s bot is on an attack.
pub(super) fn attacking(bots: &Bots, place: Place) -> bool {
    bots.bots[place]
        .as_ref()
        .and_then(|b| b.playing.assignment.as_ref())
        .is_some_and(|a| a.kind.attacks_container())
}

/// Whether `place`'s bot holds its team's container.
pub(super) fn holder(bots: &Bots, place: Place) -> bool {
    bots.bots[place]
        .as_ref()
        .and_then(|b| b.playing.assignment.as_ref())
        .and_then(|a| a.slot)
        .is_some_and(super::super::plays::guard_lead::is_holder_slot)
}
