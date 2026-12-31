//! A bot that left the match and comes back, made anew ([`Bots::come_back`]).

use std::sync::Arc;

use super::*;
use crate::v026g::bots::commander::Wake;
use crate::v026g::bots::tests::soak::lone_field;
use crate::v026g::bots::zone_cost::ZoneArmour;
use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, bot_profile};
use survarium::v026g::maps::RuleMode;
use survarium::v026g::skills::modifier_index;

const ROLE: BotRole = BotRole::Support;
/// The place that leaves and comes back.
const PLACE: usize = 1;

/// Four bots of `sides` in the lobby's kits on `world`, all in the match. The third kit of the one that leaves guards
/// against zones as its other kits do not.
fn four(rule: RuleMode, sides: [Side; 4], world: Arc<World>) -> Bots {
    let who = BotIdentity { equipment: BotEquipment::of(BotTier::Mid, RusherKits::default()), role: ROLE };
    let bots = Bots::new(0xBAC, rule, 0, &sides, &[true; 4], &[Some(ROLE.name()); 4], Arc::new(Tuning::default()), Trace::none(0));
    let mut profiles: Vec<_> = (0..4).map(|place| bot_profile(place + 1, 0, who.role, who.equipment)).collect();
    profiles[PLACE].kits[2].modifiers[modifier_index("anomaly_damage").expect("a modifier")] = -0.5;
    let mut bots = bots.with_issued_kits(&[Some(who); 4], &profiles, None).expect("a bot can use its own kits");
    bots.map_ready(world);
    for place in 0..4 {
        bots.entered(place, true, 0);
    }
    bots
}

/// Polls from `from` to `to`, the worlds of every second showing the bodies of `places` alive, in the match since
/// `inserted`: the places that made inputs.
fn play(bots: &mut Bots, places: &[usize], inserted: u32, from: u32, to: u32) -> Vec<usize> {
    let mut made = Vec::new();
    for clock in (from..to).step_by(TICK_MS as usize) {
        if clock.is_multiple_of(1_000) {
            for &place in places {
                let at = [(10.0, 30.0), (14.0, 30.0), (70.0, 30.0), (72.0, 34.0)][place];
                let fix = Fix {
                    fall: None, controller: None, gates: None, jump: None, carried: None, time: clock, alive: true, inserted,
                    feet: Some(Vec3::new(at.0, 0.0, at.1)), yaw: 0.0, pitch: 0.0, keys: 0, speed: Some(0.0),
                };
                bots.fixed(place, fix, Some(1.0));
            }
        }
        let (inputs, _) = bots.poll(Clock { clock, time_left_s: 600.0, total_s: 900.0, match_runs: true });
        made.extend(inputs.iter().map(|input| input.place));
    }
    made
}

#[test]
fn a_bot_made_again_plays_in_the_kit_it_left_in_with_its_crews_present_skill() {
    let sides = [Side::FIRST, Side::FIRST, Side::SECOND, Side::SECOND];
    let mut bots = four(RuleMode::TeamDeathmatch, sides, soak_world());
    play(&mut bots, &[0, 1, 2, 3], 100, 50, 20_000);
    bots.entered(PLACE, false, 20_000);
    assert!(bots.bots[PLACE].is_none(), "a bot that left is forgotten");
    // What its crew plays at has moved since.
    let slot = bots.sides.slot_of(sides[PLACE]);
    bots.sides.crew_of_mut(slot).dial.skill = 0.3;
    let made = play(&mut bots, &[0, 2, 3], 100, 20_000, 25_000);
    assert!(!made.contains(&PLACE));

    let profile = bots.issued.as_ref().unwrap()[PLACE].clone();
    assert_ne!(ZoneArmour::of_profile(&profile, 0), ZoneArmour::of_profile(&profile, 2));
    bots.come_back(PLACE, Some(ROLE), 2, None, 25_000).expect("its kits arm it as before");
    let bot = bots.bots[PLACE].as_ref().expect("made again");
    assert_eq!(bot.gear.kit, 2, "the kit it left in");
    assert_eq!(bot.features.crossing.armour, Arc::new(ZoneArmour::of_profile(&profile, 2)));
    assert_eq!(bot.skill, 0.3);
    assert_eq!(bots.sides.crew_of(slot).dial.skill, 0.3, "no dial is made anew");
    bots.entered(PLACE, true, 25_000);

    let made = play(&mut bots, &[0, 1, 2, 3], 25_000, 25_000, 45_000);
    assert!(made.contains(&PLACE), "it makes inputs");
    assert!(bots.bots[PLACE].as_ref().unwrap().playing.running.is_some(), "it has a play");
    // A world's word on its kit reaches the new bot.
    bots.worn_kit(PLACE, 1, 45_000);
    assert_eq!(bots.bots[PLACE].as_ref().unwrap().gear.kit, 1);
}

/// Where every player is alone its side is its own: it starts as for a new round, and is thought about as soon as the bot's
/// life begins, not at its commander's next turn.
#[test]
fn a_lone_bot_made_again_gets_a_play_at_once() {
    let sides = [0, 1, 2, 3].map(Side::Lone);
    let mut bots = four(RuleMode::FreeForAll, sides, lone_field());
    play(&mut bots, &[0, 1, 2, 3], 100, 50, 20_000);
    bots.entered(PLACE, false, 20_000);
    play(&mut bots, &[0, 2, 3], 100, 20_000, 21_000);
    // Its commander's turn is far off, and it remembers what happened before.
    let slot = bots.sides.slot_of(sides[PLACE]);
    bots.sides.side_mut(slot).clock.wake(Wake::At(60_000));
    bots.sides.side_mut(slot).knowledge.stolen.thefts_match = 3;
    bots.come_back(PLACE, Some(ROLE), 0, None, 21_000).expect("its kits arm it as before");
    assert_eq!(bots.sides.side_mut(slot).knowledge.stolen.thefts_match, 0);
    bots.entered(PLACE, true, 21_000);
    let made = play(&mut bots, &[0, 1, 2, 3], 21_000, 21_000, 23_000);
    assert!(made.contains(&PLACE), "it makes inputs");
    assert!(bots.bots[PLACE].as_ref().unwrap().playing.running.is_some(), "it has a play");
}
