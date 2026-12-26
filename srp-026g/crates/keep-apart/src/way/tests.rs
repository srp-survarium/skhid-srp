//! A man, players who walk at him, and walls, played at two tick lengths.

use super::*;

/// How fast the man steps: a little under the game's strafe.
const MAN_MPS: f32 = 2.4;
const TICKS_MS: [u32; 2] = [25, 20];

/// A man who looks along +z, so his left is +x (as the game's yaw 0 has it: any pair at right angles does).
fn man(x: f32, z: f32) -> Man {
    Man { at: [x, 0.0, z], front: [0.0, 1.0], left: [1.0, 0.0], walks: false, place: None }
}

fn player(x: f32, z: f32, vx: f32, vz: f32) -> Player {
    Player { at: [x, 0.0, z], velocity: [vx, vz] }
}

struct Played {
    man: [f32; 2],
    /// The least distance between him and any player over the run.
    nearest_m: f32,
}

/// The man and the players over `ms`, `clear` saying where he has ground. A player stops at his `stop_z`.
fn play(tick_ms: u32, ms: u32, mut players: Vec<(Player, f32)>, clear: impl Fn([f32; 2]) -> bool, held: Held) -> Played {
    let (mut state, mut at) = (GiveWay::default(), [0.0f32, 0.0]);
    let mut nearest = f32::MAX;
    let mut walks = false;
    let dt = tick_ms as f32 / 1000.0;
    let mut now = 0;
    while now < ms {
        now += tick_ms;
        for (p, stop_z) in &mut players {
            p.at[0] += p.velocity[0] * dt;
            p.at[2] += p.velocity[1] * dt;
            if p.velocity[1] != 0.0 && (p.at[2] - *stop_z) * p.velocity[1] >= 0.0 {
                p.at[2] = *stop_z;
                p.velocity = [0.0, 0.0];
            }
        }
        let seen: Vec<Player> = players.iter().map(|(p, _)| *p).collect();
        let stood = at;
        if let Does::Steps(steps) = state.look(now, &Man { walks, ..man(at[0], at[1]) }, held, &seen) {
            let to = |step| match step {
                Step::Left => [1.0, 0.0],
                Step::Right => [-1.0, 0.0],
                Step::Back => [0.0, -1.0],
                Step::Forward => [0.0, 1.0],
            };
            let next = steps.iter().map(to).map(|[x, z]| [at[0] + x * MAN_MPS * dt, at[1] + z * MAN_MPS * dt]).find(|&next| clear(next));
            at = next.unwrap_or(at);
        }
        walks = at != stood;
        for p in &seen {
            nearest = nearest.min((p.at[0] - at[0]).hypot(p.at[2] - at[1]));
        }
    }
    Played { man: at, nearest_m: nearest }
}

fn open(_: [f32; 2]) -> bool {
    true
}

#[test]
fn in_the_open_he_steps_to_a_side_before_a_walking_player_is_in_him() {
    for tick in TICKS_MS {
        let walks_at_him = vec![(player(0.05, 4.0, 0.0, -3.7), -3.0)];
        let played = play(tick, 3_000, walks_at_him, open, Held::default());
        assert!(played.nearest_m > 0.55, "{} m at {tick} ms", played.nearest_m);
        assert!(played.man[0] < -0.4 && played.man[1].abs() < 0.1, "to the far side, not back: {:?}", played.man);
    }
}

#[test]
fn a_player_who_stops_where_he_stands_finds_him_gone() {
    for tick in TICKS_MS {
        let stops_on_him = vec![(player(0.0, 3.0, 0.0, -3.7), 0.0)];
        let played = play(tick, 4_000, stops_on_him, open, Held::default());
        assert!(played.man[0].hypot(played.man[1]) >= CROWDS_M, "{:?} at {tick} ms", played.man);
    }
}

#[test]
fn in_a_door_he_goes_back_through_it() {
    // A doorway 1 m wide along z: no room to a side.
    let door = |at: [f32; 2]| at[0].abs() <= 0.12;
    for tick in TICKS_MS {
        let comes_through = vec![(player(0.0, 4.0, 0.0, -1.5), 0.4)];
        let played = play(tick, 4_000, comes_through, door, Held::default());
        assert!(played.man[1] < -0.25, "back: {:?} at {tick} ms", played.man);
        assert!(played.man[0].abs() <= 0.12);
    }
}

