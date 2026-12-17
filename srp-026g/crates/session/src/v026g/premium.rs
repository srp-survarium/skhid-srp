//! The premium shop and the premium items, all paid in silver (gold is
//! gone, the owner's of 2026-11-08)
//! (`docs/notes/lobby.md` §2.18; `lobby_requests.md` `47 00`, `47 02`).
//!
//! - **No premium account** (the owner, 2026-11-09: "let's do the same with
//!   premium", "no premium state anywhere should exist", "essentially we
//!   should just increase numbers premium does"): what it paid, half again
//!   of a match's rows, every account is paid, by the rates
//!   (`pay::DEFAULT_MONEY_RATE`, `pay::DEFAULT_EXPERIENCE_RATE`,
//!   `pay::DEFAULT_REPUTATION_RATE`); nothing sells, gives or shows premium
//!   time (`docs/notes/premium.md`).
//! - **The shop offers no bundle** (the owner, 2026-12-04: "we need to also
//!   get rid of sellable bundles", `survarium::v026g::shop_offers`): a
//!   `47 02` is refused; what the bundles held is sold on its own.
//! - **Premium items one by one** ([`buy_item`], `47 00` for an item of
//!   `shop_offers::premium_price_list`): paid in silver.
//! - **No vouchers but the drop card** (the owner, 2026-11-08: "premium
//!   ticket and repair kit should be removed too", "remove them
//!   completely"): the one-day premium voucher, the rename voucher and the
//!   repair kit are sold by no shop and dropped by no table
//!   (`scripts/content-edit/shop.tsv`, `vouchers-removed-1.json`), nothing
//!   uses them (`46 04`, the only request that used an item, is not read),
//!   and the release that removed them paid their owners their price in
//!   silver, once (`persist::PAID_BACK`, `docs/notes/silver-only.md`).
//!
//! **There is no gold** (the owner, 2026-11-08): every price that was gold
//! is its gold times `prices::GOLD_IN_SILVER` in silver, and what gave gold
//! gives that silver.

use std::sync::OnceLock;

use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::lobby::requests::{INVENTORY_SLOT, Relocation};
use survarium::v026g::lobby::{Bought, FULL_CONDITION};
use survarium::v026g::shop_offers;

use super::account::Account;
use super::rules::{self, ActionError};

/// Silver for a nickname change unless `SRP_RENAME_COST` says otherwise:
/// what the rename voucher cost (its 250 gold in silver) before the
/// vouchers were removed.
pub const DEFAULT_RENAME_COST: u32 = 25_000;
/// Most items one purchase of a premium item that is no stack makes, as
/// the shop's ([`rules::MAX_BOUGHT_AT_ONCE`]).
const MAX_BOUGHT_AT_ONCE: u32 = rules::MAX_BOUGHT_AT_ONCE;

/// What the operator may set of these features (the environment, read
/// once at start; every value has a default).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// `SRP_RENAME_COST`: silver for a nickname change (0x8D's fourth
    /// price). Default: [`DEFAULT_RENAME_COST`].
    pub rename_cost: u32,
    /// `SRP_AMMO_USE=off`: a match takes no supplies off the account (its
    /// name is of before rounds, which no match takes: [`super::autobuy`]).
    pub ammo_use: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            rename_cost: DEFAULT_RENAME_COST,
            ammo_use: true,
        }
    }
}

impl Settings {
    /// The settings `var` gives (the environment's `std::env::var`, or a
    /// test's).
    pub fn read(var: impl Fn(&str) -> Option<String>) -> Self {
        let mut settings = Self::default();
        if let Some(value) = var("SRP_RENAME_COST") {
            match value.trim().parse::<u32>() {
                Ok(cost) => settings.rename_cost = cost,
                Err(_) => log::error!(
                    "SRP_RENAME_COST is `{value}`; it must be a price in silver. Using {}",
                    settings.rename_cost
                ),
            }
        }
        let ammo_use = var("SRP_AMMO_USE");
        settings.ammo_use =
            crate::switch_value("SRP_AMMO_USE", ammo_use.as_deref(), settings.ammo_use);
        settings
    }
}

/// The settings of this srp: the environment's, read at first use.
pub fn settings() -> &'static Settings {
    static SHARED: OnceLock<Settings> = OnceLock::new();
    SHARED.get_or_init(|| Settings::read(|name| std::env::var(name).ok()))
}

