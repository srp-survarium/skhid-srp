use mapdata::Vec3;

use super::super::tests::on_the_slab;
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
