//! The tested gun and the player's range profile ([`tested_gun`], [`range_profile`]): an owned gun
//! as it is, a sandbox build on a shop gun, an overloaded kit relieved on its armour only, every
//! bad module refused; and the range match of a setup ([`range_match`]).

use session::v026g::account::Upgrade;
use session::v026g::{Account, wire};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::item_params;
use survarium::v026g::lobby::range::{AskBuild, AskGun, AskSide, RangeAsk};
use survarium::v026g::match_msgs::static_info::{KIT_NOT_LOADED, KIT_USABLE};
use survarium::v026g::weapon_modules::{Kind, Modules, fixtures};

use survarium::v026g::loadouts::{BotRole, BotTier, POCKET_SLOTS};
use survarium::v026g::shooting_range::{TARGETS, target_equipment, target_profile, target_role};

use super::*;

fn dict(name: &str) -> u16 {
    Dictionary::shared().item_named(name).unwrap_or_else(|| panic!("no {name}")).dict_id
}

fn is_gun(dict_id: u16) -> bool {
    Dictionary::shared().fits(dict_id, 7) && item_params::item_params(dict_id).is_some_and(|params| params.gun.is_some())
}

/// A gun the shop sells that `account` does not own, the heaviest of them when `heaviest`.
fn shop_gun(account: &Account, heaviest: bool) -> u16 {
    let owned: Vec<u16> = account.inventory.iter().map(|item| item.dict_id).collect();
    let mut guns: Vec<u16> = shop_offers::price_list()
        .iter()
        .map(|price| price.dict_id)
        .filter(|&id| is_gun(id) && !owned.contains(&id) && default_ammo(id).is_some())
        .collect();
    guns.dedup();
    if heaviest {
        guns.sort_by(|a, b| item_params::carried_weight(*b, 1).total_cmp(&item_params::carried_weight(*a, 1)));
    }
    *guns.first().expect("a gun of the shop")
}

fn bare() -> AskBuild {
    AskBuild { scope: None, muzzle: None, grip: None, second_sight: None, ammo: None, parts: Vec::new() }
}

/// The profile's weapon 1: its item.
fn weapon_1(profile: &MatchProfile) -> &survarium::v026g::match_msgs::static_info::MatchItem {
    let (index, _) = profile.kits[0].slots[7].expect("weapon 1");
    &profile.items[usize::from(index)]
}

/// The range kit holds weapon 1, its round in slot 8, nothing in weapon 2's place or any other
/// ammo slot; the others are empty and not loaded.
fn assert_one_gun(profile: &MatchProfile, ammo: u16) {
    let kit = &profile.kits[0];
    assert_eq!(kit.state, KIT_USABLE);
    assert!(kit.slots[10].is_none(), "no weapon 2");
    let (round, rounds) = kit.slots[8].expect("its rounds");
    assert_eq!(profile.items[usize::from(round)].dict_id, ammo);
    assert!(rounds > 0 && u32::from(rounds) < ROUNDS_ASKED, "{rounds}: what its bags take");
    for slot in AMMO_SLOTS.into_iter().map(usize::from).filter(|&slot| slot != 8) {
        assert!(kit.slots[slot].is_none(), "ammo slot {slot}");
    }
    for other in &profile.kits[1..] {
        assert_eq!(other.state, KIT_NOT_LOADED);
        assert!(other.slots.iter().all(Option::is_none));
    }
    assert_eq!((profile.team, profile.squad), (0, 0));
}

