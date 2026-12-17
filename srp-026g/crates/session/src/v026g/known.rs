//! What `srp.db` and the code name of the game's data, checked against the
//! server's game data at start: the kept state ([`Lacking`]) and the items
//! and ids the lobby's rules name ([`check_code`]).
//!
//! The accounts keep items by their dict id, their modifications and
//! defects by id, the daily bonus's reward by dict id and quests by id; the
//! kept results screens keep the items they show. All of these are
//! definitions of the server's game data (`survarium::v026g::game_data`):
//! of `resources.db` or of one of its patches. One that the data lacks
//! means data made without a patch the items came from (or a bad build),
//! not an item to throw away: `srp` refuses to start and names them
//! ([`GameAccounts::with_repository`](super::GameAccounts::with_repository)),
//! and nothing of the accounts is changed. [`Account::repair`] never deletes
//! anything for an unknown definition.
//!
//! Not checked here: the dict id an upgrade record holds. A record saved up
//! to release 68 holds a scope variant (`survarium::v026g::scopes`), an
//! entry of the game data that is no item anyone owns and that a release
//! may withdraw; and a release may withdraw a pair of the modules table.
//! Such a record is repaired, not refused: the load gives a scope's record
//! its scope's own dict id
//! ([`super::items_rules::scope_records_to_own_ids`]), takes off the item
//! what no longer fits it and says so
//! ([`super::items_rules::upgrades_taken_off`]), a kept results screen
//! loses it when restored ([`super::rewards::Results::restored`]), and the
//! wire never sends one whose dict id the data lacks
//! ([`super::wire::item_descr`]). The scope item a player owns is an
//! item like any other and stays checked.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::game_data::GameDataError;
use survarium::v026g::lobby::ItemDescr;
use survarium::v026g::modifications::Modifications;
use survarium::v026g::quests::Quests;
use survarium::v026g::retired_items;
use survarium::v026g::retired_rolls;
use survarium::v026g::tables::{self, Named};

use super::account::Account;
use super::rewards::MatchReport;

/// How many accounts a line names before it says how many more.
const NAMED: usize = 5;

/// What the kept state names that the game data lacks: each id with where
/// it is named (`account <id>`, `report <match id>`).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Lacking {
    pub items: BTreeMap<u32, BTreeSet<String>>,
    pub modifications: BTreeMap<u32, BTreeSet<String>>,
    pub quests: BTreeMap<u32, BTreeSet<String>>,
}

fn note(map: &mut BTreeMap<u32, BTreeSet<String>>, id: u32, place: &str) {
    map.entry(id).or_default().insert(place.to_owned());
}

impl Lacking {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.modifications.is_empty() && self.quests.is_empty()
    }

    /// An item; a copy no longer in the game is none missing: the load makes it its plain item
    /// (`items_rules::retired_items_to_plain`, `rewards::retired_items_to_plain`).
    fn item(&mut self, dict_id: u32, place: &str) {
        let known = u16::try_from(dict_id).ok().is_some_and(|dict_id| {
            let dictionary = Dictionary::shared();
            dictionary.item(retired_items::current_in(dictionary, dict_id)).is_some()
        });
        if !known {
            note(&mut self.items, dict_id, place);
        }
    }

    fn modification(&mut self, id: u32, place: &str) {
        let table = Modifications::shared();
        if table.modification(id).is_none() && table.defect(id).is_none() {
            note(&mut self.modifications, id, place);
        }
    }

    /// An account's modification, or a kept report's: one the load replaces
    /// before anything reads it ([`retired_rolls::is_replaced_at_load`]: a
    /// removed grade or kind; `items_rules::replace_retired_rolls`,
    /// `rewards::replace_retired_rolls`) is no data missing.
    fn own_modification(&mut self, id: u32, place: &str) {
        if !retired_rolls::is_replaced_at_load(id) {
            self.modification(id, place);
        }
    }

    /// Everything of `account` that names the game's data.
    pub fn account(&mut self, account_id: u32, account: &Account) {
        let place = format!("account {account_id}");
        for item in &account.inventory {
            self.item(u32::from(item.dict_id), &place);
            for &(id, _) in &item.modifications {
                self.own_modification(id, &place);
            }
            let reroll = &item.reroll;
            if reroll.modification != 0 {
                self.own_modification(reroll.modification, &place);
            }
            if let Some((replaced, choices)) = reroll.offer {
                for &id in std::iter::once(&replaced).chain(choices.ids()) {
                    self.own_modification(id, &place);
                }
            }
        }
        let quests = Quests::shared();
        let ids = account.quests.iter().map(|quest| quest.quest_id);
        for id in ids.chain(account.quest_cooldowns.iter().map(|&(id, _)| id)) {
            if quests.quest(id).is_none() {
                note(&mut self.quests, id, &place);
            }
        }
    }

    fn descr(&mut self, item: &ItemDescr, place: &str) {
        self.item(u32::from(item.dict_id), place);
        // Reports store the wire copy, where a part is a gun-specific modification.
        // Inventory and reroll fields above can never hold these wire-only ids.
        let dictionary = Dictionary::shared();
        let mut current = item.clone();
        super::rewards::restore_descriptor(&mut current, dictionary);
        let kept = current.modifications.iter()
            .filter(|entry| entry.state || !retired_rolls::is_replaced_at_load(entry.id))
            .map(|entry| (entry.id, entry.state));
        if let Err((id, _)) = Modifications::shared().check_on(dictionary, current.dict_id, kept) {
            note(&mut self.modifications, id, place);
        }
    }

    /// Every item a kept results screen shows.
    pub fn report(&mut self, report: &MatchReport) {
        let place = format!("report {:#x}", report.match_id);
        for player in &report.players {
            let reward = &player.reward;
            if let Some(drop) = &reward.drop {
                self.item(u32::from(drop.dict_id), &place);
            }
            for &(dict_id, _) in &reward.supplies_used {
                self.item(u32::from(dict_id), &place);
            }
            for (_, rows, _) in reward.spent.lists() {
                for &(_, dict_id) in rows {
                    self.item(u32::from(dict_id), &place);
                }
            }
            if let Some(dropped) = &player.full.dropped {
                self.descr(dropped, &place);
            }
            for item in &player.body.items {
                self.descr(item, &place);
            }
        }
    }
}

