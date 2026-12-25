use mapdata::Vec3;

use super::super::tests::on_the_slab;
use super::*;
use crate::v026g::bots::side::Side;
use crate::v026g::bots::tuning::Tuning;

#[test]
fn hands_at_a_handle_hold_a_man_turn_him_to_the_door_and_keep_his_fire() {
    let me = on_the_slab(52.0, 0.0, 0.0);
    let mut bot = Bot::new(1, 0, Side::FIRST, None, &Tuning::default());
    bot.walking.door_work = Some(DoorWork { at: me.feet + Vec3::new(1.0, 0.0, 0.0), until: 2_000 });
    let wants = key::FORWARD | key::FIRE | key::CROUCH;
    let mut decision = Decision { keys: wants, turn: (0.0, 0.1) };
    work(&mut bot, &me, 1_000, &mut decision);
    assert_eq!(decision.keys, key::CROUCH, "he stays down, and neither walks nor shoots");
    assert_eq!(decision.turn.1, 0.0);
    assert!(decision.turn.0.abs() == TURN_RAD, "the door is a quarter turn aside");

    decision = Decision { keys: wants, turn: (0.0, 0.1) };
    work(&mut bot, &me, 2_000, &mut decision);
    assert_eq!((decision.keys, decision.turn), (wants, (0.0, 0.1)), "his hands are free again");
    assert!(bot.walking.door_work.is_none());
}
