//! A calm man in the stand-in's match. He walks to a point ahead and lets the key go when the server's
//! reckoning of him says so ([`body::Estimate::lets_go`]). That reckoning goes by his keys alone, and has
//! to be where he is.

use super::super::reflex::WeaponKind;
use super::*;

const START: Vec3 = Vec3::new(20.0, 0.0, 4.0);
/// The shortest calm walk, metres, and the ticks from its first key until he stands.
const SHORTEST: f32 = 5.67;
const SHORTEST_TICKS: usize = 106;
/// A tick moves him if it takes him farther than this, metres: a stop ends in steps too small to see.
const MOVES: f32 = 0.002;
/// The tick of his first key. Before it he stands calmly: one who is made calm with the key down walks at
/// once, without setting off.
const SETS_OFF: u32 = 10 * TICK_MS;
/// A step of his walk.
const STEP: f32 = 0.93;

struct Walked {
    metres: f32,
    /// The ticks in which he moved.
    ticks: usize,
    /// The farthest that the reckoning was from him.
    apart: f32,
}

/// A calm man's walk to a point `metres` straight ahead, on flat ground.
fn walks(metres: f32) -> Walked {
    let world = soak_world();
    let mut game = Game::new(world.clone(), &[0], 1, None, None);
    let body = &mut game.bodies[0];
    (body.node, body.feet, body.yaw, body.alive) = (world.grid.locate(START, 1.0), START, 0.0, true);
    body.calm.tell(true);
    let kin = Kinematics::default();
    let mut track = body::BodyTrack::default();
    let fix = Fix { fall: None, controller: None, gates: None, jump: None, carried: None, time: 0, alive: true, inserted: 1, feet: Some(START), yaw: 0.0, pitch: 0.0, keys: 0, speed: Some(0.0) };
    track.fixed(fix, &kin, Some(&world.grid));
    assert!(track.tell_calm(0, true, WeaponKind::Rifle));
    let gone = |feet: Vec3| feet.z - START.z;
    let (mut keys, mut walked) = (0, Walked { metres: 0.0, ticks: 0, apart: 0.0 });
    for tick in (TICK_MS..=30_000).step_by(TICK_MS as usize) {
        let reckoned = *track.estimate().unwrap();
        if tick == SETS_OFF {
            keys = key::FORWARD;
        } else if reckoned.lets_go(metres - gone(reckoned.feet)) == Some(true) {
            keys = 0;
        }
        track.decided(tick, keys, (0.0, 0.0), 0.0, &kin, Some(&world.grid));
        // The reckoning is before the move of its tick, as a world shows a body.
        let before = game.bodies[0].feet;
        walked.apart = walked.apart.max(track.estimate().unwrap().feet.distance_xz(before));
        game.inputs[0].push_back((tick, keys, (0.0, 0.0), None, Arms::fallback().primary.0));
        game.step();
        walked.ticks += usize::from(game.bodies[0].feet.distance_xz(before) > MOVES);
    }
    walked.metres = gone(game.bodies[0].feet);
    walked
}

#[test]
fn a_calm_man_walks_as_long_as_his_clips_and_the_server_knows_where_he_is() {
    let shortest = walks(SHORTEST);
    assert!((shortest.metres - SHORTEST).abs() < 0.05, "{} m", shortest.metres);
    assert!(shortest.ticks.abs_diff(SHORTEST_TICKS) <= 3, "{} ticks", shortest.ticks);
    for metres in [SHORTEST, 7.0, 8.0, 9.5, 12.0, 20.0] {
        let walked = walks(metres);
        assert!(walked.apart < 0.1, "the server was {} m from him on his way of {metres} m", walked.apart);
        assert!((walked.metres - metres).abs() < STEP + 0.1, "he stands at {} m, his point is at {metres} m", walked.metres);
    }
}
