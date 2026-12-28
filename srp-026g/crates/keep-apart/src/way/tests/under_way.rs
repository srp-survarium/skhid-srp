//! A man on his way, and players in it: in a porch, in the open, walking to and fro, two side by side, one lying.

use super::*;

/// The man's walk, metres a second: the carrier's, the slowest.
const PACE_MPS: f32 = 1.5;
/// The time of a walk with nobody in the way, and what a curve may add to it.
const PLAIN_MS: u32 = 4_000;
const CURVE_MS: u32 = 1_000;
/// How far from the porch doorway's middle the floor lets a man stand: 2.1 m of doorway, less his radius.
const DOOR_M: f32 = 0.67;
const OPEN_M: f32 = 10.0;

/// What a man's walk past players came to.
struct Walk {
    arrived_ms: u32,
    /// The farthest he got off his straight way, metres.
    off_m: f32,
    nearest_m: f32,
}

/// The man walks from (0, -3) to (0, 3) with `half_width` of ground to each side; `players` gives them at a time.
fn walk(tick_ms: u32, half_width: f32, players: impl Fn(u32) -> Vec<Player>) -> Walk {
    let (mut state, mut at, dt) = (GiveWay::default(), [0.0f32, -3.0], tick_ms as f32 / 1000.0);
    let (mut now, mut off, mut nearest) = (0, 0.0f32, f32::MAX);
    while at[1] < 3.0 && now < 30_000 {
        now += tick_ms;
        let seen = players(now);
        let walking = Man { under_way: true, ..man(at[0], at[1]) };
        let open = |step| match step {
            Step::Left => at[0] + ROOM_M <= half_width,
            Step::Right => at[0] - ROOM_M >= -half_width,
            _ => true,
        };
        let pace = PACE_MPS * dt;
        match state.look(now, &walking, Held::default(), &seen, open) {
            Does::Nothing => {
                // His route leads him back to its line.
                let back = (-at[0]).clamp(-pace * 0.7, pace * 0.7);
                at = [at[0] + back, at[1] + pace];
            }
            Does::Rounds(side) => {
                let sign = if side == Step::Left { 1.0 } else { -1.0 };
                at = [at[0] + sign * pace * 0.7, at[1] + pace * 0.7];
            }
            does => panic!("a man on his way neither stops nor steps back: {does:?} at {now} ms"),
        }
        off = off.max(at[0].abs());
        for p in &seen {
            nearest = nearest.min((p.at[0] - at[0]).hypot(p.at[2] - at[1]));
        }
    }
    Walk { arrived_ms: now, off_m: off, nearest_m: nearest }
}

fn stands_at(x: f32) -> Player {
    player(x, 0.0, 0.0, 0.0)
}

#[test]
fn in_a_doorway_he_goes_straight_through_a_player_and_is_not_held_up() {
    for tick in TICKS_MS {
        for x in [-0.6, -0.2, 0.0, 0.3, 0.6] {
            let walked = walk(tick, DOOR_M, |_| vec![stands_at(x)]);
            assert!(walked.arrived_ms <= PLAIN_MS + tick && walked.off_m == 0.0, "player at {x}: {} ms, {} m off", walked.arrived_ms, walked.off_m);
        }
        let two = walk(tick, DOOR_M, |_| vec![stands_at(-0.5), stands_at(0.5)]);
        assert!(two.arrived_ms <= PLAIN_MS + tick && two.off_m == 0.0);
    }
}

#[test]
fn in_the_open_he_goes_round_a_player_who_stands_in_his_way() {
    for tick in TICKS_MS {
        for x in [-0.4, 0.0, 0.4] {
            let walked = walk(tick, OPEN_M, |_| vec![stands_at(x)]);
            assert!(walked.nearest_m > 0.55, "player at {x}: {} m at {tick} ms", walked.nearest_m);
            assert!(walked.off_m < 1.6 && walked.arrived_ms <= PLAIN_MS + CURVE_MS, "{} m off, {} ms", walked.off_m, walked.arrived_ms);
        }
    }
}

#[test]
fn a_player_who_walks_to_and_fro_in_the_doorway_does_not_hold_him() {
    for tick in TICKS_MS {
        let paces = |now: u32| {
            let phase = (now % 1_200) as f32 / 600.0;
            let (x, speed) = if phase < 1.0 { (phase - 0.5, 1.7) } else { (1.5 - phase, -1.7) };
            vec![player(x, 0.0, speed, 0.0)]
        };
        let walked = walk(tick, DOOR_M, paces);
        assert!(walked.arrived_ms <= PLAIN_MS + tick, "{} ms at {tick} ms", walked.arrived_ms);
    }
}

#[test]
fn he_does_not_walk_round_one_who_walks_nor_one_beside_his_way() {
    for tick in TICKS_MS {
        let comes = walk(tick, OPEN_M, |now| vec![player(0.0, 3.0 - now as f32 * 0.0017, 0.0, -1.7)]);
        assert_eq!(comes.off_m, 0.0, "towards him");
        assert_eq!(walk(tick, OPEN_M, |_| vec![stands_at(1.2)]).off_m, 0.0, "beside his way");
    }
}

#[test]
fn after_a_step_aside_he_waits_short_of_his_place_no_longer_than_a_few_seconds() {
    for tick in TICKS_MS {
        let mut state = GiveWay::default();
        let crowd = [player(0.0, 0.3, 0.0, 0.0)];
        assert!(matches!(state.look(tick, &man(0.0, 0.0), Held::default(), &crowd, |_| false), Does::Steps(_)));
        let aside = Man { under_way: true, place: Some([0.0, 0.0, 0.0]), ..man(1.2, 0.0) };
        let on_place = [stands_at(0.0)];
        let (mut now, mut waited) = (2_000, 0);
        while state.look(now, &aside, Held::default(), &on_place, |_| false) == Does::Waits {
            now += tick;
            waited += tick;
            assert!(waited <= WAITS_MS, "still waiting at {tick} ms");
        }
        assert!(waited >= WAITS_MS - tick);
    }
}
