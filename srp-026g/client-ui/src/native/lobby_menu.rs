//! The lobby. This is the whole of what passes between it and the game. Of
//! its parts only `rooms`, `skills` and `chat` have their state, without a
//! picture.
//!
//! - `message.rs` takes a call in to the part it is for, whose own
//!   `<part>/message.rs` reads it.
//! - `ranking.rs` does the same for our server's answers, which all come by
//!   one call and are told apart by their address.
//! - `question.rs` is what the game waits an answer to.
//! - `action.rs` is what the lobby asks of the game, of which each part has
//!   its own in `<part>/action.rs`.
//!
//! Past these files nothing is a `Value` or a name.
#![forbid(unsafe_code)]
#![allow(
    dead_code,
    reason = "used by the lobby's parts and pictures, which are not written yet"
)]

mod action;
mod ids;
mod item;
mod message;
mod question;
mod ranking;
mod wire;

mod account;
mod cards;
mod catalogue;
mod chat;
mod clan;
mod dialogs;
mod factions;
mod friends;
mod inventory;
mod invitations;
mod kits;
mod loading;
mod matchmaking;
mod missions;
mod notifications;
mod player_info;
mod player_menu;
mod players;
mod range;
mod results;
mod rooms;
mod shell;
mod shop;
mod skills;
mod squad;
mod top_bar;
mod workshop;

use crate::Value;
use ui_model::Reply;

/// A call of the game, as `Screen::call` gets it.
#[derive(Clone, PartialEq, Debug)]
enum Call {
    Tell(message::Message),
    /// Its answer goes back with the call.
    Ask(question::Question),
}

impl Call {
    fn parse(path: &str, args: &[Value]) -> Reply<Self> {
        match question::Question::parse(path, args) {
            Some(question) => question.map(Self::Ask),
            None => message::Message::parse(path, args).map(Self::Tell),
        }
    }
}
