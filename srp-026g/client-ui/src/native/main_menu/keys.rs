//! The keys: the actions the game lists, the table of its key binder with
//! patch 258's holds, and what the Bindings window waits for.
#![forbid(unsafe_code)]
use super::scale::closed;
use crate::Value as Raw;
use ui_model::{Fault, Reply};

mod table;
pub(super) use table::Table;

/// The game's number of an action: jump is 4.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct Action(pub u32);

/// The binder's code of a key. The mouse's are above 255.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct Code(pub u32);

closed! {
    Group { Lobby, Chat, Match }
}

/// A row of `set_keybindings`.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Listed {
    pub action: Action,
    pub group: Group,
    /// The two chat keys are fixed.
    pub bindable: bool,
    pub caption: String,
}

impl Listed {
    pub fn parse(raw: &Raw) -> Reply<Self> {
        use super::{message::uint, scale::Closed};
        let Raw::Object(fields) = raw else {
            return Err(Fault::Argument);
        };
        let number = |name| uint(fields.get(name).ok_or(Fault::Argument)?);
        Ok(Self {
            action: Action(number("action_id")?),
            group: Group::numbered(number("group_id")?)?,
            bindable: match number("type")? {
                0 => false,
                1 => true,
                _ => return Err(Fault::Argument),
            },
            // Two of the game's own labels end in a blank.
            caption: match fields.get("label") {
                Some(Raw::String(label)) => label.trim_end().to_owned(),
                _ => return Err(Fault::Argument),
            },
        })
    }
}
