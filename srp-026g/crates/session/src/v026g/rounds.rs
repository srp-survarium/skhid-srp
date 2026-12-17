//! Rounds: the ammunition a kit loads (`docs/notes/ammo.md`; the owner, 2026-12-17: "no need for
//! ammo to be bought at all, you always have enough, it doesn't cost anything, the only way ammo
//! matters is which one you choose").
//!
//! Every round a player could load is every account's, always full: one stack of [`STOCK`] units
//! that no account owns, buys, sells, is given, spends or keeps. It is not in
//! [`Account::inventory`]: [`Account::item`] finds it by its id ([`item_id`]), so a kit's slot
//! names a round as it names an owned item, and the account body, the inventory push and the
//! match profile carry it like any stack.
//!
//! - **Which rounds**: every ammunition stack of the game data still in the game
//!   ([`is_round`]): the ones a player could load before, by buying them.
//!   No reputation gated a round (shop.tsv's ranks were not asked for, 2026-10-13); the round's
//!   grade still sets its kit's equipment level (`matchmaking::kit_level`).
//! - **The id**: [`FIRST_ID`] plus the round's dict id. An account's own items are numbered from
//!   1 and the lobby movie's guessed ids start at 0x7000_0000 (`Guesses.FIRST_GUESSED_ID`), so the
//!   range names no other item.
//! - **[`STOCK`]** is what a stack is to the lobby and the match's store of a round
//!   (`amount_in_storage`: each life and each ammo crate fill the kit's slots from it, and only
//!   the rounds fired leave it; `snapshot_rules.md` §7.3). Nothing changes in a match: the kit's
//!   slots, bags and magazines hold what they held, and crates refill them as before.
//! - **The stacks of before**: the load makes them rounds ([`stacks_to_rounds`]), once.

use std::sync::OnceLock;

use survarium::v026g::dictionary::Dictionary;
pub use survarium::v026g::rounds::is_ammo;
use survarium::v026g::rounds::is_round;

use super::account::{Account, Item, KitSlot, Reroll};
use super::presets::PresetSlot;

/// The units of a round's stack: what the lobby sees owned and what a match's store holds of it.
/// No match spends it: the most one weapon fired in a recorded match is 7,410 (the history of
/// 2026-12-15, 65,942 weapons in matches: 99 % fired under 1,000), and the matches of the twists
/// play with stores past 100,000 (`twist::STORE_LIVES`). Live accounts held stacks of up to
/// 24,368 in the lobby.
pub const STOCK: u32 = 100_000;

/// The first id of the rounds' range ([`item_id`]).
pub const FIRST_ID: u32 = 0x6F00_0000;

/// The id a round goes by.
pub fn item_id(dict_id: u16) -> u32 {
    FIRST_ID + u32::from(dict_id)
}

/// Every round, by dict id: each a full stack under its id.
pub fn all() -> &'static [Item] {
    static ROUNDS: OnceLock<Vec<Item>> = OnceLock::new();
    ROUNDS.get_or_init(|| {
        let mut rounds: Vec<Item> = Dictionary::shared()
            .items
            .iter()
            .filter(|item| is_round(item))
            .map(|item| Item {
                item_id: item_id(item.dict_id),
                dict_id: item.dict_id,
                condition_or_stack: STOCK,
                modifications: Vec::new(),
                upgrades: Vec::new(),
                reroll: Reroll::default(),
                roll_seed: 0,
            })
            .collect();
        rounds.sort_by_key(|round| round.dict_id);
        rounds
    })
}

/// The round `dict_id`, if it is one.
pub fn of_dict(dict_id: u16) -> Option<&'static Item> {
    let rounds = all();
    rounds
        .binary_search_by_key(&dict_id, |round| round.dict_id)
        .ok()
        .map(|index| &rounds[index])
}

/// The round whose id is `item_id`, if it is one.
pub fn by_id(item_id: u32) -> Option<&'static Item> {
    let dict_id = u16::try_from(item_id.checked_sub(FIRST_ID)?).ok()?;
    of_dict(dict_id)
}

/// What the load made of an account's ammunition stacks ([`stacks_to_rounds`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Converted {
    /// The stacks taken out of the inventory.
    pub stacks: usize,
    /// Their units together.
    pub units: u64,
    /// The kits' and presets' slots that named one and name its round now.
    pub slots: usize,
}

