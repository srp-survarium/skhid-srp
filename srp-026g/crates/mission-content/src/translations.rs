//! The lines that players read, in the other languages.

#[cfg(test)]
pub(crate) mod tests;

use std::collections::BTreeMap;

use mission::{Language, Text};

use crate::definitions::Definitions;
use crate::forms::TextState;
use crate::lists::ROW;
use crate::read::Given;
use crate::shown_text::checked;
use crate::{Fault, Unfit};

/// The translations of each language, by the English words as the files write them. What nobody has translated yet is
/// left out: players read it in English.
pub(crate) fn read(definitions: &mut Definitions) -> BTreeMap<Language, BTreeMap<String, Text>> {
    let mut translations: BTreeMap<_, BTreeMap<_, _>> = BTreeMap::new();
    let tables = definitions.each_file("text", |reader, file| {
        let mut lines = BTreeMap::new();
        let rows = file.checked.lines().all(ROW);
        for row in rows.filter(|row| is_translated(*row)) {
            let english: Text = row.one("english");
            if has_number(&english) {
                let form = "text of a line with a number".to_owned();
                reader.fault(Fault::new(row.node.line, Unfit::NotYet(form)));
                continue;
            }
            let text: Option<String> = row.at_most_one("text");
            lines.extend(text.map(|text| (english.written().to_owned(), checked(&text))));
        }
        (Language::of(file.stem()), lines)
    });
    // The mission's own files come behind the shared ones, and its own words count more.
    for (language, lines) in tables {
        let language = language.unwrap_or_else(|| panic!("a table's language was looked up"));
        translations.entry(language).or_default().extend(lines);
    }
    translations
}

/// Whether players read this `row` of a table; until somebody has translated the line they read the English one.
pub(crate) fn is_translated(row: Given) -> bool {
    row.one::<TextState>("state") != TextState::New
}

/// Each language has forms of its own for the numbers.
pub(crate) fn has_number(english: &Text) -> bool {
    english.numbers().next().is_some()
}