/// Puts `units` of `dict_id` into the inventory: onto the stack owned, or
/// as a new item (a new item for each unit of what is no stack). Returns
/// what `83 47 00` would list for it.
pub fn grant(account: &mut Account, dict_id: u16, units: u32) -> Vec<Bought> {
    if Dictionary::shared().is_stack(dict_id) {
        let owned = account
            .inventory
            .iter_mut()
            .find(|item| item.dict_id == dict_id);
        let item_id = match owned {
            Some(owned) => {
                owned.condition_or_stack = owned.condition_or_stack.saturating_add(units);
                owned.item_id
            }
            None => account.add_item(dict_id, units),
        };
        vec![Bought {
            dict_id,
            item_id,
            value: units,
        }]
    } else {
        (0..units)
            .map(|_| Bought {
                dict_id,
                item_id: account.add_item(dict_id, FULL_CONDITION),
                value: FULL_CONDITION,
            })
            .collect()
    }
}

/// Whether `dict_id` is a premium item the shop sells one by one.
pub fn sells(dict_id: u16) -> bool {
    shop_offers::premium_price(dict_id).is_some()
}

/// `47 00` for a premium item: buy `count` of it. With a
/// `target_slot` that is a kit's slot the first item bought goes into it,
/// as the shop's own purchase does ([`rules::buy`]). All or nothing.
pub fn buy_item(
    account: &mut Account,
    dict_id: u16,
    count: u32,
    target_slot: u8,
    kit_id: u32,
    now: u64,
) -> Result<Vec<Bought>, ActionError> {
    let dictionary = Dictionary::shared();
    let item = dictionary.item(dict_id).ok_or(ActionError::NotSold)?;
    let price = shop_offers::premium_price(dict_id).ok_or(ActionError::NotSold)?;
    if count == 0 || (!item.is_stack && count > MAX_BOUGHT_AT_ONCE) {
        return Err(ActionError::BadCount);
    }
    let cost = u64::from(price.cost) * u64::from(count);
    if cost > u64::from(account.generic_money) {
        return Err(ActionError::NotEnoughMoney);
    }
    let mut changed = account.clone();
    changed.generic_money -= cost as u32;
    let bought = grant(&mut changed, dict_id, count);
    if target_slot != INVENTORY_SLOT {
        let first = bought[0];
        let relocation = Relocation {
            item_id: first.item_id,
            dict_id,
            source_slot: INVENTORY_SLOT,
            target_slot,
            count: if item.is_stack { first.value } else { 1 },
            count_in_inventory: 0,
        };
        rules::move_items(&mut changed, kit_id, &[relocation], now)?;
    }
    *account = changed;
    Ok(bought)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dict(name: &str) -> u16 {
        Dictionary::shared().item_named(name).unwrap().dict_id
    }

    fn rich(silver: u32) -> Account {
        let mut account = Account::new("Alice");
        account.generic_money = silver;
        account
    }

    #[test]
    fn the_settings_have_defaults_and_take_the_operators() {
        let none = Settings::read(|_| None);
        assert_eq!(none, Settings::default());
        // What the rename voucher cost: its 250 gold, in silver.
        assert_eq!(none.rename_cost, DEFAULT_RENAME_COST);
        assert!(none.ammo_use);

        let set = Settings::read(|name| {
            Some(
                match name {
                    "SRP_RENAME_COST" => "0",
                    "SRP_AMMO_USE" => "OFF",
                    _ => return None,
                }
                .to_owned(),
            )
        });
        assert_eq!(set.rename_cost, 0);
        assert!(!set.ammo_use);

        // What is no value is not used.
        let bad = Settings::read(|name| {
            Some(
                match name {
                    "SRP_RENAME_COST" => "free",
                    "SRP_AMMO_USE" => "maybe",
                    _ => return None,
                }
                .to_owned(),
            )
        });
        assert_eq!(bad, Settings::default());
    }

    /// A premium item still in the game is bought on its own for its
    /// silver; a copy no longer in the game is sold neither way (every
    /// golden weapon since 2026-12-06).
    #[test]
    fn a_premium_item_is_bought_on_its_own_and_a_retired_one_is_not() {
        let mut account = rich(300_000);
        let kit = account.kits[0].id;
        let offer = shop_offers::premium_price_list()[0];
        let bought = buy_item(&mut account, offer.dict_id, 1, INVENTORY_SLOT, kit, 0).unwrap();
        assert_eq!(account.generic_money, 300_000 - offer.cost);
        assert_eq!(account.item(bought[0].item_id).unwrap().dict_id, offer.dict_id);
        let before = account.clone();
        for name in ["vss_premium", "scav_torso_4_premium", "kiparis_premium", "sr3m_premium"] {
            assert!(!sells(dict(name)), "{name}");
            assert_eq!(
                buy_item(&mut account, dict(name), 1, INVENTORY_SLOT, kit, 0),
                Err(ActionError::NotSold),
                "{name}"
            );
        }
        assert_eq!(account, before);
    }
}
