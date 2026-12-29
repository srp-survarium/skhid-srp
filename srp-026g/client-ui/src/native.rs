//! The screens written in Rust. Each is typed state changed by the game's
//! calls, the player's input and the clock, drawn through `ui::Scene`.
//! Its movie's file is the container of its art and nothing else.
//!
//! What several screens need is beside them: `controls` (a struct each,
//! skinned by the movie's art), `focus`, `pointer`, `motion`, `words` and
//! `game`.
#![forbid(unsafe_code)]

mod controls;
mod focus;
mod game;
pub(crate) mod login_menu;
mod motion;
pub(crate) mod player_icons;
mod pointer;
mod words;
