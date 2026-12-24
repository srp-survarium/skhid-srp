use super::*;
use super::objective::{LoneMode, Mode, TeamMode};
use super::side::Relations;
use super::standin_catch::{self, CatchRule};
use super::standin_ffa::Goal;
use super::standin_race::{self, RaceRule};
use super::tuning::CrewTunings;
use survarium::v026g::arms_race::{self, Race, Tier};
use survarium::v026g::lobby::rooms::RoomSize;
use survarium::v026g::twist::Armed;

/// A match of `per_team` bots a side to `win` batteries (Team Deathmatch
/// when `win` is 0: the most kills when time is up), for at most
/// `limit_s`.
pub(crate) fn soak(per_team: usize, win: u32, tdm_tickets: u32, limit_s: u32, seed: u64) -> Outcome {
    soak_mode(per_team, win, tdm_tickets, None, limit_s, seed)
}

/// [`soak`], with timed batteries (one every `timed_s`) when given.
pub(crate) fn soak_mode(
    per_team: usize,
    win: u32,
    tdm_tickets: u32,
    timed_s: Option<u32>,
    limit_s: u32,
    seed: u64,
) -> Outcome {
    soak_tuned(
        per_team,
        win,
        tdm_tickets,
        timed_s,
        limit_s,
        seed,
        bench_tuning(),
    )
}

/// [`soak_mode`] with the bots' `tuning`.
pub(crate) fn soak_tuned(
    per_team: usize,
    win: u32,
    tdm_tickets: u32,
    timed_s: Option<u32>,
    limit_s: u32,
    seed: u64,
    tuning: Tuning,
) -> Outcome {
    soak_volume(per_team, win, tdm_tickets, timed_s, limit_s, seed, tuning, HitVolume::Disc)
}

/// [`soak_tuned`] with the stand-in's shots tested against `volume` (the soaks keep the old disc; the bench sets
/// its own, [`HitVolume::bench`]).
#[allow(clippy::too_many_arguments, reason = "a test's case, written out at each call")]
pub(crate) fn soak_volume(
    per_team: usize,
    win: u32,
    tdm_tickets: u32,
    timed_s: Option<u32>,
    limit_s: u32,
    seed: u64,
    tuning: Tuning,
    volume: HitVolume,
) -> Outcome {
    let world = soak_world();
    let teams: Vec<u8> = (0..2 * per_team).map(|p| u8::from(p >= per_team)).collect();
    let driven = vec![true; teams.len()];
    let roles: Vec<Option<&str>> = vec![None; teams.len()];
    let mode = if timed_s.is_some() {
        survarium::v026g::maps::RuleMode::TimedBatteries
    } else if win > 0 {
        survarium::v026g::maps::RuleMode::Batteries
    } else {
        survarium::v026g::maps::RuleMode::TeamDeathmatch
    };
    // `SRP_SOAK_TRACE=<dir>`: the decision trace of each run there.
    let trace = std::env::var_os("SRP_SOAK_TRACE").map_or(Trace::none(0), |dir| {
        Trace::open(std::path::Path::new(&dir), seed as u32, 0, u64::MAX)
    });
    let cheat = if tuning.cheats.batteries { "-cheat" } else { "" };
    let mut bots = Bots::new(
        0x50AC + seed as u32,
        mode,
        0,
        &Side::of_bytes(&teams),
        &driven,
        &roles,
        Arc::new(tuning),
        trace,
    );
    bots.map_ready(world.clone());
    let tickets = (win == 0).then_some(tdm_tickets);
    // Timed batteries by the game's rule (`standin_timed.rs`) on the soak's field: its two stations, both in play, the
    // first with the spawner at it and the second with the other two, so three batteries, one every `timed_s` give or
    // take a quarter of it.
    let timed = timed_s.map(|every_s| {
        let stations: Vec<mapdata::project::Station> = world
            .map
            .stations
            .iter()
            .zip([vec![0], vec![1, 2]])
            .map(|(station, spawners)| mapdata::project::Station {
                position: station.position,
                draw: Some(mapdata::project::StationDraw { weight: 1, spawners }),
            })
            .collect();
        let drawn = mapdata::stations::draw(&stations, 0x8000_50AC ^ seed as u32, 2, 3).expect("the soak's draw");
        let places: Vec<Vec3> = world.map.battery_spawners.iter().map(|s| s.item).collect();
        super::standin_timed::TimedRule::Drawn(super::standin_timed::TimedSpawns::new(drawn, &places, every_s * 1000, every_s * 250))
    });
    if let Some(in_play) = timed.as_ref().and_then(|timed| timed.in_play()) {
        bots.set_stations_in_play(crate::v026g::bots::view::StationsInPlay::of(in_play));
    }
    let mut game = Game::new(world, &teams, seed, tickets, timed);
    game.volume = volume;
    play_soak(Soak { bots, game, name: format!("soak{per_team}-s{seed}{cheat}"), win, limit_s }).0
}

