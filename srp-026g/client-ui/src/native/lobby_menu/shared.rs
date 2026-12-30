//! What every part of the lobby reads. The screen holds it, changes it by
//! the game's calls alone, and lends it to the parts.
use super::account::{self, Account};
use super::catalogue::{self, Catalogue};
use super::factions::{self, Factions};
use super::message::Message;

#[derive(Default)]
pub(crate) struct Shared {
    pub catalogue: Catalogue,
    pub account: Account,
    pub factions: Factions,
}

/// What of it is new, for the parts that show it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Change {
    Catalogue(catalogue::Change),
    Account(account::Change),
    Factions(factions::Change),
}

impl Shared {
    /// What the call changes here. The message comes back for the part it
    /// is for, but a list of the catalogue, which is no part's.
    pub fn told(&mut self, message: Message) -> (Option<Change>, Option<Message>) {
        match message {
            Message::Catalogue(list) => (Some(Change::Catalogue(self.catalogue.told(list))), None),
            message => {
                let account = self.account.told(&message).map(Change::Account);
                let factions = || self.factions.told(&message).map(Change::Factions);
                (account.or_else(factions), Some(message))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Value;

    #[test]
    fn a_message_goes_on_to_its_part_but_a_list_of_the_catalogue() {
        let mut shared = Shared::default();
        let mut told = |name: &str, args: &[Value]| {
            let (change, message) = shared.told(Message::parse(name, args).unwrap());
            (change, message.is_some())
        };
        let items = told("_itemDescriptor.setItemsDictionary", &[Value::List(vec![])]);
        let change = Change::Catalogue(catalogue::Change::Items);
        assert_eq!(items, (Some(change), false));
        let gear = told("set_equipment_level", &[7u32.into()]);
        assert_eq!(gear, (Some(Change::Account(account::Change::Gear)), true));
        let faction = told("set_quest_active_faction", &[1u32.into()]);
        let change = Change::Factions(factions::Change::Active);
        assert_eq!(faction, (Some(change), true));
        assert_eq!(told("set_disk_query", &[2u32.into()]), (None, true));
    }
}
