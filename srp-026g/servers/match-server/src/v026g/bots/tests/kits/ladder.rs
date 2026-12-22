//! A bot on Arms Race's ladder: the gun of each rung of a real race, its rounds, and what a world's pickup record moves.

use survarium::v026g::arms_race::{self, Gun as RungGun, LadderGun, Race, Tier};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::item_params::item_params;
use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, bot_profile};
use survarium::v026g::match_msgs::static_info::MatchProfile;

use super::super::super::guns::{Gun, first_kit, on_rung};
use super::twists::rolls;
use super::*;

/// Who the bot is.
fn support() -> BotIdentity {
    BotIdentity { equipment: BotEquipment::of(BotTier::Mid, RusherKits::default()), role: BotRole::Support }
}

/// A race and the profile a bot of the support's role has in it.
fn race(tier: Tier, seed: u64) -> (Race, MatchProfile) {
    let race = Race::draw(tier, &mut rolls(seed)).expect("a race");
    let mut profile = bot_profile(1, 0, support().role, support().equipment);
    arms_race::arm(&mut profile, &race);
    (race, profile)
}

/// A match of one bot in it.
fn racing(race: &Race, profile: &MatchProfile) -> Bots {
    let profiles = std::slice::from_ref(profile);
    Bots::new(
        0x420, survarium::v026g::maps::RuleMode::Batteries, 1,
        &[Side::FIRST], &[true], &[Some(support().role.name())], Arc::new(Tuning::default()), Trace::none(0),
    )
    .with_issued_kits(&[Some(support())], profiles)
    .and_then(|bots| bots.with_ladder(race.ladder(), profiles))
    .expect("a bot can hold every gun of the ladder")
}

fn name(dict_id: u16) -> &'static str {
    &Dictionary::shared().item(dict_id).unwrap().name
}

/// The rounds of a clip of the ammunition `ammo`, and the bags one takes.
fn clips(ammo: u16) -> (u32, u32) {
    let params = item_params(ammo).unwrap();
    (params.clip_size, params.required_bags)
}

fn bot(bots: &mut Bots) -> &mut Bot {
    bots.bots[0].as_mut().unwrap()
}

/// The rounds its gun has fired are gone.
fn fire(bot: &mut Bot, rounds: u32) {
    bot.reflex.hands().primary.rounds -= rounds;
}

/// Up a real ladder, rung by rung as the worlds show it: the rung's gun with its dress, its own ammunition in the clips the
/// kit's bags carry, whole again at each change; and the next life has the rung's gun, whole.
#[test]
fn each_rung_is_its_own_gun_with_its_own_rounds() {
    climb_ladders();
}

/// The same with the guns of the players' data.
#[test]
#[ignore = "needs the live game data (SRP_GAME_DATA)"]
fn on_the_live_data_each_rung_is_its_own_gun_with_its_own_rounds() {
    survarium::v026g::game_data::init().expect("SRP_GAME_DATA names the server's game data");
    climb_ladders();
}

fn climb_ladders() {
    for tier in Tier::ALL {
        for seed in 0..12 {
            let (race, profile) = race(tier, seed);
            let mut bots = racing(&race, &profile);
            let first = race.ladder().gun(RungGun::FIRST);
            let (clip, clip_bags) = clips(first.ammo);
            let (_, issued) = profile.kits[0].slots[8].unwrap();
            let bags = u32::from(issued) / clip * clip_bags;
            for (gun, rung) in race.ladder().guns() {
                let at = format!("{tier:?} {seed}, gun {}: {} with {}", gun.get() + 1, name(rung.gun), name(rung.ammo));
                let moved = bots.hold_rung(0, gun, None, 1_000);
                assert_eq!(moved.len(), usize::from(gun != RungGun::FIRST), "{at}");
                let bot = bot(&mut bots);
                assert_eq!(bot.reflex.held_gun().item, name(rung.gun), "{at}");
                let (clip, clip_bags) = clips(rung.ammo);
                let rounds = bags / clip_bags * clip;
                assert_eq!((bot.reflex.left(), bot.ammo().whole), (rounds, rounds), "{at}");
                let store = profile.items[usize::from(rung.ammo_item)].condition_or_stack;
                assert_eq!(bot.kit_left(0), store, "{at}");
                assert_eq!(bot.ammo().storage, store - rounds, "{at}: what a resupply can give");
                // Its magazine empty, then a life later: the same gun, whole.
                let loaded = rounds.min(bot.reflex.held_gun().magazine);
                fire(bot, loaded);
                bot.new_life(0.5, None, Vec3::ZERO);
                assert_eq!((bot.reflex.held_gun().item, bot.reflex.left()), (name(rung.gun), rounds), "{at}");
                fire(bot, 1);
            }
        }
    }
}

/// A rung's dress is the gun's own: the numbers its client fires it with are those of the item with its rolled modifications.
#[test]
fn a_rungs_gun_has_its_dress() {
    let mut dressed = 0;
    for seed in 0..12 {
        let (race, profile) = race(Tier::Full, seed);
        let mut bots = racing(&race, &profile);
        for (gun, rung) in race.ladder().guns() {
            bots.hold_rung(0, gun, None, 1_000);
            let held = bot(&mut bots).reflex.held_gun();
            let weapon = survarium::v026g::weapons::weapon(rung.gun).unwrap();
            let worn = Gun::of(&weapon.with_mods(&race.dress(gun).modifications()));
            // What only the gun's own modifications change: neither a skill nor the armour has a part in it.
            let own = |gun: &Gun| (gun.magazine, gun.rpm, gun.dispersion, gun.bullet_damage, gun.optic);
            assert_eq!(own(held), own(&worn), "{seed}: {}", held.item);
            dressed += u32::from(own(held) != own(&Gun::of(weapon)));
        }
    }
    assert!(dressed > 0, "no gun of the test data's ladders wears a modification that shows here");
}

