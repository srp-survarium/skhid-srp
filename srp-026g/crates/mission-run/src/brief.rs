//! The rows of things to know, under a job's brief and on the card that asks whether the squad is ready: each with its
//! grey word, which the panel has, and what it says.

#![forbid(unsafe_code)]

use mission::head::Head;
use mission::talk::Row;
use mission::{Language, Text};

use super::tell::{Moment, filled_in};

/// What a row says.
pub enum Fact {
    Words(Text),
    /// A number that the panel words: minutes, silver.
    Number(u64),
}

impl Fact {
    pub fn said(&self, language: Option<Language>, moment: Moment) -> String {
        match self {
            Fact::Words(text) => filled_in(text, language, moment),
            Fact::Number(number) => number.to_string(),
        }
    }
}

/// The row's grey word and what stands behind it. A row of the time or the pay with no words of its own shows the
/// mission's.
pub fn row(row: &Row, head: &Head) -> (&'static str, Fact) {
    match row {
        Row::Where(text) => ("where", Fact::Words(text.clone())),
        Row::Who(text) => ("who", Fact::Words(text.clone())),
        Row::Time(Some(text)) => ("time", Fact::Words(text.clone())),
        Row::Pay(Some(text)) => ("pay", Fact::Words(text.clone())),
        Row::Time(None) => ("time", Fact::Number(head.time_limit.duration().as_secs().div_ceil(60))),
        Row::Pay(None) => ("pay", Fact::Number(head.bonus.unwrap_or_default().unsigned_abs())),
    }
}
