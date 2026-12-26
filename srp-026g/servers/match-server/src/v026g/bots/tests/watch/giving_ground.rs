//! A camp that is shot at from afar: what its men do with their feet.

use std::sync::Arc;

use camp_tactics::retreat::Nerve;

use super::*;
use super::super::super::think::alert::Haven;
use super::super::super::body::tests::wall_x;

/// Behind the camp as the player sees it, and well inside a rifle's reach of nobody who holds a pistol.
const HAVEN: [f32; 2] = [72.0, 8.0];
/// Farther from the men by the fire than a pistol carries, and within a rifle's reach.
const AFAR: [f32; 2] = [-20.0, 30.0];

/// The camp's three men with this gun, shot at twice from [`AFAR`], with these solids on the field. How much nearer to
/// the haven the guard is after twenty seconds, metres.
fn goes_nearer_with(gun: &str, solids: Vec<mapdata::Triangle>) -> f32 {
    let mut setup = Setup { solids, ..Setup::with_player_at(AFAR) };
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

/// A wall between the shooter and the men's way to the haven.
fn cover() -> Vec<mapdata::Triangle> {
    let across = |t: mapdata::Triangle| mapdata::Triangle { v: t.v.map(|p| Vec3::new(p.z, p.y, p.x)), walker: t.walker };
    wall_x(20.0, 0.0, 70.0).into_iter().map(across).collect()
}

#[test]
fn a_camp_that_cannot_reach_who_shoots_at_it_goes_to_its_haven_by_cover_and_one_that_can_does_not() {
    let with_pistols = goes_nearer_with("tt_33", cover());
    assert!(with_pistols > 20.0, "with pistols they went {with_pistols} m nearer to safety");
    let with_rifles = goes_nearer_with("akmn", cover());
    assert!(with_rifles < 10.0, "with rifles they went {with_rifles} m nearer to safety");
}

#[test]
fn over_open_ground_they_do_not_run_for_it() {
    let went = goes_nearer_with("tt_33", Vec::new());
    assert!(went < 10.0, "over open ground they went {went} m");
}
