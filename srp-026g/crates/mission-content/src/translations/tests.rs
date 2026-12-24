use std::collections::BTreeMap;

use mission::{Language, Text};

use crate::files::Texts;
use crate::files::tests::{compiled, files};
use crate::read::asked;

/// Of lines that the small mission's files have.
pub(crate) const TABLE: &str = "english\tstate\ttext\tnote
First\treviewed\tErste\tthe title
A first step.\tnew\t\ton its card
";

fn texts(tables: &[(&str, &str)]) -> Texts {
    let mut texts = files();
    for (path, table) in tables {
        texts.insert(path.to_string(), table.to_string());
    }
    texts
}

#[test]
fn players_read_the_missions_own_words_before_the_shared_ones() {
    let shared = "english\tstate\ttext\tnote\nVillager\tchanged\tBauer\nFirst\tmachine\tZuerst\n";
    let texts = texts(&[
        ("first/text/de.tsv", TABLE),
        ("shared/text/de.tsv", shared),
        ("shared/text/fi.tsv", "english\tstate\ttext\tnote\n"),
    ]);
    let read = compiled(&texts, super::read).unwrap();
    let line = |english: &str, text: &str| (english.to_owned(), Text::read(text).unwrap());
    let german = [line("First", "Erste"), line("Villager", "Bauer")];
    let expected = [
        (Language::Finnish, BTreeMap::new()),
        (Language::German, BTreeMap::from(german)),
    ];
    assert_eq!(read, BTreeMap::from(expected));
    // The note is for the translators.
    assert_eq!(asked::missed("text"), ["text: row note"]);
}

#[test]
fn a_line_with_a_number_is_told_until_each_language_has_its_forms() {
    let table = "english\tstate\ttext\tnote\n{n:villagers} at the mill\tnew\n{n:villagers} at home\tmachine\t{n:villagers} zu Hause\n";
    let told = compiled(&texts(&[("first/text/de.tsv", table)]), super::read);
    let slip = "first/text/de.tsv:3: 'text of a line with a number' cannot be compiled yet: nothing plays it";
    assert_eq!(told, Err(vec![slip.to_owned()]));
}
