//! [held watch] The owner's rev-75 test's top places where a bot walked into an object (owner-20261128-analysis REPORT §8d), replayed
//! on the stand-in over the real mapdata: a bot started a few metres before the face its route met, sent to a floor past the
//! route's next point there. Per place it reports the stand-in body's held time at the spot (a walk key sent, the body moved
//! under 1 cm in a tick, within [`SPOT_M`] of it), when it first left the spot, how often it came back, and whether it got to
//! the goal; and the bot's own `nav: held` holds. Reported, not asserted: the stand-in's collision is the walk grid's and its
//! walker's, not every face of the client's (the moss rock of level_08 stops the client's body where the reckoning walks on,
//! REPORT §8f).
//!
//! ```text
//! SRP_MAPDATA_DIR=<dir> [SRP_BENCH_GRID_CACHE=<dir>] cargo test -p match-server --release held_spots -- --ignored --nocapture
//! ```

use super::*;

use crate::v026g::bots::plays::{Go, Intent, Pace};
use crate::v026g::bots::view::Clock;

/// Within this of a place's spot, flat, the body is at it, m.
const SPOT_M: f32 = 1.0;
/// Past this from the spot, flat, the body has left it, m.
const LEFT_M: f32 = 1.5;
/// How long a replay runs, ms.
const RUN_MS: u32 = 30_000;

/// A place: its project, where the recorded body was held, and the route's next point there (the server's stuck note).
struct Place {
    name: &'static str,
    project: &'static str,
    spot: Vec3,
    next: Vec3,
    /// The recorded start and goal where the leg's own (3 m back, 4 m on) do not lead the route over the spot.
    start: Option<Vec3>,
    goal: Option<Vec3>,
}

const PLACES: [Place; 5] = [
    // 0x629c6040 bot 4, 608-643 s: 8 stretches, 5 give-ups ("route leg 0/29 next -66.0,19.4,-0.5 0.2 m, heading off -63 deg").
    Place {
        name: "Vector Laboratory generator",
        project: "level_07/day_2",
        spot: Vec3::new(-65.93, 19.73, -0.35),
        next: Vec3::new(-66.0, 19.4, -0.5),
        start: None,
        goal: None,
    },
    // The same, from where the bot walked on (607,600 ms: "walked on from (-65.8, 19.7, 1.4)") along its leg (-65.7, 19.7, 0.7) ->
    // (-66.0, 19.4, -0.3), the goal 8 m on along it.
    Place {
        name: "Vector Laboratory generator, recorded start",
        project: "level_07/day_2",
        spot: Vec3::new(-65.93, 19.73, -0.35),
        next: Vec3::new(-66.0, 19.4, -0.5),
        start: Some(Vec3::new(-65.8, 19.7, 1.4)),
        goal: Some(Vec3::new(-68.3, 19.4, -8.2)),
    },
    // 0x3326169b bots 5, 8, 11: the route's own walk-off down to (32.0, 21.0, -14.5) under a wall of passage_02.
    Place { name: "Vector Laboratory passage_02 walk-off", project: "level_07/day_2", spot: Vec3::new(31.42, 22.30, -14.19), next: Vec3::new(32.0, 21.0, -14.5), start: None, goal: None },
    // 0x11addb9d bot 5 366-373 s and 0x3326169b bot 5 857-862 s: a wall of base_a.
    Place { name: "Vector Laboratory base_a wall", project: "level_07/day_2", spot: Vec3::new(51.61, 20.88, -12.77), next: Vec3::new(51.3, 21.0, -13.0), start: None, goal: None },
    // 0x44264ac5 bot 10 428-438 s: a moss rock (mossmoss_03); the bot's reckoning meant 2.0 m there (not held).
    Place { name: "level_08 moss rock", project: "level_08/day_2", spot: Vec3::new(3.43, 35.48, 32.01), next: Vec3::new(3.0, 35.7, 32.4), start: None, goal: None },
];

/// What one replay came to.
#[derive(Debug, Default)]
struct Run {
    /// The stand-in body's ticks held at the spot with a walk key sent, ms.
    held_ms: u32,
    /// The first time the body was at the spot, and the first after it that it had left, ms.
    at_spot: Option<u32>,
    left: Option<u32>,
    /// Times it came back to the spot after leaving it.
    returns: u32,
    /// When it got within 1 m of the goal, ms.
    goal: Option<u32>,
    /// The stuck notes, and the bot's own `nav: held` holds (4+ ticks) with their held ms.
    stuck: usize,
    holds: Vec<u32>,
}

