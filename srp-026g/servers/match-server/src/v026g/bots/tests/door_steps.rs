//! A man who is to take a door walks to the exact place for it and turns square, by the real drive and the stand-in of the
//! game's body: the hand of his motion is to meet the leaf.

use super::*;

use super::super::body::tests::floor;
use super::super::tactics::tests::field_with_solids;
use crate::v026g::bots::STANDS_MPS;
use crate::v026g::bots::view::Clock;

/// The server's measure of a man at his place: metres, and radians of his turn.
const AT_M: f32 = 0.05;
const TURNED_RAD: f32 = 0.05;

/// So long a man has to come to his place in this test: as long as one who asks at a door has, ms.
const WITHIN_MS: u32 = mission_rule::Door::WAITS_MS;

#[test]
fn a_man_at_a_door_steps_to_his_place_from_any_side_and_turns_square() {
    // A floor 2 m over the field, 6 m square.
    let world = field_with_solids(&floor(50.0, 30.0, 56.0, 36.0, 2.0), |_| {});
    let to = Vec3::new(53.0, 2.0, 33.0);
    let starts = [(51.6, 33.0), (54.4, 33.3), (52.8, 31.9), (53.9, 34.0), (53.0, 33.3)];
    for (number, (x, z)) in starts.into_iter().enumerate() {
        for yaw in [0.0, 2.0] {
            let came = steps(&world, Vec3::new(x, 2.0, z), to, yaw);
            assert!(came.is_some(), "start {number}, to look {yaw}: he is not at his place");
        }
    }
}

/// The clock at which the man, set out from `start`, stands at `to` and looks `yaw`, as the server's view of him has it, and
/// does so for half a second.
fn steps(world: &Arc<World>, start: Vec3, to: Vec3, yaw: f32) -> Option<u32> {
    let teams = [0u8, 1];
    let mut bots = Bots::new(
        7,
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
    game.bodies[0].node = world.grid.locate(start, 1.0);
    game.bodies[0].feet = start;
    bots.entered(0, true, 0);
    let (mut clock, mut next_world, mut at_since) = (0, 1_000, None);
    while clock < WITHIN_MS {
        clock += 25;
        while game.tick + TICK_MS <= clock {
            game.step();
        }
        if clock >= next_world {
            next_world += 1_000;
            if let Some((_, fixes, health, facts)) = game.world_at(clock / TICK_MS * TICK_MS - 300) {
                for (place, (fix, health)) in fixes.into_iter().zip(health).enumerate() {
                    bots.fixed(place, fix, Some(health));
                }
                bots.facts(facts);
            }
            bots.steps_to_door(0, to, yaw);
        }
        let view = bots.tracker.view(&Clock::running(clock, 600.0, 900.0), &bots.match_wide_tuning().kin, Some(world));
        let floors = bots.match_wide_tuning().think.search_floors_per_poll as usize;
        bots.features.searching.new_poll(floors, &crate::v026g::bots::search::living(&bots.bots, &bots.sides, &view));
        bots.go_on_searching();
        let mut made = Vec::new();
        bots.ticks(0, PlayNow::On, &view, &mut made);
        for made in made {
            let r = made.input.rotation;
            let turn = (half_value(u16::from_le_bytes([r[0], r[1]])), half_value(u16::from_le_bytes([r[2], r[3]])));
            let gun = Arms::fallback().primary.0;
            game.inputs[made.place].push_back((made.time, made.input.actions, turn, None, gun));
        }
        let seen = &view.places[0];
        let turned = crate::v026g::bots::kin::wrap(yaw - seen.yaw).abs();
        let is_at = seen.feet.distance_xz(to) <= AT_M && turned <= TURNED_RAD && seen.speed() <= STANDS_MPS;
        at_since = is_at.then(|| at_since.unwrap_or(clock));
        if at_since.is_some_and(|since| clock - since >= 500) {
            assert!(game.bodies[0].feet.distance_xz(to) <= 2.0 * AT_M, "the game has him there too: {:?}", game.bodies[0].feet);
            return at_since;
        }
    }
    None
}
