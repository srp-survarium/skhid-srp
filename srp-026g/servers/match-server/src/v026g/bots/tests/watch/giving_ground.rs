//! A camp that is shot at from afar: what its men do with their feet.

use std::sync::Arc;

use camp_tactics::retreat::Nerve;

use super::*;
use super::super::super::think::alert::Haven;

/// Behind the camp as the player sees it, and well inside a rifle's reach of nobody who holds a pistol.
const HAVEN: [f32; 2] = [72.0, 8.0];
/// Farther from the men by the fire than a pistol carries, and within a rifle's reach.
const AFAR: [f32; 2] = [-20.0, 30.0];

/// The camp's three men with this gun, shot at twice from [`AFAR`]. How much nearer to the haven the guard is after
/// twenty seconds, metres.
fn goes_nearer_with(gun: &str) -> f32 {
    let mut setup = Setup::with_player_at(AFAR);
    // Where the player's bullet goes is not what is tried here: every shot that he is heard to fire is at the camp.
    setup.tuning.alert.hears.passing_shot_m = Metres::of(500.0);
    let mut game = setup.begins();
    for man in [GUARD, MATE, FAR] {
        game.holds(man, gun);
    }
    let haven = Haven { ground: Arc::new(Ground::round(at(HAVEN), 6.0)), nerve: Nerve::Steady, boss: None };
    game.bots.has_haven(GUARD, Some(haven));
    game.until(2_000);
    let away = |game: &Match| game.game.bodies[GUARD].feet.distance_xz(at(HAVEN));
    let was_m = away(&game);
    for _ in 0..2 {
        game.game.bodies[PLAYER].yaw = yaw_to(at(AFAR), at(STANDS[GUARD]));
        game.player_fires(240.0);
        game.until(game.clock + 1_000);
    }
    game.until(game.clock + 20_000);
    was_m - away(&game)
}

#[test]
fn a_camp_that_cannot_reach_who_shoots_at_it_goes_to_its_haven_and_one_that_can_does_not() {
    let with_pistols = goes_nearer_with("tt_33");
    assert!(with_pistols > 20.0, "with pistols they went {with_pistols} m nearer to safety");
    let with_rifles = goes_nearer_with("akmn");
    assert!(with_rifles < 10.0, "with rifles they went {with_rifles} m nearer to safety");
}