#[test]
fn an_owned_gun_goes_as_it_is_and_the_account_is_untouched() {
    let mut account = Account::new("Alice");
    let pistol = account.kits[0].slots[7].unwrap().item_id;
    let pistol_dict = account.item(pistol).unwrap().dict_id;
    // Its camouflage and a roll; the PPSh it owns in weapon 2's place.
    let camo = account.add_item(dict("camo_city"), lobby::FULL_CONDITION);
    let roll = Modifications::shared().candidates(pistol_dict, &[]).first().map(|row| row.id);
    {
        let item = account.item_mut(pistol).unwrap();
        item.upgrades = vec![Upgrade { id: camo, a: u32::from(dict("camo_city")), value: 0, param: 2 }];
        item.modifications = roll.map(|id| vec![(id, false)]).unwrap_or_default();
    }
    let ppsh = account.inventory.iter().find(|item| item.dict_id == dict("ppsh")).unwrap().item_id;
    account.kits[0].slots[10] = Some(KitSlot { item_id: ppsh, count: 1 });
    let before = account.clone();

    let ask = RangeAsk { weapon: pistol_dict, gun: AskGun::Owned { item: pistol } };
    let gun = tested_gun(&account, &ask, &Modules::NONE).expect("its own gun");
    let profile = range_profile(&account, &gun, 0).expect("a profile");
    assert_eq!(account, before, "nothing of the account is changed");
    let item = weapon_1(&profile);
    let owned = account.item(pistol).unwrap();
    assert_eq!((item.instance_id, item.dict_id), (pistol, pistol_dict));
    assert_eq!(item.modifications, owned.modifications);
    let upgrades: Vec<(u32, u32, u64, u8)> = item.upgrades.iter().map(|u| (u.id, u.unknown_4, u.unknown_8, u.param)).collect();
    let sent: Vec<(u32, u32, u64, u8)> = wire::upgrades_descr(owned).iter().map(|u| (u.id, u.a, u.value, u.param)).collect();
    assert_eq!(upgrades, sent, "its camouflage as the lobby sends it");
    // Its usual round: the one its kit loads.
    let loaded = account.kits[0].slots[8].and_then(|held| account.item(held.item_id)).unwrap().dict_id;
    assert_eq!(gun.ammo, loaded);
    assert_one_gun(&profile, loaded);
    assert_eq!(profile.notice, Notice::Skipped);
    // Every kit slot names an item of the table (`drop_unheld`), and the PPSh is in no kit.
    assert!(profile.items.iter().all(|item| item.instance_id != ppsh));
    assert!(
        profile.kits.iter().flat_map(|kit| kit.slots.iter().flatten()).all(|&(index, _)| usize::from(index) < profile.items.len())
    );
}

#[test]
fn a_sandbox_build_on_a_shop_gun_is_stock_with_what_was_asked() {
    let account = Account::new("Alice");
    let gun = shop_gun(&account, false);
    // A made-up modules table: the gun takes 69 as a scope and the camouflage's dict id as a grip (any item).
    let scope = 69;
    let grip = dict("camo_city");
    let modules = fixtures::modules(&[(gun, scope, Kind::Scope), (gun, grip, Kind::Grip)]);
    let ask = |build: AskBuild| RangeAsk { weapon: gun, gun: AskGun::Build { item: None, build } };
    let tested = tested_gun(&account, &ask(AskBuild { scope: Some(scope), grip: Some(grip), ..bare() }), &modules)
        .expect("a build that fits");
    assert_eq!(tested.owned, None);
    let profile = range_profile(&account, &tested, 0).unwrap();
    let item = weapon_1(&profile);
    assert_eq!((item.dict_id, item.modifications.clone()), (gun, Vec::new()), "stock: no rolls");
    let wire: Vec<lobby::Upgrade> = item
        .upgrades
        .iter()
        .map(|u| lobby::Upgrade { id: u.id, a: u.unknown_4, value: u.unknown_8, param: u.param })
        .collect();
    let mut logical: Vec<(u32, u8)> = weapon_kit::unpack(&wire).unwrap().iter().map(|u| (u.a, u.param)).collect();
    logical.sort_unstable();
    assert_eq!(logical, vec![(u32::from(scope), 3), (u32::from(grip), 5)]);
    assert_eq!(Some(tested.ammo), default_ammo(gun));
    assert_one_gun(&profile, tested.ammo);
    // Every record's item id is new: none is one of the account's items.
    assert!(item.upgrades.iter().all(|u| account.item(u.id).is_none()));
    assert!(account.item(item.instance_id).is_none());

    // Every bad module, side, ammunition and part is refused.
    let refused = |build: AskBuild| tested_gun(&account, &ask(build), &modules).is_err();
    assert!(refused(AskBuild { muzzle: Some(scope), ..bare() }), "a module of another kind");
    assert!(refused(AskBuild { scope: Some(grip), ..bare() }), "a grip as a scope");
    assert!(refused(AskBuild { scope: Some(60_000), ..bare() }), "no such item");
    assert!(refused(AskBuild { second_sight: Some((scope, AskSide::Right)), ..bare() }), "no second sight on it");
    assert!(refused(AskBuild { ammo: Some(gun), ..bare() }), "no round");
    let other_round = rounds::all().iter().map(|round| round.dict_id).find(|&ammo| !takes_round(gun, ammo)).unwrap();
    assert!(refused(AskBuild { ammo: Some(other_round), ..bare() }), "another gun's round");
    assert!(refused(AskBuild { parts: vec![2682], ..bare() }), "a part of no set");
    // Another table: it takes nothing.
    assert!(tested_gun(&account, &ask(AskBuild { scope: Some(scope), ..bare() }), &Modules::NONE).is_err());
    // An owned item of another weapon, or one the account lacks.
    let pistol = account.kits[0].slots[7].unwrap().item_id;
    let wrong = RangeAsk { weapon: gun, gun: AskGun::Build { item: Some(pistol), build: bare() } };
    assert!(tested_gun(&account, &wrong, &modules).is_err());
    let unknown = RangeAsk { weapon: gun, gun: AskGun::Owned { item: 9_999 } };
    assert!(tested_gun(&account, &unknown, &modules).is_err());
    // A gun neither offered nor owned, if the data has one; no gun at all.
    let not_offered = Dictionary::shared()
        .items
        .iter()
        .map(|item| item.dict_id)
        .find(|&id| is_gun(id) && shop_offers::price_list().iter().all(|price| price.dict_id != id));
    if let Some(not_offered) = not_offered {
        let ask = RangeAsk { weapon: not_offered, gun: AskGun::Build { item: None, build: bare() } };
        assert!(tested_gun(&account, &ask, &modules).is_err());
    }
    let ask = RangeAsk { weapon: dict("camo_city"), gun: AskGun::Build { item: None, build: bare() } };
    assert!(tested_gun(&account, &ask, &modules).is_err());
}

