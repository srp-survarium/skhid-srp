use std::collections::BTreeSet;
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

#[test]
fn a_restart_holds_its_black_until_the_story_has_looked_and_the_replayed_scene_stands() {
    for tick in TICKS {
        let looks = LeftBlack::Looks;
        let black = Some(View::BLACK);
        assert_eq!(looks.lifted(1_000, true, None, black), (looks, false), "not looked yet");
        assert_eq!(looks.lifted(1_000, false, None, black), (LeftBlack::Nothing, true), "no scene: at once");
        let opening = Some(Camera::Black { next: Some(0) });
        let (mut left, gives_back) = looks.lifted(1_000, false, opening, black);
        assert_eq!((left, gives_back), (LeftBlack::Waits { until: 1_000 + BLACK_AT_MOST_MS }, false));
        let shot = Some(Camera::Shot { shot: 0, lasts: Duration::from_secs(3) });
        for time in (1_000..3_000).step_by(tick as usize) {
            let next = left.lifted(time, false, opening, black);
            assert_eq!(next, (left, false), "the black stays at {time} ms");
            left = next.0;
        }
        let stands = Some(View { black: false, ..View::OWN });
        assert_eq!(left.lifted(3_000, false, shot, stands).1, false, "never out of the hold into their own view");
    }
}

#[test]
fn only_a_scene_that_takes_player_actors_into_black_is_watched() {
    let black = Some(Camera::Black { next: Some(0) });
    let waits = LeftBlack::Waits { until: 700 + BLACK_AT_MOST_MS };
    assert_eq!(LeftBlack::Nothing.watching(700, None, black, true), waits);
    assert_eq!(LeftBlack::Nothing.watching(700, None, black, false), LeftBlack::Nothing, "no player actors");
    assert_eq!(LeftBlack::Nothing.watching(700, None, Some(Camera::Own), true), LeftBlack::Nothing);
    assert_eq!(LeftBlack::Nothing.watching(700, black, black, true), LeftBlack::Nothing, "it has begun before");
    assert_eq!(LeftBlack::Looks.watching(700, None, black, true), LeftBlack::Looks, "a restart's is its own");
}

#[test]
fn a_player_who_is_not_in_the_scene_is_told_nothing_of_his_own() {
    let none = BTreeSet::new();
    assert_eq!(to_tell(&[0, 2], &none, &none), [0, 2], "player 1 is not in the scene");
    assert_eq!(to_tell(&[0, 2], &BTreeSet::from([2]), &none), [0]);
    assert_eq!(to_tell(&[0, 2], &none, &BTreeSet::from([0, 2])), [] as [usize; 0]);
}
