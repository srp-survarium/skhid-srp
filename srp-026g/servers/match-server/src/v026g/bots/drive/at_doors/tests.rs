use mapdata::{Body, Vec3, WalkGrid};
use mission_rule::CalmPace;
use survarium::v026g::match_msgs::TICK_MS;

use super::super::tests::on_the_slab;
use super::super::super::body::BodyTrack;
use super::super::super::body::tests::{fix, floor};
use super::super::super::doors::to_an_exact_place;
use super::super::super::plays::duty::Duty;
use super::super::super::plays::sentry::Post;
use super::*;
use crate::v026g::bots::side::Side;
use crate::v026g::bots::tuning::Tuning;

#[test]
fn hands_at_a_handle_hold_a_man_turn_him_to_the_door_and_keep_his_fire() {
    let me = on_the_slab(52.0, 0.0, 0.0);
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &Tuning::default());
    let aside = kin::yaw_of([1.0, 0.0]);
    bot.walking.door_work = Some(DoorWork::Works { yaw: aside, until: 2_000 });
    let wants = key::FORWARD | key::FIRE | key::CROUCH;
    let mut decision = Decision { keys: wants, turn: (0.0, 0.1) };
    work(&mut bot, &me, 1_000, &mut decision);
    assert_eq!(decision.keys, key::CROUCH, "he stays down, and neither walks nor shoots");
    assert_eq!(decision.turn.1, 0.0);
    assert!(decision.turn.0.abs() == TURN_RAD_PER_S * kin::TICK_S, "the door is a quarter turn aside");

    decision = Decision { keys: wants, turn: (0.0, 0.1) };
    work(&mut bot, &me, 2_000, &mut decision);
    assert_eq!((decision.keys, decision.turn), (wants, (0.0, 0.1)), "his hands are free again");
    assert!(bot.walking.door_work.is_none());
}

#[test]
fn a_man_who_is_to_take_a_door_walks_on_from_far_and_comes_by_single_presses_from_near() {
    // Looking along +x, at a place so far ahead.
    let ahead = kin::yaw_of([1.0, 0.0]);
    let mut me = on_the_slab(52.0, ahead, 0.0);
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &Tuning::default());
    let steps = |bot: &mut Bot, me: &PlaceView, far: f32, clock: u32, pressed: Option<u32>| {
        bot.walking.door_work = Some(DoorWork::Steps { to: me.feet + Vec3::new(far, 0.0, 0.0), yaw: ahead, pressed });
        let mut decision = Decision { keys: key::SPRINT | key::CROUCH | key::FIRE, turn: (0.0, 0.0) };
        work(bot, me, clock, &mut decision);
        (decision.keys, decision.turn.0)
    };
    me.velocity = [3.7, 0.0];
    assert_eq!(steps(&mut bot, &me, 2.0, 1_000, Some(950)), (key::FORWARD, 0.0));
    assert_eq!(steps(&mut bot, &me, 0.5, 1_000, Some(950)), (0, 0.0), "he lets the walk run out");
    me.velocity = [0.0, 0.0];
    assert_eq!(steps(&mut bot, &me, TAP_M, 1_000, Some(950)), (0, 0.0), "his press has not run out yet");
    assert_eq!(steps(&mut bot, &me, TAP_M, 1_000, Some(500)), (key::FORWARD, 0.0));
    assert!(matches!(bot.walking.door_work, Some(DoorWork::Steps { pressed: Some(1_000), .. })));
    // Less than a press is left: he turns aside of it first, and presses when he looks there.
    let (keys, turn) = steps(&mut bot, &me, 0.1, 1_000, None);
    assert!(keys == 0 && turn.abs() == TURN_RAD_PER_S * kin::TICK_S, "{keys} {turn}");
    assert_eq!(steps(&mut bot, &me, 0.02, 1_000, None), (0, 0.0), "he is there");
}

/// The games play what a man is told so long after the server has said it.
const TOLD_AFTER_MS: u32 = 350;

/// Whose place a man is to come to.
#[derive(Clone, Copy, Debug)]
enum Goal {
    Door,
    /// A motion of two.
    Meeting,
}