/// A kit of the heaviest armour of every slot and the heaviest shop gun: relieved on its armour,
/// the gun as it was asked.
#[test]
fn an_overloaded_kit_is_relieved_on_its_armour_only() {
    let mut account = Account::new("Alice");
    let dictionary = Dictionary::shared();
    let mut covered = [false; 7];
    for slot in 0..7u8 {
        if covered[usize::from(slot)] {
            continue;
        }
        let heaviest = dictionary
            .items
            .iter()
            .filter(|item| !item.is_stack && dictionary.fits(item.dict_id, slot))
            .filter(|item| item_params::covered_slots(item.dict_id).iter().all(|&other| other == slot || !covered.get(usize::from(other)).copied().unwrap_or(false)))
            .max_by(|a, b| item_params::carried_weight(a.dict_id, 1).total_cmp(&item_params::carried_weight(b.dict_id, 1)));
        let Some(piece) = heaviest else { continue };
        let id = account.add_item(piece.dict_id, lobby::FULL_CONDITION);
        account.kits[0].slots[usize::from(slot)] = Some(KitSlot { item_id: id, count: 1 });
        covered[usize::from(slot)] = true;
        for &other in item_params::covered_slots(piece.dict_id) {
            if let Some(flag) = covered.get_mut(usize::from(other)) {
                *flag = true;
            }
        }
    }
    let gun = shop_gun(&account, true);
    let ask = RangeAsk { weapon: gun, gun: AskGun::Build { item: None, build: bare() } };
    let tested = tested_gun(&account, &ask, &Modules::NONE).unwrap();
    let relieved = range_profile(&account, &tested, 0).unwrap();
    // The same profile with the reliefs taken off: what the kit weighed.
    let (weight_relief, carry_relief) = roulette::reliefs().expect("the reliefs of the data");
    let mut plain = relieved.clone();
    for item in &mut plain.items {
        item.modifications.retain(|&(id, _)| id != weight_relief && id != carry_relief);
    }
    let (weight, capacity) = load(&plain);
    assert!(weight > capacity, "the test's kit is overloaded: {weight} kg of {capacity}");
    let (after, after_capacity) = load(&relieved);
    assert!(after < weight || after_capacity > capacity, "relieved: {after} of {after_capacity}");
    // The gun is as asked, stock; only armour pieces carry a relief.
    assert_eq!(weapon_1(&relieved).modifications, Vec::new());
    let kit = &relieved.kits[0];
    for (slot, held) in kit.slots.iter().enumerate() {
        let Some((index, _)) = held else { continue };
        let reliefs = relieved.items[usize::from(*index)]
            .modifications
            .iter()
            .filter(|&&(id, _)| id == weight_relief || id == carry_relief)
            .count();
        if slot >= 7 {
            assert_eq!(reliefs, 0, "slot {slot}");
        }
    }
    assert!(relieved.items.iter().any(|item| item.modifications.iter().any(|&(id, _)| id == weight_relief || id == carry_relief)));
}

