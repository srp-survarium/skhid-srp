//! Who is speaking. Not written: HC8.
#![forbid(unsafe_code)]
use super::ids::{Place, Side};
use super::read::text;
use crate::Value;
use ui_model::{Fault, Reply};

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Speaker {
    pub name: String,
    pub side: Side,
}

/// All who speak now, sent at each change.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Message(pub Vec<Speaker>);

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        if name != "srp_voice_talking" {
            return Err(Fault::UnknownMethod);
        }
        let (speakers, []) = args.as_chunks::<2>() else {
            return Err(Fault::Argument);
        };
        if speakers.len() > Place::COUNT as usize {
            return Err(Fault::Argument);
        }
        speakers
            .iter()
            .map(|[name, side]| {
                Ok(Speaker {
                    name: text(name)?,
                    side: match text(side)?.as_str() {
                        "mate" => Side::Ally,
                        "opponent" => Side::Enemy,
                        _ => return Err(Fault::Argument),
                    },
                })
            })
            .collect::<Reply<_>>()
            .map(Self)
    }
}
