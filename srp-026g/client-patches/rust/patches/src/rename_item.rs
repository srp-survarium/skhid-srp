//! Patch 312: the lobby movie's `srp_rename_item(item, name)` becomes srp's
//! lobby request `46 0C <u32 item> <str name>`, and its
//! `srp_rename_loadout(loadout, name)` srp's `46 0D <u32 loadout> <str name>`
//! (`docs/notes/client_patch.md` 3.136, `docs/notes/item-names.md`). An owned
//! weapon's or armour's tile and each row of the loadout list have a rename
//! icon that opens the profiles' rename window; its Accept shows the name at
//! once and calls this; the lobby names the item or loadout (a kit's name
//! rules) and answers with the account's names, which the movie shows. The
//! client's inventory is not touched here: the game keeps no name of an item
//! or a loadout.
//!
//! The hook is `rename_item.toml`'s, at the start of the lobby movie's every
//! call (`lobby.callback`, after patches 207, 276 and 294): these methods are
//! ours, taken whatever they hold; every other call goes on.
//!
//! A call is parsed at the boundary into a [`Rename`]: two arguments, a whole
//! number (an item of the account's inventory, or a loadout, 1 to 5) and a
//! string of 63 bytes at most; sent only while the lobby connection is up;
//! else nothing is sent and the patches' log says why. Nothing a match
//! computes.

#![forbid(unsafe_code)]

use crate::vostok::log::{self, Piece};
use crate::vostok::{Context, Flow, LobbyCall, Loadout, NotSent, Reg, RenameItemOnLobbyCallExit, WireName};

/// The lobby movie's method that names an item.
const ITEM_METHOD: &[u8] = b"srp_rename_item";
/// The lobby movie's method that names a loadout.
const LOADOUT_METHOD: &[u8] = b"srp_rename_loadout";

/// What a call names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    /// An item of the inventory, by its id.
    Item(u32),
    /// A loadout.
    Loadout(Loadout),
}

/// Which of our methods a call is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Method {
    Item,
    Loadout,
}

impl Method {
    fn of(name: &[u8]) -> Option<Self> {
        match name {
            ITEM_METHOD => Some(Self::Item),
            LOADOUT_METHOD => Some(Self::Loadout),
            _ => None,
        }
    }

    /// What the call's whole number names.
    fn target(self, number: u32) -> Option<Target> {
        match self {
            Self::Item => Some(Target::Item(number)),
            Self::Loadout => Loadout::from_number(number).map(Target::Loadout),
        }
    }
}

/// Why nothing was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refusal {
    /// Not an item id (a loadout) and a name of [`WireName::LIMIT`] bytes at most.
    Arguments,
    /// No lobby client to send with.
    NoLobby,
    Inventory(NotSent),
}

fn send(method: Method, call: &LobbyCall<'_>) -> Result<(), (Option<u32>, Refusal)> {
    let number = (call.argument_count() == 2).then(|| call.uint_argument(0)).flatten();
    let target = number.and_then(|number| method.target(number));
    let name = call.string_argument(1).and_then(|text| WireName::parse(text.to_bytes()));
    let (Some(target), Some(name)) = (target, name) else { return Err((number, Refusal::Arguments)) };
    let inventory = call.inventory().ok_or((number, Refusal::NoLobby))?;
    match target {
        Target::Item(item) => inventory.rename_item(item, &name),
        Target::Loadout(loadout) => inventory.rename_loadout(loadout, &name),
    }
    .map_err(|why| (number, Refusal::Inventory(why)))
}

/// lobby_menu::scaleform_callback's start (0x28C2C0): every call of the
/// lobby movie.
pub fn on_lobby_call(ctx: &mut Context<'_>) -> Flow<RenameItemOnLobbyCallExit> {
    {
        let Some(call) = LobbyCall::at(ctx) else { return Flow::Continue };
        let Some(method) = Method::of(call.method().to_bytes()) else { return Flow::Continue };
        if let Err((number, refusal)) = send(method, &call) {
            let why = match refusal {
                Refusal::Arguments => "the arguments are not an item id (a loadout) and a name of 63 bytes at most",
                Refusal::NoLobby => "no lobby client",
                Refusal::Inventory(NotSent::NotOwned) => "no item of the inventory",
                Refusal::Inventory(NotSent::NotConnected) => "the lobby connection is down",
                Refusal::Inventory(NotSent::NoPacket) => "no packet",
            };
            let what = match method {
                Method::Item => "rename_item: ",
                Method::Loadout => "rename_loadout: ",
            };
            log::refusal(call.thread(), &[Piece::Text(what), Piece::Dec(number.unwrap_or(0)),
                                          Piece::Text(": "), Piece::Text(why), Piece::Text(", nothing sent")]);
        }
    }
    // the menu's own handlers answer al 1, handled (GFx's caller drops it)
    ctx.set_reg(Reg::Eax, 1);
    Flow::Exit(RenameItemOnLobbyCallExit::Done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_names_an_item_or_one_of_five_loadouts() {
        assert_eq!(Method::of(b"srp_rename_item"), Some(Method::Item));
        assert_eq!(Method::of(b"srp_rename_loadout"), Some(Method::Loadout));
        assert_eq!(Method::of(b"srp_rename"), None);
        assert_eq!(Method::Item.target(77), Some(Target::Item(77)));
        assert_eq!(Method::Loadout.target(5), Loadout::from_number(5).map(Target::Loadout));
        assert_eq!(Method::Loadout.target(0), None);
        assert_eq!(Method::Loadout.target(6), None);
    }
}
