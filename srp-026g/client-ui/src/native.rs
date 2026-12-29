//! The screens written in Rust. Each is typed state changed by the game's
//! calls and the clock, drawn through `ui::Scene`. Its movie's file is the
//! container of its art and nothing else.
#![forbid(unsafe_code)]

pub(crate) mod hud;
pub(crate) mod layout;
pub(crate) mod lobby_menu;
pub(crate) mod main_menu;
pub(crate) mod motion;
pub(crate) mod player_icons;
pub(crate) mod replay_player;
