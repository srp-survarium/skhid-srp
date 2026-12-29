use super::super::action::Call;
use super::super::ids::{BundleId, DictId, Faction, ItemId};
use super::super::ranking::HIDE_OWNED;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    /// Into the inventory. One bought into a slot is a move from the shop.
    Buy {
        dict: DictId,
        /// Clips of a round, pieces of anything else.
        count: u32,
        seller: Option<Faction>,
    },
    BuyBundle(BundleId),
    Sell {
        item: ItemId,
        count: u32,
    },
    /// Answered by `Message::HideOwned`.
    AskHideOwned,
    HideOwned(bool),
}

impl Action {
    pub fn call(&self) -> Call {
        match self {
            // The last was whether gold pays.
            Self::Buy {
                dict,
                count,
                seller,
            } => Call::new(
                "buy_ok_clicked",
                [
                    dict.get().into(),
                    (*count).into(),
                    seller.map_or(0, Faction::code).into(),
                    false.into(),
                ],
            ),
            Self::BuyBundle(bundle) => Call::new("buy_shop_item", [bundle.0.into()]),
            Self::Sell { item, count } => {
                Call::new("sell_ok_clicked", [item.0.get().into(), (*count).into()])
            }
            Self::AskHideOwned => Call::ask(HIDE_OWNED),
            Self::HideOwned(ticked) => Call::ask(HIDE_OWNED + 1 + u32::from(*ticked)),
        }
    }
}
