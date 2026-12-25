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
fn a_man_who_is_to_take_a_door_walks_to_his_place_with_the_keys_that_lead_there() {
    // Looking along +x: ahead is +x, and his left is +z.
    let yaw = kin::yaw_of([1.0, 0.0]);
    let mut me = on_the_slab(52.0, yaw, 0.0);
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &Tuning::default());
    let pressed = |bot: &mut Bot, me: &PlaceView, x: f32, z: f32| {
        bot.walking.door_work = Some(DoorWork::Steps { to: me.feet + Vec3::new(x, 0.0, z), yaw });
        let mut decision = Decision { keys: key::SPRINT | key::CROUCH | key::FIRE, turn: (0.0, 0.0) };
        work(bot, me, 0, &mut decision);
        decision.keys
    };
    assert_eq!(pressed(&mut bot, &me, 1.0, 0.0), key::FORWARD);
    assert_eq!(pressed(&mut bot, &me, -1.0, 0.0), key::BACK);
    assert_eq!(pressed(&mut bot, &me, 0.0, -1.0), key::RIGHT);
    assert_eq!(pressed(&mut bot, &me, 1.0, 1.0), key::FORWARD | key::LEFT);
    assert_eq!(pressed(&mut bot, &me, 0.01, -0.01), 0, "he is there");
    // At 1 m/s his stop takes him 0.125 m on.
    me.velocity = [1.0, 0.0];
    assert_eq!(pressed(&mut bot, &me, 0.12, 0.0), 0, "he comes to rest there as he is");
    assert_eq!(pressed(&mut bot, &me, 0.0, 0.0), key::BACK, "he would go past it");
}
