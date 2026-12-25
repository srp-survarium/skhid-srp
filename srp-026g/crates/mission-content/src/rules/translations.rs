//! The tables of translations against the lines that they translate.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use mission::text::{Garbled, Number, Translated};
use mission::{Language, Text};

use super::{Breach, lacks_letters};
use crate::files::{File, FileFault, Layer, Sources};
use crate::game::GameData;
use crate::kdl::Value;
use crate::lists::{Kind, ROW};
use crate::read::Given;
use crate::shown_text::DIGITS;
use crate::translations::is_translated;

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
    /// The English line has a number, and this one has not as many forms as its language.
    Forms {
        language: Language,
        has: usize,
    },
    /// A form says a number that the English line does not.
    OtherNumber,
    /// A form that is read of more than one number does not say which.
    NoNumber(Language),
    /// A player would read nothing of the line.
    EmptyForm,
    /// More letters than the lists give to the narrowest place of the line.
    TooLong {
        letters: usize,
        most: usize,
    },
    /// Told at an English line of the mission: the shared table's words are too many for this place.
    SharedTooLong {
        language: Language,
        letters: usize,
        most: usize,
    },
}

/// The English lines, each with its narrowest place.
type Lines<'a> = BTreeMap<&'a str, Place<'a>>;

#[derive(Clone, Copy)]
struct Place<'a> {
    /// The letters that the lists give to it; None: it takes any line.
    most: Option<usize>,
    file: &'a File,
    line: u32,
}

/// A translation is found by its English words, wherever they stand: the mission's rows are laid over the shared
/// ones. So it has to fit every place of its line, in whichever table it stands.
pub(super) fn faults(sources: &Sources, game: &dyn GameData) -> Vec<FileFault> {
    let is_shared = |file: &File| file.layer == Layer::Shared;
    let shared = lines(sources.files().iter().filter(|file| is_shared(file)));
    let own = lines(sources.files().iter().filter(|file| !is_shared(file)));
    let everywhere = lines(sources.files().iter());
    let mut faults = Vec::new();
    // What players read of each shared line, and what the mission says in its place.
    let mut of_shared: BTreeMap<(Language, String), usize> = BTreeMap::new();
    let mut said_by_own: BTreeSet<(Language, String)> = BTreeSet::new();
    for file in tables(sources) {
        let lines = if is_shared(file) { &shared } else { &own };
        let language = Language::of(file.stem());
        if language.is_none() {
            let slip = TranslationSlip::NoLanguage(file.stem().to_owned());
            faults.push(file.fault(1, Breach::Translation(slip)));
        }
        let mut first: BTreeMap<String, u32> = BTreeMap::new();
        for row in file.checked.lines().all(ROW) {
            let line = row.node.line;
            let english: Text = row.one("english");
            // An own row may stand in places that only the shared files have, too.
            let narrowest = if is_shared(file) { lines } else { &everywhere };
            let breach = match first.insert(english.written().to_owned(), line) {
                Some(first) => Some(Breach::Translation(TranslationSlip::Twice { first })),
                None => of_the_row(row, language, lines, narrowest, game),
            };
            if let (Some(language), Some(letters)) = (language, translated(row)) {
                let row = (language, english.written().to_owned());
                if !is_shared(file) {
                    said_by_own.insert(row);
                } else if breach.is_none() {
                    of_shared.insert(row, letters);
                }
            }
            faults.extend(breach.map(|breach| file.fault(line, breach)));
        }
    }
    for (row, letters) in of_shared {
        let (language, english) = &row;
        let Some(place) = own.get(english.as_str()) else {
            continue;
        };
        let Some(most) = place.most.filter(|most| letters > *most) else {
            continue;
        };
        if !said_by_own.contains(&row) {
            let slip = TranslationSlip::SharedTooLong {
                language: *language,
                letters,
                most,
            };
            faults.push(place.file.fault(place.line, Breach::Translation(slip)));
        }
    }
    faults
}

/// The letters that players read of the `row`; None: they read the English line.
fn translated(row: Given) -> Option<usize> {
    if !is_translated(row) {
        return None;
    }
    let text = Translated::read(&row.at_most_one::<String>("text")?).ok()?;
    Some(longest(&text))
}

/// The letters of its longest form.
fn longest(said: &Translated) -> usize {
    let forms = said.forms(|_| DIGITS.to_owned()).into_iter();
    forms.map(|form| form.chars().count()).max().unwrap_or(0)
}

fn tables(sources: &Sources) -> impl Iterator<Item = &File> {
    let files = sources.files().iter();
    files.filter(|file| file.checked.block() == "text")
}

