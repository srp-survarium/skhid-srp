//! The lines of the card that asks whether the squad is ready. The panel words them: it knows the players' names by
//! their places.

use std::fmt;

use super::vote::{Voter, listed};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadyLine {
    /// One row of the card behind its grey word. The rows come before the line that shows it.
    Row {
        row: usize,
        rows: usize,
        word: &'static str,
        text: String,
    },
    /// The card shows: these of so many are ready.
    Waiting { ready: Vec<Voter>, of: usize, title: String },
    /// The count to setting out runs, with `left` tenths of a second.
    Counting { ready: Vec<Voter>, of: usize, left: u128, title: String },
    /// There is no card.
    Gone,
}

impl fmt::Display for ReadyLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadyLine::Row { row, rows, word, text } => write!(f, "J r {row} {rows} {word}|{text}"),
            ReadyLine::Waiting { ready, of, title } => write!(f, "J w {} {of}|{title}", listed(ready)),
            ReadyLine::Counting { ready, of, left, title } => {
                write!(f, "J c {} {of} {left}|{title}", listed(ready))
            }
            ReadyLine::Gone => f.write_str("J -|"),
        }
    }
}
