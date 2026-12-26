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

/// The man at place 0, a player or not, has been sent his landing to 10 m east from 0, at the tick 2000.
fn landing(players: &[usize], sight: Sight) -> Teleports<Feet> {
    let mut teleports = Teleports::default();
    for place in teleports.order(&[to(0, 10.0)], players, true, sight, 1000) {
        teleports.black_sent(place, 1000, 1300);
        assert_eq!(hears(&mut teleports, 1100, sight, players, Word::Had, 0.0), Again::default());
    }
    assert_eq!(due(&mut teleports, 1800, &[Some(at(0.0))]), [moved(0, 10.0)]);
    teleports.landing_sent(0, 1800, 2000);
    teleports
}

/// The man at place 0 stands `x` east, by a world of the time `now`, and the games say `word`.
fn hears(teleports: &mut Teleports<Feet>, now: u32, sight: Sight, players: &[usize], word: Word, x: f64) -> Again {
    let living = [Some(at(x))];
    teleports.hear(&Now { time: now, sight, players, seen: now, living: &living }, |_| word, |to| to)
}

fn tried() -> Again {
    Again { tried: vec![0], ..Again::default() }
}

#[test]
fn a_landing_that_the_games_have_is_over() {
    let mut teleports = landing(&[], Sight::Own);
    assert!(teleports.is_on_its_way());
    assert_eq!(hears(&mut teleports, 1900, Sight::Own, &[], Word::Had, 0.0), Again::default());
    assert!(!teleports.is_on_its_way());
}

#[test]
fn a_lost_landing_is_done_anew_once_a_world_of_its_time_shows_him_where_he_was() {
    let mut teleports = landing(&[], Sight::Own);
    assert_eq!(hears(&mut teleports, 1999, Sight::Own, &[], Word::Lost, 0.0), Again::default(), "no world of its time yet");
    assert_eq!(hears(&mut teleports, 2900, Sight::Own, &[], Word::Lost, 0.3), tried());
    assert_eq!(due(&mut teleports, 2900, &[Some(at(0.3))]), [moved(0, 10.0)]);
}

#[test]
fn a_man_whom_a_world_shows_at_his_point_is_not_moved_a_second_time() {
    let mut teleports = landing(&[], Sight::Own);
    assert_eq!(hears(&mut teleports, 2900, Sight::Own, &[], Word::Lost, 8.0), Again::default());
    assert!(!teleports.is_on_its_way());
    assert!(due(&mut teleports, 2900, &[Some(at(8.0))]).is_empty());
}

#[test]
fn a_player_whose_landing_is_lost_goes_black_again_and_is_moved_only_on_a_black_that_is_had() {
    for step in [20, 25, 50] {
        let mut teleports = landing(&[0], Sight::Own);
        let again = hears(&mut teleports, 2900, Sight::Own, &[0], Word::Lost, 0.0);
        assert_eq!(again, Again { blacked: vec![0], ..tried() });
        teleports.black_sent(0, 2900, 3200);
        for now in (2900..3800).step_by(step) {
            assert_eq!(hears(&mut teleports, now, Sight::Own, &[0], Word::Unheard, 0.0), Again::default());
            assert!(due(&mut teleports, now, &[Some(at(0.0))]).is_empty(), "not before the black is had");
        }
        assert_eq!(hears(&mut teleports, 3800, Sight::Own, &[0], Word::Had, 0.0), Again::default());
        let goes = (3800..4200).step_by(step).find(|&now| !due(&mut teleports, now, &[Some(at(0.0))]).is_empty());
        assert!(goes.is_some_and(|now| now >= 2900 + WHOLE_BLACK_MS), "{goes:?}");
    }
}

#[test]
fn a_black_that_is_lost_or_heard_of_too_late_is_sent_anew_before_any_landing() {
    for (word, now) in [(Word::Lost, 1100), (Word::Unheard, 2001), (Word::Had, 2001)] {
        let mut teleports = Teleports::default();
        teleports.order(&[to(0, 10.0)], &[0], true, Sight::Own, 1000);
        teleports.black_sent(0, 1000, 1300);
        assert_eq!(hears(&mut teleports, now, Sight::Own, &[0], word, 0.0), Again { blacked: vec![0], ..tried() }, "{word:?}");
        assert!(due(&mut teleports, 9000, &[Some(at(0.0))]).is_empty());
    }
}

#[test]
fn a_move_is_given_up_after_so_many_tries() {
    let mut teleports = landing(&[], Sight::Own);
    for round in 1..u32::from(TRIES) {
        let now = 2000 + round * 1000;
        assert_eq!(hears(&mut teleports, now, Sight::Own, &[], Word::Lost, 0.0), tried());
        assert_eq!(due(&mut teleports, now, &[Some(at(0.0))]).len(), 1);
        teleports.landing_sent(0, now, now + 300);
    }
    let again = hears(&mut teleports, 6000, Sight::Own, &[], Word::Lost, 0.0);
    assert_eq!(again, Again { given_up: vec![0], ..Again::default() });
    assert!(!teleports.is_on_its_way());
}

#[test]
fn nothing_is_done_anew_late_or_in_sight_of_what_was_to_be_hidden() {
    let given_up = Again { given_up: vec![0], ..Again::default() };
    let mut teleports = landing(&[], Sight::Own);
    assert_eq!(hears(&mut teleports, 1801 + AGAIN_WITHIN_MS, Sight::Own, &[], Word::Lost, 0.0), given_up);
    let mut teleports = landing(&[], Sight::Camera);
    assert!(teleports.holds_a_scene(2000));
    assert!(!teleports.holds_a_scene(1801 + AGAIN_WITHIN_MS), "no longer than it is tried");
    assert_eq!(hears(&mut teleports, 2900, Sight::Own, &[], Word::Lost, 0.0), given_up);
    // A player gets a black of his own first, so his is done.
    let mut teleports = landing(&[0], Sight::Camera);
    assert_eq!(hears(&mut teleports, 2900, Sight::Own, &[0], Word::Lost, 0.0), Again { blacked: vec![0], ..tried() });
}

#[test]
fn a_later_move_takes_the_place_of_one_that_is_on_its_way() {
    let mut teleports = landing(&[], Sight::Own);
    teleports.order(&[to(0, 20.0)], &[], true, Sight::Own, 1900);
    assert_eq!(hears(&mut teleports, 2900, Sight::Own, &[], Word::Lost, 0.0), Again::default());
    assert_eq!(due(&mut teleports, 2900, &[Some(at(0.0))]), [moved(0, 20.0)]);
}

#[test]
fn the_dead_are_not_tried_anew() {
    let mut teleports = landing(&[], Sight::Own);
    let living = [None];
    let now = Now { time: 2900, sight: Sight::Own, players: &[], seen: 2900, living: &living };
    assert_eq!(teleports.hear(&now, |_| Word::Lost, |to| to), Again::default());
    assert!(!teleports.is_on_its_way());
}
