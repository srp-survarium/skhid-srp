//! The screens written in Rust. Each is typed state changed by the game's
//! calls and the clock, drawn through `ui::Scene`. Its movie's file is the
//! container of its art and nothing else. `chat` is what two movies share.
#![forbid(unsafe_code)]

mod chat;
mod glyphs;
pub(crate) mod hud;
pub(crate) mod lobby_menu;
pub(crate) mod main_menu;
pub(crate) mod player_icons;
pub(crate) mod replay_player;
