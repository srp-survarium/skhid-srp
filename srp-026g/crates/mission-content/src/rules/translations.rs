//! The tables of translations against the lines that they translate.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fmt;

use mission::text::Garbled;
use mission::{Language, Text};

use super::{Breach, lacks_letters};
use crate::files::{File, FileFault, Layer, Sources};
use crate::game::GameData;
use crate::kdl::Value;
use crate::lists::{Kind, ROW};
use crate::read::Given;
use crate::shown_text::letters;
use crate::translations::{has_number, is_translated};

/// A table that players could not read, or not where they should.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TranslationSlip {
    /// The file is not called like a language.
    NoLanguage(String),
    /// The English line has a row already, at the line `first`.
    Twice {
        first: u32,
    },
    /// No file that the table belongs to has this English line.
    NoSuchLine,
    /// The row says that the line is translated, and has no text.
    NoText,
    Garbled(Garbled),
    /// It says a number, and the English line has none.
    OwnNumber,
    /// More letters than the lists give to the narrowest place of the line.
    TooLong {
        letters: usize,
        most: usize,
    },
}

/// The English lines, each with the letters that the lists give to its narrowest place; None: every place takes any
/// line.
type Lines<'a> = BTreeMap<&'a str, Option<usize>>;

pub(super) fn faults(sources: &Sources, game: &dyn GameData) -> Vec<FileFault> {
    let is_shared = |file: &File| file.layer == Layer::Shared;
    let shared = lines(sources.files().iter().filter(|file| is_shared(file)));
    let own = lines(sources.files().iter().filter(|file| !is_shared(file)));
    let mut faults = Vec::new();
    for file in tables(sources) {
        let lines = if is_shared(file) { &shared } else { &own };
        if Language::of(file.stem()).is_none() {
            let slip = TranslationSlip::NoLanguage(file.stem().to_owned());
            faults.push(file.fault(1, Breach::Translation(slip)));
        }
        let mut first: BTreeMap<String, u32> = BTreeMap::new();
        for row in file.checked.lines().all(ROW) {
            let line = row.node.line;
            let english: Text = row.one("english");
            let breach = match first.insert(english.written().to_owned(), line) {
                Some(first) => Some(Breach::Translation(TranslationSlip::Twice { first })),
                None => of_the_row(row, lines, game),
            };
            faults.extend(breach.map(|breach| file.fault(line, breach)));
        }
    }
    faults
}

fn tables(sources: &Sources) -> impl Iterator<Item = &File> {
    let files = sources.files().iter();
    files.filter(|file| file.checked.block() == "text")
}

/// The lines that players read in these `files`.
fn lines<'a>(files: impl Iterator<Item = &'a File>) -> Lines<'a> {
    let mut lines = Lines::new();
    let files = files.filter(|file| file.checked.block() != "text");
    for held in files.flat_map(|file| &file.checked.values) {
        if let (Kind::Text { most }, Value::Text(text)) = (held.kind, &held.value) {
            let narrowest = lines.entry(text.as_str()).or_insert(*most);
            *narrowest = [*narrowest, *most].into_iter().flatten().min();
        }
    }
    lines
}

fn of_the_row(row: Given, lines: &Lines, game: &dyn GameData) -> Option<Breach> {
    let english: Text = row.one("english");
    let Some(most) = lines.get(english.written()) else {
        return Some(Breach::Translation(TranslationSlip::NoSuchLine));
    };
    if !is_translated(row) {
        return None;
    }
    let slip = match row.at_most_one::<String>("text") {
        None => TranslationSlip::NoText,
        // Its forms are told where it is compiled.
        Some(_) if has_number(&english) => return None,
        Some(text) => match Text::read(&text) {
            Err(garbled) => TranslationSlip::Garbled(garbled),
            Ok(text) if text.numbers().next().is_some() => TranslationSlip::OwnNumber,
            Ok(text) => {
                let letters = letters(&text);
                match most.filter(|most| letters > *most) {
                    Some(most) => TranslationSlip::TooLong { letters, most },
                    None => return lacks_letters(&text, game),
                }
            }
        },
    };
    Some(Breach::Translation(slip))
}

impl fmt::Display for TranslationSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TranslationSlip::NoLanguage(name) => {
                let codes = Language::ALL.map(Language::code).join(" ");
                write!(
                    f,
                    "a table is called like the game calls its language, and '{name}' is none of {codes}"
                )
            }
            TranslationSlip::Twice { first } => {
                write!(f, "this English line has a row already (line {first})")
            }
            TranslationSlip::NoSuchLine => {
                f.write_str("no line that players read has these English words, letter for letter")
            }
            TranslationSlip::NoText => {
                f.write_str("the cell 'text' is empty: a line that is not translated yet is 'new'")
            }
            TranslationSlip::Garbled(garbled) => garbled.fmt(f),
            TranslationSlip::OwnNumber => {
                f.write_str("the text says a number, and the English line has none")
            }
            TranslationSlip::TooLong { letters, most } => {
                write!(f, "{letters} letters, and the screen holds {most}")
            }
        }
    }
}
