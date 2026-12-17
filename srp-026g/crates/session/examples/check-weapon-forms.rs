//! Exercise the lobby's real upgrade and form-switch rules on an in-memory
//! account. Run with the composed server-game-data.db as the only argument.
//! A part goes on over what the gun holds, and comes off again, unless the form
//! it makes cannot hold that (a worn forend where a second sight's rail was):
//! then the server refuses it and the gun stays as it was.
#![forbid(unsafe_code)]

use std::path::PathBuf;

use session::v026g::items_rules::ItemError;
use session::v026g::{Account, KitSlot, items_rules, rules};
use survarium::v026g::lobby::requests::INVENTORY_SLOT;
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::game_data;
use survarium::v026g::weapon_modules::{Kind, Modules, slot_of};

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
    for id in (2296..=2299).chain(2301..=2312) {
        assert!(modules.fits(id).contains(&scope));
        let w = survarium::v026g::weapons::weapon(id).unwrap();
        assert_eq!((w.bullet_damage, w.aim_time), (donor.bullet_damage, donor.aim_time));
        let tune = w.recoil_tuning;
        let top = tune.growth.top.unwrap();
        assert_eq!((tune.first_shot_scale, top.per_shot, top.limit), (0.24, 0.30, Some(1.44)));
        assert_eq!(tune.first_shot_after_ms, 200);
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
    assert!(edges.len() >= 5, "the AK-74's four parts and the RPD's bipod at least");
    for &(set, part, fit) in &edges {
        let start = set.base();
        let end = fit.on;
        assert_eq!(fit.off, start);
        let fits = modules.fits(start);
        assert!(!fits.is_empty());
        assert_eq!(fits, modules.fits(end));
        assert_eq!(dictionary.other_form(start), None);
        assert_eq!(dictionary.other_form(end), None);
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
            // Some starting models already wear a part. Own it first, since
            // buying runs sync_kits and strips any unowned configuration.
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
                        let mut expected = before.clone();
                        expected.dict_id = end;
                        assert_eq!(account.item(host), Some(&expected));
                        assert!(account.kits.iter().take(2).all(|kit| kit.slots[7] == held));
                        items_rules::detach_upgrade(&mut account, host, part_id).unwrap();
                    }
                    Err(ItemError::Unfit) => refused.push(kit),
                    Err(error) => panic!("{start} -> {end} holding {kit:?}: {error:?}"),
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
            println!(
                "{start} -> {end} -> {start}, {} individual modules and {} together, {} of those kits refused{}",
                fits.len(),
                combined.len(),
                refused.len(),
                if refused.is_empty() { String::new() } else { format!(": {refused:?}") }
            );
        }
    }
    // a form held without its parts (a Drum bought as a gun): its parts given at load, once, and
    // the kits' sync keeps the form
    for set in &dictionary.part_sets {
        for &form in &set.forms[1..] {
            let mut account = Account::new("form without its parts");
            let host = account.add_item(form, 83);
            let given: Vec<u16> = items_rules::forms_parts(&mut account).iter().map(|&(part, _)| part).collect();
            let parts: Vec<u16> = set.parts(form).iter().map(|&(_, part)| part).collect();
            assert_eq!(given, parts);
            assert!(items_rules::forms_parts(&mut account).is_empty());
            account.sync_kits();
            assert_eq!(account.item(host).unwrap().dict_id, form);
        }
        println!("{}: each of its {} forms held without its parts given them once, kept", set.forms[0], set.forms.len() - 1);
    }
}
