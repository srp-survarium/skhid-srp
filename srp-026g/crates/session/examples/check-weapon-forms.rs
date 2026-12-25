//! Exercise stock attachment requests and login migrations on an in-memory
//! account. Run with the composed server-game-data.db as the only argument.
//! A change that would displace a sight must leave the entire kit intact.
#![forbid(unsafe_code)]

use std::path::PathBuf;

use session::v026g::items_rules::ItemError;
use session::v026g::{Account, KitSlot, items_rules, rules, wire};
use survarium::v026g::lobby::requests::INVENTORY_SLOT;
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::faces::Face;
use survarium::v026g::match_msgs::static_info::{
    MatchItem, MatchKit, MatchOptions, MatchProfile, NO_PROTECTION, Notice, Privacy,
    SCORE_WEIGHTS, Start, StaticInfo, parse_payload,
};
use survarium::v026g::weapons::ReloadBank;
use survarium::v026g::{game_data, maps};
use survarium::v026g::weapon_modules::{Kind, Modules, slot_of};

/// Run the exact item rows through the match writer and reader, including
/// the five-part weapon whose three rolls exhaust the native array.
fn round_trip(sent: &survarium::v026g::lobby::ItemDescr) {
    let dictionary = Dictionary::shared();
    let mut kit = MatchKit::empty(1, "test");
    kit.slots[7] = Some((0, 1));
    let item = MatchItem {
        instance_id: sent.item_id,
        dict_id: sent.dict_id,
        condition_or_stack: sent.condition_or_stack,
        modifications: sent.modifications.iter().map(|m| (m.id, m.state)).collect(),
        ..MatchItem::default()
    };
    let options = MatchOptions {
        players: vec![MatchProfile {
            team: 0,
            name: "test".into(),
            clan_tag: String::new(),
            protection: NO_PROTECTION,
            kits: vec![kit],
            items: vec![item],
            squad: 0,
            face: Face::DEFAULT,
            notice: Notice::Skipped,
        }],
        map: maps::MatchMap::of(maps::MapId::new(61)).unwrap(),
        match_id: 1,
        match_level: 3,
        score_weights: SCORE_WEIGHTS,
        privacy: Privacy::Public,
        ladder: None,
        factions: None,
        start: Start::Countdown,
        kind: survarium::v026g::match_msgs::static_info::OptionsBeyond::Plain,
    };
    let payload = StaticInfo::new(&options, dictionary).unwrap().payload(0).unwrap();
    let (_, read) = parse_payload(&payload, dictionary).unwrap();
    assert_eq!(read.players[0].items, options.players[0].items);
}

