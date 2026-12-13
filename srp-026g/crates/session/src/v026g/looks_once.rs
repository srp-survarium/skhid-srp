//! A retired copy's look given once to the accounts that owned the copy before its look was a
//! camouflage (`docs/notes/weapon-camo.md`, "Twins"): the H&K MP7A1 "Legend", retired on 2026-12-04
//! with no look, whose look is the MP7's own camouflage since 2026-12-08 (the owner: "MP7A1 Legend
//! should become a skin"). Its owners are the accounts that held one in the newest database copy
//! before then, listed in `mp7_legend_owners.tsv`: their Legends are other items now, so nothing in
//! the database tells them. `GameAccounts::give_look_once` gives it at srp's start, once in the
//! database's life.

use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::lobby::FULL_CONDITION;

use super::account::Account;

/// A look given once to listed accounts.
pub struct LookGrant {
    /// The `g26_meta` key written once the accounts given it are.
    pub mark: &'static str,
    /// The camouflage given, by its dictionary name.
    pub look: &'static str,
    /// The accounts: one id a line, `#` a comment line.
    owners: &'static str,
}

/// The H&K MP7A1 "Legend"'s look, the MP7's own camouflage "Legend" (3307).
pub const MP7_LEGEND: LookGrant = LookGrant::new(
    "mp7_legend_look_given",
    "camo_own_mp7_silencer_special",
    include_str!("mp7_legend_owners.tsv"),
);

impl LookGrant {
    /// `look` given to `owners` (one account id a line, `#` a comment line), marked `mark`.
    pub const fn new(mark: &'static str, look: &'static str, owners: &'static str) -> Self {
        Self { mark, look, owners }
    }

    /// The accounts given it.
    pub fn accounts(&self) -> Vec<u32> {
        self.owners
            .lines()
            .filter(|line| !line.starts_with('#'))
            .map(|line| {
                line.parse()
                    .unwrap_or_else(|_| panic!("{}: `{line}` is no account id", self.mark))
            })
            .collect()
    }

    /// The look's dictionary id in `dictionary`.
    pub fn look_in(&self, dictionary: &Dictionary) -> Option<u16> {
        dictionary.item_named(self.look).map(|item| item.dict_id)
    }

    /// Gives `account` the look `look` (its dictionary id), into its inventory, unless it owns one:
    /// the item given.
    pub fn give(account: &mut Account, look: u16) -> Option<u32> {
        if account.inventory.iter().any(|item| item.dict_id == look) {
            return None;
        }
        Some(account.add_item(look, FULL_CONDITION))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_legend_owners_are_ids_each_once() {
        let mut accounts = MP7_LEGEND.accounts();
        assert_eq!(accounts.len(), 44);
        accounts.sort_unstable();
        accounts.dedup();
        assert_eq!(accounts.len(), 44);
    }

    #[test]
    fn an_account_owning_the_look_gets_none() {
        let mut account = Account::new("legend");
        let given = LookGrant::give(&mut account, 3307).expect("given");
        assert!(account.item(given).is_some_and(|item| item.dict_id == 3307));
        assert_eq!(LookGrant::give(&mut account, 3307), None);
        assert_eq!(
            account
                .inventory
                .iter()
                .filter(|item| item.dict_id == 3307)
                .count(),
            1
        );
    }
}
