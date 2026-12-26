//! A mission's man and a player of his side in his way (26 December, the church porch of the missions' Rudnya: a player stood
//! by the door and the man with him stuck in front of the wall). The new steering is a man with a duty; a man with none is stepped apart
//! and queued as the bots of an ordinary match are, which is what a mission's man did before.
//!
//! The porch's walks are on the real map: `SRP_MAPDATA_DIR=<folder with level_01_day_2-mission.mapdata> SRP_GAME_DATA=<db> cargo
//! test -p match-server --release porch -- --nocapture`; without the folder they are skipped.

use super::*;

use crate::v026g::bots::plays::duty::Duty;
use crate::v026g::bots::plays::sentry::Post;
use crate::v026g::bots::plays::{Go, Intent, Pace};
use crate::v026g::bots::tactics::tests::field;
use crate::v026g::bots::view::Clock;

/// The man at place 0, and a player of his side, who only stands.
const MAN: usize = 0;
const PLAYER: usize = 1;
/// Come when this near his goal, metres, and in this long, ms.
const THERE_M: f32 = 1.5;
const IN_MS: u32 = 20_000;

/// What a walk came to.
#[derive(Debug)]
struct Came {
    reached: bool,
    stuck: usize,
    /// The farthest the man got off the straight line from his start to his goal, m.
    off_m: f32,
    feet: Vec3,
}

/// The man's walk at `pace` from `start` to `goal` for [`IN_MS`] (or, with no goal, his standing there for that long), with
/// a player of his side standing at `player`.
fn walk(world: &Arc<World>, start: Vec3, goal: Option<Vec3>, player: Option<Vec3>, has_duty: bool, pace: Pace) -> Came {
    let teams = [0u8, 0];
    let mut bots = Bots::new(
        0x0D00,
        survarium::v026g::maps::RuleMode::TeamDeathmatch,
        0,
        &Side::of_bytes(&teams),
        &[true, false],
        &[None, None],
        Arc::new(Tuning::default()),
        Trace::none(0),
    );
    bots.map_ready(world.clone());
    let mut game = Game::new(world.clone(), &teams, 3, None, None);
    for (place, feet) in [(MAN, Some(start)), (PLAYER, player)] {
        let Some(feet) = feet else { continue };
        game.bodies[place].node = world.grid.locate(feet, 1.0);
        game.bodies[place].feet = feet;
        bots.entered(place, true, 0);
    }
    if has_duty {
        let at = goal.unwrap_or(start);
        bots.give_duty(MAN, Some(Duty::Post(Post { at, looks: vec![at], pace: None, pose: None, seat: None })));
    }
    let (mut clock, mut next_world) = (0, 1_000);
    let mut came = Came { reached: false, stuck: 0, off_m: 0.0, feet: start };
    while clock < IN_MS && !came.reached {
        clock += 25;
        while game.tick + TICK_MS <= clock {
            game.step();
        }
        if clock >= next_world {
            next_world += 1_000;
            if let Some((_, fixes, health, facts)) = game.world_at(clock / TICK_MS * TICK_MS - 300) {
                for (place, (fix, health)) in fixes.into_iter().zip(health).enumerate().filter(|&(place, _)| place == MAN || player.is_some()) {
                    came.stuck += bots.fixed(place, fix, Some(health)).iter().filter(|note| note.text.contains("is stuck at")).count();
                }
                bots.facts(facts);
            }
        }
        let clock_now = Clock::running(clock, 600.0, 900.0);
        let view = bots.tracker.view(&clock_now, &bots.match_wide_tuning().kin, Some(world));
        bots.features.searching.new_poll(
            bots.match_wide_tuning().think.search_floors_per_poll as usize,
            &crate::v026g::bots::search::living(&bots.bots, &bots.sides, &view),
        );
        bots.go_on_searching();
        if let Some(bot) = bots.bots[MAN].as_mut() {
            bot.playing.intent = match goal {
                Some(at) => Intent { go: Go::To { at, within_m: 0.0 }, pace, fire: false, exact_arrive_m: Some(0.1), ..Intent::stay() },
                None => Intent::stay(),
            };
        }
        let mut made = Vec::new();
        bots.ticks(MAN, PlayNow::On, &view, &mut made);
        for made in made {
            let r = made.input.rotation;
            let turn = (half_value(u16::from_le_bytes([r[0], r[1]])), half_value(u16::from_le_bytes([r[2], r[3]])));
            game.inputs[made.place].push_back((made.time, made.input.actions, turn, None, Arms::fallback().primary.0));
        }
        came.feet = game.bodies[MAN].feet;
        if let Some(goal) = goal {
            let (way, out) = (goal - start, came.feet - start);
            came.off_m = came.off_m.max((way.x * out.z - way.z * out.x).abs() / way.x.hypot(way.z));
            came.reached = came.feet.distance_xz(goal) < THERE_M;
        }
    }
    came
}