fn main() {
    let path = std::env::args_os().nth(1).expect("expected server-game-data.db");
    game_data::init_from(&PathBuf::from(path)).expect("server game data");
    let dictionary = Dictionary::shared();
    let modules = Modules::shared();
    let donor = survarium::v026g::weapons::weapon(3).unwrap();
    let scope = (2121, Kind::Scope);
    for id in [3, 14, 2249, 2292] {
        assert!(modules.fits(id).contains(&scope), "missing Leupold V2 x6 on {id}");
    }
    for id in [77, 216, 2244] {
        assert!(!modules.fits(id).contains(&scope), "unexpected Leupold V2 x6 on {id}");
    }
    assert_eq!((donor.bullet_damage, donor.aim_time), (0.51, 0.225));
    {
        let id = 2296;
        assert!(modules.fits(id).contains(&scope));
        let w = survarium::v026g::weapons::weapon(id).unwrap();
        assert_eq!((w.bullet_damage, w.aim_time), (donor.bullet_damage, donor.aim_time));
        let tune = w.recoil_tuning;
        let top = tune.growth.top.unwrap();
        assert_eq!((tune.first_shot_scale, top.per_shot, top.limit), (0.24, 0.30, Some(1.44)));
        assert_eq!(tune.first_shot_after_ms, 150);
        assert!(tune.growth.left.is_none() && tune.growth.right.is_none());
        assert_eq!((w.left_recoil, w.right_recoil), (donor.left_recoil, donor.right_recoil));
    }
    // Each part on its set's base, and off again.
    let edges: Vec<_> = dictionary
        .part_sets
        .iter()
        .flat_map(|set| set.slots.iter().flat_map(move |slot| slot.parts.iter().map(move |&part| (set, part))))
        .map(|(set, part)| (set, part, dictionary.part_fit(set.base(), part).expect("a part of its set")))
        .collect();
    assert_eq!(dictionary.part_sets.len(), 32);
    assert_eq!(edges.len(), 90);
    for &(set, part, fit) in &edges {
        let start = set.base();
        let changes = survarium::v026g::modifications::Modifications::shared();
        let entry = (fit.modification, false);
        assert!(changes.check_on(dictionary, start, [entry]).is_ok());
        assert!(changes.check_on(dictionary, 0, [entry]).is_err());
        assert!(changes.check_on(dictionary, start, [entry, entry]).is_err());
        assert!(changes.check_on(dictionary, start, [(fit.modification, true)]).is_err());
        let fits = modules.fits(start);
        assert!(!fits.is_empty());
        assert_eq!(dictionary.other_form(start), None);
        {
            let mut account = Account::new("forms");
            account.generic_money = 100_000;
            let mut part_id = None;
            for other in set.slots.iter().flat_map(|slot| &slot.parts) {
                if account.inventory.iter().any(|item| item.dict_id == *other) {
                    continue;
                }
                let silver = account.generic_money;
                let bought = rules::buy(&mut account, *other, 1, 0, INVENTORY_SLOT, 0, 0).expect("shop purchase");
                assert_eq!(silver - account.generic_money, 6_000);
                let id = bought[0].item_id;
                if *other == part {
                    part_id = Some(id);
                }
            }
            let host = account.add_item(start, 83);
            assert!(items_rules::switch_form(&mut account, dictionary, host, false).is_err());
            let part_id = part_id.unwrap();
            let slot = fit.slot as u8;
            assert!(items_rules::attach_upgrade(&mut account, host, part_id, 3).is_err());
            // an item of no set that takes the part is no host for it (parts are shared: the
            // RPK-74M's 45 goes on the AK-74M and the AKS-74U alike)
            let other = [3, 63].into_iter().find(|&id| dictionary.part_fit(id, part).is_none()).expect("a gun without the part");
            let other = account.add_item(other, 83);
            assert!(items_rules::attach_upgrade(&mut account, other, part_id, slot).is_err());
            let held = Some(KitSlot { item_id: host, count: 1 });
            assert!(account.kits.len() >= 2);
            for kit in account.kits.iter_mut().take(2) {
                kit.slots[7] = held;
            }
            account.sync_kits();
            let combined = [Kind::Scope, Kind::Muzzle, Kind::Grip]
                .into_iter()
                .filter_map(|kind| fits.iter().find(|(_, k)| *k == kind).copied())
                .collect::<Vec<_>>();
            let mut refused = Vec::new();
            for kit in fits.iter().map(std::slice::from_ref).chain([combined.as_slice()]) {
                let mut parts = Vec::new();
                for &(id, kind) in kit {
                    let part = if (id, kind) == scope {
                        let silver = account.generic_money;
                        let bought = rules::buy(&mut account, id, 1, 0, INVENTORY_SLOT, 0, 0).expect("Leupold V2 x6 purchase");
                        assert_eq!(silver - account.generic_money, 17_000);
                        bought[0].item_id
                    } else {
                        account.add_item(id, 100)
                    };
                    items_rules::attach_upgrade(&mut account, host, part, slot_of(kind)).expect("install");
                    parts.push(part);
                }
                let before = account.item(host).unwrap().clone();
                assert_eq!(before.upgrades.len(), kit.len());
                assert_eq!(before.dict_id, start);
                match items_rules::attach_upgrade(&mut account, host, part_id, slot) {
                    Ok(_) => {
                        let after = account.item(host).unwrap();
                        let attached = after.upgrades.last().unwrap();
                        assert_eq!((attached.id, attached.param, attached.a), (part_id, slot, u32::from(part)));
                        assert_eq!(after.dict_id, start);
                        let sent = wire::item_descr(after);
                        assert_eq!(sent.upgrades, wire::upgrades_descr(&before));
                        assert_eq!(sent.modifications.last().unwrap().id, fit.modification);
                        assert_eq!(items_rules::rank(after), items_rules::rank(&before));
                        assert!(account.kits.iter().take(2).all(|kit| kit.slots[7] == held));
                        items_rules::detach_upgrade(&mut account, host, part_id).unwrap();
                    }
                    Err(ItemError::Unfit) => refused.push(kit),
                    Err(error) => panic!("{start} + {part} holding {kit:?}: {error:?}"),
                }
                assert_eq!(account.item(host), Some(&before));
                for part in parts {
                    items_rules::detach_upgrade(&mut account, host, part).expect("remove");
                }
                assert!(account.item(host).unwrap().upgrades.is_empty());
            }
            items_rules::attach_upgrade(&mut account, host, part_id, slot).unwrap();
            rules::sell(&mut account, part_id, 1).expect("sell the fitted part");
            assert_eq!(account.item(host).unwrap().dict_id, start);
            assert!(account.item(host).unwrap().upgrades.is_empty());
            println!(
                "{start} + {part} -> {start}, {} individual modules and {} together, {} of those kits refused{}",
                fits.len(),
                combined.len(),
                refused.len(),
                if refused.is_empty() { String::new() } else { format!(": {refused:?}") }
            );
        }
    }
    // Every combination that shipped must convert once and preserve the
    // instance, rolls and condition. The weapon's descriptor is also the
    // input to a match profile.
    let mut total = 0;
    let mut full = 0;
    let mut rng = survarium::v026g::drops::Rng::new(1);
    for set in &dictionary.part_sets {
        for (&old, selection) in &set.legacy {
            assert!(dictionary.item(old).is_none());
            let mut account = Account::new("migration");
            let host = account.add_item(set.base(), 83);
            // Give every old item its own valid rolls before replaying login.
            items_rules::roll_modifications(&mut account, host, 3, &mut rng);
            account.item_mut(host).unwrap().dict_id = old;
            let initial = account.item(host).unwrap().clone();
            let mut missing = session::v026g::known::Lacking::default();
            missing.account(1, &account);
            assert!(missing.is_empty(), "{missing}");
            items_rules::forms_parts(&mut account);
            account.repair();
            account.sync_kits();
            let held = account.item(host).unwrap();
            assert_eq!(held.dict_id, set.base());
            assert_eq!(held.condition_or_stack, initial.condition_or_stack);
            assert_eq!(held.modifications, initial.modifications);
            let sent = wire::item_descr(held);
            assert_eq!(sent.modifications.len(), initial.modifications.len() + selection.len());
            assert_eq!(items_rules::rank(held), initial.modifications.len());
            assert!(sent.modifications.iter().zip(&initial.modifications).all(|(m, &row)| (m.id, m.state) == row));
            round_trip(&sent);
            if sent.modifications.len() == 8 {
                assert_eq!((selection.len(), initial.modifications.len()), (5, 3));
                full += 1;
            }
            wire::inventory(&account).expect("an inventory the client can read");
            for &(slot, part) in selection {
                assert!(held.upgrades.iter().any(|u| u.param == slot as u8 && u.a == u32::from(part)));
                assert!(sent.modifications.iter().any(|m| !m.state && m.id == set.fits[&part].modification));
            }
            assert!(items_rules::forms_parts(&mut account).is_empty());
            assert_eq!(wire::item_descr(account.item(host).unwrap()), sent);
            total += 1;
        }
    }
    let mut account = Account::new("retired PPSh");
    let host = account.add_item(2295, 83);
    let mut missing = session::v026g::known::Lacking::default();
    missing.account(1, &account);
    assert!(missing.is_empty(), "{missing}");
    items_rules::retired_items_to_plain(&mut account);
    items_rules::forms_parts(&mut account);
    let ppsh = account.item(host).unwrap();
    assert_eq!(ppsh.dict_id, 106);
    assert!(ppsh.upgrades.iter().any(|u| u.param == 7 && u.a == 2740));
    let mods = wire::item_descr(ppsh).modifications;
    let mut changes: Vec<_> = mods.iter().map(|m| (m.id, m.state)).collect();
    let gun = survarium::v026g::weapons::weapon(106).unwrap();
    let drum = gun.with_mods(&changes);
    assert_eq!(drum.magazine_capacity, 71);
    assert!((drum.reload_time - 4.202143).abs() < 0.00001);
    let [tactical, empty] = gun.reload_hands_for(&changes, None).expect("the shared drum clips");
    assert!((tactical - 4.202143 * 30.0).abs() < 0.001, "drum tactical: {tactical}");
    assert!((empty - 5.602857 * 30.0).abs() < 0.001, "drum empty: {empty}");
    let pair = [(dictionary.part_fit(2296, 2682).unwrap().modification, false)];
    let ak = survarium::v026g::weapons::weapon(2296).unwrap();
    assert_eq!(ak.reload_hands_for(&pair, None), None);
    for (bank, expected) in [(ReloadBank::First, [60., 96.]), (ReloadBank::Second, [84., 120.])] {
        let hands = ak.reload_hands_for(&pair, Some(bank)).expect("the paired reload clips");
        for (frames, want) in hands.into_iter().zip(expected) {
            assert!((frames - want).abs() < 0.001, "AK pair: {frames}, expected {want}");
        }
    }
    changes.insert(0, (2044, false)); // -15% reload roll
    let rolled = gun.with_mods(&changes);
    assert!((rolled.reload_time - 4.202143 * 0.85).abs() < 0.00001);
    assert_eq!(total, 353 + 15 + 1);
    assert!(full > 0);
    println!("Migrated {total} retired weapon configurations, {full} with all eight modification slots full.");
}
