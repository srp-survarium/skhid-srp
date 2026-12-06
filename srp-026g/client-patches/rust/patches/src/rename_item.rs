//! Patch 312: the lobby movie's `srp_rename_item(item, name)` becomes srp's
//! lobby request `46 0C <u32 item> <str name>` (`docs/notes/client_patch.md`
//! 3.134, `docs/notes/item-names.md`). The inventory tile's rename icon opens
//! the profiles' rename window; its Accept shows the name at once and calls
//! this; the lobby names the weapon (a kit's name rules) and answers with the
//! account's names, which the movie shows. The client's inventory is not
//! touched here: the game keeps no name of an item.
//!
//! The hook is `rename_item.toml`'s, at the start of the lobby movie's every
//! call (`lobby.callback`, after patches 207, 276 and 294): this method is
//! ours, taken whatever it holds; every other call goes on.
//!
//! The call is parsed at the boundary: two arguments, a whole number (an item
//! of the account's inventory) and a string of 63 bytes at most; sent only
//! while the lobby connection is up; else nothing is sent and the patches'
//! log says why. Nothing a match computes.

#![forbid(unsafe_code)]

use crate::vostok::log::{self, Piece};
use crate::vostok::{Context, Flow, LobbyCall, NotSent, Reg, RenameItemOnLobbyCallExit, WireName};

/// The lobby movie's method.
const METHOD: &[u8] = b"srp_rename_item";

/// Why nothing was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refusal {
    /// Not an item id and a name of [`WireName::LIMIT`] bytes at most.
    Arguments,
    /// No lobby client to send with.
    NoLobby,
    Inventory(NotSent),
}

fn send(call: &LobbyCall<'_>) -> Result<(), (Option<u32>, Refusal)> {
    let item = (call.argument_count() == 2).then(|| call.uint_argument(0)).flatten();
    let name = call.string_argument(1).and_then(|text| WireName::parse(text.to_bytes()));
    let (Some(item), Some(name)) = (item, name) else { return Err((item, Refusal::Arguments)) };
    let inventory = call.inventory().ok_or((Some(item), Refusal::NoLobby))?;
    inventory.rename_item(item, &name).map_err(|why| (Some(item), Refusal::Inventory(why)))
}

/// lobby_menu::scaleform_callback's start (0x28C2C0): every call of the
/// lobby movie.
pub fn on_lobby_call(ctx: &mut Context<'_>) -> Flow<RenameItemOnLobbyCallExit> {
    {
        let Some(call) = LobbyCall::at(ctx) else { return Flow::Continue };
        if call.method().to_bytes() != METHOD {
            return Flow::Continue;
        }
        if let Err((item, refusal)) = send(&call) {
            let why = match refusal {
                Refusal::Arguments => "the arguments are not an item id and a name of 63 bytes at most",
                Refusal::NoLobby => "no lobby client",
                Refusal::Inventory(NotSent::NotOwned) => "no item of the inventory",
                Refusal::Inventory(NotSent::NotConnected) => "the lobby connection is down",
                Refusal::Inventory(NotSent::NoPacket) => "no packet",
            };
            log::refusal(call.thread(), &[Piece::Text("rename_item: "), Piece::Dec(item.unwrap_or(0)),
                                          Piece::Text(": "), Piece::Text(why), Piece::Text(", nothing sent")]);
        }
    }
    // the menu's own handlers answer al 1, handled (GFx's caller drops it)
    ctx.set_reg(Reg::Eax, 1);
    Flow::Exit(RenameItemOnLobbyCallExit::Done)
}