/// The world says how many rounds the client put in its hands, where it shows them: the ledger starts from that.
#[test]
fn a_change_of_gun_takes_the_worlds_count() {
    let (race, profile) = race(Tier::Full, 1);
    let mut bots = racing(&race, &profile);
    let second = RungGun::FIRST.next().unwrap();
    assert_eq!(bots.hold_rung(0, second, Some(7), 1_000).len(), 1);
    let bot = bot(&mut bots);
    assert_eq!((bot.reflex.left(), bot.gear.life_carried), (7, 7));
    let whole = bot.kit_left(0);
    fire(bot, 2);
    assert_eq!(bot.kit_left(0), whole - 2, "only the rounds fired are gone");
}

/// A world that shows the gun it has changes nothing: the rounds fired stay fired. Nor is there a rung in a match of no ladder.
#[test]
fn the_same_rung_again_and_no_ladder_move_nothing() {
    let (race, profile) = race(Tier::Full, 2);
    let mut bots = racing(&race, &profile);
    let third = RungGun::new(2).unwrap();
    bots.hold_rung(0, third, None, 1_000);
    let left = {
        let bot = bot(&mut bots);
        fire(bot, 1);
        bot.reflex.left()
    };
    assert!(bots.hold_rung(0, third, None, 3_000).is_empty());
    assert_eq!(bot(&mut bots).reflex.left(), left);

    let mut plain = Bots::new(
        0x421, survarium::v026g::maps::RuleMode::Batteries, 1,
        &[Side::FIRST], &[true], &[Some(support().role.name())], Arc::new(Tuning::default()), Trace::none(0),
    )
    .with_issued_kits(&[Some(support())], std::slice::from_ref(&profile))
    .unwrap();
    let held = bot(&mut plain).reflex.held_gun().item;
    assert!(plain.hold_rung(0, third, None, 1_000).is_empty());
    assert_eq!(bot(&mut plain).reflex.held_gun().item, held);
}

/// The battery's rung: a respawn there has the kit's own gun in the slot again (its record has no pick), which is the first.
#[test]
fn a_slot_with_its_own_gun_again_is_the_first_rungs() {
    let (race, profile) = race(Tier::Full, 3);
    let mut bots = racing(&race, &profile);
    let issued = bot(&mut bots).gear.kits[0].unwrap();
    bots.hold_rung(0, RungGun::LAST, None, 1_000);
    assert_ne!(bot(&mut bots).reflex.held_gun().item, issued.arms.primary.0.item);
    assert_eq!(bots.hold_rung(0, RungGun::FIRST, None, 5_000).len(), 1);
    let bot = bot(&mut bots);
    assert!(std::ptr::eq(bot.gear.kits[0].unwrap().arms, issued.arms));
    assert_eq!(bot.reflex.left(), issued.arms.primary.1);
}

/// A ladder with a gun the game data has no weapon of leaves the match without bots, and says whose kit.
#[test]
fn a_ladder_a_bot_cannot_hold_says_why() {
    let (race, mut profile) = race(Tier::Full, 4);
    let ammo = race.ladder().gun(RungGun::LAST).ammo;
    profile.items[usize::from(race.ladder().gun(RungGun::LAST).gun_item)].dict_id = ammo;
    let profiles = std::slice::from_ref(&profile);
    let bots = Bots::new(
        0x422, survarium::v026g::maps::RuleMode::Batteries, 1,
        &[Side::FIRST], &[true], &[Some(support().role.name())], Arc::new(Tuning::default()), Trace::none(0),
    )
    .with_issued_kits(&[Some(support())], profiles)
    .and_then(|bots| bots.with_ladder(race.ladder(), profiles));
    assert_eq!(bots.err(), Some((0, super::super::super::guns::ArmError::UnknownWeapon { kit: 0, dict_id: ammo })));
}

/// The profile of a rung is the holder's own but for the gun and its ammunition: the kit by its number, the armour, the pockets
/// and the skills. A rung of a kit the profile has not is the profile.
#[test]
fn a_rungs_profile_is_the_holders_kit_with_that_gun() {
    let (race, profile) = race(Tier::Ten, 5);
    let rung: LadderGun = race.ladder().gun(RungGun::LAST);
    let on = on_rung(&profile, 0, &rung);
    assert_eq!(first_kit(&on), Some(0));
    assert_eq!(on.items, profile.items);
    for slot in 0..profile.kits[0].slots.len() {
        let held = on.kits[0].slots[slot].map(|(index, _)| index);
        match slot {
            7 => assert_eq!(held, Some(u16::from(rung.gun_item))),
            8 => assert_eq!(held, Some(u16::from(rung.ammo_item))),
            _ => assert_eq!(on.kits[0].slots[slot], profile.kits[0].slots[slot], "slot {slot}"),
        }
    }
    assert_eq!(on.kits[0].modifiers, profile.kits[0].modifiers);
    assert_eq!(on.kits[1..], profile.kits[1..]);
    assert_eq!(on_rung(&profile, 9, &rung), profile);
}
