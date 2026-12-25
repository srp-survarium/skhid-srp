use super::*;

fn at(x: f64) -> Feet {
    [x, 0.0, 0.0]
}

fn to(place: usize, x: f64) -> Move<Feet> {
    Move { place, to: at(x) }
}

/// The time at which the first of them goes, by frames of `step` ms from 1000.
fn goes_at(teleports: &mut Teleports<Feet>, living: &[Option<Feet>], step: usize) -> Option<u32> {
    (1000..5000).step_by(step).find(|&now| !teleports.due(now, living, |to| to).is_empty())
}

#[test]
fn a_player_with_his_own_picture_goes_black_and_is_moved_once_it_is_whole() {
    for step in [20, 25, 50] {
        let mut teleports = Teleports::default();
        let blacked = teleports.order(&[to(0, 10.0), to(1, 12.0)], &[0], true, Sight::Own, 1000);
        assert_eq!(blacked, [0]);
        let moved = goes_at(&mut teleports, &[Some(at(0.0)), Some(at(2.0))], step).unwrap();
        assert!((1000 + FADE_MS..1000 + mission_rule::BLACKOUT_MS).contains(&moved), "{moved}");
    }
}

#[test]
fn with_the_black_off_a_character_and_under_a_scenes_camera_it_is_done_at_once() {
    for (players, black, sight) in [(&[0][..], false, Sight::Own), (&[][..], true, Sight::Own), (&[0][..], true, Sight::Camera)] {
        let mut teleports = Teleports::default();
        assert!(teleports.order(&[to(0, 10.0)], players, black, sight, 1000).is_empty());
        assert_eq!(teleports.due(1000, &[Some(at(0.0))], |to| to), [to(0, 10.0)]);
        assert!(teleports.due(1000, &[Some(at(0.0))], |to| to).is_empty(), "once");
    }
}

#[test]
fn under_a_scenes_black_they_wait_until_it_is_whole_and_no_picture_goes_black_of_its_own() {
    let mut teleports = Teleports::default();
    assert!(teleports.order(&[to(0, 10.0)], &[0], true, Sight::Black { since: 900 }, 1000).is_empty());
    assert_eq!(goes_at(&mut teleports, &[Some(at(0.0))], 20), Some(1700));
}

#[test]
fn nobody_is_put_into_one_who_stands_there_and_he_goes_when_it_is_free() {
    let mut teleports = Teleports::default();
    teleports.order(&[to(0, 10.0), to(1, 20.0)], &[], true, Sight::Camera, 1000);
    let with_one_there = [Some(at(0.0)), Some(at(1.0)), Some(at(10.3))];
    assert_eq!(teleports.due(1000, &with_one_there, |to| to), [to(1, 20.0)]);
    assert!(teleports.due(2000, &with_one_there, |to| to).is_empty());
    assert_eq!(teleports.due(2025, &[Some(at(0.0)), Some(at(20.0)), Some(at(12.0))], |to| to), [to(0, 10.0)]);
}

#[test]
fn two_who_change_places_go_together_and_one_who_waits_keeps_his_spot() {
    let mut teleports = Teleports::default();
    let living = [Some(at(0.0)), Some(at(5.0))];
    teleports.order(&[to(0, 5.0), to(1, 0.0)], &[], true, Sight::Camera, 1000);
    assert_eq!(teleports.due(1000, &living, |to| to).len(), 2);
    teleports.order(&[to(0, 9.0), to(1, 0.0)], &[], true, Sight::Camera, 1000);
    let third_there = [Some(at(0.0)), Some(at(5.0)), Some(at(9.0))];
    assert!(teleports.due(1000, &third_there, |to| to).is_empty());
}

#[test]
fn the_dead_are_not_moved_later_either() {
    let mut teleports = Teleports::default();
    teleports.order(&[to(0, 10.0)], &[], true, Sight::Camera, 1000);
    assert!(teleports.due(1000, &[None], |to| to).is_empty());
    assert!(teleports.due(1100, &[Some(at(0.0))], |to| to).is_empty());
}