/// Where the artefact may appear on the soak's field, and the seconds of it that win there. On the maps it is 180; eight on 80 by 40 m
/// live for 13 s on the average, and every hold ends with a life.
const ARTEFACT_PLACES: [[f32; 3]; 4] = [[12.0, 0.0, 30.0], [30.0, 0.0, 8.0], [52.0, 0.0, 32.0], [68.0, 0.0, 10.0]];
const ARTEFACT_GOAL_S: u32 = 10;

/// What a soak of lone players plays: a mode, or Free for All with a twist's kits.
#[derive(Clone, Copy, Debug)]
pub(crate) enum LonePlay {
    Mode(LoneMode),
    Twist(Armed),
}

/// A match of `play` with `size` players on the soak's field ([`lone_field`]) by `tunings`, to its end or `limit_s`: how it went, and its
/// bots and bodies then.
pub(crate) fn lone_soak(play: LonePlay, size: RoomSize, limit_s: u32, seed: u64, tunings: CrewTunings) -> (Outcome, Bots, Game) {
    let world = lone_field();
    let seats = Seat::of_room(size, &tunings);
    let mut roster = bench_roster(&seats, bench_equipment(), &tunings);
    let mut ladder = None;
    let mode = match play {
        LonePlay::Mode(mode) => mode,
        LonePlay::Twist(twist) => {
            roster.profiles.iter_mut().for_each(|profile| twist.arm(profile));
            LoneMode::FreeForAll
        }
    };
    let goal = match mode {
        LoneMode::FreeForAll => Goal::Kills { to_win: standin_ffa::KILLS_TO_WIN },
        LoneMode::CatchTheBattery => Goal::Catch(CatchRule::new(standin_catch::params_on(&ARTEFACT_PLACES, ARTEFACT_GOAL_S), seed)),
        LoneMode::ArmsRace => {
            let mut rng = Rng::new(0xA235 ^ seed);
            let race = Race::draw(Tier::Full, &mut |n| rng.below(n)).expect("the game data has a ladder");
            roster.profiles.iter_mut().for_each(|profile| arms_race::arm(profile, &race));
            ladder = Some(*race.ladder());
            Goal::Race(RaceRule::new(*race.ladder(), &roster.profiles))
        }
    };
    let mut bots = Bots::new_with(
        0xFFA0 + seed as u32,
        Mode::Lone(mode),
        0,
        &seats.iter().map(|seat| seat.side).collect::<Vec<_>>(),
        &vec![true; seats.len()],
        &roster.identities,
        tunings,
        Trace::none(0),
    )
    .with_issued_kits(&roster.identities, &roster.profiles, ladder.as_ref())
    .expect("a bot can use its kits");
    bots.map_ready(world.clone());
    let rule = standin_ffa::LoneRule::new(&world.map, seats.len(), goal, seed);
    let game = Game::seated(world, &seats, seed, None, None, Some(rule));
    play_soak(Soak { bots, game, name: format!("{mode:?}{}-s{seed}", seats.len()), win: 0, limit_s })
}

