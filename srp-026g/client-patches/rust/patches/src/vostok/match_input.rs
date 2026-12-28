//! What patch 316's match input timeline reads of the game
//! (`docs/notes/match-input-timeline.md`): the match's clock, whether a text
//! input has the keyboard, and the mouse as a poll read it. The keys and the
//! view's turn are read through `GameWorldKey` and `InputHandler`.

use super::context::Context;
use super::hook::Thread;
use super::world::read;
use crate::raw;
use srp_validate::timeline::MatchTime;

/// The match's clock now: the world core's time (+18FC0h, the match
/// server's clock in ms, which the replays are timed by) of the game
/// world's match; none while the world has no match.
pub fn match_time(_: &Thread) -> Option<MatchTime> {
    let game = raw::image::game();
    // SAFETY: the game is a static object of the image and its world is
    // inside it; the world's match (+4D4Ch) is 0 or a match the game's
    // thread holds a reference to, its core inside it. A plain word read on
    // that thread, the caller's (a hook of the game's logic).
    let ms = unsafe { read(game.world().pvp_match()?.core().time()) };
    Some(MatchTime::from_ms(ms))
}

/// A text input has the keyboard: the game's count of them (+586Ch) is not
/// 0. In a match that is the chat being typed in (chat_handler::focus adds
/// one and takes it off; switch_to_game_world starts the match at 0); the
/// login and the lobby hold one.
pub fn text_input_open(_: &Thread) -> bool {
    let game = raw::image::game();
    // SAFETY: a word of the static game (0 before game::game), which the
    // game's thread writes; read on it.
    unsafe { read(game.text_inputs()) != 0 }
}

/// Closes the chat line, as Esc in it does: nothing of it is sent. No-op when the chat is not being typed in.
pub fn close_chat(_: &Thread) {
    // SAFETY: the image's engine world slot, its world and game live while the game runs (each 0 when absent), the
    // chat handler is made with the game; its focus(false) is the engine's own way out of the chat, called on the
    // game's thread.
    unsafe {
        let Some(game) = raw::image::engine_world().world().and_then(|world| world.game()) else { return };
        if let Some(chat) = game.chat_handler() {
            raw::engine_chat_focus(Some(chat), 0);
        }
    }
}

/// The hud shows the Tab list (show_player_list keeps it in the hud, +BAh): the mouse is the list's, whether or not
/// the hud has its cursor for another reason (a death screen's kits).
pub fn player_list_shown(_: &Thread) -> bool {
    let game = raw::image::game();
    // SAFETY: a byte of the hud inside the static game's world, written by the game's thread at a key; read on it.
    unsafe { read(game.world().ui().list_shown()) != 0 }
}

/// The mouse as a poll of mouse::execute read it (`mouse.read`): the
/// movement since the last poll, in its counts, and the buttons held, a bit
/// a button (DirectInput's rgbButtons, as the game's copy 0x3B9610 reads
/// them: a byte not 0 is held). Patch 271's polls come here too, with the
/// state it wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseRead {
    pub x: i32,
    pub y: i32,
    pub buttons: u8,
}

impl MouseRead {
    pub fn at(ctx: &Context<'_>) -> Option<MouseRead> {
        use raw::site::mouse_read as site;
        // SAFETY: the site is inside execute with the state read: the
        // site's ESP its frame, the DIMOUSESTATE2 at +14h, alive for the
        // hook; four words read.
        let (x, y, first, more) = unsafe {
            let state = site::frame(ctx)?.state();
            (read(state.x()), read(state.y()), read(state.buttons()), read(state.more_buttons()))
        };
        Some(MouseRead { x, y, buttons: held(first) | held(more) << 4 })
    }
}

/// Four buttons' bytes, a bit each held.
fn held(bytes: u32) -> u8 {
    bytes.to_le_bytes().iter().enumerate().fold(0, |bits, (n, &byte)| if byte != 0 { bits | 1 << n } else { bits })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_byte_not_0_is_held() {
        assert_eq!(held(0), 0);
        assert_eq!(held(0x0000_0080), 0b0001);
        assert_eq!(held(0x8001_0000), 0b1100);
        assert_eq!(held(0x8000_0080) | held(0x80) << 4, 0b1_1001);
    }
}
