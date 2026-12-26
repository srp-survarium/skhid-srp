use std::time::Duration;

use super::*;

/// The games' ticks, milliseconds.
const TICKS: [u32; 2] = [25, 20];

#[test]
fn a_picture_that_never_comes_gives_the_players_back_after_the_limit_and_not_before() {
    for tick in TICKS {
        let shot = Some(Camera::Shot { shot: 0, lasts: Duration::from_secs(3) });
        let (began, black) = (8_000, Some(View::BLACK));
        let until = began + BLACK_AT_MOST_MS;
        let given_back = (began..).step_by(tick as usize).find(|&time| LeftBlack::waits(until, time, shot, black).1);
        let after = given_back.expect("given back") - began;
        println!("{tick} ms ticks: a picture that never comes: the players are given back after {after} ms");
        assert!((BLACK_AT_MOST_MS..BLACK_AT_MOST_MS + tick).contains(&after), "{after}");
    }
}

#[test]
fn no_scene_and_a_scenes_own_black_give_nobody_back() {
    let black = Some(View::BLACK);
    let waits = LeftBlack::Waits { until: 100 };
    assert_eq!(LeftBlack::waits(100, 900, None, black), (LeftBlack::Nothing, false));
    assert_eq!(LeftBlack::waits(100, 900, Some(Camera::Black { next: Some(0) }), black), (waits, false));
    let shot = Some(Camera::Shot { shot: 0, lasts: Duration::from_secs(3) });
    assert_eq!(LeftBlack::waits(100, 900, shot, None), (waits, false), "no hold to give back from");
}