/// `limit_s` of Team Deathmatch between `parties`, a party a place, that stand to each other by `relations`, on the soak's field: how it
/// went, and its bots and bodies then. The field has a corner for each party of three, and party 5 stands in the gap of the wall, where
/// the others meet. Whoever falls comes back where he began.
pub(crate) fn party_soak(parties: &[u8], relations: Relations, limit_s: u32, seed: u64) -> (Outcome, Bots, Game) {
    let world = party_field(&[(0, 5.0, 5.0), (1, 75.0, 5.0), (4, 34.0, 33.0), (5, 40.0, 28.0)]);
    let sides: Vec<Side> = parties.iter().map(|&party| Side::party(party)).collect();
    let tunings = CrewTunings::new(Arc::new(bench_tuning()));
    let seats: Vec<Seat> = sides.iter().map(|&side| Seat { side, crew: tunings.crew_of(side) }).collect();
    let (driven, identities) = (vec![true; sides.len()], vec![None; sides.len()]);
    let mode = Mode::Teams(TeamMode::TeamDeathmatch);
    let mut bots = Bots::new_with(0x3155 + seed as u32, mode, 0, &sides, &driven, &identities, tunings, Trace::none(0));
    bots.set_relations(relations);
    bots.map_ready(world.clone());
    let game = Game::seated(world, &seats, seed, None, None, None);
    play_soak(Soak { bots, game, name: format!("parties{}-s{seed}", sides.len()), win: 0, limit_s })
}

/// The soak's field for parties: five points in a row for each `(party, x, z)`, the first of them there.
pub(crate) fn party_field(corners: &[(i32, f32, f32)]) -> Arc<World> {
    super::tactics::tests::field_with_solids(&[], |map| {
        let point = |team: i32, x: f32, z: f32| mapdata::project::Spawn {
            position: Vec3::new(x, 0.0, z),
            rotation: Vec3::ZERO,
            team,
            priority: 0,
            point_id: 0,
            layer: "default".into(),
        };
        map.spawns = corners.iter().flat_map(|&(team, x, z)| (0..5).map(move |n| point(team, x, z + n as f32))).collect();
    })
}

/// The soak's field for lone players: solo points all over it, and nothing of a team's.
pub(crate) fn lone_field() -> Arc<World> {
    super::tactics::tests::field_with_solids(&[], |map| {
        let columns = [5.0, 20.0, 34.0, 46.0, 60.0, 75.0];
        let point = |x: f32, z: f32| mapdata::project::Spawn {
            position: Vec3::new(x, 0.0, z),
            rotation: Vec3::ZERO,
            team: survarium::v026g::maps::SOLO_TEAM,
            priority: 0,
            point_id: 0,
            layer: "default".into(),
        };
        map.spawns = columns.iter().flat_map(|&x| [5.0, 20.0, 35.0].map(|z| point(x, z))).collect();
    })
}

/// A soak's match, ready to begin.
pub(crate) struct Soak {
    pub(crate) bots: Bots,
    pub(crate) game: Game,
    pub(crate) name: String,
    /// The batteries that win; 0 in a mode of none.
    pub(crate) win: u32,
    pub(crate) limit_s: u32,
}

