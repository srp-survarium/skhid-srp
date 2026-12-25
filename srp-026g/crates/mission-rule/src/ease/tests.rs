use super::*;

fn place(number: u8) -> Place {
    Place::new(number).unwrap()
}

fn easing(to: Spot, since: u32) -> State {
    let mut state = State::EMPTY;
    state.eases[2] = Some(Ease { to, since });
    state
}

/// Where a man ends up who is stepped from `since` on, and after how long he is there.
fn walk(state: &State, from: ([f32; 3], f32), since: u32, step: u32) -> (Eased, u32, f32) {
    let (mut man, mut last, mut longest) = (Eased { feet: from.0, yaw: from.1 }, since, 0.0_f32);
    for now in (since..since + 2_000).step_by(step as usize) {
        if let Some(next) = state.eased(place(2), now, step, man.feet, man.yaw) {
            longest = longest.max((next.feet[0] - man.feet[0]).hypot(next.feet[2] - man.feet[2]));
            (man, last) = (next, now);
        }
    }
    (man, last - since, longest)
}

#[test]
fn a_man_a_little_off_comes_exactly_onto_the_spot_evenly_at_any_tick_length() {
    let (to, yaw) = ([123.456, -87.65], 1.5);
    for step in [20, 25, 50] {
        let from = [to[0] + 0.06, 4.0, to[1] - 0.05];
        let (man, after, longest) = walk(&easing(Spot::at(to, yaw), 1_000), (from, yaw + 0.12), 1_000, step);
        assert!((man.feet[0] - to[0]).abs() < 0.0015 && (man.feet[2] - to[1]).abs() < 0.0015, "{step}: {man:?}");
        assert!((man.yaw - yaw).abs() <= TURN_STEP_RAD / 2.0 + 1e-4, "{step}: {man:?}");
        assert_eq!(man.feet[1], 4.0);
        assert!((EASE_MS..EASE_MS + step).contains(&after), "{step}: {after}");
        // No step jumps: each takes about the same part of the way.
        assert!(longest < 0.078 * step as f32 / EASE_MS as f32 * 1.2, "{step}: {longest}");
    }
}

#[test]
fn a_man_too_far_off_is_left_where_he_is() {
    let to = Spot::at([10.0, 10.0], 0.0);
    assert!(to.off([10.099, 0.0, 10.0], 0.0).is_some());
    assert_eq!(to.off([10.11, 0.0, 10.0], 0.0), None);
    assert_eq!(to.off([10.08, 0.0, 10.08], 0.0), None);
    assert_eq!(to.off([10.0, 0.0, 10.0], EASE_TURN_RAD + 0.02), None);
    assert_eq!(easing(to, 1_000).eased(place(2), 1_000, 50, [11.0, 0.0, 10.0], 0.0), None);
}

#[test]
fn a_spot_is_read_on_the_near_side_of_its_span_and_of_the_circle() {
    for (x, yaw) in [(0.511, 0.01), (0.512, -0.01), (-0.002, TAU - 0.01), (-300.257, 3.14)] {
        let off = Spot::at([x, -x], yaw).off([x + 0.04, 0.0, -x - 0.04], yaw - 0.05).expect("near");
        assert!((off.over[0] + 0.04).abs() < 0.0015 && (off.over[1] - 0.04).abs() < 0.0015, "{x}: {off:?}");
        assert!((off.turn - 0.05).abs() < TURN_STEP_RAD, "{yaw}: {off:?}");
    }
}

#[test]
fn nothing_moves_before_the_way_begins_or_after_it_is_over() {
    let state = easing(Spot::at([1.0, 1.0], 0.0), 5_000);
    let at = |now| state.eased(place(2), now, 25, [1.05, 0.0, 1.0], 0.0);
    assert_eq!(at(4_975), None);
    assert!(at(5_000).is_some() && at(5_250).is_some());
    assert_eq!(at(5_275), None);
    assert_eq!(state.eased(place(3), 5_000, 25, [1.05, 0.0, 1.0], 0.0), None);
}

#[test]
fn nobody_is_eased_into_a_body_but_may_move_off_one() {
    let from = [0.0, 0.0, 0.0];
    assert!(runs_into(from, [0.08, 0.0], [[0.65, 0.0, 0.0]]));
    assert!(!runs_into(from, [-0.08, 0.0], [[0.55, 0.0, 0.0]]));
    assert!(!runs_into(from, [0.08, 0.0], [[0.65, 3.0, 0.0]]), "a storey above");
    assert!(!runs_into(from, [0.08, 0.0], [[2.0, 0.0, 0.0]]));
}

#[test]
fn a_way_has_one_writing() {
    let ease = Some(Ease { to: Spot::at([-3.25, 7.5], -1.0), since: 123_456 });
    for ease in [None, ease] {
        assert_eq!(Ease::decode(Ease::encode(ease)), Some(ease));
    }
    assert_eq!(Ease::decode([1, 0, 0, 0, 0, 0, 0, 0]), None);
    assert_eq!(Ease::decode([0, 0, 0, 0, 1, 0, 0, 0]), None);
}