#[test]
fn a_friend_who_stands_gets_out_of_the_way_of_a_player_in_him() {
    let world = field();
    let stands = Vec3::new(20.0, 0.0, 20.0);
    let came = walk(&world, stands, None, Some(stands + Vec3::new(0.2, 0.0, 0.0)), true, Pace::Run);
    assert!(came.feet.distance_xz(stands + Vec3::new(0.2, 0.0, 0.0)) > 0.55, "{came:?}");
}

#[test]
fn a_friend_on_his_way_goes_round_a_player_who_stands_in_it_and_comes_to_his_place() {
    let world = field();
    let (start, goal) = (Vec3::new(10.0, 0.0, 20.0), Vec3::new(20.0, 0.0, 20.0));
    for x in [14.0, 15.0, 16.0] {
        let came = walk(&world, start, Some(goal), Some(Vec3::new(x, 0.0, 20.05)), true, Pace::Run);
        assert!(came.reached && came.stuck == 0, "a player at {x}: {came:?}");
        assert!(came.off_m > 0.4 && came.off_m < 2.0, "a curve round him: {came:?}");
    }
}

/// The church porch: the yard before the door, a floor inside, and where a player stands (none; where the test player
/// stood on 26 December; by the left jamb, where our side step trapped a man; before the right jamb).
const YARD: [f32; 2] = [-39.0, 9.6];
const INSIDE: [f32; 2] = [-47.3, 18.1];
const PLAYERS: [Option<[f32; 2]>; 4] = [None, Some([-40.89, 10.79]), Some([-40.2, 11.2]), Some([-39.9, 10.9])];

#[test]
fn a_friend_goes_in_at_the_church_door_past_a_player_wherever_he_stands() {
    let Some(dir) = super::real_maps::dir() else {
        eprintln!("skipping: SRP_MAPDATA_DIR is not set");
        return;
    };
    let path = dir.join(mapdata::format::file_name("level_01/day_2-mission"));
    let Ok(map) = mapdata::MapData::read(&path) else {
        eprintln!("skipping: no {}", path.display());
        return;
    };
    let world = Arc::new(World::build(map, mapdata::CELL, mapdata::Body::default()));
    let floor = |[x, z]: [f32; 2]| {
        let node = world.grid.floors_in([x, z, x, z]).min_by(|a, b| (world.grid.position(*a).y - 22.3).abs().total_cmp(&(world.grid.position(*b).y - 22.3).abs()));
        Vec3::new(x, node.map_or(22.3, |node| world.grid.position(node).y), z)
    };
    let mut new_failures = Vec::new();
    for player in PLAYERS {
        for has_duty in [false, true] {
            let runs: Vec<Came> = (0..20)
                .map(|i| {
                    let a = i as f32 * 0.7;
                    let start = [YARD[0] + a.cos() * (1.0 + (i % 3) as f32 * 0.3), YARD[1] + a.sin() * 0.6];
                    // Every other one at a walk: the man who carries the case does not sprint.
                    let pace = if i % 2 == 0 { Pace::Run } else { Pace::Walk };
                    walk(&world, floor(start), Some(floor(INSIDE)), player.map(floor), has_duty, pace)
                })
                .collect();
            let through = runs.iter().filter(|run| run.reached).count();
            let stuck: usize = runs.iter().map(|run| run.stuck).sum();
            let held = runs.iter().find(|run| !run.reached).map(|run| run.feet);
            println!("player {player:?}, {}: {through}/20 in, {stuck} stucks, held at {held:?}", if has_duty { "new" } else { "old" });
            if has_duty && (through < 20 || stuck > 0) {
                new_failures.push((player, through, stuck));
            }
        }
    }
    assert!(new_failures.is_empty(), "{new_failures:?}");
}