/// Plays `soak` to its end: how it went, and its bots and bodies as they are then.
pub(crate) fn play_soak(soak: Soak) -> (Outcome, Bots, Game) {
    let Soak { mut bots, mut game, name, win, limit_s } = soak;
    let places = game.bodies.len();
    game.use_ray_m = bots.match_wide_tuning().sense.use_ray_m;
    for place in 0..places {
        bots.entered(place, true, 0);
    }
    let mut out = Outcome {
        carry: CarryTally::new(name),
        lone: game.lone.is_some().then(|| LoneTally::start(places, bench_tier(), None)),
        ..Outcome::default()
    };
    let rays_before = super::aimpoint::rays_cast();
    let limit_ms = limit_s * 1000;
    let mut raids = RaidTally::default();
    let (mut clock, mut next_world) = (0, 1_000);
    while clock < limit_ms {
        clock += 25;
        while game.tick + TICK_MS <= clock {
            let before = game.stats.clone();
            game.step();
            out.carry.deaths(&before, &game, &bots);
            if let Some(lone) = out.lone.as_mut() {
                std::mem::take(&mut game.shot_facts).iter().for_each(|fact| lone.shot(fact));
                lone.tick(&game, &bots);
            }
        }
        let thieves = std::mem::take(&mut game.thieves);
        raids.bodies(&game, &thieves, clock);
        if clock >= next_world {
            next_world += 1_000;
            if let Some((_, fixes, health, facts)) = game.world_at(clock / TICK_MS * TICK_MS - 300)
            {
                for (place, (fix, health)) in fixes.into_iter().zip(health).enumerate() {
                    let notes = bots.fixed(place, fix, Some(health));
                    notes.iter().for_each(|note| out.decisions.note(note));
                    notes.iter().for_each(|note| out.carry.note(note));
                    out.notes.extend(notes);
                }
                let notes = standin_race::tell(&mut game, &mut bots, clock / TICK_MS * TICK_MS - 300);
                notes.iter().for_each(|note| out.decisions.note(note));
                out.notes.extend(notes);
                let notes = bots.facts(facts);
                notes.iter().for_each(|note| out.decisions.note(note));
                notes.iter().for_each(|note| out.carry.note(note));
                out.notes.extend(notes);
                out.carry.world(&game, &bots);
            }
        }
        let (made, notes) = bots.poll(Clock {
            clock,
            time_left_s: (limit_ms - clock) as f32 / 1000.0,
            total_s: limit_s as f32,
            match_runs: true,
        });
        notes.iter().for_each(|note| out.decisions.note(note));
        notes.iter().for_each(|note| out.carry.note(note));
        raids.polled(&bots, &notes, &made);
        if let Some(lone) = out.lone.as_mut() {
            lone.polled(&bots, clock);
        }
        out.notes.extend(notes);
        for made in made {
            out.decisions.made(&made);
            // Every input keeps the rules: on the grid, ahead, in order,
            // no forbidden bit, a turn under π.
            assert!(made.time > clock && made.time <= clock + 100);
            assert_eq!(made.input.actions & key::NEVER, 0);
            assert!(made.input.rotation_is_sane());
            assert!(game.inputs[made.place].back().is_none_or(|last| last.0 < made.time));
            game.take_input(&bots, &made);
            let turn = game.inputs[made.place].back().expect("just taken").2;
            assert!(turn.0.abs() < std::f32::consts::PI && turn.1.abs() < std::f32::consts::PI);
        }
        if win > 0
            && let Some(team) = (0..2u8).find(|&t| game.points[usize::from(t)] >= win)
        {
            out.winner = Some(Side::of_byte(team));
            break;
        }
        // Lone players: whoever wins by the rule.
        if let Some((place, _)) = game.lone.as_ref().and_then(|lone| lone.won) {
            out.winner = Some(Side::Lone(place));
            break;
        }
        // Team Deathmatch: a team out of tickets with no one alive loses.
        if let Some(tickets) = game.tickets
            && let Some(loser) = (0..2u8).find(|&t| {
                tickets[usize::from(t)] == 0 && !game.bodies.iter().any(|b| b.side == Side::of_byte(t) && b.alive)
            })
        {
            out.winner = Some(Side::of_byte(1 - loser));
            break;
        }
    }
    out.end_s = clock as f32 / 1000.0;
    out.raids = raids.finish();
    for (body, stats) in game.bodies.iter().zip(&game.stats) {
        out.kills[body.crew.index()] += stats.0;
    }
    // Time up: the mode's leader wins (batteries home, else kills); no lone player does before the kills that win.
    if out.winner.is_none() && game.lone.is_none() {
        let (a, b) = if win > 0 {
            (game.points[0], game.points[1])
        } else {
            (out.kills[0], out.kills[1])
        };
        out.winner = match a.cmp(&b) {
            std::cmp::Ordering::Greater => Some(Side::FIRST),
            std::cmp::Ordering::Less => Some(Side::SECOND),
            std::cmp::Ordering::Equal => None,
        };
    }
    out.delivered = game.delivered;
    out.stolen = game.stolen;
    out.taken = game.taken;
    out.taken_killed = game.taken_killed;
    out.shots = game.shots;
    out.hits = game.hits;
    out.team_hits = game.team_hits;
    out.team_kills = game.team_kills;
    out.walled = game.walled;
    out.hidden = game.hidden;
    out.rays_per_bot_s = (super::aimpoint::rays_cast() - rays_before - game.metric_rays) as f32
        / places as f32
        / out.end_s.max(1.0);
    out.least_moved_m = game
        .bodies
        .iter()
        .map(|b| b.moved)
        .fold(f32::INFINITY, f32::min);
    out.stuck_notes = out
        .notes
        .iter()
        .filter(|n| n.text.contains("stuck"))
        .count();
    if std::env::var_os("SRP_BOT_NOTES").is_some() {
        for note in &out.notes {
            eprintln!(
                "{:>7} ms  bot {:>2}: {}",
                note.time, note.place as i64, note.text
            );
        }
        eprintln!(
            "winner {:?} at {} s; kills {:?}; delivered {:?}; stolen {}; hits {} of {} shots, {} into a wall short of the target, {} at a hidden target; {:.1} sight and aim rays per bot a second; least moved {:.0} m; stuck notes {}",
            out.winner,
            out.end_s,
            out.kills,
            out.delivered,
            out.stolen,
            out.hits,
            out.shots,
            out.walled,
            out.hidden,
            out.rays_per_bot_s,
            out.least_moved_m,
            out.stuck_notes
        );
    }
    (out, bots, game)
}