fn run(world: &Arc<World>, start: Vec3, spot: Vec3, goal: Vec3) -> Run {
    let tuning = Tuning::default();
    let teams = [0u8, 1];
    let mut bots = Bots::new(0x1005, survarium::v026g::maps::RuleMode::TeamDeathmatch, 0, &teams, &[true, false], &[None, None], Arc::new(tuning), Trace::none(0));
    bots.map_ready(world.clone());
    let mut game = Game::new(world.clone(), &teams, 3, None, None);
    game.bodies[0].node = world.grid.locate(start, 1.0);
    game.bodies[0].feet = start;
    game.bodies[1].alive = false;
    bots.entered(0, true, 0);
    let (mut clock, mut next_world) = (0, 1_000);
    let mut out = Run::default();
    let mut keys = 0u32;
    let mut last_feet = start;
    let mut away = false;
    while clock < RUN_MS {
        clock += 25;
        while game.tick + TICK_MS <= clock {
            game.step();
            let feet = game.bodies[0].feet;
            let near = feet.distance_xz(spot) <= SPOT_M && (feet.y - spot.y).abs() < 1.0;
            let walking = keys & (key::FORWARD | key::BACK | key::LEFT | key::RIGHT) != 0;
            if near && walking && (feet - last_feet).length() < 0.01 {
                out.held_ms += TICK_MS;
            }
            if near {
                if out.at_spot.is_none() {
                    out.at_spot = Some(game.tick);
                } else if away {
                    out.returns += 1;
                }
                away = false;
            } else if out.at_spot.is_some() && feet.distance_xz(spot) > LEFT_M && !away {
                away = true;
                out.left.get_or_insert(game.tick);
            }
            last_feet = feet;
        }
        let mut notes = Vec::new();
        if clock >= next_world {
            next_world += 1_000;
            if let Some((_, fixes, health, facts)) = game.world_at(clock / TICK_MS * TICK_MS - 300) {
                for (place, (fix, health)) in fixes.into_iter().zip(health).enumerate() {
                    notes.extend(bots.fixed(place, fix, Some(health)));
                }
                bots.facts(facts);
            }
        }
        let clock_now = Clock { clock, time_left_s: 600.0, total_s: 900.0, playing: true };
        let view = bots.tracker.view(&clock_now, &bots.match_wide_tuning().kin, Some(world));
        bots.features.searching.new_poll(
            bots.match_wide_tuning().think.search_queue,
            bots.match_wide_tuning().think.search_floors_per_poll as usize,
            crate::v026g::bots::search::living(&bots.bots, &view),
        );
        bots.go_on_searching();
        if let Some(bot) = bots.bots[0].as_mut() {
            bot.intent = Intent { go: Go::To { at: goal, within_m: 0.0 }, pace: Pace::Run, fire: false, exact_arrive_m: Some(0.5), ..Intent::stay() };
        }
        let mut made = Vec::new();
        bots.ticks(0, &clock_now, &view, &mut made);
        for made in made {
            let r = made.input.rotation;
            let turn = (half_value(u16::from_le_bytes([r[0], r[1]])), half_value(u16::from_le_bytes([r[2], r[3]])));
            let gun = Arms::fallback().primary.0;
            keys = made.input.actions;
            game.inputs[made.place].push_back((made.time, made.input.actions, turn, None, gun));
        }
        out.stuck += notes.iter().filter(|n| n.text.contains("is stuck at")).count();
        if let Some(bot) = bots.bots[0].as_mut() {
            for (_, line) in bot.nav_log.take() {
                if let Some(ms) = line.strip_prefix("nav: held ").and_then(|rest| rest.split(' ').next()).and_then(|ms| ms.parse().ok()) {
                    out.holds.push(ms);
                }
            }
        }
        let feet = game.bodies[0].feet;
        if feet.distance_xz(goal) <= 1.0 && (feet.y - goal.y).abs() <= 1.0 && game.bodies[0].alive {
            out.goal = Some(clock);
            break;
        }
    }
    out
}

#[test]
#[ignore = "needs SRP_MAPDATA_DIR"]
fn held_spots() {
    let Some(dir) = super::real_maps::dir() else {
        eprintln!("skipping: SRP_MAPDATA_DIR is not set");
        return;
    };
    let t = Tuning::default();
    for place in &PLACES {
        let bytes = std::fs::read(dir.join(mapdata::format::file_name(place.project))).unwrap();
        let map_file = {
            let mut digest = mapdata::digest::Digest::new();
            digest.bytes(&bytes);
            digest.finish()
        };
        let map = mapdata::MapData::from_bytes(&bytes).unwrap();
        let extras = mapdata::GridExtras {
            wall_clearance: t.needs_wall_clearance(),
            open_sides: t.needs_open_sides(),
            pull_hold: t.grid.wall_clear_pull.then_some(crate::v026g::bots::tuning::PULL_HOLD_M),
            pull_walk: t.grid.pull_walk,
            walker_shapes: t.grid.walker_shapes,
        };
        let world = Arc::new(super::grid_cache::world(map, map_file, &mapdata::grid::controlled::HumanKept::default(), mapdata::CELL, t.grid_body(), t.off_mesh_links(), extras));
        let grid = &world.grid;
        // The leg's way across, the start 3 m back along it from the spot, the goal 4 m on past the route's next point: floors.
        let (dx, dz) = (place.next.x - place.spot.x, place.next.z - place.spot.z);
        let len = dx.hypot(dz).max(1e-3);
        let along = |from: Vec3, m: f32| Vec3::new(from.x + dx / len * m, from.y, from.z + dz / len * m);
        let floor = |p: Vec3| grid.locate(p, 2.0).map(|n| grid.position(n));
        let (Some(start), Some(goal)) =
            (floor(place.start.unwrap_or(along(place.spot, -3.0))), floor(place.goal.unwrap_or(along(place.next, 4.0))))
        else {
            eprintln!("HELD {}: no start or goal floor", place.name);
            continue;
        };
        for fast in [false, true] {
            crate::v026g::bots::drive::held_counts::FAST_OFF.store(!fast, std::sync::atomic::Ordering::Relaxed);
            let r = run(&world, start, place.spot, goal);
            eprintln!("HELD {} fail-fast {}: from {start:?} to {goal:?}: {r:?}", place.name, if fast { "on" } else { "off" });
        }
        crate::v026g::bots::drive::held_counts::FAST_OFF.store(false, std::sync::atomic::Ordering::Relaxed);
    }
}
