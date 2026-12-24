//! A bot at the start of a match with a twist: armed by the kits every one of its versions deals, whatever its role's own were.

use survarium::v026g::cowboy::Variation;
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, bot_profile};
use survarium::v026g::match_msgs::static_info::MatchProfile;
use survarium::v026g::pistols::{self, Pair};
use survarium::v026g::racket;
use survarium::v026g::roulette::{Band, Hand};
use survarium::v026g::twist::Armed;

use super::super::super::bot_state::NextKit;
use super::super::super::guns::loaded_kits;
use super::super::super::reflex::WeaponKind;
use super::*;

/// Rolls from a seed: the same seed, the same rolls.
pub(super) fn rolls(seed: u64) -> impl FnMut(usize) -> usize {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    move |n| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % n.max(1)
    }
}

/// Supports of the middle tier, one for each of `sides`, armed by `twist`, in a match of it.
pub(in crate::v026g::bots) fn in_a_match_of(twist: Armed, sides: &[Side]) -> Bots {
    let who = BotIdentity { equipment: BotEquipment::of(BotTier::Mid, RusherKits::default()), role: BotRole::Support };
    let mut profile = bot_profile(1, 0, who.role, who.equipment);
    twist.arm(&mut profile);
    let (driven, roles) = (vec![true; sides.len()], vec![Some(who.role.name()); sides.len()]);
    Bots::new(
        0x424, survarium::v026g::maps::RuleMode::FreeForAll, 1,
        sides, &driven, &roles, Arc::new(Tuning::default()), Trace::none(0),
    )
    .with_issued_kits(&vec![Some(who); sides.len()], &vec![profile; sides.len()], None)
    .expect("a bot can use every kit of a twist")
    .with_twist(Some(twist))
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

/// Roulette and Pistols deal everyone the same kits: a bot draws one for every life, once a life, by the shares of its twist, of the kits
/// the match loads and with a round left. Its choice stands until it draws another.
#[test]
fn a_bot_draws_its_kit_for_every_life_of_a_dealt_hand() {
    const LIVES: usize = 20_000;
    let rolls = || rolls(3);
    for (twist, spent, shares) in [
        (Armed::Roulette(Hand::deal(Band::Low, &mut rolls())), None, [0.69, 0.21, 0.10]),
        (Armed::Roulette(Hand::deal(Band::Low, &mut rolls())), Some(0), [0.0, 0.677, 0.323]),
        (Armed::Pistols(Pair::deal(pistols::Band::Low, &mut rolls())), None, [0.65, 0.35, 0.0]),
    ] {
        let mut bots = in_a_match_of(twist, &[Side::Lone(0)]);
        let bot = bots.bots[0].as_mut().unwrap();
        let mut lives = [0_usize; 3];
        for _ in 0..LIVES {
            if let Some(kit) = spent {
                set_left(bot, kit, 0);
            }
            let (before, chosen) = (bot.gear.kit_chosen, bot.pick_kit().map(|(kit, ..)| kit));
            assert_ne!(chosen, Some(before), "{twist:?}: a choice that changes nothing is none");
            assert_eq!(bot.gear.kit_chosen, chosen.unwrap_or(before));
            assert_eq!(bot.pick_kit(), None, "{twist:?}: one draw a life");
            bot.new_life(LifeSkill::even(0.5), None, Vec3::ZERO);
            assert_eq!(bot.gear.kit, chosen.unwrap_or(before));
            lives[bot.gear.kit] += 1;
        }
        for (kit, share) in shares.into_iter().enumerate() {
            let drawn = lives[kit] as f32 / LIVES as f32;
            assert!((drawn - share).abs() < 0.015, "{twist:?} kit {kit}: {drawn} of its lives, not {share}");
        }
    }
}

/// A step of the poll picks it, once play has begun, and keeps each choice for the games: a kit other than the one chosen before.
#[test]
fn a_drawn_kit_is_a_choice_the_games_are_told() {
    let mut bots = in_a_match_of(Armed::Pistols(Pair::deal(pistols::Band::Low, &mut rolls(3))), &[Side::Lone(0)]);
    bots.entered(0, true, 0);
    let mut notes = Vec::new();
    let mut lives = |bots: &mut Bots, playing| {
        for _ in 0..50 {
            bots.next_kit(0, &Clock { clock: 1_000, time_left_s: 600.0, total_s: 900.0, match_runs: playing }, &mut notes);
            bots.bots[0].as_mut().unwrap().new_life(LifeSkill::even(0.5), None, Vec3::ZERO);
        }
        bots.take_kit_choices()
    };
    assert!(lives(&mut bots, false).is_empty(), "before play begins");
    let picked = lives(&mut bots, true);
    assert_eq!(picked.first(), Some(&(0, 1)), "from the first kit to the second");
    assert!(picked.windows(2).all(|two| two[0].1 != two[1].1), "{picked:?}");
    assert_eq!(notes.len(), picked.len());
}

/// Racket and Saloon change the guns of a player's own kits, and a match of no twist has the lobby's: a bot keeps its kit until it is
/// spent, and draws no number for it.
#[test]
fn a_bot_draws_no_kit_of_its_own() {
    let changed = racket::Gun::ALL.map(Armed::Racket).into_iter().chain([Variation::WinchesterAndColt, Variation::Colt].map(Armed::Cowboy));
    for twist in changed.map(Some).chain([None]) {
        let mut bots = in_a_match_of(Armed::Cowboy(Variation::Colt), &[Side::Lone(0)]).with_twist(twist);
        let bot = bots.bots[0].as_mut().unwrap();
        let stream = bot.rng.state();
        assert_eq!(bot.gear.next_kit, NextKit::WhenSpent, "{twist:?}");
        assert_eq!(bot.pick_kit(), None, "{twist:?}");
        assert_eq!(bot.rng.state(), stream, "{twist:?}");
    }
}

/// A Winchester has iron sights: a bot that plays alone fights with it at the rifles' distances, one of a team at the snipers' until
/// `combat.band_by_sights` is on. The others read his gun by its sights where every player is alone, and in a match of two teams never.
#[test]
fn a_saloon_bot_alone_fights_at_a_rifles_distance() {
    let mut tuning = Tuning::default();
    let bands = tuning.aim.combat.clone();
    for (side, by_sights, kind) in [
        (Side::Lone(0), false, WeaponKind::IronSniper),
        (Side::FIRST, false, WeaponKind::Sniper),
        (Side::FIRST, true, WeaponKind::IronSniper),
    ] {
        tuning.aim.combat.band_by_sights = by_sights;
        let mut bots = in_a_match_of(Armed::Cowboy(Variation::WinchesterAndColt), &[side]);
        let bot = bots.bots[0].as_ref().unwrap();
        let gun = bot.reflex.held_gun();
        assert_eq!(gun.item, "winchester_1894");
        assert_eq!(bot.weapon(&[], &tuning), Some(kind), "{side:?}, by sights {by_sights}");
        let shown = Some(WeaponKind::of_gun(gun));
        let read = Some(if side.team().is_none() { WeaponKind::IronSniper } else { WeaponKind::Sniper });
        bots.set_weapon(0, shown);
        assert_eq!(bots.features.weapons, [read], "{side:?}: to the others");
        bots.set_weapons(vec![shown]);
        assert_eq!(bots.features.weapons, [read], "{side:?}: to the others, at the start");
    }
    assert_eq!(bands.band(WeaponKind::IronSniper), bands.band_rifle);
    // Its own rifle, and a sniper's with a scope, are what they are.
    for (gun, kind) in [("ak_74n", WeaponKind::Rifle), ("sv_98", WeaponKind::Sniper), ("mosin_nagant", WeaponKind::IronSniper)] {
        assert_eq!(WeaponKind::of_gun(super::super::super::guns::gun(gun).unwrap()), kind, "{gun}");
    }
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
                .with_issued_kits(&[Some(who)], std::slice::from_ref(&profile), None)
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