/// [smoke review S1] `aim.combat.aim_last_known` over many soaks: the fallback point's use (aims at a target with no
/// part seen, and how far the remembered place is from his true chest) and the outcome, paired by seed, with the disc
/// and with the hit boxes. `cargo test -p match-server --release aim_last_known_soaks -- --ignored --nocapture`.
#[test]
#[ignore]
fn aim_last_known_soaks() {
    for volume in [HitVolume::Disc, HitVolume::ON] {
        let mut sums = [0u64; 4];
        for seed in 1..=12u64 {
            let tuning = bench_tuning();
            let before = super::aimpoint::fallback_aims();
            let out = soak_volume(4, 0, 12, None, 120, seed, tuning, volume);
            let after = super::aimpoint::fallback_aims();
            let (n, metres) = (after.0 - before.0, after.1 - before.1);
            sums[0] += u64::from(out.shots);
            sums[1] += u64::from(out.hits);
            sums[2] += n;
            sums[3] += (metres * 10.0) as u64;
            println!(
                "{volume:?} seed {seed}: shots {} hits {} kills {:?} walled {} hidden {}; fallback aims {n}, mean {:.1} m off his chest",
                out.shots, out.hits, out.kills, out.walled, out.hidden, if n > 0 { metres / n as f64 } else { 0.0 }
            );
        }
        println!(
            "{volume:?}: shots {} hits {} rate {:.3}; fallback aims {} mean {:.1} m",
            sums[0], sums[1], sums[1] as f64 / sums[0].max(1) as f64, sums[2], sums[3] as f64 / 10.0 / sums[2].max(1) as f64
        );
    }
}
