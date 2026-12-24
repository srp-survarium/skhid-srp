//! What one group of a party goes through is its own ([`Scope`]).

use super::body::tests::wall_x;
use super::objective::{Mode, TeamMode};
use super::side::{Party, Scope};
use super::soak::party_points;
use super::tactics::tests::field_with_level;
use super::tuning::CrewTunings;
use super::*;

const CAMP: [Place; 3] = [0, 1, 2];
/// Where each stands at the start, by place: the camp behind the wall, the pair and the three players on the other side of it.
const STARTS: [[f32; 2]; 8] = [[75.0, 5.0], [76.0, 12.0], [74.0, 20.0], [30.0, 8.0], [30.0, 12.0], [10.0, 6.0], [10.0, 10.0], [10.0, 14.0]];

/// Twenty seconds of a match of the pair and the camp against the players, who are at war: how many fell, and all that the camp and the pair
/// know then. The men of the camp keep their posts, and unless `they_fight` everybody else keeps his place and holds his fire. The field's
/// wall is closed to its end, so nobody comes nearer to the camp than 34 m, which is farther than anything it can hear.
fn meeting(they_fight: bool) -> (u32, [String; 2]) {
    let [camp, pair] = [1, 2].map(|group| Scope::of_group(Party::numbered(1), group));
    let players = Scope::whole(Side::party(0));
    let scopes = [camp, camp, camp, pair, pair, players, players, players];
    let mut tuning = Tuning::bench();
    tuning.sense.shots.unknown_m = 25.0;
    let tunings = CrewTunings::new(Arc::new(tuning));
    let seats: Vec<Seat> = scopes.iter().map(|scope| Seat { side: scope.side(), crew: tunings.crew_of(scope.side()) }).collect();
    let world = field_with_level(&wall_x(40.0, 25.0, 40.0), |map| map.spawns = party_points(&[(0, 5.0, 5.0), (1, 34.0, 5.0)]));
    let mode = Mode::Teams(TeamMode::TeamDeathmatch);
    let mut bots = Bots::new_with(0x6E0, mode, 0, &scopes, &[true; 8], &[None; 8], tunings, Trace::none(0));
    bots.map_ready(world.clone());
    let mut game = Game::seated(world.clone(), &seats, 5, None, None, None);
    for (place, [x, z]) in STARTS.into_iter().enumerate() {
        let feet = Vec3::new(x, 0.0, z);
        (game.bodies[place].feet, game.bodies[place].node) = (feet, world.grid.locate(feet, 1.0));
        bots.entered(place, true, 0);
    }
    let mut next_world = 1_000;
    for clock in (25..=20_000).step_by(25) {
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
        for made in made.iter().filter(|made| they_fight && !CAMP.contains(&made.place)) {
            game.take_input(&bots, made);
        }
    }
    let knows = |scope| format!("{:#?}", bots.sides.of(scope));
    (game.stats.iter().map(|stats| stats.1).sum(), [knows(camp), knows(pair)])
}

/// A pair fights thirty metres and a wall away from its own party's camp. The camp's whole state is then, to the last field, what it is
/// if nobody fires a shot.
#[test]
fn a_camp_knows_nothing_of_the_fight_that_its_partys_pair_has_elsewhere() {
    let (fell, [camp, pair]) = meeting(true);
    let (none_fell, [quiet_camp, quiet_pair]) = meeting(false);
    assert!(fell > 0 && none_fell == 0, "{fell} and {none_fell} fell");
    assert_ne!(pair, quiet_pair, "the fight leaves nothing in the state of those who fought it");
    let differs = camp.lines().zip(quiet_camp.lines()).filter(|(one, other)| one != other);
    assert!(camp == quiet_camp, "with the fight and without it the camp's state differs: {:#?}", differs.collect::<Vec<_>>());
}
