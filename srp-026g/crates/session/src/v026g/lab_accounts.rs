//! Only the isolated equipment lab grants the whole playable catalogue.
#![forbid(unsafe_code)]

use super::{Account, GameAccounts, account, tutorial};
use crate::LockExt;
use std::collections::HashMap;
use survarium::v026g::{dictionary::Dictionary, lobby::FULL_CONDITION, prices, quests::FACTIONS};

enum Grant {
    Item,
    Stack(u32),
}

pub(super) struct StarterPack {
    items: Vec<(u16, Grant)>,
    reputations: Vec<(u8, u32)>,
}

impl StarterPack {
    fn from_game_data() -> Self {
        let data = Dictionary::shared();
        let items = data
            .items
            .iter()
            .filter(|item| prices::inventory_item(item))
            .map(|item| {
                let grant = if !item.is_stack {
                    Grant::Item
                } else if item.cfg_name.starts_with(tutorial::AMMO_CONFIGS) {
                    Grant::Stack(tutorial::new_account().rounds)
                } else {
                    Grant::Stack(100)
                };
                (item.dict_id, grant)
            })
            .collect();
        let reputations = data
            .factions
            .iter()
            .filter(|f| FACTIONS.contains(&f.id))
            .filter_map(|f| Some((f.id, f.levels.last()?.value)))
            .collect();
        Self { items, reputations }
    }

    /// Keep kits, item instances and their rolls. Top up only the missing amounts.
    pub(super) fn give(&self, account: &mut Account) {
        account.generic_money = account.generic_money.max(100_000_000);
        account.exp_total = account
            .exp_total
            .max(account::level_start(account::MAX_LEVEL));
        for &(faction, points) in &self.reputations {
            account.add_reputation(faction, points.saturating_sub(account.reputation(faction)));
        }
        let owned: HashMap<_, _> = account
            .inventory
            .iter()
            .map(|item| (item.dict_id, item.condition_or_stack))
            .collect();
        for &(id, ref grant) in &self.items {
            match grant {
                Grant::Item if !owned.contains_key(&id) => {
                    account.add_item(id, FULL_CONDITION);
                }
                Grant::Stack(count) => {
                    let missing = count.saturating_sub(owned.get(&id).copied().unwrap_or_default());
                    if missing != 0 {
                        account.add_to_stack(id, missing);
                    }
                }
                Grant::Item => {}
            }
        }
    }
}

impl GameAccounts {
    /// Called before the lab stack starts accepting connections. Publish the
    /// pack for new accounts before taking the snapshot of existing accounts.
    pub fn enable_lab_starter_pack(&self) {
        let pack = self.lab_pack.get_or_init(StarterPack::from_game_data);
        let existing = self.accounts.locked().clone();
        for (id, account) in existing {
            pack.give(&mut account.locked());
            self.mark_dirty(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::wire::{SignInInfo, sign_in_push};
    use survarium::v026g::lobby::client_model::Client;

    #[test]
    fn existing_and_new_lab_accounts_own_the_catalogue_and_can_sign_in() {
        let accounts = GameAccounts::new();
        let (old, _) = accounts.sign_up(1, "Early");
        let kits = old.locked().kits.clone();
        old.locked().generic_money = 123_456_789;
        accounts.enable_lab_starter_pack();
        assert_eq!(old.locked().kits, kits);
        assert_eq!(old.locked().generic_money, 123_456_789);
        let (new, _) = accounts.sign_up(2, "Later");
        assert_eq!(new.locked().generic_money, 100_000_000);
        for account in [old, new, accounts.get_or_create(3, "Third")] {
            let mut a = account.locked();
            assert_eq!(a.level(), 100);
            let d = Dictionary::shared();
            for f in &d.factions {
                if FACTIONS.contains(&f.id) {
                    assert_eq!(a.reputation(f.id), f.levels.last().unwrap().value);
                }
            }
            let ids = a.owned_dict_ids();
            for item in d.items.iter().filter(|item| prices::inventory_item(item)) {
                assert!(ids.contains(&item.dict_id), "{}", item.name);
            }
            let before = a.clone();
            accounts.lab_pack.get().unwrap().give(&mut a);
            assert_eq!(*a, before);
            let mut client = Client::new();
            client
                .receive_all(&sign_in_push(&a, &SignInInfo::at(1_000)).unwrap())
                .unwrap();
            assert_eq!(client.inventory().len(), a.inventory.len());
        }
        let (regular, _) = GameAccounts::new().sign_up(1, "Elsewhere");
        assert!(regular.locked().level() < 100);
    }
}