/// Walks a man, as the server reckons him, to a place so far from him, told how to go as the match tells him: whether he
/// stands at it, square to it, within 15 s.
fn comes_to_his_place(goal: Goal, far: f32, side: bool, calm: Option<CalmPace>) -> bool {
    let triangles = floor(0.0, 0.0, 40.0, 40.0, 0.0).to_vec();
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 40.0, 40.0], 0.25, Body::default()).with_client_walker(&triangles);
    let kin = kin::Kinematics::default();
    let ahead = kin::yaw_of([1.0, 0.0]);
    let from = Vec3::new(20.0, 0.0, 20.0);
    let to = from + if side { Vec3::new(0.0, 0.0, far) } else { Vec3::new(far, 0.0, 0.0) };
    let mut track = BodyTrack::default();
    track.fixed(fix(1_000, from, ahead), &kin, Some(&grid));
    track.tell_calm(1_000, calm);
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &Tuning::default());
    let mut pressed = None;
    (1..=300).any(|tick| {
        let clock = 1_000 + tick * TICK_MS;
        let is = *track.estimate().expect("reckoned");
        let me = PlaceView { feet: is.feet, yaw: is.yaw, velocity: is.velocity, ..on_the_slab(0.0, is.yaw, 0.0) };
        match goal {
            Goal::Door => bot.walking.door_work = Some(DoorWork::Steps { to, yaw: ahead, pressed }),
            Goal::Meeting => {
                let looks = vec![to + Vec3::new(3.0, 0.0, 0.0)];
                bot.playing.duty = Some(Duty::Meet(Post { at: to, looks, pace: None, pose: None, seat: None }));
                bot.reckoning.reckoned = Some((is, 0.0));
            }
        }
        let mut decision = Decision { keys: 0, turn: (0.0, 0.0) };
        work(&mut bot, &me, clock, &mut decision);
        if let Some(DoorWork::Steps { pressed: at, .. }) = bot.walking.door_work {
            pressed = at;
        }
        let told = calm.map(|pace| to_an_exact_place(pace, track.told_calm(), is.feet.distance_xz(to)));
        if told != track.told_calm() {
            track.tell_calm(clock + TOLD_AFTER_MS, told);
        }
        track.decided(clock, decision.keys, decision.turn, 0.0, &kin, Some(&grid));
        let is_square = kin::wrap(is.yaw - ahead).abs() <= 0.05;
        is.feet.distance_xz(to) <= 0.05 && is.velocity[0].hypot(is.velocity[1]) <= STANDS_MPS && is_square
    })
}

#[test]
fn a_man_comes_to_his_place_at_a_door_from_near_and_from_far_ahead_and_aside_calm_or_not() {
    let missed: Vec<(f32, bool, Option<CalmPace>)> = [0.5, 2.0, 5.7, 8.0]
        .into_iter()
        .flat_map(|far| [false, true].map(|side| (far, side)))
        .flat_map(|(far, side)| [None, Some(CalmPace::Walk), Some(CalmPace::Jog)].map(|calm| (far, side, calm)))
        .filter(|&(far, side, calm)| !comes_to_his_place(Goal::Door, far, side, calm))
        .collect();
    assert_eq!(missed, []);
}

/// From farther off than these the route brings him.
#[test]
fn a_calm_man_comes_to_his_place_of_a_motion_of_two_from_the_last_stretch() {
    let missed: Vec<(f32, bool, CalmPace)> = [0.2, 0.5, 0.95]
        .into_iter()
        .flat_map(|far| [false, true].map(|side| (far, side)))
        .flat_map(|(far, side)| [CalmPace::Walk, CalmPace::Jog].map(|calm| (far, side, calm)))
        .filter(|&(far, side, calm)| !comes_to_his_place(Goal::Meeting, far, side, Some(calm)))
        .collect();
    assert_eq!(missed, []);
}

#[test]
fn a_calm_man_walks_calmly_to_the_last_stretch_and_steps_from_there_on() {
    let (walk, exact) = (CalmPace::Walk, CalmPace::Exact);
    assert_eq!(to_an_exact_place(walk, Some(walk), 3.0), walk);
    assert_eq!(to_an_exact_place(walk, Some(walk), 1.0), exact);
    assert_eq!(to_an_exact_place(walk, Some(exact), 1.2), exact, "he turned away, and steps on");
}
