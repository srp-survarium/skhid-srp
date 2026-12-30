use super::super::action::Call;
use super::super::action::Few;
use super::super::ids::ItemId;
use super::super::ranking::ITEM_NAMES;
use crate::Value;
use ui_model::slots::Slot;

/// No id the movie made up for a thing just bought may be in any of these:
/// the account's own state holds such an action until the server's id came.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    /// Armour and first weapons the player may put on next, nearest first,
    /// for the character to load.
    Near(Few<(Slot, ItemId), 0, 256>),
    /// The names of the account's things and loadouts, which a sign-in also
    /// brings.
    AskNames,
    /// An empty name is the item's own again.
    Rename { item: ItemId, name: String },
    /// Opens or closes a visor.
    SwitchForm(ItemId),
}

impl Action {
    pub fn call(&self) -> Call {
        match self {
            Self::Near(items) => {
                let pairs = items.as_slice().iter();
                let numbers = pairs.flat_map(|&(slot, item)| [slot as u32, item.0.get()]);
                Call::new("srp_near_items", numbers.map(Value::from))
            }
            Self::AskNames => Call::ask(ITEM_NAMES),
            Self::Rename { item, name } => Call::new(
                "srp_rename_item",
                [item.0.get().into(), name.as_str().into()],
            ),
            Self::SwitchForm(item) => Call::new("srp_switch_form", [item.0.get().into()]),
        }
    }
}
