//! The use prompt: what the player may do here, or how far they are with
//! it. Not written: HC10. Freeze Tag's line takes its place.
#![forbid(unsafe_code)]
use super::read::{exactly, int, text};
use crate::Value;
use std::num::NonZeroI32;
use ui_model::{Fault, Reply};

/// A pickup's text, by its key, with the value it names if it has one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Offer {
    pub key: String,
    pub value: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Message {
    /// The game's own text, also an empty one, and per cent done of what
    /// it says. It is kept while an offer covers it.
    Use {
        text: String,
        progress: Option<NonZeroI32>,
    },
    /// Our patches' offer, over the game's text until it is taken back.
    Offer(Option<Offer>),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "set_context" => {
                // The time was the old movie's to ignore, too.
                let [words, progress, ms] = exactly(args)?;
                int(ms)?;
                Ok(Self::Use {
                    text: text(words)?,
                    progress: NonZeroI32::new(int(progress)?),
                })
            }
            "show_artefact_offer" => {
                let (key, value) = match args {
                    [key] => (text(key)?, None),
                    [key, value] => (text(key)?, Some(text(value)?)),
                    _ => return Err(Fault::Argument),
                };
                Ok(Self::Offer(
                    (!key.is_empty()).then_some(Offer { key, value }),
                ))
            }
            _ => Err(Fault::UnknownMethod),
        }
    }
}
