//! What the premium shop (lobby 0x95, `lobby.md` §2.18) offers: nothing.
//! There is no premium account (the owner, 2026-11-09: what it paid, every
//! account is paid, `docs/notes/premium.md`), so the dictionary's seven
//! premium-time bundles (ids 1..=7) were offered by no record, and since
//! 2026-12-04 neither are its seven item bundles (ids 8..=14; the owner:
//! "we need to also get rid of sellable bundles"). The lobby is sent the
//! shop with no record, and a `47 02` is refused.
//!
//! What the bundles held is in the shop on its own (the owner, 2026-12-04:
//! "if something is not sellable, we should sell it for the normal silver
//! price from that bundle"; `docs/notes/premium.md`, "The bundles").
//!
//! # Premium items one by one
//!
//! A 0x95 record can only be premium time or a bundle, so the premium
//! items (the premium camouflages and decals, the AK-74N, the golden
//! weapons and premium armour still in the game) go where the client has a
//! place for them: the price list (0x8A), which the shop's window fills its
//! list from whatever the category (`GangShop.setupShopItems`; it has icons
//! for vouchers, decals and camouflages); the stock buy dialog paid gold for
//! an item the dictionary calls premium (`MessageAsk`: `_money_type =
//! isPremium`), srp's lobby movie pays silver for every item. PROVEN for
//! the window. [choice] srp lists every premium item with a price at its
//! `base_cost` (silver, `items.tsv`), under seller 0 (sold to everyone):
//! [`premium_price_list`]. The items no shop sells ([`prices::is_not_sold`]:
//! the Russian and Belarusian flags and coats of arms, the flag of the USSR
//! and the red star, the owner's choice of 2026-10-18; the copies no longer
//! in the game) are not listed.

use super::dictionary::Dictionary;
use super::prices::{self, PriceItem};

/// The premium items sold one by one, by `dict_id`.
pub fn premium_price_list() -> &'static [PriceItem] {
    static SHARED: std::sync::OnceLock<Vec<PriceItem>> = std::sync::OnceLock::new();
    SHARED.get_or_init(|| {
        Dictionary::shared()
            .items
            .iter()
            .filter(|item| item.is_premium && item.base_cost > 0)
            .filter(|item| !prices::is_not_sold(item))
            .map(|item| PriceItem {
                cost: item.base_cost,
                dict_id: item.dict_id,
                level: 0,
                faction_id: 0,
            })
            .collect()
    })
}

/// The price of a premium item sold one by one.
pub fn premium_price(dict_id: u16) -> Option<&'static PriceItem> {
    let list = premium_price_list();
    list.binary_search_by_key(&dict_id, |price| price.dict_id)
        .ok()
        .map(|index| &list[index])
}

/// The whole price list the lobby is sent (0x8A): the shop's
/// ([`prices::price_list`]; an item two factions sell has two records) and
/// the premium items, all in silver, by `dict_id` and seller.
pub fn price_list() -> &'static [PriceItem] {
    static SHARED: std::sync::OnceLock<Vec<PriceItem>> = std::sync::OnceLock::new();
    SHARED.get_or_init(|| {
        let mut list: Vec<PriceItem> = prices::price_list()
            .iter()
            .chain(premium_price_list())
            .copied()
            .collect();
        list.sort_by_key(|price| (price.dict_id, price.faction_id));
        list
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dict(name: &str) -> u16 {
        Dictionary::shared().item_named(name).unwrap().dict_id
    }

    /// The decals no shop sells (2026-10-18, `prices::is_not_sold`), the
    /// three vouchers removed (2026-11-08) and the copies retired
    /// (2026-12-04): the premium list is every other premium item with a
    /// price, and neither list the lobby is sent has them.
    #[test]
    fn the_premium_list_leaves_out_what_is_not_sold() {
        let dictionary = Dictionary::shared();
        let excluded: Vec<u16> = dictionary
            .items
            .iter()
            .filter(|item| item.is_premium && prices::is_not_sold(item))
            .map(|item| item.dict_id)
            .collect();
        let retired = dictionary.items.iter().filter(|item| item.retired_for.is_some()).count();
        // Those of `items.tsv` the test data has: the eleven of 2026-12-04 but the MP7A1
        // "Legend" (a Skhid item) and, of the fifteen of 2026-12-06, the SR-3M's copy.
        assert_eq!(retired, 11);
        assert_eq!(excluded.len(), 9 + retired);
        for &dict_id in &excluded {
            assert_eq!(premium_price(dict_id), None);
            assert!(price_list().iter().all(|price| price.dict_id != dict_id));
        }
        let kept: Vec<u16> = dictionary
            .items
            .iter()
            .filter(|item| item.is_premium && item.base_cost > 0)
            .map(|item| item.dict_id)
            .filter(|dict_id| !excluded.contains(dict_id))
            .collect();
        let listed: Vec<u16> = premium_price_list().iter().map(|p| p.dict_id).collect();
        assert_eq!(listed, kept);
        // The other 77 premium flags and coats of arms stay at their 300
        // gold, in silver.
        let decals = premium_price_list()
            .iter()
            .filter(|price| dictionary.item(price.dict_id).unwrap().category == 26)
            .inspect(|price| assert_eq!(price.cost, 30_000))
            .count();
        assert_eq!(decals, 83 - 6);
    }

    /// What the bundles held is sold on its own (2026-12-04), the copies
    /// retired since as their plain items (the SR-3M, 2026-12-06).
    #[test]
    fn what_the_bundles_held_is_sold_on_its_own() {
        let sold = |name: &str| price_list().iter().any(|price| price.dict_id == dict(name));
        for name in [
            "bm_torso_4",
            "bm_legs_4",
            "uzi",
            "ak_74n",
            "izh_27_lancaster",
            "sr3m",
            "vityaz",
            "vss",
            "scav_torso_4",
            "scav_legs_4",
            "kiparis",
            "ammo_9x19p_para",
            "ammo_5.45x39_7n6m",
            "ammo_12mm_buck",
            "ammo_sp6",
            "ammo_sp5",
            "ammo_9x18_makarov",
        ] {
            assert!(sold(name), "{name}");
        }
        for name in [
            "bm_torso_4_premium",
            "bm_legs_4_premium",
            "uzi_premium",
            "ak_74n_premium",
            "izh_27_lancaster_premium",
            "vityaz_premium",
            "vss_premium",
            "scav_torso_4_premium",
            "scav_legs_4_premium",
            "kiparis_premium",
            "sr3m_premium",
        ] {
            assert!(!sold(name), "{name}");
        }
    }
}
