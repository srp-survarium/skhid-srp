//! The performance readout under the fps line. Not written: HC10.
#![forbid(unsafe_code)]
use super::read::uint;
use crate::Value;
use ui_model::performance::Reading;
use ui_model::{Fault, Reply};

/// A second's reading while the setting is on, `None` once it goes off.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Message(pub Option<Reading>);

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        if name != "srp_perf_readout" {
            return Err(Fault::UnknownMethod);
        }
        let words = args.iter().map(uint).collect::<Reply<Vec<_>>>()?;
        match words.len() {
            0 => Ok(Self(None)),
            // Without and with the video memory.
            8 | 10 => Reading::parse(&words)
                .map(|reading| Self(Some(reading)))
                .ok_or(Fault::Argument),
            _ => Err(Fault::Argument),
        }
    }
}