#[test]
fn in_a_corner_he_takes_the_way_that_there_is() {
    // Walls behind him and to his right.
    let corner = |at: [f32; 2]| at[0] >= -0.1 && at[1] >= -0.1;
    for tick in TICKS_MS {
        let comes = vec![(player(0.0, 4.0, 0.0, -2.0), 0.3)];
        let played = play(tick, 4_000, comes, corner, Held::default());
        assert!(played.man[0] > 0.4, "left: {:?} at {tick} ms", played.man);
    }
}

#[test]
fn shut_in_he_stays_and_nothing_is_forced() {
    for tick in TICKS_MS {
        let comes = vec![(player(0.0, 3.0, 0.0, -2.0), 0.0)];
        let played = play(tick, 3_000, comes, |_| false, Held::default());
        assert_eq!(played.man, [0.0, 0.0]);
    }
}

#[test]
fn two_players_do_not_catch_him_between_them() {
    for tick in TICKS_MS {
        let two = vec![(player(0.0, 4.0, 0.0, -2.5), 0.0), (player(-4.0, 0.0, 2.5, 0.0), -9.0)];
        let two: Vec<_> = two.into_iter().map(|(p, stop)| (p, if p.velocity[1] == 0.0 { f32::MAX } else { stop })).collect();
        let played = play(tick, 4_000, two, open, Held::default());
        assert!(played.man[0].hypot(played.man[1]) >= CROWDS_M, "{:?} at {tick} ms", played.man);
    }
}

#[test]
fn whatever_holds_him_keeps_him_where_he_is() {
    let held = [
        Held { posed: true, ..Held::default() },
        Held { paired: true, ..Held::default() },
        Held { errand: true, ..Held::default() },
        Held { gestures: true, ..Held::default() },
        Held { busy: true, ..Held::default() },
    ];
    for held in held {
        let played = play(25, 2_000, vec![(player(0.0, 2.0, 0.0, -2.0), 0.0)], open, held);
        assert_eq!(played.man, [0.0, 0.0], "{held:?}");
    }
}

#[test]
fn a_man_who_walks_minds_only_whoever_is_ahead() {
    let mut walks = man(0.0, 0.0);
    walks.walks = true;
    let mut state = GiveWay::default();
    for behind_or_beside in [player(0.0, -0.5, 0.0, 0.0), player(0.6, 0.0, 0.0, 0.0)] {
        assert_eq!(state.look(100, &walks, Held::default(), &[behind_or_beside]), Does::Nothing);
    }
    assert!(matches!(state.look(120, &walks, Held::default(), &[player(0.1, 0.6, 0.0, 0.0)]), Does::Steps(_)));
}

#[test]
fn he_waits_a_while_and_does_not_walk_back_into_a_player() {
    let mut state = GiveWay::default();
    let crowd = [player(0.0, 0.3, 0.0, 0.0)];
    assert!(matches!(state.look(1_000, &man(0.0, 0.0), Held::default(), &crowd), Does::Steps(_)));
    assert!(state.is_on());
    let gone = [player(0.0, 9.0, 0.0, 0.0)];
    assert_eq!(state.look(1_000 + HOLDS_MS - 1, &man(0.0, 0.0), Held::default(), &gone), Does::Waits);
    assert_eq!(state.look(1_000 + HOLDS_MS, &man(0.0, 0.0), Held::default(), &gone), Does::Nothing);
    assert!(!state.is_on());
    // Stepped 1.2 m aside, and the player stands where he stood.
    let mut aside = man(1.2, 0.0);
    aside.place = Some([0.0, 0.0, 0.0]);
    assert_eq!(state.look(3_000, &aside, Held::default(), &[player(0.0, 0.0, 0.0, 0.0)]), Does::Waits);
}

#[test]
fn a_player_on_another_floor_is_nobody() {
    let mut above = player(0.0, 0.0, 0.0, 0.0);
    above.at[1] = 3.0;
    assert_eq!(GiveWay::default().look(10, &man(0.0, 0.0), Held::default(), &[above]), Does::Nothing);
}
