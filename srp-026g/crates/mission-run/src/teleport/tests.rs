use super::*;

fn at(x: f64) -> Feet {
    [x, 0.0, 0.0]
}

fn to(place: usize, x: f64) -> Move<Feet> {
    Move { place, to: at(x) }
}

fn moved(place: usize, x: f64) -> Moved<Feet> {
    Moved { place, to: at(x), aside: Aside::ON }
}

/// Those who go now, where nobody can stand beside a point.
fn due(teleports: &mut Teleports<Feet>, now: u32, living: &[Option<Feet>]) -> Vec<Moved<Feet>> {
    teleports.due(now, living, |to| to, |_, _| None)
}

/// Those who go now, where a place beside a point is as far east of it as its number says.
fn due_beside(teleports: &mut Teleports<Feet>, now: u32, living: &[Option<Feet>]) -> Vec<Moved<Feet>> {
    teleports.due(now, living, |to| to, |to, aside| Some([to[0] + f64::from(aside.get()), 0.0, 0.0]))
}

/// The time at which the first of them goes, by frames of `step` ms from 1000.
fn goes_at(teleports: &mut Teleports<Feet>, living: &[Option<Feet>], step: usize) -> Option<u32> {
    (1000..5000).step_by(step).find(|&now| !due(teleports, now, living).is_empty())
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
        assert_eq!(due(&mut teleports, 1000, &[Some(at(0.0))]), [moved(0, 10.0)]);
        assert!(due(&mut teleports, 1000, &[Some(at(0.0))]).is_empty(), "once");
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
    assert_eq!(due(&mut teleports, 1000, &with_one_there), [moved(1, 20.0)]);
    assert!(due(&mut teleports, 2000, &with_one_there).is_empty());
    assert_eq!(due(&mut teleports, 2025, &[Some(at(0.0)), Some(at(20.0)), Some(at(12.0))]), [moved(0, 10.0)]);
}

#[test]
fn two_who_change_places_go_together_and_one_who_waits_keeps_his_spot() {
    let mut teleports = Teleports::default();
    let living = [Some(at(0.0)), Some(at(5.0))];
    teleports.order(&[to(0, 5.0), to(1, 0.0)], &[], true, Sight::Camera, 1000);
    assert_eq!(due(&mut teleports, 1000, &living).len(), 2);
    teleports.order(&[to(0, 9.0), to(1, 0.0)], &[], true, Sight::Camera, 1000);
    let third_there = [Some(at(0.0)), Some(at(5.0)), Some(at(9.0))];
    assert!(due(&mut teleports, 1000, &third_there).is_empty());
}

#[test]
fn the_dead_are_not_moved_later_either() {
    let mut teleports = Teleports::default();
    teleports.order(&[to(0, 10.0)], &[], true, Sight::Camera, 1000);
    assert!(due(&mut teleports, 1000, &[None]).is_empty());
    assert!(due(&mut teleports, 1100, &[Some(at(0.0))]).is_empty());
}

#[test]
fn one_who_stays_on_a_point_for_good_is_stood_beside_after_a_while() {
    for step in [20, 25, 50] {
        let mut teleports = Teleports::default();
        teleports.order(&[to(0, 10.0)], &[], true, Sight::Camera, 1000);
        // somebody on the point, and another at the first place beside it
        let living = [Some(at(0.0)), Some(at(10.0)), Some(at(11.0))];
        let goes = (1000..9000).step_by(step).find_map(|now| {
            let goes = due_beside(&mut teleports, now, &living);
            (!goes.is_empty()).then_some((now, goes))
        });
        let (now, goes) = goes.expect("he goes");
        assert_eq!(now, 1000 + WAITS_FOR_THE_POINT_MS, "{step}");
        assert_eq!(goes, [Moved { place: 0, to: at(10.0), aside: Aside::new(2).unwrap() }]);
    }
}

#[test]
fn two_who_are_stood_beside_do_not_get_one_spot_and_with_none_free_they_wait_on() {
    let mut teleports = Teleports::default();
    teleports.order(&[to(0, 10.0), to(1, 10.0)], &[], true, Sight::Camera, 1000);
    let living = [Some(at(0.0)), Some(at(5.0)), Some(at(10.0))];
    assert!(due(&mut teleports, 9000, &living).is_empty(), "nowhere to stand");
    let goes = due_beside(&mut teleports, 9000, &living);
    assert_eq!(goes.len(), 2);
    assert_ne!(goes[0].aside, goes[1].aside);
}
