//! The lines of an open talk, and whom a panel shows as speaking in it.

use std::fmt;

use mission::{Language, Speaker};

use super::{Moment, shown_name};

/// Who is seen in a talk: the emblem of the faction, by the game's own word, and the name. A voice with no body has
/// neither.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub emblem: String,
    pub name: String,
}

impl Seen {
    pub fn of(speaker: &Speaker, language: Option<Language>, moment: Moment) -> Seen {
        let Speaker::Character(character) = speaker else {
            return Seen {
                emblem: "-".to_owned(),
                name: String::new(),
            };
        };
        let mission = moment.run.mission();
        let person = &mission.cast.character(character).person;
        let faction = &mission.shared.shown_names[&person.shown_name].faction;
        let emblem = mission.shared.factions[faction].emblem.clone();
        Seen {
            emblem: emblem.unwrap_or_else(|| "-".to_owned()),
            name: shown_name(person, language, moment),
        }
    }
}

/// What a row of the list of answers is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Takes the job on, or starts the mission.
    Takes,
    Other,
    /// A question that was asked already.
    Asked,
    /// Shown dark, with the reason.
    Closed,
}

impl Kind {
    pub fn can_be_picked(self) -> bool {
        matches!(self, Kind::Takes | Kind::Other)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TalkLine {
    /// A talk is open: the number that its picks name, and whom it is with.
    Open {
        talk: u32,
        with: Seen,
    },
    End,
    /// The talk's own words, one page of so many.
    Words {
        who: Seen,
        page: usize,
        pages: usize,
        words: String,
    },
    /// The question that the next words answer.
    Question(String),
    Answer {
        row: usize,
        kind: Kind,
        rows: usize,
        /// The mark begins here.
        is_marked: bool,
        label: String,
        /// Why it is closed.
        reason: String,
    },
    /// One row of the brief behind its grey word.
    Brief {
        row: usize,
        rows: usize,
        word: &'static str,
        text: String,
    },
}

impl fmt::Display for TalkLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TalkLine::Open { talk, with } => write!(f, "T {talk} {}|{}", with.emblem, with.name),
            TalkLine::End => f.write_str("T -|"),
            TalkLine::Words {
                who,
                page,
                pages,
                words,
            } => write!(f, "S - {} {page} {pages}|{}|{words}", who.emblem, who.name),
            TalkLine::Question(question) => write!(f, "Q|{question}"),
            TalkLine::Answer {
                row,
                kind,
                rows,
                is_marked,
                label,
                reason,
            } => {
                let letter = match kind {
                    Kind::Takes => "y",
                    Kind::Other => "w",
                    Kind::Asked => "g",
                    Kind::Closed => "d",
                };
                let mark = if *is_marked { " *" } else { "" };
                write!(f, "A {row} {letter} {rows}{mark}|{label}")?;
                if *kind == Kind::Closed {
                    write!(f, "|{reason}")?;
                }
                Ok(())
            }
            TalkLine::Brief { row, rows, word, text } => write!(f, "B {row} {rows} {word}|{text}"),
        }
    }
}