/// `ids` of `what`, each with up to [`NAMED`] places.
fn list(
    f: &mut fmt::Formatter<'_>,
    what: &str,
    ids: &BTreeMap<u32, BTreeSet<String>>,
) -> fmt::Result {
    if ids.is_empty() {
        return Ok(());
    }
    write!(f, "; {what}")?;
    for (index, (id, places)) in ids.iter().enumerate() {
        let named: Vec<&str> = places.iter().take(NAMED).map(String::as_str).collect();
        let more = places.len().saturating_sub(NAMED);
        write!(
            f,
            "{} {id} ({}{})",
            if index == 0 { "" } else { "," },
            named.join(", "),
            if more > 0 {
                format!(" and {more} more")
            } else {
                String::new()
            }
        )?;
    }
    Ok(())
}

impl fmt::Display for Lacking {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the kept accounts name what the server's game data ({}) lacks",
            survarium::v026g::game_data::shared().origin
        )?;
        list(f, "item dict ids", &self.items)?;
        list(f, "modification ids", &self.modifications)?;
        list(f, "quest ids", &self.quests)?;
        write!(
            f,
            ". The data was made without a patch these came from (or is not the release's): \
             build it with every patch released (srp-game-data build) and start srp again. \
             Nothing was changed"
        )
    }
}

/// Every item this crate's code names (the game's files do not): the drop
/// card and the grenade of the grenade quests. See [`check_code`].
pub fn named_items() -> Vec<Named> {
    vec![
        ("rewards::DROP_CARD", super::rewards::DROP_CARD),
        ("quests::GRENADE", super::quests::GRENADE),
    ]
}

/// What the code of the lobby's rules names of the game's data, all in
/// the data of this process ([`survarium::v026g::game_data::shared`]):
/// the items of [`named_items`], the dict id of silver the
/// rewards and the daily bonus give (what a new account is given is checked
/// by `game_data::init`, `survarium::v026g::new_account`). Else an error that
/// lists every one it lacks: srp does not start (`survarium`'s own names
/// are checked by `game_data::init`, `tables::named_items`). Each is
/// otherwise looked up when used, and one the data lacks would be
/// skipped there without a word.
pub fn check_code() -> Result<(), GameDataError> {
    let data = survarium::v026g::game_data::shared();
    let dictionary = Dictionary::shared();
    let mut missing = tables::lacking(dictionary, &named_items());
    let ids = [
        ("rewards::GENERIC_MONEY", super::rewards::GENERIC_MONEY),
        ("bonus::GENERIC_MONEY", super::bonus::GENERIC_MONEY),
    ];
    for (place, dict_id) in ids {
        if dictionary.item(dict_id).is_none() {
            missing.push(format!("{place} dict id {dict_id}"));
        }
    }
    if missing.is_empty() {
        Ok(())
    } else {
        Err(tables::lacking_error(&data.origin, &missing))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_lobby_code_names_is_in_the_data() {
        assert_eq!(check_code(), Ok(()));
    }

    /// Data without the drop card or the quests' grenade: named, with where.
    #[test]
    fn an_item_the_lobby_code_names_and_the_data_lacks_is_named() {
        let mut dictionary = Dictionary::shared().clone();
        dictionary.items.retain(|item| {
            item.name != super::super::rewards::DROP_CARD
                && item.name != super::super::quests::GRENADE
        });
        assert_eq!(
            tables::lacking(&dictionary, &named_items()),
            [
                "rewards::DROP_CARD drop_card",
                format!("quests::GRENADE {}", super::super::quests::GRENADE).as_str(),
            ]
        );
    }
}
