//! What happens to the player's things, and what is to be done then.
use super::super::action;
use super::super::catalogue::Catalogue;
use super::super::ids::{ItemId, ModifierId, Silver, ThingId};
use super::super::inventory::Inventory;
use super::super::inventory::message::{Message as Items, Names};
use super::super::inventory::owned::Owned;
use super::super::item::Modifier;
use super::super::kits::loadouts::{Loadout, Loadouts};
use super::super::kits::message::{Counts, Kit, Mark, Message as Kits};
use super::super::message::Message;
use super::super::shell::message::Lock;
use super::super::workshop::action::Choice;
use super::super::workshop::message::{Message as Workshop, Roll};
use super::ask::{Ask, Moves, Purchase, Request, Sale};
use super::names::GivenName;
use std::collections::BTreeSet;
use ui_model::Reply;

/// What the game and the server say, each thing read by the dictionary.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Told {
    Inventory(Inventory),
    Thing(Box<Owned>),
    /// The game takes a fitting it has sold off its item by a call.
    Sold(ItemId),
    Kit(Kit),
    Counts(Counts),
    Silver(Silver),
    /// An upgrade's, by the item's grade.
    UpgradePrices(Vec<Silver>),
    Rolls(Vec<Roll>),
    /// The modification window's, for the item of the last answering roll.
    Changeable {
        cost: Silver,
        /// The modification changed last.
        last: Option<ModifierId>,
    },
    /// What a change paid for offers, for the same item.
    Offers(Vec<Modifier>),
    Names(Names<ItemId>),
    LoadoutNames(Names<Loadout>),
    Loadouts(Box<Loadouts>),
    Mark(Mark),
}

impl Told {
    /// `None` for what says nothing of the player's things. Of an item that
    /// is in no dictionary nothing is taken.
    pub fn new(message: Message, catalogue: &Catalogue) -> Reply<Option<Self>> {
        use super::super::account::message::Message as Account;
        Ok(Some(match message {
            Message::Inventory(message) => match message {
                Items::All(rows) => Self::Inventory(Inventory::new(rows, catalogue)?),
                Items::One(row) => Self::Thing(Box::new(Owned::new(*row, catalogue)?)),
                Items::Sold(item) => Self::Sold(item),
                Items::Names(names) => Self::Names(names),
            },
            Message::Account(Account::Silver(silver)) => Self::Silver(silver),
            Message::Kits(Kits::Kit(kit)) => Self::Kit(kit),
            Message::Kits(Kits::Counts(counts)) => Self::Counts(counts),
            Message::Kits(Kits::Loadouts(list)) => Self::Loadouts(list),
            Message::Kits(Kits::LoadoutNames(names)) => Self::LoadoutNames(names),
            Message::Kits(Kits::Mark(mark)) => Self::Mark(mark),
            Message::Workshop(Workshop::UpgradePrices(prices)) => Self::UpgradePrices(prices),
            Message::Workshop(Workshop::Rolls(rolls)) => Self::Rolls(rolls),
            Message::Workshop(Workshop::Changeable { cost, modifiers }) => {
                let last = modifiers.iter().find(|row| row.changed);
                Self::Changeable {
                    cost,
                    last: last.map(|row| row.modifier.id),
                }
            }
            Message::Workshop(Workshop::Offers(offers)) => Self::Offers(offers),
            _ => return Ok(None),
        }))
    }
}

/// What the player did. Any may come at any time: what cannot be done then
/// does nothing, but what the server alone can judge is asked of it.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Input {
    Move(Moves),
    Buy(Purchase),
    /// One after the other, and shown together.
    Sell(Vec<Sale>),
    /// Pays for the offers in place of a modification.
    Change {
        item: ThingId,
        old: ModifierId,
    },
    Choose {
        item: ThingId,
        choice: Choice,
    },
    Upgrade {
        item: ThingId,
        donor: ThingId,
    },
    /// `None` for the stock name.
    RenameLoadout {
        loadout: Loadout,
        name: Option<GivenName>,
    },
    Ask(Request),
}

/// What the items' windows work on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Access {
    Account,
    /// The sandbox or the range's desk: things are tried for nothing, and
    /// nothing is asked of the account.
    Trying,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Event {
    Told(Told),
    /// The game takes the lobby's calls from now on.
    Started,
    Access(Access),
    Input(Input),
}

/// Why something asked is not shown any more, or never went out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Why {
    /// The server has not done it. The game's own box has said the reason,
    /// but for an upgrade, which it answers with `Upgrade::Failed`.
    Refused,
    /// It is about a thing that was not bought.
    NotBought,
    /// The game signed in anew while it was held back.
    SignedIn,
    /// Things are only tried now.
    Trying,
}

/// What is shown otherwise now.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Change {
    /// These came, went, or are not as they were, their marks included.
    Things(BTreeSet<ThingId>),
    Kit,
    Silver,
    /// Where changes of these items' modifications stand.
    Rolls(BTreeSet<ItemId>),
    LoadoutNames,
    /// The clock by the silver comes or goes.
    Waits,
}

/// In this order, each after the game's own answers to the one before.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Action {
    Call(action::Action),
    /// As if the game said it: the panel it locked inside the call before
    /// stays open.
    Lock(Lock),
    /// Where the asker showed it done already, it is not.
    TakenBack(Ask, Why),
    Changed(Change),
}
