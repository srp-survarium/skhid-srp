//! A bot at the start of a match with a twist: armed by the kits every one of its versions deals, whatever its role's own were.

use survarium::v026g::cowboy::Variation;
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, bot_profile};
use survarium::v026g::match_msgs::static_info::MatchProfile;
use survarium::v026g::pistols::{self, Pair};
use survarium::v026g::racket;
use survarium::v026g::roulette::{Band, Hand};
use survarium::v026g::twist::Armed;

use super::super::super::guns::loaded_kits;
use super::*;

/// Rolls from a seed: the same seed, the same rolls.
pub(super) fn rolls(seed: u64) -> impl FnMut(usize) -> usize {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    move |n| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % n.max(1)
    }
}

/// Every version of every twist, the drawn ones by `seeds` seeds a band.
pub(in super::super) fn every_twist(seeds: u64) -> Vec<Armed> {
    let mut all = Vec::new();
    all.extend(racket::Gun::ALL.map(Armed::Racket));
    all.extend([Variation::WinchesterAndColt, Variation::Colt].map(Armed::Cowboy));
    for seed in 0..seeds {
        all.extend(Band::ALL.map(|band| Armed::Roulette(Hand::deal(band, &mut rolls(seed)))));
        all.extend(pistols::Band::ALL.map(|band| Armed::Pistols(Pair::deal(band, &mut rolls(seed)))));
    }
    all
}

/// The gun and its ammunition's rounds in kit `number` of `profile`, by its slots `weapon` and the two after it.
fn dealt(profile: &MatchProfile, number: usize, weapon: usize) -> Option<(&'static str, u32)> {
    let slots = &profile.kits[number].slots;
    let (index, _) = slots[weapon]?;
    let gun = Dictionary::shared().item(profile.items[usize::from(index)].dict_id)?;
    let rounds = [weapon + 1, weapon + 2].iter().filter_map(|&slot| slots[slot]).map(|(_, count)| u32::from(count)).sum();
    Some((gun.name.as_str(), rounds))
}

/// Every bot the lobby makes can play every version of every twist, and holds in each kit what the match dealt it: the gun, a
/// life's rounds, the pistol beside it.
#[test]
fn a_bot_holds_what_a_twist_dealt_it() {
    assert!(every_bot_holds_what_every_twist_deals() > 0, "Saloon's Colt beside the Winchester");
}

/// The same with the guns of the players' data. No bot has a pistol there: their skills hold Deep Pockets, with which a kit
/// carries one weapon, so Saloon gives them the Winchester alone.
#[test]
#[ignore = "needs the live game data (SRP_GAME_DATA)"]
fn on_the_live_data_a_bot_holds_what_a_twist_dealt_it() {
    survarium::v026g::game_data::init().expect("SRP_GAME_DATA names the server's game data");
    assert_eq!(every_bot_holds_what_every_twist_deals(), 0);
}

/// How many of the kits have a pistol.
fn every_bot_holds_what_every_twist_deals() -> u32 {
    let mut pistols = 0;
    for tier in BotTier::ALL {
        for role in BotRole::ALL {
            let who = BotIdentity { equipment: BotEquipment::of(tier, RusherKits::default()), role };
            for twist in every_twist(6) {
                let mut profile = bot_profile(1, 0, role, who.equipment);
                twist.arm(&mut profile);
                let at = format!("{tier} {role} {twist:?}");
                let bots = Bots::new(
                    0x423, survarium::v026g::maps::RuleMode::Batteries, 1,
                    &[Side::FIRST], &[true], &[Some(role.name())], Arc::new(Tuning::default()), Trace::none(0),
                )
                .with_issued_kits(&[Some(who)], std::slice::from_ref(&profile))
                .unwrap_or_else(|why| panic!("{at}: {why:?}"));
                let bot = bots.bots[0].as_ref().unwrap();
                for number in loaded_kits(&profile) {
                    let arms = bot.gear.kits[number].unwrap().arms;
                    let (gun, rounds) = arms.primary;
                    assert_eq!(Some((gun.item, rounds)), dealt(&profile, number, 7), "{at} kit {number}");
                    assert!(rounds >= gun.magazine, "{at} kit {number}: {rounds} rounds of {}", gun.item);
                    let beside = dealt(&profile, number, 10).filter(|&(_, rounds)| rounds > 0);
                    assert_eq!(arms.pistol.map(|(gun, rounds)| (gun.item, rounds)), beside, "{at} kit {number}");
                    pistols += u32::from(beside.is_some());
                }
                assert_eq!(bot.reflex.held_gun().item, dealt(&profile, 0, 7).unwrap().0, "{at}: its first life's");
            }
        }
    }
    pistols
}
