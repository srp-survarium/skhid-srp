//! A player whom a short scene finds far from its mark: his place is kept as it begins, and he is put back there when
//! it ends, when it is skipped and when it is broken off; one who has left the match is not.

use super::*;

const SCENE: &str = "
    mark at=bridge
    far-return 25
    actors baker
    players most=3
    shot close=baker for=3
    captions-only {
        say baker \"Another time.\"
    }";

fn playing_with(players: &[(usize, f64)]) -> Show {
    Show::in_mission(playing(SCENE), players)
}

fn places(told: &[(Duration, Vec<usize>)]) -> Vec<Vec<usize>> {
    told.iter().map(|(_, places)| places.clone()).collect()
}

/// Where the players stand, and which of them are farther than the scene's `far-return`.
type Squad = (&'static [(usize, f64)], &'static [usize]);

/// One, two and three players.
const SQUADS: [Squad; 4] = [
    (&[(0, 40.0)], &[0]),
    (&[(0, 2.0)], &[]),
    (&[(0, 2.0), (3, 25.1)], &[3]),
    (&[(0, 25.0), (3, 90.0), (5, 26.0)], &[3, 5]),
];

#[test]
fn only_who_stood_farther_than_its_far_return_is_kept_and_then_put_back() {
    for (players, far) in SQUADS {
        for step_ms in [20, 25] {
            let mut show = playing_with(players);
            show.steps_on_to(1.0, step_ms);
            let kept: &[&[usize]] = if far.is_empty() { &[] } else { &[far] };
            assert_eq!(places(&show.kept), kept, "{players:?}");
            assert_eq!(places(&show.put_back), [[0; 0]; 0]);
            show.steps_on_to(20.0, step_ms);
            assert_eq!(show.camera, None);
            assert_eq!(places(&show.put_back), kept, "{players:?}");
        }
    }
}

#[test]
fn a_skipped_scene_puts_them_back_in_its_black() {
    for (players, far) in SQUADS {
        let mut show = playing_with(players);
        show.goes_on_to(2.0);
        for &(place, _) in players {
            show.says(place, "X");
        }
        show.goes_on_to(2.2);
        assert!(show.is_skipped(), "{players:?}");
        show.goes_on_to(8.0);
        assert_eq!(show.camera, None);
        let kept: &[&[usize]] = if far.is_empty() { &[] } else { &[far] };
        assert_eq!(places(&show.put_back), kept, "{players:?}");
    }
}

#[test]
fn one_who_has_left_the_match_is_put_nowhere() {
    let mut show = playing_with(&[(0, 2.0), (3, 40.0), (5, 40.0)]);
    show.goes_on_to(1.0);
    show.ground.metres.remove(&3);
    show.goes_on_to(20.0);
    assert_eq!(places(&show.put_back), [[5]]);
}

/// A scene that moves its one actor itself: in a shot, in a later one, and in `after`.
const MOVES_HIM: &str = "
    mark at=bridge
    far-return 25
    actors baker
    players most=1
    shot close=baker for=3 {
        teleport player_1 at=\"bridge\"
    }
    shot close=baker for=3 {
        teleport player_1 at=\"bridge\"
    }
    after {
        teleport player_1 at=\"bridge\"
    }
    captions-only {
        say baker \"Another time.\"
    }";

#[test]
fn what_after_does_of_him_comes_with_the_putting_back_or_behind_it_and_what_a_shot_does_before_it() {
    for is_skipped in [false, true] {
        let mut show = Show::in_mission(playing(MOVES_HIM), &[(0, 40.0)]);
        show.goes_on_to(2.0);
        if is_skipped {
            show.says(0, "X");
        }
        show.goes_on_to(20.0);
        let [(back, _)] = show.put_back[..] else { panic!("{:?}", show.put_back) };
        let [of_first, of_second, of_after] = show.teleports[..] else { panic!("{:?}", show.teleports) };
        assert!(of_first < back && of_second < back, "skipped: {is_skipped}, {:?} {back:?}", show.teleports);
        assert_eq!(of_after, back, "skipped: {is_skipped}");
    }
}
