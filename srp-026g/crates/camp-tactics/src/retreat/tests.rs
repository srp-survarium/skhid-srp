use super::*;

/// The steps of the matches that the tests play: nothing may depend on a tick's length.
const STEPS_MS: [u32; 2] = [25, 20];
/// As far as a man with a rifle and one with a long rifle fire.
const RIFLE_M: f32 = 65.0;
const LONG_M: f32 = 150.0;

fn man(id: usize, x: f32, reach_m: f32) -> Man {
    Man { id, at: Spot::new(x, id as f32), reach_m, ..Man::default() }
}

/// Six riflemen near the origin.
fn camp() -> Vec<Man> {
    (0..6).map(|id| man(id, id as f32, RIFLE_M)).collect()
}

fn far() -> Spot {
    Spot::new(120.0, 0.0)
}

/// Plays `retreat` from one time to another in steps of `step_ms`, and gives the last orders and how often it was called.
fn play(
    retreat: &mut Retreat,
    men: &[Man],
    [from_ms, to_ms]: [u32; 2],
    step_ms: u32,
) -> (BTreeMap<usize, Order>, usize) {
    let mut calls = 0;
    let mut orders = BTreeMap::new();
    let mut now_ms = from_ms;
    while now_ms <= to_ms {
        let (new, is_called) = retreat.step(&Situation { now_ms, men, boss_is_dead: false, foes: 1 });
        (orders, calls, now_ms) = (new, calls + usize::from(is_called), now_ms + step_ms);
    }
    (orders, calls)
}

fn shot_at(retreat: &mut Retreat, times_ms: &[u32], from: Spot) {
    times_ms.iter().for_each(|&at_ms| retreat.is_shot_at(at_ms, from));
}

#[test]
fn fire_from_beyond_their_guns_sends_them_all_in_the_second_half_later() {
    for step_ms in STEPS_MS {
        let (mut retreat, men) = (Retreat::default(), camp());
        shot_at(&mut retreat, &[1_000, 1_500], far());
        let (first, calls) = play(&mut retreat, &men, [2_000, 4_000], step_ms);
        assert_eq!((retreat.cause(), calls), (Some(Cause::Outranged), 1));
        // Those farthest from the shooter are the first three of them.
        assert_eq!(first.keys().copied().collect::<Vec<_>>(), [0, 1, 2], "steps of {step_ms} ms");
        let (all, _) = play(&mut retreat, &men, [4_000, 8_000], step_ms);
        assert_eq!(all.len(), 6);
        assert!(all.values().all(|&order| order == Order::FallBack { from: far() }));
    }
}

#[test]
fn one_shot_from_far_or_fire_that_they_can_answer_moves_nobody() {
    let near = Spot::new(40.0, 0.0);
    for (times, from) in [(&[1_000][..], far()), (&[1_000, 1_100, 1_200], near)] {
        let mut retreat = Retreat::default();
        shot_at(&mut retreat, times, from);
        let (orders, calls) = play(&mut retreat, &camp(), [1_500, 9_000], 25);
        assert_eq!((orders.len(), calls, retreat.cause()), (0, 0, None), "from {from:?}");
    }
}

#[test]
fn the_long_rifle_stays_and_answers_while_the_others_go() {
    let mut men = camp();
    men[3].reach_m = LONG_M;
    let mut retreat = Retreat::default();
    shot_at(&mut retreat, &[1_000, 1_500], far());
    let (orders, _) = play(&mut retreat, &men, [2_000, 12_000], 20);
    assert_eq!(orders.keys().copied().collect::<Vec<_>>(), [0, 1, 2, 4, 5]);
    // He does not stay for ever.
    let (orders, _) = play(&mut retreat, &men, [12_000, 40_000], 20);
    assert_eq!(orders.len(), 6);
}

#[test]
fn two_deaths_to_a_shooter_they_cannot_answer_send_them_in_and_answered_ones_do_not() {
    for (was_answerable, cause) in [(false, Some(Cause::PickedOff)), (true, None)] {
        let mut retreat = Retreat::default();
        let mut men = camp();
        men.extend((6..10).map(|id| man(id, 3.0, RIFLE_M)));
        play(&mut retreat, &men, [0, 500], 25);
        retreat.loses(1_000, Some(Spot::new(30.0, 0.0)), was_answerable);
        retreat.loses(20_000, Some(Spot::new(-30.0, 0.0)), was_answerable);
        play(&mut retreat, &men[2..], [20_000, 20_100], 25);
        assert_eq!(retreat.cause(), cause);
    }
}

