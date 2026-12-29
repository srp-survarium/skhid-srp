//! The kits to pick from before the start and while dead, and the panel
//! that shows what one holds. Not written: HC11.
#![forbid(unsafe_code)]
use super::ids::{Icon, ItemId, Kit};
use super::read::{Row, exactly, flag, int, list, text, uint};
use crate::Value;
use ui_model::slots::Slot;
use ui_model::{Fault, Reply};

/// An item of the game's dictionary, as the panel needs it. The game sends
/// some twenty fields more, for the lobby.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Item {
    pub id: ItemId,
    pub name: String,
    pub category: u32,
    pub icon: Icon,
    /// Its amount is a count, not a condition.
    pub stack: bool,
    /// The slots it covers besides its own.
    pub covers: Vec<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum State {
    Ready,
    /// Something in it cannot be used.
    NotReady,
    /// It needs a premium account.
    Premium,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Worn {
    pub item: ItemId,
    pub slot: Slot,
    /// A stack's count, or per cent of the condition.
    pub amount: u32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Contents {
    pub name: String,
    pub level: i32,
    pub state: State,
    pub pockets: u32,
    pub containers: u32,
    pub items: Vec<Worn>,
}

/// The answer to the panel's question about a kit. It may come after the
/// player went on to another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Preview {
    pub kit: Kit,
    pub pockets: u32,
    pub containers: u32,
    /// How many of the artefacts are the kit's own, first in their order.
    /// Courier brings the rest.
    pub own: u32,
    pub artefacts: [Option<ItemId>; 6],
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Message {
    Items(Vec<Item>),
    Kits(Vec<Contents>),
    /// The kit in use, told and not chosen by the player.
    Chosen(Kit),
    /// The frame shows and hides the kits.
    Show(bool),
    /// A kit's key, which picks it as a click on its tab does.
    Key(Kit),
    Preview(Preview),
}

fn item(value: &Value) -> Reply<Item> {
    let row = Row::of(value)?;
    let field = |name| uint(row.get(name)?);
    Ok(Item {
        id: ItemId::parse(row.get("dictId")?)?.ok_or(Fault::Argument)?,
        name: text(row.get("name")?)?,
        category: field("category")?,
        icon: Icon {
            row: field("icon_row")?,
            column: field("icon_column")?,
        },
        stack: flag(row.get("is_stack")?)?,
        covers: list(row.get("additional_slots")?, uint)?,
    })
}

fn worn(value: &Value) -> Reply<Worn> {
    let row = Row::of(value)?;
    Ok(Worn {
        item: ItemId::parse(row.get("dictId")?)?.ok_or(Fault::Argument)?,
        slot: Slot::from_index(int(row.get("slotId")?)?).ok_or(Fault::Argument)?,
        amount: uint(row.get("condition_or_stack")?)?,
    })
}

fn contents(value: &Value) -> Reply<Contents> {
    let row = Row::of(value)?;
    Ok(Contents {
        name: text(row.get("name")?)?,
        level: int(row.get("level")?)?,
        state: match uint(row.get("state")?)? {
            0 => State::Ready,
            1 => State::NotReady,
            2 => State::Premium,
            _ => return Err(Fault::Argument),
        },
        pockets: uint(row.get("item_slots")?)?,
        containers: uint(row.get("artifact_slots")?)?,
        items: list(row.get("items")?, worn)?,
    })
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "itemDescriptor.setItemsDictionary" => {
                let [items] = exactly(args)?;
                list(items, item).map(Self::Items)
            }
            "setup_player_profiles" => {
                let [kits] = exactly(args)?;
                let kits = list(kits, contents)?;
                if kits.len() > Kit::COUNT {
                    return Err(Fault::Argument);
                }
                Ok(Self::Kits(kits))
            }
            "select_player_profile" => {
                let [kit] = exactly(args)?;
                Kit::parse(kit).map(Self::Chosen)
            }
            "show_profiles_selector" => {
                let [shown] = exactly(args)?;
                flag(shown).map(Self::Show)
            }
            "select_kit_key" => {
                let [kit] = exactly(args)?;
                Kit::parse(kit).map(Self::Key)
            }
            "srp_kit_preview" => {
                let [kit, pockets, containers, own, artefacts @ ..] = exactly::<10>(args)?;
                let mut ids = [None; 6];
                for (id, value) in ids.iter_mut().zip(artefacts) {
                    *id = ItemId::parse(value)?;
                }
                Ok(Self::Preview(Preview {
                    kit: Kit::parse(kit)?,
                    pockets: uint(pockets)?,
                    containers: uint(containers)?,
                    own: uint(own)?,
                    artefacts: ids,
                }))
            }
            _ => Err(Fault::UnknownMethod),
        }
    }
}
