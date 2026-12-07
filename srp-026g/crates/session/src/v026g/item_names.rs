//! The names players give their equipment and loadouts
//! (`docs/notes/item-names.md`): the lobby shows an item's custom name in
//! place of its stock one, to its owner and to whoever looks at the owner's
//! kits, and a loadout's in place of "Loadout N". Nothing of a match reads
//! them.
//!
//! An item's name is the account's, by the item's id; an item gone from the
//! inventory takes its name with it ([`ItemNames::owned`] skips it, the save
//! drops it). A loadout's is the account's, by the loadout.

use std::collections::BTreeMap;

use survarium::v026g::dictionary::Item as DictionaryItem;
use survarium::v026g::lobby::presets::Loadout;
use survarium::v026g::{armour, weapon};

use super::account::{Item, cap_name};
use super::presets::PRESETS;

/// A name as players give one, to a kit, an item or a loadout: blanks at
/// its ends trimmed, cut to the client's name limit (`limits::NAME`, 63
/// bytes, on a character's boundary). Empty: the stock name again.
pub fn given_name(name: &str) -> String {
    cap_name(name.trim())
}

/// A custom name: never empty, at most `limits::NAME` bytes, trimmed
/// ([`given_name`]).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GivenName(String);

impl GivenName {
    /// The name `raw` makes ([`given_name`]); none when it is empty.
    pub fn parse(raw: &str) -> Option<Self> {
        let name = given_name(raw);
        (!name.is_empty()).then_some(Self(name))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What of an inventory takes a name of its own, by the game data's
/// category of the item (`items_dict.item_category`): the weapons and the
/// seven pieces of armour, each one owned item. Stacks (ammo, medicines,
/// traps, grenades, artefacts, money) are counts, not things, and cosmetics
/// and attachments are parts of another item: none takes a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renamable {
    /// Categories 8 and 13 to 17 ([`weapon::CATEGORIES`]).
    Weapon,
    /// 1.
    Helmet,
    /// 2.
    Mask,
    /// 3.
    BodyArmour,
    /// 4: a backpack or an oxygen tank ("Gear").
    Gear,
    /// 5.
    Trousers,
    /// 6.
    Gloves,
    /// 7.
    Boots,
}

impl Renamable {
    /// The kind of an item of the dictionary; none for one that takes no
    /// name.
    pub fn of(item: &DictionaryItem) -> Option<Self> {
        if item.is_stack {
            return None;
        }
        if weapon::CATEGORIES.contains(&item.category) {
            return Some(Self::Weapon);
        }
        const _: () = assert!(*armour::CATEGORIES.start() == 1 && *armour::CATEGORIES.end() == 7);
        Some(match item.category {
            1 => Self::Helmet,
            2 => Self::Mask,
            3 => Self::BodyArmour,
            4 => Self::Gear,
            5 => Self::Trousers,
            6 => Self::Gloves,
            7 => Self::Boots,
            _ => return None,
        })
    }
}

/// The account's custom names of items, by item id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemNames(BTreeMap<u32, GivenName>);

impl ItemNames {
    /// Names `item_id`, or gives it its stock name again (`None`). Whether
    /// anything changed.
    pub fn set(&mut self, item_id: u32, name: Option<GivenName>) -> bool {
        match name {
            Some(name) => self.0.insert(item_id, name.clone()).as_ref() != Some(&name),
            None => self.0.remove(&item_id).is_some(),
        }
    }

    pub fn get(&self, item_id: u32) -> Option<&GivenName> {
        self.0.get(&item_id)
    }

    /// The names of the items `inventory` still holds, by item id.
    pub fn owned<'a>(&'a self, inventory: &'a [Item]) -> impl Iterator<Item = (u32, &'a GivenName)> + 'a {
        self.0
            .iter()
            .filter(|(id, _)| inventory.iter().any(|item| item.item_id == **id))
            .map(|(id, name)| (*id, name))
    }
}

/// The account's custom names of its loadouts; none: "Loadout N", the
/// client's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadoutNames([Option<GivenName>; PRESETS]);

