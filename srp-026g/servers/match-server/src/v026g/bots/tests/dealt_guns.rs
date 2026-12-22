//! Every gun a match can deal a bot, by a twist or by Arms Race's ladder, with every ammunition it can come with: the rows the
//! bots fire it by are its own, and a gun without one is named here before a match deals it.

use std::collections::BTreeSet;

use survarium::v026g::arms_race::{self, Tier};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, bot_profile};
use survarium::v026g::weapons;

use super::super::guns::{self, Gun, Handling, WeaponClass, loaded_kits};
use super::super::recoil::kicks;
use super::super::reflex::{EnemyShot, WeaponKind};
use super::super::shot_reach::reach_of_item;
use super::super::tuning::CombatTuning;
use super::kits::twists::every_twist;

/// A gun and its ammunition, by their items.
type Dealt = (u16, u16);

/// Every gun Arms Race's ladder can hold, each with every ammunition it can come with: the ladder's own draw
/// ([`arms_race::draw`]), once for each answer of the first roll of a part, over every answer of the ammunitions' rolls. The first
/// gun of a part is any of its strengths', and the parts together take every strength.
fn of_the_ladder() -> BTreeSet<Dealt> {
    const PARTS: [usize; 3] = [0, arms_race::GUNS_A_PART, 2 * arms_race::GUNS_A_PART];
    const GUNS: usize = 3 * arms_race::GUNS_A_PART;
    let mut dealt = BTreeSet::new();
    for part in PARTS {
        let (mut gun, mut guns) = (0, 1);
        while gun < guns {
            let (mut ammo, mut kinds) = (0, 1);
            while ammo < kinds {
                let mut roll = 0;
                let ladder = arms_race::draw(Tier::Full, &mut |n| {
                    let at = roll;
                    roll += 1;
                    if at == part {
                        guns = n;
                        gun
                    } else if at < GUNS {
                        0
                    } else {
                        kinds = kinds.max(n);
                        ammo % n
                    }
                });
                dealt.extend(ladder.expect("a ladder").guns().map(|(_, rung)| (rung.gun, rung.ammo)));
                ammo += 1;
            }
            gun += 1;
        }
    }
    dealt
}

/// The guns of every twist's kits, both weapon slots, as a bot's profile has them: every version, the drawn ones by `seeds`.
fn of_the_twists(seeds: u64) -> BTreeSet<Dealt> {
    let mut dealt = BTreeSet::new();
    for twist in every_twist(seeds) {
        let mut profile = bot_profile(1, 0, BotRole::Support, BotEquipment::of(BotTier::Mid, RusherKits::default()));
        twist.arm(&mut profile);
        for number in loaded_kits(&profile) {
            let item = |slot: usize| Some(profile.items[usize::from(profile.kits[number].slots[slot]?.0)].dict_id);
            for weapon in [7, 10] {
                let Some(gun) = item(weapon) else { continue };
                dealt.extend([weapon + 1, weapon + 2].into_iter().filter_map(item).map(|ammo| (gun, ammo)));
            }
        }
    }
    dealt
}

/// What the bots lack to fight with gun `gun` and ammunition `ammo`, or against it.
fn missing(tuning: &CombatTuning, (gun, ammo): Dealt) -> Vec<String> {
    let dictionary = Dictionary::shared();
    let mut lacks = Vec::new();
    let mut need = |has: bool, what: &str| {
        if !has {
            lacks.push(what.to_owned());
        }
    };
    let Some(weapon) = weapons::weapon(gun) else { return vec!["its numbers".to_owned()] };
    let Some(row) = guns::gun(weapon.name) else { return vec!["its row".to_owned()] };
    let ammo = &dictionary.item(ammo).expect("a dealt ammunition").name;
    need(!WeaponKind::by_fallback(weapon.kind, weapon.category), "a kind the bots know its type by");
    need(row.magazine > 0 && row.rpm > 0, "rounds and a rate");
    need(row.show_ms > 0 && row.hide_ms > 0 && row.aim_ms > 0, "the times it is drawn, put away and aimed in");
    need(reload_ms(row) > 0, "a reload's time");
    let range = tuning.fire_range_m(row, f32::INFINITY);
    need((10.0..=120.0).contains(&range), "a range");
    // One press, one round: a queue of a few is fired by the press, and the bots' count would lose the rest.
    need(row.auto || weapon.first_fire_mode == 1, "a first fire mode the bots count");
    need(reach_of_item(dictionary, gun).is_some(), "how far its shot is heard");
    need(kicks().iter().any(|kick| kick.item == weapon.name), "its own kick");
    need(EnemyShot::named(weapon.name, ammo).is_some(), "its shot as an enemy's");
    lacks
}

