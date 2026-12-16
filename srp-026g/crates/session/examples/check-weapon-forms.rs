//! Exercise the lobby's real upgrade and form-switch rules on an in-memory
//! account. Run with the composed server-game-data.db as the only argument.
#![forbid(unsafe_code)]

use std::path::PathBuf;

use session::v026g::{Account, KitSlot, items_rules};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::game_data;
use survarium::v026g::weapon_modules::{Kind, Modules, slot_of};

fn main() {
    let path = std::env::args_os().nth(1).expect("expected server-game-data.db");
    game_data::init_from(&PathBuf::from(path)).expect("server game data");
    let dictionary = Dictionary::shared();
    let modules = Modules::shared();
    let mut pairs = 0;
    for item in &dictionary.items {
        let Some(base) = item.form_of.filter(|&id| modules.is_gun(id)) else { continue };
        let other = item.dict_id;
        let fits = modules.fits(base);
        assert!(!fits.is_empty(), "no fits for {}", item.name);
        assert_eq!(fits, modules.fits(other), "different fits on {}", item.name);
        for (start, end) in [(base, other), (other, base)] {
            let mut account = Account::new("forms");
            let host = account.add_item(start, 83);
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
            for kit in fits.iter().map(std::slice::from_ref).chain([combined.as_slice()]) {
                let mut parts = Vec::new();
                for &(id, kind) in kit {
                    let part = account.add_item(id, 100);
                    items_rules::attach_upgrade(&mut account, host, part, slot_of(kind)).expect("install");
                    parts.push(part);
                }
                let before = account.item(host).unwrap().clone();
                assert_eq!(before.upgrades.len(), kit.len());
                assert!(items_rules::switch_form(&mut account, dictionary, host, true).is_err());
                assert_eq!(account.item(host), Some(&before));
                assert_eq!(items_rules::switch_form(&mut account, dictionary, host, false), Ok(end));
                let mut expected = before.clone();
                expected.dict_id = end;
                assert_eq!(account.item(host), Some(&expected));
                assert!(account.kits.iter().take(2).all(|kit| kit.slots[7] == held));
                assert_eq!(items_rules::switch_form(&mut account, dictionary, host, false), Ok(start));
                assert_eq!(account.item(host), Some(&before));
                for part in parts {
                    items_rules::detach_upgrade(&mut account, host, part).expect("remove");
                }
                assert!(account.item(host).unwrap().upgrades.is_empty());
            }
            println!("{start} -> {end} -> {start}, {} individual modules and {} together", fits.len(), combined.len());
        }
        pairs += 1;
    }
    assert!(pairs > 0, "no weapon forms in these data");
}
