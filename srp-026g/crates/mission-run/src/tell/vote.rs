//! The lines of a vote of the squad. The panel words them: it knows the players' names by their places.

use std::fmt;

/// A player as a line names him to its reader: by his place, with a star after the reader's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Voter {
    pub place: usize,
    pub is_reader: bool,
}

impl Voter {
    /// The player at this place, to the reader at `reader`'s.
    pub fn of(place: usize, reader: usize) -> Voter {
        Voter {
            place,
            is_reader: place == reader,
        }
    }
}

/// Who may start a waiting question without those who are not near.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Without {
    Nobody,
    /// The room's owner.
    Owner(Voter),
    /// Any of those near, the reader among them: the owner is not.
    AnyNear,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VoteLine {
    /// No vote is told, and nobody waits for the reader.
    None,
    /// The squad waits for the reader, with the one at this place in the match.
    Awaited { at: usize },
    /// The question waits for who is not near.
    Waiting { here: usize, of: usize, without: Without, away: Vec<usize> },
    /// The vote runs. Times in tenths of a second.
    Open { left: u128, whole: u128, decides: Voter, voters: usize },
    /// The vote is over, and this answer won it.
    Won(usize),
    /// Who picked this answer, in the order of picking.
    Picked { answer: usize, by: Vec<Voter> },
}

impl fmt::Display for Voter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let star = if self.is_reader { "*" } else { "" };
        write!(f, "{}{star}", self.place)
    }
}

impl fmt::Display for Without {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Without::Nobody => f.write_str("-"),
            Without::Owner(owner) => owner.fmt(f),
            Without::AnyNear => f.write_str("*"),
        }
    }
}

impl fmt::Display for VoteLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VoteLine::None => f.write_str("V -|"),
            VoteLine::Awaited { at } => write!(f, "V a @{at}|"),
            VoteLine::Waiting { here, of, without, away } => {
                write!(f, "V w {here} {of} {without} {}|", listed(away))
            }
            VoteLine::Open { left, whole, decides, voters } => write!(f, "V o {left} {whole} {decides} {voters}|"),
            VoteLine::Won(answer) => write!(f, "V x {answer}|"),
            VoteLine::Picked { answer, by } => write!(f, "V p {answer} {}|", listed(by)),
        }
    }
}

/// With commas between, `-` for none.
pub(super) fn listed(all: &[impl ToString]) -> String {
    if all.is_empty() {
        return "-".to_owned();
    }
    all.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")
}
