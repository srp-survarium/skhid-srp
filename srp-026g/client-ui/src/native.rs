//! The screens written in Rust. Each is typed state changed by the game's
//! calls, the player's input and the clock, drawn through `ui::Scene`.
//! Its movie's file is the container of its art and nothing else.
//!
//! What several screens need is beside them: `controls` (a struct each,
//! skinned by the movie's art), `focus`, `pointer`, `motion` (tweens and
//! waits), `layout` (scales, anchors, margins), `words`, `game`, `glyphs`
//! (what the markers and the HUD draw alike) and `chat` (what the HUD's and
//! the lobby's have in common).
#![forbid(unsafe_code)]

mod chat;
mod controls;
mod focus;
mod game;
mod glyphs;
pub(crate) mod hud;
mod layout;
pub(crate) mod lobby_menu;
pub(crate) mod login_menu;
pub(crate) mod main_menu;
mod motion;
pub(crate) mod player_icons;
mod pointer;
pub(crate) mod replay_player;
mod words;