impl LoadoutNames {
    /// Names `loadout`, or gives it its stock name again (`None`). Whether
    /// anything changed.
    pub fn set(&mut self, loadout: Loadout, name: Option<GivenName>) -> bool {
        let slot = &mut self.0[loadout.index()];
        let changed = *slot != name;
        *slot = name;
        changed
    }

    pub fn get(&self, loadout: Loadout) -> Option<&GivenName> {
        self.0[loadout.index()].as_ref()
    }

    /// The loadouts named, loadout 1 first.
    pub fn named(&self) -> impl Iterator<Item = (Loadout, &GivenName)> + '_ {
        Loadout::ALL
            .into_iter()
            .filter_map(|loadout| Some((loadout, self.get(loadout)?)))
    }
}

#[cfg(test)]
mod tests {
    use survarium::v026g::dictionary::Dictionary;

    use super::*;

    #[test]
    fn a_name_is_trimmed_and_cut_and_an_empty_one_is_none() {
        assert_eq!(GivenName::parse("  feather ").unwrap().as_str(), "feather");
        assert_eq!(GivenName::parse("   "), None);
        assert_eq!(GivenName::parse(""), None);
        // 63 bytes at most, on a character's boundary: 31 two-byte letters.
        let long = "п".repeat(40);
        assert_eq!(GivenName::parse(&long).unwrap().as_str(), "п".repeat(31));
        assert_eq!(GivenName::parse(&"x".repeat(100)).unwrap().as_str().len(), 63);
    }

    #[test]
    fn set_says_whether_it_changed() {
        let mut names = ItemNames::default();
        let feather = GivenName::parse("feather");
        assert!(names.set(4, feather.clone()));
        assert!(!names.set(4, feather.clone()));
        assert!(names.set(4, GivenName::parse("quill")));
        assert!(names.set(4, None));
        assert!(!names.set(4, None));
        assert_eq!(names.get(4), None);
    }

    #[test]
    fn a_loadout_is_named_and_given_its_stock_name_again() {
        let mut names = LoadoutNames::default();
        let third = Loadout::from_number(3).unwrap();
        assert!(names.set(third, GivenName::parse(" Snipers ")));
        assert!(!names.set(third, GivenName::parse("Snipers")));
        assert_eq!(names.get(third).unwrap().as_str(), "Snipers");
        let named: Vec<(u8, &str)> = names.named().map(|(loadout, name)| (loadout.number(), name.as_str())).collect();
        assert_eq!(named, vec![(3, "Snipers")]);
        assert!(names.set(third, None));
        assert!(!names.set(third, None));
        assert_eq!(names.named().count(), 0);
    }

    /// Every weapon and piece of armour of the game data takes a name; no
    /// stack, cosmetic or attachment does.
    #[test]
    fn the_renamable_kinds_are_the_weapons_and_armour_of_the_game_data() {
        let dictionary = Dictionary::shared();
        for item in &dictionary.items {
            let kind = Renamable::of(item);
            let gear = weapon::CATEGORIES.contains(&item.category) || armour::CATEGORIES.contains(&item.category);
            assert_eq!(kind.is_some(), gear && !item.is_stack, "{} ({})", item.name, item.category);
        }
        let of = |name: &str| Renamable::of(dictionary.item_named(name).unwrap());
        assert_eq!(of("ak_74m"), Some(Renamable::Weapon));
        assert!(dictionary.items.iter().filter(|item| item.category == 4).all(|item| Renamable::of(item) == Some(Renamable::Gear)));
        assert!(dictionary.items.iter().filter(|item| item.category == 3).all(|item| Renamable::of(item) == Some(Renamable::BodyArmour)));
        // Ammo, artefacts (stacks since 0.26g), scopes, camouflages, decals, money: none.
        for category in [9, 10, 11, 12, 22, 24, 25, 26, 27, 28] {
            assert!(dictionary.items.iter().filter(|item| item.category == category).all(|item| Renamable::of(item).is_none()), "{category}");
        }
    }
}