/// An account saved before rounds: its ammunition stacks leave the inventory, and every slot of
/// its kits and presets that named one names that stack's round, with the units it took. A stack
/// of an ammunition that is no round (none in the data of 2026-12-17) leaves its slots empty, as
/// an item gone does. No silver is paid for the stacks [choice, `docs/notes/ammo.md`].
pub fn stacks_to_rounds(account: &mut Account) -> Converted {
    let stacks: Vec<(u32, u16, u32)> = account
        .inventory
        .iter()
        .filter(|item| is_ammo(item.dict_id))
        .map(|item| (item.item_id, item.dict_id, item.condition_or_stack))
        .collect();
    let mut converted = Converted {
        stacks: stacks.len(),
        units: stacks.iter().map(|&(_, _, units)| u64::from(units)).sum(),
        slots: 0,
    };
    if stacks.is_empty() {
        return converted;
    }
    let round_of = |item_id: u32| {
        stacks
            .iter()
            .find(|&&(id, _, _)| id == item_id)
            .map(|&(_, dict_id, _)| of_dict(dict_id).map(|round| round.item_id))
    };
    for slot in account.kits.iter_mut().flat_map(|kit| kit.slots.iter_mut()) {
        let Some(held) = *slot else { continue };
        let Some(round) = round_of(held.item_id) else { continue };
        converted.slots += 1;
        *slot = round.map(|item_id| KitSlot { item_id, ..held });
    }
    for preset in account.presets.iter_mut().flatten() {
        for slot in preset.kits.iter_mut().flatten() {
            let Some(saved) = *slot else { continue };
            let Some(round) = round_of(saved.item_id) else { continue };
            converted.slots += 1;
            *slot = round.map(|item_id| PresetSlot { item_id, ..saved });
        }
    }
    account.inventory.retain(|item| !is_ammo(item.dict_id));
    converted
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::presets;

    fn dict(name: &str) -> u16 {
        Dictionary::shared().item_named(name).unwrap().dict_id
    }

    #[test]
    fn every_ammunition_a_shop_sold_is_a_round() {
        let ammo: Vec<u16> = Dictionary::shared()
            .items
            .iter()
            .filter(|item| is_ammo(item.dict_id))
            .map(|item| item.dict_id)
            .collect();
        let rounds: Vec<u16> = all().iter().map(|round| round.dict_id).collect();
        assert_eq!(rounds, ammo);
        assert_eq!(rounds.len(), 29);
        for round in all() {
            assert_eq!(by_id(round.item_id), Some(round));
            assert_eq!(round.condition_or_stack, STOCK);
            // A round is sold by no shop, for nothing.
            assert!(survarium::v026g::prices::sellers(round.dict_id).is_empty());
        }
        // Not a round: an item that is no ammunition, an id out of the range.
        assert_eq!(of_dict(dict("medkit")), None);
        assert_eq!(by_id(item_id(dict("ak_74m"))), None);
        assert_eq!(by_id(FIRST_ID - 1), None);
        assert_eq!(by_id(FIRST_ID + 0x1_0000), None);
    }

    /// A kit names a round as an owned item, but no action on what the account owns takes one:
    /// nothing a client sends gets anything of a round but the round in a kit.
    #[test]
    fn no_action_on_owned_items_takes_a_round() {
        use crate::v026g::{items_rules, moderation, rewards, rules};
        let mut account = Account::new("Alice");
        account.generic_money = 1_000_000;
        let round = account.kits[0].slots[8].unwrap().item_id;
        let pistol = account.kits[0].slots[7].unwrap().item_id;
        let camo = account.add_item(dict("camo_city"), survarium::v026g::lobby::FULL_CONDITION);
        let before = account.clone();
        assert_eq!(rules::sell(&mut account, round, 1), Err(rules::ActionError::NoSuchItem));
        assert_eq!(rules::rename_item(&mut account, round, "x"), Err(rules::ActionError::NotRenamable));
        assert!(items_rules::craft(&mut account, pistol, round, false).is_err());
        assert!(items_rules::craft(&mut account, round, pistol, false).is_err());
        assert!(items_rules::attach_upgrade(&mut account, round, camo, 3).is_err());
        assert!(items_rules::attach_upgrade(&mut account, pistol, round, 3).is_err());
        assert!(items_rules::reroll(&mut account, round, 1004).is_err());
        assert!(items_rules::switch_form(&mut account, Dictionary::shared(), round, false).is_err());
        assert_eq!(items_rules::roll_modifications(&mut account, round, 3, &mut survarium::v026g::drops::Rng::new(1)), 0);
        assert!(rewards::use_drop_card(&mut account, round, 5, &mut survarium::v026g::drops::Rng::new(1)).is_err());
        assert!(moderation::plan_take(&account, &[moderation::Pick { item_id: round, units: None }]).is_err());
        assert_eq!(account, before);
    }

    #[test]
    fn the_load_makes_the_stacks_of_before_rounds() {
        let mut account = Account::new("Alice");
        let rounds = dict("ammo_5.45x39_7n6m");
        let medkit = dict("medkit");
        // Saved before rounds: two ammunition stacks owned, one in kit 2 and a preset.
        account.inventory.push(Item {
            item_id: 900,
            dict_id: rounds,
            condition_or_stack: 330,
            modifications: Vec::new(),
            upgrades: Vec::new(),
            reroll: Reroll::default(),
            roll_seed: 0,
        });
        let stack = account.inventory.last().unwrap().clone();
        account.inventory.push(Item { item_id: 901, dict_id: dict("ammo_7.62x25"), ..stack });
        let kits = account.add_item(medkit, 4);
        account.kits[1].slots[8] = Some(KitSlot { item_id: 900, count: 120 });
        account.kits[1].slots[13] = Some(KitSlot { item_id: kits, count: 2 });
        let mut preset = presets::Preset::EMPTY;
        preset.kits[0][9] = Some(PresetSlot { item_id: 901, dict_id: dict("ammo_7.62x25"), count: 40 });
        account.presets[2] = Some(preset);
        let starter = account.kits[0].slots[8];
        let converted = stacks_to_rounds(&mut account);
        assert_eq!(converted, Converted { stacks: 2, units: 660, slots: 2 });
        assert!(account.inventory.iter().all(|item| !is_ammo(item.dict_id)));
        assert_eq!(account.kits[1].slots[8], Some(KitSlot { item_id: item_id(rounds), count: 120 }));
        assert_eq!(account.kits[1].slots[13], Some(KitSlot { item_id: kits, count: 2 }));
        // A new account's kit names its round already.
        assert_eq!(account.kits[0].slots[8], starter);
        assert_eq!(starter.unwrap().item_id, item_id(dict("ammo_7.62x25")));
        assert_eq!(
            account.presets[2].as_ref().unwrap().kits[0][9].unwrap().item_id,
            item_id(dict("ammo_7.62x25"))
        );
        // Again: nothing to do.
        assert_eq!(stacks_to_rounds(&mut account), Converted::default());
    }
}
