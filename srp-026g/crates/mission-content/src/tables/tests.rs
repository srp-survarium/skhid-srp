use super::read;
use crate::kdl::{Node, Number, Value};

const HEAD: &str = "event\twho\tvoice\tline\tcaption\tcooldown\tgroup\n";

fn said(text: &str) -> Vec<String> {
    let faults = read(text, "barks").err().unwrap_or_default();
    faults.iter().map(|fault| fault.in_file("a.tsv")).collect()
}

#[test]
fn a_row_reads_as_a_line_with_a_named_value_for_each_cell() {
    let row = |line, cells: Vec<(&str, Value)>| Node {
        line,
        word: "row".to_owned(),
        values: vec![],
        named: Vec::from_iter(
            cells
                .into_iter()
                .map(|(column, value)| (column.to_owned(), value)),
        ),
        block: None,
    };
    let word = |word: &str| Value::Word(word.to_owned());
    let text = |text: &str| Value::Text(text.to_owned());
    let twenty = || Value::Number(Number::Whole(20));
    let rows = "chat\tmillers\tcalm\t\tnone\t20\tx\nshout\tfriend\t\tMind the oven.\tnone\t20\n";
    let expected = vec![
        row(
            2,
            vec![
                ("event", word("chat")),
                ("who", word("millers")),
                ("voice", text("calm")),
                ("caption", word("none")),
                ("cooldown", twenty()),
                ("group", word("x")),
            ],
        ),
        row(
            3,
            vec![
                ("event", word("shout")),
                ("who", word("friend")),
                ("line", text("Mind the oven.")),
                ("caption", word("none")),
                ("cooldown", twenty()),
            ],
        ),
    ];
    assert_eq!(read(&format!("{HEAD}{rows}"), "barks"), Ok(expected));
}

#[test]
fn a_row_that_is_not_as_a_table_has_it_is_told_in_words() {
    let head = "a table begins with the names of its columns and a tab between them: event who voice line caption cooldown group";
    for text in [
        "",
        "event who\n",
        &HEAD.replace("who", "whom"),
        &format!("\u{FEFF}{HEAD}"),
    ] {
        assert_eq!(said(text), [format!("a.tsv:1: {head}")], "{text:?}");
    }
    for (row, slip) in [
        (
            "chat\tmillers\tcalm\t\tnone\t20\t\tloud",
            "more cells than the 7 columns of the table",
        ),
        (
            "chat\tmillers\tcalm",
            "the cell 'caption' is empty, and every row has one",
        ),
        ("", "the cell 'event' is empty, and every row has one"),
        (
            "chat\tmillers\tcalm \t\tnone\t20",
            "the cell 'voice' begins or ends with a space",
        ),
        (
            "shout\tfriend\t\tMind\u{A0}the oven.\tnone\t20",
            "the cell 'line' holds a letter that nobody sees: U+00A0",
        ),
    ] {
        // The other row is told, too.
        let text = format!("{HEAD}{row}\nchat\n");
        let other = "a.tsv:3: the cell 'who' is empty, and every row has one";
        assert_eq!(
            said(&text),
            [format!("a.tsv:2: {slip}"), other.to_owned()],
            "{row:?}"
        );
    }
}

#[test]
fn a_table_with_the_line_ends_of_windows_is_told_once() {
    let told = said(&HEAD.replace('\n', "\r\n").repeat(2));
    assert_eq!(told.len(), 1);
    assert!(
        told[0].starts_with("a.tsv:1: the lines end as Windows ends them"),
        "{told:?}"
    );
}
