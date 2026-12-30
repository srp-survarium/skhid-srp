//! The place on a report where a drop card gives one more item. The server
//! takes one card a player a match (`docs/notes/drop_cards.md`).
use super::super::catalogue::Catalogue;
use super::super::catalogue::entry::{Kind, Voucher};
use super::super::ids::ItemId;
use super::super::inventory::message::Item;
use super::super::item::Prize;
use std::num::NonZeroU32;

/// The drop cards the account owns, in one stack.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Cards {
    pub item: ItemId,
    pub count: NonZeroU32,
}

impl Cards {
    /// A stack used up stays in the game's inventory with 0 until the next.
    pub fn of(items: &[Item], catalogue: &Catalogue) -> Option<Self> {
        items.iter().find_map(|item| {
            let entry = catalogue.entry(item.dict)?;
            let count = NonZeroU32::new(item.amount)?;
            (entry.kind == Kind::Voucher(Voucher::DropCard)).then_some(Self {
                item: item.id,
                count,
            })
        })
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Slot {
    /// Grey: the match takes no card, or the server refused one.
    Shut,
    /// A press uses a card, or buys one where there is none.
    Open,
    /// One was bought for it, and is not in the inventory yet.
    Buying,
    /// A card's use waits for the answer to the buy that brought the card.
    Held,
    /// A card is used: its item comes, or a refusal.
    Asked,
    /// What the card gave.
    Done(Prize),
}

/// What happens to a slot.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Step {
    Pressed,
    /// The buy dialog's yes.
    Bought,
    /// The inventory was told anew.
    Inventory,
    /// The use went out to the server.
    Sent,
    /// It never will: the buy made no card, or a sign-in came first.
    Dropped,
    Refused,
    Gave(Prize),
    /// Nothing asked before is answered any more.
    SignedIn,
    /// Another report is shown.
    Left,
}

/// What the slot wants done.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Want {
    Use(ItemId),
    Buy,
}

impl Slot {
    pub(super) fn step(self, step: Step, cards: Option<Cards>) -> (Self, Option<Want>) {
        match (self, step, cards) {
            (Self::Open, Step::Pressed | Step::Bought, Some(cards))
            | (Self::Buying, Step::Inventory, Some(cards)) => {
                (Self::Held, Some(Want::Use(cards.item)))
            }
            (Self::Open, Step::Pressed, None) => (Self::Open, Some(Want::Buy)),
            (Self::Open, Step::Bought, None) => (Self::Buying, None),
            (Self::Held, Step::Sent, _) => (Self::Asked, None),
            // The box is of the buy. A use held for it is dropped by itself.
            (Self::Buying, Step::Refused | Step::Left, _)
            | (Self::Held, Step::Dropped, _)
            | (Self::Buying | Self::Held | Self::Asked, Step::SignedIn, _) => (Self::Open, None),
            (Self::Asked, Step::Refused, _) => (Self::Shut, None),
            // A box does not say what it refuses. One of another request, a
            // friend's, may have shut the slot before the item came.
            (Self::Asked | Self::Shut, Step::Gave(prize), _) => (Self::Done(prize), None),
            (slot, _, _) => (slot, None),
        }
    }

    /// Until it is over no other slot takes a card: neither a refusal nor an
    /// item says which it is for.
    pub(super) fn is_under_way(&self) -> bool {
        matches!(self, Self::Buying | Self::Held | Self::Asked)
    }
}
