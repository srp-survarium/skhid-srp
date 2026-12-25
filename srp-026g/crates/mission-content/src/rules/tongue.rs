//! The lines of the screen's rules in each language. A table can make a line longer than the English one, so what the
//! screen holds is asked of every language that has a table.

use std::collections::BTreeMap;

use mission::text::Translated;
use mission::{Language, Text};

use super::Breach;
use crate::files::{FileFault, Sources};
use crate::game::GameData;
use crate::lists::ROW;
use crate::read::Given;
use crate::shown_text::{DIGITS, forms, letters};
use crate::translations::is_translated;

/// What players of one language read.
#[derive(Default)]
pub(super) struct Tongue {
    /// None: English, which has no table.
    language: Option<Language>,
    /// Of each line what may be read: one, or for a line with a number each of its forms.
    lines: BTreeMap<String, Vec<Text>>,
}

impl Tongue {
    /// What is read of this line, the one with the most letters: for a place that counts them.
    pub fn say(&self, english: Text) -> Text {
        self.longest(english, letters)
    }

    /// The same, the one that is widest on the screen: for a place that measures it.
    pub fn widest(&self, english: Text, game: &dyn GameData) -> Text {
        let width = |form: &Text| {
            let letters = forms(form).concat();
            letters
                .chars()
                .filter_map(|letter| game.width(letter))
                .sum::<u32>() as usize
        };
        self.longest(english, width)
    }

    fn longest(&self, english: Text, by: impl Fn(&Text) -> usize) -> Text {
        let said = self
            .lines
            .get(english.written())
            .and_then(|said| said.iter().max_by_key(|form| by(form)));
        said.cloned().unwrap_or(english)
    }

    /// A breach of a screen's rule as it is told: with the language in whose lines it is.
    pub fn breach(&self, breach: Breach) -> Breach {
        match self.language {
            Some(language) => Breach::InLanguage(language, Box::new(breach)),
            None => breach,
        }
    }

    /// The faults that `asked` finds in English, and those that only the lines of another language have.
    pub fn in_every(
        sources: &Sources,
        asked: impl Fn(&Tongue) -> Vec<FileFault>,
    ) -> Vec<FileFault> {
        let english = asked(&Tongue::default());
        let is_told = |fault: &FileFault| {
            let mut told = english.iter();
            told.any(|own| own.file == fault.file && own.fault.line == fault.fault.line)
        };
        let tongues = tables(sources);
        let others = tongues.iter().flat_map(&asked);
        let others: Vec<FileFault> = others.filter(|fault| !is_told(fault)).collect();
        [english, others].concat()
    }
}

/// The languages that have tables, the mission's own rows laid over the shared ones. A line that nobody can read is
/// told by the tables' rules.
fn tables(sources: &Sources) -> Vec<Tongue> {
    let mut tables: BTreeMap<Language, BTreeMap<String, Vec<Text>>> = BTreeMap::new();
    let files = sources.files().iter();
    for file in files.filter(|file| file.checked.block() == "text") {
        let Some(language) = Language::of(file.stem()) else {
            continue;
        };
        let lines = tables.entry(language).or_default();
        let rows = file.checked.lines().all(ROW);
        lines.extend(rows.filter_map(said));
    }
    let tongue = |(language, lines)| Tongue {
        language: Some(language),
        lines,
    };
    tables.into_iter().map(tongue).collect()
}

/// The English line of a row and what players may read in its place.
fn said(row: Given) -> Option<(String, Vec<Text>)> {
    let english: Text = row.one("english");
    if !is_translated(row) {
        return None;
    }
    let said = Translated::read(&row.at_most_one::<String>("text")?).ok()?;
    let shown = said.forms(|_| DIGITS.to_owned()).into_iter();
    let shown = shown.map(|form| Text::read(&form.replace('|', "\\|")).ok());
    Some((english.written().to_owned(), shown.collect::<Option<_>>()?))
}
