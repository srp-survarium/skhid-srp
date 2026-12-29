//! The warning that the server does not answer. Not written: HC10.
#![forbid(unsafe_code)]
use super::read::{exactly, text, uint};
use crate::Value;
use std::time::Duration;
use ui_model::{Fault, Reply};

/// Told again and again while it lasts. It goes `hold` after the last.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Message {
    pub text: String,
    pub hold: Duration,
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        if name != "set_warning_message" {
            return Err(Fault::UnknownMethod);
        }
        let [words, ms] = exactly(args)?;
        Ok(Self {
            text: text(words)?,
            hold: Duration::from_millis(uint(ms)?.into()),
        })
    }
}
