//! The names players give their weapons (`docs/notes/item-names.md`): the
//! lobby shows a weapon's custom name in place of its stock one, to its owner
//! and to whoever looks at the owner's kits. Nothing of a match reads them.
//!
//! A name is the account's, by the item's id; an item gone from the
//! inventory takes its name with it ([`ItemNames::owned`] skips it, the save
//! drops it).

use std::collections::BTreeMap;

use super::account::{Item, cap_name};

/// A name as players give one, to a kit or a weapon: blanks at its ends
/// trimmed, cut to the client's name limit (`limits::NAME`, 63 bytes, on a
/// character's boundary). Empty: the stock name again.
pub fn given_name(name: &str) -> String {
    cap_name(name.trim())
}

/// A custom name: never empty, at most `limits::NAME` bytes, trimmed
/// ([`given_name`]).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ItemName(String);

impl ItemName {
    /// The name `raw` makes ([`given_name`]); none when it is empty.
    pub fn parse(raw: &str) -> Option<Self> {
        let name = given_name(raw);
        (!name.is_empty()).then_some(Self(name))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The account's custom names, by item id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemNames(BTreeMap<u32, ItemName>);

impl ItemNames {
    /// Names `item_id`, or gives it its stock name again (`None`). Whether
    /// anything changed.
    pub fn set(&mut self, item_id: u32, name: Option<ItemName>) -> bool {
        match name {
            Some(name) => self.0.insert(item_id, name.clone()).as_ref() != Some(&name),
            None => self.0.remove(&item_id).is_some(),
        }
    }

    pub fn get(&self, item_id: u32) -> Option<&ItemName> {
        self.0.get(&item_id)
    }

    /// The names of the items `inventory` still holds, by item id.
    pub fn owned<'a>(&'a self, inventory: &'a [Item]) -> impl Iterator<Item = (u32, &'a ItemName)> + 'a {
        self.0
            .iter()
            .filter(|(id, _)| inventory.iter().any(|item| item.item_id == **id))
            .map(|(id, name)| (*id, name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_trimmed_and_cut_and_an_empty_one_is_none() {
        assert_eq!(ItemName::parse("  feather ").unwrap().as_str(), "feather");
        assert_eq!(ItemName::parse("   "), None);
        assert_eq!(ItemName::parse(""), None);
        // 63 bytes at most, on a character's boundary: 31 two-byte letters.
        let long = "п".repeat(40);
        assert_eq!(ItemName::parse(&long).unwrap().as_str(), "п".repeat(31));
        assert_eq!(ItemName::parse(&"x".repeat(100)).unwrap().as_str().len(), 63);
    }

    #[test]
    fn set_says_whether_it_changed() {
        let mut names = ItemNames::default();
        let feather = ItemName::parse("feather");
        assert!(names.set(4, feather.clone()));
        assert!(!names.set(4, feather.clone()));
        assert!(names.set(4, ItemName::parse("quill")));
        assert!(names.set(4, None));
        assert!(!names.set(4, None));
        assert_eq!(names.get(4), None);
    }
}
