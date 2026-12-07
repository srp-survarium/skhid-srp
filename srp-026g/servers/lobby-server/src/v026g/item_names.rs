//! The names players give their weapons (`docs/notes/item-names.md`): the
//! rename (`46 0C`, from client patch `rename_item`), the asker's own names
//! (`lobby::item_names::own_names`) and those of the account whose kits a
//! `93` shows (`viewed_names`, right before it).

use session::LockExt;
use session::v026g::account::Account;
use session::v026g::item_names::ItemNames;
use session::v026g::rules;
use survarium::v026g::lobby::AccountBody;
use survarium::v026g::lobby::item_names::{self, OwnNames};
use survarium::v026g::lobby::requests::id;

use super::core::{Core, Who};

/// The names of the items `account` owns, by item id.
fn owned(account: &Account) -> Vec<(u32, String)> {
    account
        .item_names
        .owned(&account.inventory)
        .map(|(id, name)| (id, name.as_str().to_owned()))
        .collect()
}

/// The names of the weapons in `body`'s kits (a `93`'s), each at its kit's
/// index and slot (`item_names::viewed_place`), by `names` (the account's
/// as they are now: a results screen's kits are the match's).
pub(super) fn viewed(body: &AccountBody, names: &ItemNames) -> Vec<(u32, String)> {
    let mut rows = Vec::new();
    for (kit_index, kit) in body.kits.iter().enumerate() {
        for (slot, held) in kit.slots.iter().enumerate() {
            let named = held
                .as_ref()
                .and_then(|held| body.items.get(usize::from(held.item_index)))
                .and_then(|item| names.get(item.item_id));
            if let Some(name) = named {
                rows.push((item_names::viewed_place(kit_index, slot), name.as_str().to_owned()));
            }
        }
    }
    rows
}

impl Core<'_> {
    /// Sends the asker its names: always for a reset or an answer, for a
    /// push only when they are not those it has.
    pub(super) fn sync_item_names(&mut self, who: &Who, kind: OwnNames) {
        let names = owned(&who.account.locked());
        let Some(player) = self.player_mut(who.addr) else {
            return;
        };
        if kind == OwnNames::Push && player.item_names_sent == names {
            return;
        }
        let rows: Vec<(u32, &str)> = names.iter().map(|(id, name)| (*id, name.as_str())).collect();
        let pages = item_names::own_names(kind, &rows);
        player.item_names_sent = names.clone();
        match pages {
            Ok(pages) => {
                for page in pages {
                    self.send(who.addr, page);
                }
            }
            Err(error) => log::error!("{}'s weapon names could not be sent: {error}", who.name),
        }
    }

    /// `46 0C`: names a weapon; answered with the names, done or refused
    /// (the movie showed the name at the click and takes the answer's). A
    /// refusal then says why in the lobby's message box (`84 49`, as a
    /// refused nickname does).
    pub(super) fn rename_item(&mut self, who: &Who, item_id: u32, name: &str) {
        let renamed = rules::rename_item(&mut who.account.locked(), item_id, name);
        if let Ok(true) = renamed {
            self.accounts.mark_dirty(who.account_id);
        }
        self.sync_item_names(who, OwnNames::Answer);
        if let Err(error) = renamed {
            log::info!("{}: rename of item {item_id} refused: {error}", who.name);
            self.deny(who.addr, id::PROFILE, error.text_key());
        }
    }

    /// The names of the weapons a `93` shows ([`viewed`]), sent to the asker
    /// right before it.
    pub(super) fn send_viewed_names(&mut self, who: &Who, names: &[(u32, String)]) {
        let rows: Vec<(u32, &str)> = names.iter().map(|(id, name)| (*id, name.as_str())).collect();
        match item_names::viewed_names(&rows) {
            Ok(pages) => {
                for page in pages {
                    self.send(who.addr, page);
                }
            }
            Err(error) => log::error!("weapon names for {} could not be sent: {error}", who.name),
        }
    }
}
