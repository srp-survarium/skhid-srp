//! The menu of a row of the Tab list: what the game answers it. Not
//! written: HC8.
#![forbid(unsafe_code)]
use super::ids::Place;
use super::read::{bit, exactly, uint};
use crate::Value;
use ui_model::{Fault, Reply};

/// How another player's chat is muted.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Muted {
    No,
    Hidden,
    Masked,
}

/// A request a menu's entry sends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Request {
    Friend,
    ChatMute,
    VoiceMute,
}

/// The game's answers, each for the row it was asked for. An answer may
/// come after the menu went on to another row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Message {
    Offered {
        place: Place,
        befriend: bool,
        mute: bool,
        muted: Muted,
    },
    Voice {
        place: Place,
        offered: bool,
        muted: bool,
    },
    Answered {
        place: Place,
        request: Request,
        done: bool,
    },
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        let answered = |request| {
            let [place, done] = exactly(args)?;
            Ok(Self::Answered {
                place: Place::parse(place)?,
                request,
                done: bit(done)?,
            })
        };
        match name {
            "srp_player_menu" => {
                let [place, befriend, mute, muted] = exactly(args)?;
                Ok(Self::Offered {
                    place: Place::parse(place)?,
                    befriend: bit(befriend)?,
                    mute: bit(mute)?,
                    muted: match uint(muted)? {
                        0 => Muted::No,
                        1 => Muted::Hidden,
                        2 => Muted::Masked,
                        _ => return Err(Fault::Argument),
                    },
                })
            }
            "srp_voice_menu" => {
                let [place, offered, muted] = exactly(args)?;
                Ok(Self::Voice {
                    place: Place::parse(place)?,
                    offered: bit(offered)?,
                    muted: bit(muted)?,
                })
            }
            "srp_friend_request" => answered(Request::Friend),
            "srp_chat_mute" => answered(Request::ChatMute),
            "srp_voice_mute" => answered(Request::VoiceMute),
            _ => Err(Fault::UnknownMethod),
        }
    }
}