/// The time to fill it from empty.
fn reload_ms(gun: &Gun) -> u32 {
    gun.reload_ms(0, gun.magazine)
}

/// The guns of `dealt` that lack something, each with what.
fn lacking(dealt: &BTreeSet<Dealt>) -> Vec<String> {
    let tuning = CombatTuning::default();
    let name = |id: u16| &Dictionary::shared().item(id).unwrap().name;
    dealt
        .iter()
        .map(|&pair| (pair, missing(&tuning, pair)))
        .filter(|(_, lacks)| !lacks.is_empty())
        .map(|((gun, ammo), lacks)| format!("{gun} {} with {}: no {}", name(gun), name(ammo), lacks.join(", no ")))
        .collect()
}

#[test]
fn every_gun_a_match_can_deal_has_its_rows() {
    let (ladder, twists) = (of_the_ladder(), of_the_twists(40));
    assert_eq!(lacking(&ladder), [""; 0], "Arms Race's ladder and Roulette's pool");
    assert_eq!(lacking(&twists), [""; 0], "the twists");
    // The ladder's draw has the whole pool: whatever the twists drew from it is in it. Racket's and Saloon's guns are their own.
    let guns = |dealt: &BTreeSet<Dealt>| dealt.iter().map(|&(gun, _)| gun).collect::<BTreeSet<_>>();
    let own: BTreeSet<u16> = survarium::v026g::racket::Gun::ALL
        .map(|gun| survarium::v026g::racket::Arms::shared(gun).gun())
        .into_iter()
        .chain([survarium::v026g::cowboy::WINCHESTER, survarium::v026g::cowboy::COLT].map(|name| weapons::weapon_named(name).unwrap().dict_id))
        .collect();
    let left: Vec<u16> = guns(&twists).difference(&guns(&ladder)).copied().filter(|gun| !own.contains(gun)).collect();
    assert_eq!(left, [0; 0], "drawn by a twist, never by the ladder");
}

/// A gun of each class is in the pool, so the test above reads each class's rows.
#[test]
fn the_pool_has_a_gun_of_each_class() {
    use WeaponClass::*;
    let classes: Vec<WeaponClass> =
        of_the_ladder().iter().filter_map(|&(gun, _)| Some(guns::gun(weapons::weapon(gun)?.name)?.class)).collect();
    for class in [Pistol, Smg, Rifle, MachineGun, Shotgun, Marksman, Bolt] {
        assert!(classes.contains(&class), "{}", class.name());
    }
}

/// The same over the server's own game data, with a table of what the bots fire each gun by.
#[test]
#[ignore = "needs the live game data (SRP_GAME_DATA)"]
fn on_the_live_data_every_gun_a_match_can_deal_has_its_rows() {
    survarium::v026g::game_data::init().expect("SRP_GAME_DATA names the server's game data");
    let tuning = CombatTuning::default();
    let mut dealt = of_the_ladder();
    dealt.extend(of_the_twists(40));
    println!("  id gun                        class     range m  fired as          cycle ms  magazine  reload ms  heard m  its ammunitions");
    let guns: BTreeSet<u16> = dealt.iter().map(|&(gun, _)| gun).collect();
    for &dict_id in &guns {
        let weapon = weapons::weapon(dict_id).unwrap();
        let gun = guns::gun(weapon.name).unwrap();
        let fired = match gun.handling {
            Handling::Burst(class) => format!("bursts ({class:?})"),
            Handling::Semi => "a press a round".to_owned(),
            Handling::Bolt => "bolt or pump".to_owned(),
            Handling::Barrels => "two barrels".to_owned(),
        };
        println!(
            "{dict_id:>5} {:<25} {:<9} {:>7.0}  {fired:<16} {:>9}  {:>8}  {:>9}  {:>7.0}  {}",
            weapon.name,
            gun.class.name(),
            tuning.fire_range_m(gun, f32::INFINITY),
            gun.cycle_ms(),
            gun.magazine,
            reload_ms(gun),
            reach_of_item(Dictionary::shared(), dict_id).unwrap_or(0.0),
            dealt.iter().filter(|(gun, _)| *gun == dict_id).count(),
        );
    }
    println!("{} guns, {} with their ammunitions", guns.len(), dealt.len());
    let lacks = lacking(&dealt);
    assert!(lacks.is_empty(), "{}", lacks.join("\n"));
}
