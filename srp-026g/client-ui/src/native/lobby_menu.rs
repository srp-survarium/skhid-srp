//! The lobby. Written are the whole of what passes between it and the game
//! and the data its parts share. A part that has its state, without a
//! picture, has it in `<part>/state.rs`. No part has a picture yet, and
//! players see the converted panels until all have.
//!
//! - `message.rs` takes a call in to the part it is for, whose own
//!   `<part>/message.rs` reads it.
//! - `ranking.rs` does the same for our server's answers, which all come by
//!   one call and are told apart by their address.
//! - `question.rs` is what the game waits an answer to.
//! - `action.rs` is what the lobby asks of the game, of which each part has
//!   its own in `<part>/action.rs`.
//! - `shared.rs` is what every part reads: the items (`catalogue`), the
//!   account and the factions.
//! - `holdings.rs` is what the player has, with what was asked and is shown
//!   before its answer. Everything the items' windows ask of the account goes
//!   through it.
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
mod samples;
mod shared;
mod wire;

mod account;
mod cards;
mod catalogue;
mod chat;
mod clan;
mod dialogs;
mod factions;
mod friends;
mod holdings;
mod inventory;
mod invitations;
mod kits;
mod loading;
mod matchmaking;
mod missions;
mod notifications;
mod player_info;
mod player_menu;
mod player_search;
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
use crate::ui::{Scene, Screen};
use message::Message;
use samples::Samples;
use shared::Shared;
use ui_model::{Fault, Reply};

/// A call of the game, as `Screen::call` gets it.
#[derive(Clone, PartialEq, Debug)]
enum Call {
    Tell(Message),
    /// Its answer goes back with the call.
    Ask(question::Question),
}

impl Call {
    fn parse(path: &str, args: &[Value]) -> Reply<Self> {
        match question::Question::parse(path, args) {
            Some(question) => question.map(Self::Ask),
            None => Message::parse(path, args).map(Self::Tell),
        }
    }
}

struct Lobby {
    shared: Shared,
    samples: Samples,
}

pub(crate) fn open(scene: &Scene<'_>) -> Reply<Box<dyn Screen>> {
    Ok(Box::new(Lobby {
        shared: Shared::default(),
        samples: Samples::new(scene)?,
    }))
}

impl Screen for Lobby {
    fn call(&mut self, scene: &Scene<'_>, path: &str, args: &[Value]) -> Reply<Value> {
        let Call::Tell(message) = Call::parse(path, args)? else {
            // No part is there to answer.
            return Err(Fault::Target);
        };
        let (change, message) = self.shared.told(message);
        if let Some(Message::Shop(shop::message::Message::Bundles(bundles))) = message {
            self.samples.bundles = bundles;
        } else if change.is_none() {
            return Ok(Value::Undefined);
        }
        self.samples.show(scene, &self.shared)?;
        Ok(Value::Undefined)
    }

    fn resize(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.samples.show(scene, &self.shared)
    }

    fn frame(&mut self, _: &Scene<'_>) -> Reply<()> {
        Ok(())
    }

    fn tick(&mut self, _: &Scene<'_>) -> Reply<()> {
        Ok(())
    }
}
