use super::super::action::{Call, Few, rows};
use super::super::ids::{DictId, ItemId, KitId};
use super::super::ranking::{LOADOUTS, MARK};
use super::loadouts::{Loadout, PerkSwitch, QuickKeys};
use crate::Value;
use ui_model::{kit::Index, slots::Slot};

/// Where a move starts or ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Place {
    Slot(Slot),
    Inventory,
    /// Bought on the way: the item has no id yet.
    Shop,
}

impl Place {
    fn code(self) -> u32 {
        match self {
            Self::Slot(slot) => slot as u32,
            Self::Inventory => 100,
            Self::Shop => 200,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Move {
    pub kit: KitId,
    /// `None` for one that is being bought.
    pub item: Option<ItemId>,
    pub dict: DictId,
    pub from: Place,
    pub to: Place,
    pub count: u32,
}

impl Move {
    fn row(&self) -> [(&'static str, u32); 6] {
        [
            ("profile", self.kit.0),
            ("id", self.item.map_or(0, |item| item.0.get())),
            ("dict_id", self.dict.get()),
            ("sourceSlot", self.from.code()),
            ("targetSlot", self.to.code()),
            ("count", self.count),
        ]
    }
}

/// A slot of the drawer or a pocket filled anew.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Refill {
    pub what: Move,
    /// Units left in the inventory.
    pub left: u32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    Select(Index),
    Rename {
        kit: Index,
        name: String,
    },
    /// Answered with whether the game took it.
    Move(Few<Move, 1, 255>),
    /// The game puts fourteen rows of its own before these, and counts
    /// them all in one byte.
    Refill(Few<Refill, 0, 241>),
    DrawerOpened,
    DrawerCount {
        value: u32,
        total: u32,
    },
    /// An item of the list is dragged, for the 3D character to take.
    DragStart(DictId),
    DragEnd(DictId),
    /// The kit drawn, for the character: a slot without the server's id
    /// yet has none.
    Shown {
        kit: KitId,
        worn: Few<(Slot, Option<ItemId>), 0, 23>,
    },
    /// All of these are answered by `Message::Loadouts`.
    AskLoadouts,
    ChooseLoadout(Loadout),
    SwitchPerk(PerkSwitch),
    SetQuickKeys {
        kit: Index,
        keys: QuickKeys,
    },
    RenameLoadout {
        loadout: Loadout,
        name: String,
    },
    /// After every request shown before its answer.
    Mark,
}

const QUICK_KEYS: u32 = 2_098_000_000;

impl Action {
    pub fn call(&self) -> Call {
        match self {
            Self::Select(kit) => Call::new("profile_changed", [(*kit as u32).into()]),
            Self::Rename { kit, name } => Call::new(
                "profile_rename",
                [(*kit as u32).into(), name.as_str().into()],
            ),
            Self::Move(moves) => Call::new("skhidMove", [rows(moves.as_slice(), Move::row)]),
            Self::Refill(refills) => Call::new(
                "apply_profile_items",
                [rows(refills.as_slice(), |refill| {
                    let [kit, id, dict, from, to, count] = refill.what.row();
                    let left = ("count_in_inventory", refill.left);
                    [kit, id, dict, from, to, count, left]
                })],
            ),
            Self::DrawerOpened => Call::bare("ammo_container_showed"),
            Self::DrawerCount { value, total } => {
                Call::new("ammo_count_updated", [(*value).into(), (*total).into()])
            }
            Self::DragStart(dict) => Call::new("handle_drag_start", [dict.get().into()]),
            Self::DragEnd(dict) => Call::new("handle_drag_end", [dict.get().into()]),
            Self::Shown { kit, worn } => {
                let pairs = worn.as_slice().iter();
                let numbers = pairs
                    .flat_map(|&(slot, item)| [slot as u32, item.map_or(0, |item| item.0.get())]);
                let args = std::iter::once(kit.0).chain(numbers).map(Value::from);
                Call::new("srp_shown_kit", args)
            }
            Self::AskLoadouts => Call::ask(LOADOUTS),
            Self::ChooseLoadout(loadout) => Call::ask(LOADOUTS + 10 + u32::from(loadout.number())),
            Self::SwitchPerk(switch) => Call::ask(LOADOUTS + 20 + switch.code()),
            Self::SetQuickKeys { kit, keys } => {
                Call::ask(QUICK_KEYS + *kit as u32 * QuickKeys::COUNT + keys.code())
            }
            Self::RenameLoadout { loadout, name } => Call::new(
                "srp_rename_loadout",
                [loadout.number().into(), name.as_str().into()],
            ),
            Self::Mark => Call::ask(MARK),
        }
    }
}
