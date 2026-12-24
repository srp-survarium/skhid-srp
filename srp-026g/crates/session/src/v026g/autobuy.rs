//! What a match took of an account's supplies, and autobuy, which buys it
//! back: always on, for every account, with no setting (the owner,
//! 2026-11-10: "internally autobuy is always on"; the kit window's box and
//! its `49 01` are gone, the stored flag is not read).
//!
//! The money the server spends this way is shown on the results screen:
//! the three lists that end `89` (`lobby.md` §2.9), "Ammunition", "Special
//! equipment" and "Repair cost", rows of `(silver, dict id)`. Only the
//! second has rows: a round is every account's and never spent
//! ([`super::rounds`]), and srp has no repair.
//!
//! # What a match is known to have used ([`used`])
//!
//! A match's world is the clients' own. The server knows of a player's
//! supplies only what a trusted snapshot says: **the player's block**
//! (`survarium::v026g::match_msgs::players::Supplies`, when the match
//! server could read it): what is left of every stack item of the profile,
//! in store (PROVEN layout) and in the hands of a player alive (LIKELY:
//! found by the item headers). What the account owned less what is left is
//! what the match used: drugs, grenades and traps. A round is owned by no
//! account, so nothing of it is used. Because part of that reading is
//! LIKELY and no 0.26g snapshot was seen yet, what it says is held to what
//! can be true:
//! - never more than a life takes times the lives the player had
//!   (`respawns + 1` times the most a kit's slots hold of the item: a
//!   life takes at most its slots' counts out of the store, 0x2FCC4A;
//!   a respawn is a death or a kit change before play began, which the
//!   games of patch 31 make a respawn in place, and in Artifact Hunt and
//!   Freeze Tag a round start after it came in, which respawns everyone);
//! - a player alive whose slots were not found says nothing; nor does a
//!   match with no block.
//!
//! `SRP_AMMO_USE=off` takes nothing at all.
//!
//! # Autobuy ([`settle`])
//!
//! - **Autobuy** buys back what was taken, one by one, as many as the
//!   silver pays for [0.21d's rule, `survarium::v021d::supplies`], at the
//!   shop's price for an account that may buy the item there. With too
//!   little silver it buys what the silver pays for and the rest stays used
//!   up; with none, nothing. What the account may not buy is not bought.
//! - **No auto-repair**: srp has no repair (the owner, 2026-11-08).

use survarium::v026g::lobby::{SpentMoney, limits};
use survarium::v026g::match_msgs::players::Supplies;
use survarium::v026g::prices;
use survarium::v026g::twist::Armed;

use super::account::Account;

/// What a match's supplies did to an account.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settled {
    /// `(dict id, units)` bought back.
    pub bought: Vec<(u16, u32)>,
    /// What the results screen lists.
    pub spent: SpentMoney,
}

fn owned(account: &Account, dict_id: u16) -> u32 {
    account
        .inventory
        .iter()
        .find(|item| item.dict_id == dict_id)
        .map_or(0, |item| item.condition_or_stack)
}

/// The most a kit's slots hold of `dict_id`: what one life can take.
fn a_life_takes(account: &Account, dict_id: u16) -> u32 {
    account
        .kits
        .iter()
        .map(|kit| {
            kit.slots
                .iter()
                .flatten()
                .filter(|slot| {
                    account
                        .item(slot.item_id)
                        .is_some_and(|item| item.dict_id == dict_id)
                })
                .map(|slot| slot.count)
                .sum::<u32>()
        })
        .max()
        .unwrap_or(0)
}

/// What the match is known to have used of the account's stacks: `(dict
/// id, units)`. `supplies` is the player's block of the last trusted
/// snapshot, `respawns` how often it began a new life: its deaths and its kit
/// changes before play began (and the round starts since it came in), `twist` the twist the match
/// armed its kits with: Roulette's and Pistols' held nothing of the account's
/// (`survarium::v026g::roulette`, `pistols`). Call it before the match's pay or
/// drop changes a stack. See the module.
pub fn used(
    account: &Account,
    supplies: Option<&Supplies>,
    respawns: u32,
    twist: Option<Armed>,
) -> Vec<(u16, u32)> {
    if twist.is_some_and(|twist| !twist.keeps_own_items()) {
        return Vec::new();
    }
    let Some(block) = supplies.filter(|supplies| !supplies.alive || supplies.inventory_read) else {
        return Vec::new();
    };
    let lives = respawns.saturating_add(1);
    block
        .left()
        .into_iter()
        .map(|(dict_id, left)| {
            let units = owned(account, dict_id)
                .saturating_sub(left)
                .min(lives.saturating_mul(a_life_takes(account, dict_id)));
            (dict_id, units)
        })
        .filter(|&(_, units)| units > 0)
        .collect()
}