/// The lines that players read in these `files`.
fn lines<'a>(files: impl Iterator<Item = &'a File>) -> Lines<'a> {
    let mut lines = Lines::new();
    let files = files.filter(|file| file.checked.block() != "text");
    for file in files {
        for held in &file.checked.values {
            let (Kind::Text { most }, Value::Text(text)) = (held.kind, &held.value) else {
                continue;
            };
            let place = Place {
                most: *most,
                file,
                line: held.line,
            };
            let narrowest = lines.entry(text.as_str()).or_insert(place);
            if most.is_some_and(|most| narrowest.most.is_none_or(|own| most < own)) {
                *narrowest = place;
            }
        }
    }
    lines
}

/// A row of a table in this `language` whose own files have the lines `named`; `narrowest` says how long its text may be.
fn of_the_row(
    row: Given,
    language: Option<Language>,
    named: &Lines,
    narrowest: &Lines,
    game: &dyn GameData,
) -> Option<Breach> {
    let english: Text = row.one("english");
    if !named.contains_key(english.written()) {
        return Some(Breach::Translation(TranslationSlip::NoSuchLine));
    }
    let most = narrowest[english.written()].most;
    if !is_translated(row) {
        return None;
    }
    let slip = match row.at_most_one::<String>("text") {
        None => TranslationSlip::NoText,
        Some(text) => match Translated::read(&text) {
            Err(garbled) => TranslationSlip::Garbled(garbled),
            Ok(said) => match of_the_numbers(&said, &english, language) {
                Some(slip) => slip,
                None => {
                    let letters = longest(&said);
                    match most.filter(|most| letters > *most) {
                        Some(most) => TranslationSlip::TooLong { letters, most },
                        None => {
                            return lacks_letters(
                                &said.forms(|_| DIGITS.to_owned()).concat(),
                                game,
                            );
                        }
                    }
                }
            },
        },
    };
    Some(Breach::Translation(slip))
}

/// Whether the forms of a translation and their numbers go with the English line and the language.
fn of_the_numbers(
    said: &Translated,
    english: &Text,
    language: Option<Language>,
) -> Option<TranslationSlip> {
    let forms: Vec<Vec<&Number>> = said.numbers().map(Iterator::collect).collect();
    let Some(first) = english.numbers().next() else {
        return match forms.as_slice() {
            [numbers] if numbers.is_empty() => None,
            [_] => Some(TranslationSlip::OwnNumber),
            _ => Some(TranslationSlip::Garbled(Garbled::FormsOfNoNumber)),
        };
    };
    // A table of no language is faulted as a whole.
    let language = language?;
    if forms.len() != language.forms() {
        let has = forms.len();
        return Some(TranslationSlip::Forms { language, has });
    }
    if said
        .forms(|_| DIGITS.to_owned())
        .iter()
        .any(|form| form.trim().is_empty())
    {
        return Some(TranslationSlip::EmptyForm);
    }
    let is_english = |number: &&Number| english.numbers().any(|own| own == *number);
    if !forms.iter().flatten().all(is_english) {
        return Some(TranslationSlip::OtherNumber);
    }
    // Where the first form is of 1 alone, it may spell it.
    let may_spell = usize::from(!language.first_form_is_of_more_than_one());
    let mut saying = forms.iter().skip(may_spell);
    (!saying.all(|numbers| numbers.contains(&first))).then_some(TranslationSlip::NoNumber(language))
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
            TranslationSlip::Forms { language, has } => write!(
                f,
                "a line with a number has {} forms in {}, with a bar between them: this one has {has}",
                language.forms(),
                language.code()
            ),
            TranslationSlip::EmptyForm => f.write_str("a form has no word in it"),
            TranslationSlip::OtherNumber => {
                f.write_str("a form says a number that the English line does not")
            }
            TranslationSlip::NoNumber(language) => write!(
                f,
                "in {} every form says the number{}",
                language.code(),
                if language.first_form_is_of_more_than_one() {
                    ": the first one is read of 21 too"
                } else {
                    ", but the first may spell it"
                }
            ),
            TranslationSlip::TooLong { letters, most } => {
                write!(f, "{letters} letters, and the screen holds {most}")
            }
            TranslationSlip::SharedTooLong {
                language,
                letters,
                most,
            } => write!(
                f,
                "its words in the shared table of {} are {letters} letters, and this place holds {most}: the mission's \
                 table needs a row of its own",
                language.code()
            ),
        }
    }
}
