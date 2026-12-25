//! Men of a mission before a gully over which no way on foot leads (`drive/on_foot.rs`), in the stand-in game, where bodies walk, jump and fall
//! as the client's do.

use mapdata::{MapData, RayTree, Triangle, WalkGrid, WalkerBehaviour};

use super::body::tests::floor;
use super::plays::duty::Duty;
use super::plays::follow::Follow;
use super::plays::sentry::Post;
use super::soak::party_points;
use super::tuning::CrewTunings;
use super::*;
use crate::v026g::bots::objective::{Mode, TeamMode};
use crate::v026g::bots::side::{Party, Scope};

/// The gully lies from here on, so wide, and so deep that whoever falls in is hurt and does not get out by a jump, metres.
const EDGE_M: f32 = 20.0;
const WIDE_M: f32 = 3.0;
const DEEP_M: f32 = 2.8;
/// The player stands on its far side, and the man begins on the near one: with room to run up, or at the very edge.
const PLAYER: Vec3 = Vec3::new(35.0, 0.0, 10.0);
const BEGINS: [Vec3; 2] = [Vec3::new(8.0, 0.0, 10.0), Vec3::new(EDGE_M - 0.5, 0.0, 10.0)];

fn gully() -> Arc<World> {
    let far = EDGE_M + WIDE_M;
    let mut triangles: Vec<Triangle> = Vec::new();
    for (from, to, y) in [(0.0, EDGE_M, 0.0), (EDGE_M, far, -DEEP_M), (far, 45.0, 0.0)] {
        triangles.extend(floor(from, 0.0, to, 20.0, y));
    }
    for x in [EDGE_M, far] {
        let [a, b, c, d] = [(0.0, -DEEP_M), (20.0, -DEEP_M), (20.0, 0.0), (0.0, 0.0)].map(|(z, y)| Vec3::new(x, y, z));
        triangles.extend([[a, b, c], [a, c, d]].map(|v| Triangle { v, walker: WalkerBehaviour::BySlope }));
    }
    let grid = WalkGrid::build_kept(&triangles, [0.0, 0.0, 45.0, 20.0], 0.25, Tuning::default().grid.body(), &BEGINS, &BEGINS);
    let map = MapData { spawns: party_points(&[(0, BEGINS[0].x, BEGINS[0].z), (1, PLAYER.x, PLAYER.z)]), ..MapData::default() };
    let sight = RayTree::build(&triangles);
    Arc::new(World::assemble(map, grid.into(), sight.into()))
}

/// Where a man who begins there with this duty is after half a minute, and his health.
fn after_half_a_minute(begins: Vec3, duty: Duty) -> (Vec3, f32) {
    let world = gully();
    let tunings = CrewTunings::new(Arc::new(Tuning::bench()));
    let side = Side::party(0);
    let scopes = [Scope::whole(side), Scope::of_group(Party::numbered(0), 2)];
    let seats = scopes.map(|scope| Seat { side: scope.side(), crew: tunings.crew_of(scope.side()) });
    let mode = Mode::Teams(TeamMode::TeamDeathmatch);
    let mut bots = Bots::new_with(7, mode, 0, &scopes, &[false, true], &[None, None], tunings, Trace::none(0));
    bots.map_ready(world.clone());
    let mut game = Game::seated(world.clone(), &seats, 5, None, None, None);
    for (place, feet) in [PLAYER, begins].into_iter().enumerate() {
        (game.bodies[place].feet, game.bodies[place].node) = (feet, world.grid.locate(feet, 1.0));
        bots.entered(place, true, 0);
    }
    bots.give_duty(1, Some(duty));
    let mut next_world = 1_000;
    for clock in (25..=30_000).step_by(25) {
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
        }
        let (made, _) = bots.poll(Clock::running(clock, 600.0, 900.0));
        for made in &made {
            game.take_input(&bots, made);
        }
    }
    (game.bodies[1].feet, game.bodies[1].health)
}

#[test]
fn a_friend_leaps_a_gully_after_the_players_and_arrives_whole() {
    for begins in BEGINS {
        let (feet, health) = after_half_a_minute(begins, Duty::Follow(Follow::default()));
        assert!(feet.distance_xz(PLAYER) < 10.0 && feet.y > -0.1, "from {begins:?} he is at {feet:?}");
        assert_eq!(health, 1.0, "from {begins:?}");
    }
}

#[test]
fn a_guard_whose_post_lies_over_a_gully_stands_before_it() {
    for begins in BEGINS {
        let (feet, health) = after_half_a_minute(begins, Duty::Post(Post { at: PLAYER, looks: Vec::new(), pace: None, pose: None, seat: None }));
        assert!(feet.x < EDGE_M && feet.y > -0.1, "from {begins:?} he is at {feet:?}");
        assert_eq!(health, 1.0, "from {begins:?}");
    }
}
