//! Patch 276: the lobby movie's `srp_switch_form(item)` becomes srp's lobby
//! request `46 0B <u32 item>` (`docs/notes/client_patch.md` 3.127,
//! `docs/notes/visor-switch.md`). The item menu's Close visor / Open visor
//! calls it; the server swaps the item's form (its dict id, a pair the game
//! data names), applies the covering rule to every kit and sends the
//! account, so the lobby shows the form the server holds. The client's
//! inventory is not touched here.
//!
//! The hook is `switch_form.toml`'s, at the start of the lobby movie's every
//! call (`lobby.callback`, after patch 207's): this method is ours, taken
//! whatever it holds; every other call goes on.
//!
//! The call is parsed at the boundary: one argument, a whole number, an item
//! of the account's inventory, sent only while the lobby connection is up;
//! else nothing is sent and the patches' log says why. Nothing a match
//! computes.

#![forbid(unsafe_code)]

use crate::vostok::log::{self, Piece};
use crate::vostok::{Context, Flow, LobbyCall, NotSwitched, Reg, SwitchFormOnLobbyCallExit};

/// The lobby movie's method.
const METHOD: &[u8] = b"srp_switch_form";

/// Why nothing was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refusal {
    /// Not one whole-number argument.
    Arguments,
    /// No lobby client to send with.
    NoLobby,
    Inventory(NotSwitched),
}

fn send(call: &LobbyCall<'_>, item: Option<u32>) -> Result<(), Refusal> {
    let item = item.ok_or(Refusal::Arguments)?;
    let inventory = call.inventory().ok_or(Refusal::NoLobby)?;
    inventory.switch_form(item).map_err(Refusal::Inventory)
}

/// lobby_menu::scaleform_callback's start (0x28C2C0): every call of the
/// lobby movie.
pub fn on_lobby_call(ctx: &mut Context<'_>) -> Flow<SwitchFormOnLobbyCallExit> {
    {
        let Some(call) = LobbyCall::at(ctx) else { return Flow::Continue };
        if call.method().to_bytes() != METHOD {
            return Flow::Continue;
        }
        let item = call.sole_uint_argument();
        if let Err(refusal) = send(&call, item) {
            let why = match refusal {
                Refusal::Arguments => "the arguments are not one item id",
                Refusal::NoLobby => "no lobby client",
                Refusal::Inventory(NotSwitched::NotOwned) => "no item of the inventory",
                Refusal::Inventory(NotSwitched::NotConnected) => "the lobby connection is down",
                Refusal::Inventory(NotSwitched::NoPacket) => "no packet",
            };
            log::refusal(call.thread(), &[Piece::Text("switch_form: "), Piece::Dec(item.unwrap_or(0)),
                                          Piece::Text(": "), Piece::Text(why), Piece::Text(", nothing sent")]);
        }
    }
    // the menu's own handlers answer al 1, handled (GFx's caller drops it)
    ctx.set_reg(Reg::Eax, 1);
    Flow::Exit(SwitchFormOnLobbyCallExit::Done)
}