/// What one of `dict_id` costs the account, if it may buy it: the shop's
/// price from a seller whose level it has.
fn unit_cost(account: &Account, dict_id: u16) -> Option<u32> {
    prices::record_for(dict_id, 0, |seller| account.reputation_level(seller))
        .ok()
        .flatten()
        .map(|record| record.cost)
}

/// After a match: take what it used ([`used`]) off the stacks and buy it
/// back (autobuy: always, for every account). Call it before the kits are
/// brought up to the inventory ([`Account::sync_kits`]).
pub fn settle(account: &mut Account, used: &[(u16, u32)]) -> Settled {
    let mut settled = Settled::default();
    for &(dict_id, units) in used {
        let mut bought = 0;
        if let Some(cost) = unit_cost(account, dict_id) {
            bought = units.min(account.generic_money / cost);
            let silver = bought * cost;
            account.generic_money -= silver;
            if bought > 0 {
                settled.bought.push((dict_id, bought));
            }
            let list = &mut settled.spent.autobuy_consumables;
            if silver > 0 && list.len() < limits::SPENT_AUTOBUY_CONSUMABLES {
                list.push((silver, dict_id));
            }
        }
        if let Some(index) = account
            .inventory
            .iter()
            .position(|item| item.dict_id == dict_id)
        {
            let stack = &mut account.inventory[index].condition_or_stack;
            *stack = stack.saturating_sub(units).saturating_add(bought);
            if *stack == 0 {
                account.inventory.remove(index);
            }
        }
    }
    settled
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::account::KitSlot;
    use crate::v026g::rounds;
    use survarium::v026g::dictionary::Dictionary;
    use survarium::v026g::lobby::FULL_CONDITION;
    use survarium::v026g::lobby::client_model::{Client, Decoded};
    use survarium::v026g::match_msgs::players::ItemLeft;
    use survarium::v026g::racket::Gun;

    fn dict(name: &str) -> u16 {
        Dictionary::shared().item_named(name).unwrap().dict_id
    }

    /// The AK-74M and 120 of its round in kit 1, with two medkits of five
    /// owned in a pocket; the starter's pistol and its round moved to kit 2.
    /// Returns the account and the medkits' item id.
    fn rifleman() -> (Account, u32) {
        let mut account = Account::new("Alice");
        // Drugs are the factions' to sell, each from a level on.
        for faction in 1..=4 {
            account.add_reputation(faction, 40_000);
        }
        let pistol = account.kits[0].slots[7].take().unwrap();
        let pistol_ammo = account.kits[0].slots[8].take().unwrap();
        account.kits[1].slots[7] = Some(pistol);
        account.kits[1].slots[8] = Some(pistol_ammo);
        let rifle = account.add_item(dict("ak_74m"), FULL_CONDITION);
        account.kits[0].slots[7] = Some(KitSlot { item_id: rifle, count: 1 });
        account.kits[0].slots[8] = Some(KitSlot {
            item_id: rounds::item_id(dict("ammo_5.45x39_7n6m")),
            count: 120,
        });
        let medkits = account.add_item(dict("medkit"), 5);
        account.kits[0].slots[13] = Some(KitSlot { item_id: medkits, count: 2 });
        (account, medkits)
    }

    /// A block that says `left` of each stack is in store, for a dead
    /// player.
    fn block(left: &[(u16, u32)]) -> Supplies {
        Supplies {
            alive: false,
            kit: 0,
            inventory_read: false,
            items: left
                .iter()
                .map(|&(dict_id, stored)| ItemLeft {
                    dict_id,
                    stack: true,
                    stored,
                    in_hand: None,
                    condition: None,
                    magazine: None,
                    slot: None,
                })
                .collect(),
            hands_slot: None,
            carried_weight: None,
            carrying: None,
        }
    }

    #[test]
    fn the_players_block_says_what_is_left_and_rounds_are_never_used() {
        let (account, _) = rifleman();
        let rounds = dict("ammo_5.45x39_7n6m");
        let medkit = dict("medkit");
        // The round's store went down by 60 and 4 medkits are left of 5.
        let supplies = block(&[(rounds, rounds::STOCK - 60), (medkit, 4)]);
        assert_eq!(used(&account, Some(&supplies), 0, None), [(medkit, 1)]);
        // It says everything is gone: no more than its lives could take
        // (2 medkits a life; one death is two lives).
        let empty = block(&[(rounds, 0), (medkit, 0)]);
        assert_eq!(used(&account, Some(&empty), 0, None), [(medkit, 2)]);
        assert_eq!(used(&account, Some(&empty), 1, None), [(medkit, 4)]);
        // More left than owned (a stack bought since): nothing used.
        let more = block(&[(medkit, 9)]);
        assert_eq!(used(&account, Some(&more), 0, None), []);
        // A player alive whose slots were not found says nothing; nor does no block.
        let mut unread = block(&[(medkit, 0)]);
        unread.alive = true;
        assert_eq!(used(&account, Some(&unread), 0, None), []);
        assert_eq!(used(&account, None, 0, None), []);
        // Alive and read: what is in store and in hand.
        let mut alive = block(&[(medkit, 3)]);
        alive.alive = true;
        alive.inventory_read = true;
        alive.items[0].in_hand = Some(1);
        assert_eq!(used(&account, Some(&alive), 0, None), [(medkit, 1)]);
        // Racket's kits are the account's; Roulette's are not.
        let racket = Armed::Racket(Gun::Ak12);
        assert_eq!(used(&account, Some(&empty), 0, Some(racket)), [(medkit, 2)]);
    }

    #[test]
    fn without_silver_what_was_used_is_gone_and_nothing_is_spent() {
        let (mut account, medkits) = rifleman();
        account.generic_money = 0;
        let medkit = dict("medkit");
        let settled = settle(&mut account, &[(medkit, 2)]);
        assert_eq!(settled, Settled::default());
        assert_eq!(account.item(medkits).unwrap().condition_or_stack, 3);
        // A stack used up leaves the inventory and its slot.
        settle(&mut account, &[(medkit, 3)]);
        assert!(account.item(medkits).is_none());
        assert!(account.sync_kits());
        assert_eq!(account.kits[0].slots[13], None);
        // The round stays where it was.
        assert!(account.kits[0].slots[8].is_some());
    }

    #[test]
    fn consumables_are_bought_back_one_by_one_within_the_money() {
        let (mut account, medkits) = rifleman();
        let medkit = dict("medkit");
        let cost = prices::price(medkit).unwrap().cost;
        account.generic_money = 2 * cost + cost / 2;
        let settled = settle(&mut account, &[(medkit, 3)]);
        assert_eq!(settled.bought, [(medkit, 2)]);
        assert_eq!(settled.spent.autobuy_consumables, [(2 * cost, medkit)]);
        assert!(settled.spent.autobuy_ammo.is_empty());
        assert_eq!(account.item(medkits).unwrap().condition_or_stack, 4);
        assert_eq!(account.generic_money, cost / 2);
        // Known to no seller: the medkits (Scavengers, level 3) are not bought.
        for (_, points) in &mut account.reputations {
            *points = 0;
        }
        account.generic_money = 10 * cost;
        assert_eq!(settle(&mut account, &[(medkit, 1)]), Settled::default());
        assert_eq!(account.item(medkits).unwrap().condition_or_stack, 3);
    }

    #[test]
    fn the_spent_lists_go_out_with_the_inventory() {
        let (mut account, _) = rifleman();
        account.generic_money = 100_000;
        let medkit = dict("medkit");
        let settled = settle(&mut account, &[(medkit, 1)]);
        account.sync_kits();
        let message = super::super::wire::inventory_with_spent(&account, &settled.spent).unwrap();
        let mut client = Client::signed_in();
        let Decoded::Inventory { spent, .. } = client.receive(&message).unwrap() else {
            panic!("not the inventory");
        };
        assert_eq!(spent, settled.spent);
        // The tail: no ammo row, one consumable, no repair rows.
        let cost = prices::price(medkit).unwrap().cost;
        let body = message.body();
        let tail = &body[body.len() - 9..];
        assert_eq!(tail[0], 0);
        assert_eq!(tail[1], 1);
        assert_eq!(tail[2..6], cost.to_le_bytes());
        assert_eq!(tail[6..8], medkit.to_le_bytes());
        assert_eq!(tail[8], 0);
    }
}
