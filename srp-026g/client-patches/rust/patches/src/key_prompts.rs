//! Patch 212: keys in texts (client-patches/README.md "Keys in texts").
//!
//! The game's localizer made a text's `{USE}` the key bound to Use and any
//! other `{NAME}` nothing, and an unbound Use "()". Here every `{NAME}` that
//! is an action's name (ASCII case aside: `{USE}`, `{SCOPE_NEXT}`,
//! `{HIDE_INTERFACE}`) is the key bound to that action, named as the game's
//! Settings name it ("E", "LMB", "Leertaste"), and an action without a key is
//! `st_srp_key_unbound` ("unbound" in the player's language). Any other name
//! is nothing, as before. An action with no key of its own that is a key's
//! hold (patch 258) is `st_srp_key_hold` with that key ("Hold G"; the owner,
//! 2026-11-29: "unbound is actually bound to hold").
//!
//! A movie is handed its texts once (the hud at each match's start, the lobby
//! once loaded), so a key rebound in the Settings left the old key in them
//! until the next match. Each scene keeps the bindings its texts were made
//! with, the holds among them; a frame of it that finds other bindings has
//! the game make its texts again (vostok::key_text). Only text: nothing a
//! match computes.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::hold_keys::{self, Holds};
use crate::vostok::key_text::{Binding, BindingsStamp, LobbyFrame, Placeholder, TEXT_ROOM, hud_texts_at};
use crate::vostok::{Context, Flow, GameCell, GameWorldUi, KeyPromptsOnPlaceholderExit, NoExit, Thread};

/// What an action with no key is called.
const UNBOUND: &CStr = c"st_srp_key_unbound";

/// What an action that is a key's hold alone is called: its `%s` the key ("Hold %s").
const HELD: &CStr = c"st_srp_key_hold";

/// The movie a scene handed its texts to (its id) and the bindings they were made with: the
/// binder's and the holds'.
type Told = (usize, (BindingsStamp, Holds));

/// The bindings a scene's texts are made with now: the binder's with the holds'.
fn with_holds(thread: &Thread, told: Option<(usize, BindingsStamp)>) -> Option<Told> {
    told.map(|(movie, stamp)| (movie, (stamp, hold_keys::holds(thread))))
}

/// `template` with its `%s` the key's text (the key's text alone for a template without one),
/// into `out`: what fits; its length.
fn held_text(template: &[u8], key: &[u8], out: &mut [u8; TEXT_ROOM]) -> usize {
    let at = template.windows(2).position(|pair| pair == b"%s");
    let (before, after) = at.map_or((&b""[..], &b""[..]), |at| (&template[..at], &template[at + 2..]));
    let mut len = 0;
    for &byte in before.iter().chain(key).chain(after).take(TEXT_ROOM - 1) {
        out[len] = byte;
        len += 1;
    }
    len
}

static HUD: GameCell<Option<Told>> = GameCell::new(None);
static LOBBY: GameCell<Option<Told>> = GameCell::new(None);

/// What a scene's frame does with its movie's texts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Texts {
    Keep,
    /// Made again: the movie that was handed them is the scene's still, and the bindings changed.
    Remake,
}

/// `told`: the movie last handed its texts and the bindings then; `now`: the scene's movie and the
/// bindings now. A movie not handed its texts yet (a new hud, a lobby before its scene is ready) is
/// left to the game, which hands them itself.
fn texts_at_frame<S: PartialEq>(told: Option<(usize, S)>, now: Option<(usize, S)>) -> Texts {
    match (told, now) {
        (Some((told_movie, told_stamp)), Some((movie, stamp))) if told_movie == movie && told_stamp != stamp => {
            Texts::Remake
        }
        _ => Texts::Keep,
    }
}

/// expand_text at a `{NAME}`: the action's key, the key it is the hold of ("Hold G"), "unbound",
/// or (no action of that name) nothing.
pub fn on_placeholder(ctx: &mut Context<'_>) -> Flow<KeyPromptsOnPlaceholderExit> {
    let Some(mut placeholder) = Placeholder::at(ctx) else { return Flow::Continue };
    let Some(binder) = placeholder.binder() else { return Flow::Continue };
    match binder.binding(placeholder.name()) {
        None => return Flow::Continue,
        Some((_, Binding::Bound(key))) => placeholder.becomes(key.name),
        Some((action, Binding::Unbound)) => {
            match hold_keys::key_of(ctx.thread(), action).and_then(|key| binder.key(key.code())) {
                Some(key) => {
                    let (mut template, mut name, mut text) = ([0; TEXT_ROOM], [0; TEXT_ROOM], [0; TEXT_ROOM]);
                    let template = placeholder.translate(HELD, &mut template);
                    let name = placeholder.translate(key.name, &mut name);
                    let len = held_text(template.to_bytes(), name.to_bytes(), &mut text);
                    placeholder.becomes_text(&text[..len]);
                }
                None => placeholder.becomes(UNBOUND),
            }
        }
    }
    Flow::Exit(KeyPromptsOnPlaceholderExit::Text)
}

/// The hud handed its texts: the bindings they are made with.
pub fn on_hud_texts(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let told = with_holds(ctx.thread(), hud_texts_at(ctx));
    HUD.set(ctx.thread(), told);
    Flow::Continue
}

/// A frame of a match: the hud's texts made again when the bindings changed, and its quick
/// cells filled again (a cell's key label is made with the cell, not with the texts; the owner,
/// 2026-11-29: "when changing settings in game, UI doesn't update").
pub fn on_hud_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(ui) = GameWorldUi::at_update_icons(ctx) else { return Flow::Continue };
    let thread = ctx.thread();
    if texts_at_frame(HUD.get(thread), with_holds(thread, ui.texts_stamp())) == Texts::Remake {
        ui.remake_texts();
        ui.redraw_quick_cells();
    }
    Flow::Continue
}

/// The lobby handed its texts: the bindings they are made with.
pub fn on_lobby_texts(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let told = with_holds(ctx.thread(), LobbyFrame::at_texts(ctx).and_then(|lobby| lobby.texts_stamp()));
    LOBBY.set(ctx.thread(), told);
    Flow::Continue
}

/// A frame of the lobby: its texts made again when the bindings changed.
pub fn on_lobby_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(lobby) = LobbyFrame::at_update(ctx) else { return Flow::Continue };
    let thread = ctx.thread();
    if texts_at_frame(LOBBY.get(thread), with_holds(thread, lobby.texts_stamp())) == Texts::Remake {
        lobby.remake_texts();
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_movie_with_other_bindings_is_made_again() {
        assert_eq!(texts_at_frame(Some((1, 10)), Some((1, 11))), Texts::Remake);
    }

    #[test]
    fn the_same_bindings_keep_the_texts() {
        assert_eq!(texts_at_frame(Some((1, 10)), Some((1, 10))), Texts::Keep);
    }

    #[test]
    fn a_movie_not_handed_its_texts_is_left_to_the_game() {
        assert_eq!(texts_at_frame(None, Some((1, 11))), Texts::Keep);
        assert_eq!(texts_at_frame(Some((1, 10)), Some((2, 11))), Texts::Keep);
    }

    #[test]
    fn a_scene_without_its_movie_or_game_keeps_nothing_to_make() {
        assert_eq!(texts_at_frame(Some((1, 10)), None), Texts::Keep);
    }
}