#[test]
fn the_range_match_is_the_player_and_eight_targets_on_its_map() {
    let account = Account::new("Alice");
    let pistol = account.kits[0].slots[7].unwrap().item_id;
    let ask = RangeAsk { weapon: account.item(pistol).unwrap().dict_id, gun: AskGun::Owned { item: pistol } };
    let profile = range_profile(&account, &tested_gun(&account, &ask, &Modules::NONE).unwrap(), 0).unwrap();
    let map = maps::playable_in(maps::GameMode::TeamDeathmatch).next().unwrap().id;
    let setup = RangeSetup { match_id: 0x1234, match_session: 0x55, map, profile: profile.clone() };
    // Through its bytes, as the local host gets it.
    let setup = RangeSetup::decode(&setup.encode()).unwrap();
    let made = range_match(&setup, 7).unwrap();
    assert_eq!(made.kind, MatchKind::ShootingRange);
    assert_eq!(made.played.map().id, map);
    assert_eq!(made.pool, QueuePool::GrowingRoster);
    assert_eq!(made.room_minimum, None);
    assert_eq!(made.players.len(), 9);
    let player = &made.players[0];
    assert_eq!((player.session_id, player.account_id, player.driven, player.bot), (0x55, 7, false, false));
    assert_eq!(player.profile, profile);
    // The stock kit is of the lowest tier, as Player vs Bots counts the account.
    let equipment = target_equipment(&profile);
    assert_eq!(equipment.tier, BotTier::of_gear(session::v026g::matchmaking::gear_level(&account, 0)));
    assert_eq!(equipment.tier, BotTier::Low);
    for (n, target) in made.players[1..].iter().enumerate() {
        assert!(target.driven && !target.bot);
        assert_eq!((target.session_id, target.account_id, target.profile.team), (0, 0, 1));
        assert_eq!(target.profile.name, format!("Target {}", n + 1));
        assert_eq!(target.profile, target_profile(n + 1, equipment), "target {} wears its tier's kit", n + 1);
    }
    // A map no match can be played on: none.
    let mut nowhere = setup;
    nowhere.map = maps::MapId::new(11);
    assert!(range_match(&nowhere, 7).is_err());
}

/// A stock account with a sandbox build of the shop's highest gun: the gun decides the level, as it
/// would in the account's kit (the client's rule: the highest `match_making_level` of what the kit
/// holds), and the targets wear the highest tier; with its own pistol the same account's targets
/// wear the lowest. Every target holds its role's gun of the tier and armour, nothing in a pocket.
#[test]
fn the_targets_wear_the_tier_of_the_kit_the_player_enters_with() {
    let account = Account::new("Alice");
    let level = |dict_id: u16| item_params::item_params(dict_id).map_or(0, |params| params.match_making_level);
    let owned: Vec<u16> = account.inventory.iter().map(|item| item.dict_id).collect();
    let gun = shop_offers::price_list()
        .iter()
        .map(|price| price.dict_id)
        .filter(|&id| is_gun(id) && !owned.contains(&id) && default_ammo(id).is_some())
        .max_by_key(|&id| (level(id), id))
        .expect("a gun of the shop");
    let ask = RangeAsk { weapon: gun, gun: AskGun::Build { item: None, build: bare() } };
    let tested = tested_gun(&account, &ask, &Modules::NONE).unwrap();
    let profile = range_profile(&account, &tested, 0).unwrap();
    // The stock kit without its pistol and round, then the gun and its round: what the kit holds.
    let stock = session::v026g::matchmaking::kit_level(&account, &account.kits[0]);
    let gear = bot_skills::profile_gear_level(&profile);
    assert_eq!(gear, stock.max(level(gun)).max(level(tested.ammo)), "the kit's level: stock {stock}, gun {}", level(gun));
    assert!(gear > 10, "the shop's highest gun is of the highest tier: {gear}");
    let high = target_equipment(&profile);
    assert_eq!(high.tier, BotTier::High);

    let map = maps::playable_in(maps::GameMode::TeamDeathmatch).next().unwrap().id;
    let made = range_match(&RangeSetup { match_id: 0x4321, match_session: 0x56, map, profile }, 7).unwrap();
    let dictionary = Dictionary::shared();
    let mut roles = Vec::new();
    for n in 1..=TARGETS {
        let target = &made.players[n].profile;
        assert_eq!(*target, target_profile(n, high));
        let role = target_role(n);
        roles.push(role);
        let kit = &target.kits[0];
        let (weapon, _) = kit.slots[7].expect("its gun");
        let name = &dictionary.item(target.items[usize::from(weapon)].dict_id).unwrap().name;
        assert_eq!(name, BotTier::High.gear().of_kit(role, high.rusher).weapon, "target {n}");
        assert!((0..7).any(|slot| kit.slots[slot].is_some()), "target {n} wears armour");
        assert!(POCKET_SLOTS.iter().all(|&slot| kit.slots[usize::from(slot)].is_none()), "target {n}: no pocket item");
    }
    assert!(BotRole::ALL.iter().all(|role| roles.contains(role)), "every role: {roles:?}");

    // The same account with its own pistol: the lowest tier.
    let pistol = account.kits[0].slots[7].unwrap().item_id;
    let own = RangeAsk { weapon: account.item(pistol).unwrap().dict_id, gun: AskGun::Owned { item: pistol } };
    let profile = range_profile(&account, &tested_gun(&account, &own, &Modules::NONE).unwrap(), 0).unwrap();
    assert_eq!(target_equipment(&profile).tier, BotTier::Low);
}