#[test]
fn a_shooter_who_waits_at_one_spot_is_known_after_two_deaths_a_minute_apart() {
    let mut retreat = Retreat::default();
    let spot = Spot::new(30.0, 0.0);
    retreat.loses(1_000, Some(spot), true);
    play(&mut retreat, &camp(), [1_000, 2_000], 25);
    retreat.loses(61_000, Some(Spot::new(33.0, 2.0)), true);
    play(&mut retreat, &camp(), [61_000, 61_100], 25);
    assert_eq!(retreat.cause(), Some(Cause::PickedOff));
}

#[test]
fn a_group_that_has_lost_half_gives_ground_once_it_is_fought() {
    let mut retreat = Retreat::default();
    let men = camp();
    play(&mut retreat, &men, [0, 500], 25);
    // Three are gone, and nobody fires: nothing to go from.
    play(&mut retreat, &men[..3], [500, 5_000], 25);
    assert_eq!(retreat.cause(), None);
    retreat.is_shot_at(6_000, Spot::new(20.0, 0.0));
    play(&mut retreat, &men[..3], [6_000, 6_100], 25);
    assert_eq!(retreat.cause(), Some(Cause::Losing));
}

#[test]
fn a_man_with_a_foe_close_fights_him_and_turns_back_only_after() {
    let mut men = camp();
    men[0].has_foe_close = true;
    let mut retreat = Retreat::default();
    shot_at(&mut retreat, &[1_000, 1_500], far());
    let (orders, _) = play(&mut retreat, &men, [2_000, 10_000], 25);
    assert!(!orders.contains_key(&0), "{orders:?}");
    men[0].has_foe_close = false;
    let (orders, _) = play(&mut retreat, &men, [10_025, 12_000], 25);
    assert!(!orders.contains_key(&0), "not at once");
    let (orders, _) = play(&mut retreat, &men, [12_000, 14_000], 25);
    assert!(orders.contains_key(&0));
}

#[test]
fn it_stays_in_while_there_is_trouble_then_two_look_and_it_is_called_once() {
    for step_ms in STEPS_MS {
        let (mut retreat, men) = (Retreat::default(), camp());
        shot_at(&mut retreat, &[1_000, 1_500], far());
        let (_, calls) = play(&mut retreat, &men, [2_000, 70_000], step_ms);
        // A shot at 70 s: 90 s have passed at 92 s, but the quiet of a minute has not.
        retreat.is_shot_at(70_000, far());
        let (orders, later_calls) = play(&mut retreat, &men, [70_000, 129_000], step_ms);
        assert_eq!((orders.len(), calls + later_calls), (6, 1), "steps of {step_ms} ms");
        let (orders, _) = play(&mut retreat, &men, [129_000, 132_000], step_ms);
        let looks: Vec<usize> = orders.iter().filter(|(_, order)| matches!(order, Order::Look { at } if *at == far())).map(|(&id, _)| id).collect();
        assert_eq!((looks.len(), orders.len()), (2, 6));
        // Nothing happens to them: they take up their life again, and stay out.
        let (orders, calls) = play(&mut retreat, &men, [132_000, 200_000], step_ms);
        assert_eq!((orders.len(), calls), (0, 0));
    }
}

#[test]
fn fire_at_those_who_look_sends_them_in_again() {
    let (mut retreat, men) = (Retreat::default(), camp());
    shot_at(&mut retreat, &[1_000, 1_500], far());
    play(&mut retreat, &men, [2_000, 95_000], 25);
    shot_at(&mut retreat, &[96_000, 96_100], far());
    let (_, calls) = play(&mut retreat, &men, [96_100, 97_000], 25);
    assert_eq!((retreat.cause(), calls), (Some(Cause::Outranged), 1));
}

#[test]
fn an_ordered_group_goes_with_no_shot_at_it_and_never_comes_out_to_look() {
    for step_ms in STEPS_MS {
        let (mut retreat, men) = (Retreat::default(), camp());
        retreat.is_ordered(far());
        let (all, calls) = play(&mut retreat, &men, [1_000, 8_000], step_ms);
        assert_eq!((retreat.cause(), calls, all.len()), (Some(Cause::Ordered), 1, 6));
        // Long after any quiet would have let another group out again.
        let (later, calls) = play(&mut retreat, &men, [300_000, 310_000], step_ms);
        assert_eq!((retreat.cause(), calls, later.len()), (Some(Cause::Ordered), 0, 6), "steps of {step_ms} ms");
        assert!(later.values().all(|&order| order == Order::FallBack { from: far() }));
    }
}
