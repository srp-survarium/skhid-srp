use super::*;

/// Six men of one group, all with bodies, at these metres from the nearest player; None: he has something on.
fn spare(floor: i64, away: [Option<f64>; 6], seen: &[usize], now: u32) -> Vec<usize> {
    let distances = Distances { near: Some(Metres(60.0)), far: Some(Metres(90.0)), floor: Some(floor) };
    let mut far = Far::of(Some(distances), away.len());
    far.weighs(StoryTime(1_000), |man| away[man]);
    far.weighs(StoryTime(now), |man| away[man]);
    let camp = Name::new("camp").expect("a name");
    let mut spare = far.spare(StoryTime(now), |_| Some(&camp), |man| !seen.contains(&man));
    std::iter::from_fn(|| spare.take(|_| true)).collect()
}

const LATE: u32 = 1_000 + RESTS_FOR;

#[test]
fn the_farthest_go_first_and_the_floor_of_the_group_stays() {
    let away = [Some(95.0), Some(300.0), Some(100.0), Some(200.0), Some(91.0), Some(150.0)];
    assert_eq!(spare(3, away, &[], LATE), [1, 3, 5]);
    assert_eq!(spare(5, away, &[], LATE), [1]);
    assert_eq!(spare(6, away, &[], LATE), [0; 0]);
}

#[test]
fn only_one_who_is_far_idle_unseen_and_has_been_so_for_a_while_goes() {
    let away = [Some(95.0), Some(90.0), Some(61.0), None, Some(200.0), Some(100.0)];
    assert_eq!(spare(0, away, &[4], LATE), [5, 0]);
    assert_eq!(spare(0, away, &[], LATE - 1), [0; 0]);
}

#[test]
fn whom_the_story_has_a_use_for_or_names_keeps_his_body() {
    let free = Claims { is_in: true, is_at_rest: true, ..Claims::default() };
    assert!(free.leave_him_free());
    assert!(!Claims { is_asked_for: true, ..free }.leave_him_free(), "a running step");
    assert!(!Claims { is_named: true, ..free }.leave_him_free());
    assert!(!Claims { lies: true, ..free }.leave_him_free());
    assert!(!Claims { is_at_rest: false, ..free }.leave_him_free());
    assert!(!Claims { is_in: false, ..free }.leave_him_free());
}

#[test]
fn a_mission_that_says_nothing_of_distances_takes_no_living_mans_body() {
    let mut far = Far::of(None, 1);
    far.weighs(StoryTime(0), |_| Some(1_000.0));
    let camp = Name::new("camp").expect("a name");
    assert_eq!(far.spare(StoryTime(LATE), |_| Some(&camp), |_| true).take(|_| true), None);
}
