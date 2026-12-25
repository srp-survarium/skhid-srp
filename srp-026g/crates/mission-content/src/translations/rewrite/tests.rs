use crate::files::tests::{Game, files};
use crate::files::{Texts, read};
use crate::talk::tests::TALK;

use super::{Rewritten, rewritten};

/// The mission's table as it is written anew, after a table with these rows.
fn anew(rows: &str) -> Rewritten {
    let mut texts: Texts = files();
    texts.insert("first/text/de.tsv".to_owned(), format!("english\tstate\ttext\tnote\n{rows}"));
    let sources = read(&texts, "first", &Game).unwrap_or_else(|faults| panic!("{faults:?}"));
    let table = rewritten(&sources, &texts).into_iter().find(|table| table.path == "first/text/de.tsv");
    table.expect("the table")
}

fn row_of<'a>(table: &'a Rewritten, english: &str) -> Option<&'a str> {
    table.text.lines().find(|row| row.split('\t').next() == Some(english))
}

#[test]
fn each_line_has_a_row_with_who_says_it_and_what_its_place_holds() {
    let table = anew("");
    let row = row_of(&table, "Go on.").expect("a line of the stage");
    assert_eq!(row, "Go on.\tnew\t\tradio to the squad; say; at most 76 letters");
    assert_eq!(table.dropped, [""; 0]);
}

#[test]
fn a_line_of_a_talk_is_said_to_one_player() {
    let mut texts: Texts = files();
    texts.insert("first/talks/buy.kdl".to_owned(), TALK.to_owned());
    texts.insert("first/text/de.tsv".to_owned(), "english\tstate\ttext\tnote\n".to_owned());
    let sources = read(&texts, "first", &Game).unwrap_or_else(|faults| panic!("{faults:?}"));
    let table = rewritten(&sources, &texts).into_iter().find(|table| table.path == "first/text/de.tsv");
    let table = table.expect("the table");
    let row = row_of(&table, "Rye bread.").expect("a reply of the talk");
    assert_eq!(row, "Rye bread.\tnew\t\tbaker to one player; say; at most 76 letters");
}

#[test]
fn what_stands_is_written_back_to_the_byte() {
    let once = anew("Go on.\tmachine\tWeiter.\tsaid on the radio\n");
    assert_eq!(row_of(&once, "Go on."), Some("Go on.\tmachine\tWeiter.\tsaid on the radio"));
    let body = once.text.split_once('\n').expect("a head").1;
    assert_eq!(anew(body), once);
}

#[test]
fn an_edited_line_takes_the_old_translation_to_be_looked_at_again() {
    let whole = anew("");
    let body = whole.text.split_once('\n').expect("a head").1;
    let old = body.replace("Go on.\tnew\t\t", "Go along.\treviewed\tWeiter.\t");
    let table = anew(&old);
    let row = row_of(&table, "Go on.").expect("a line of the stage");
    assert!(row.starts_with("Go on.\tchanged\tWeiter.\t"), "{row}");
    assert_eq!(table.dropped, [""; 0]);
}

#[test]
fn a_row_whose_line_has_gone_and_that_no_new_line_takes_is_told() {
    let whole = anew("");
    let body = whole.text.split_once('\n').expect("a head").1;
    let table = anew(&format!("{body}A line of old.\tmachine\tAlt.\n"));
    assert_eq!(table.dropped, ["A line of old.\tmachine\tAlt."]);
    assert_eq!(row_of(&table, "A line of old."), None);
}
