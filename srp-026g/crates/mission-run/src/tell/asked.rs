//! The lines of the questions that the players ask inside a short scene. The panel words them: it knows the players'
//! names by their places.

use std::fmt;

use super::vote::{Voter, listed};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AskedLine {
    /// Nothing is said of who asks or who is awaited.
    None,
    /// This player asked this question, whose answer plays.
    By { who: Voter, question: String },
    /// The reader has no more to ask, and these have not said so yet.
    Awaited(Vec<Voter>),
}

impl fmt::Display for AskedLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AskedLine::None => f.write_str("C -|"),
            AskedLine::By { who, question } => write!(f, "C {who}|{question}"),
            AskedLine::Awaited(players) => write!(f, "C w {}|", listed(players)),
        }
    }
}
