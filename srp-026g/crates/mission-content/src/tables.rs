//! The reader of the tables: rows of cells with a tab between them, and the names of the columns in the first
//! row. A row reads as a line of the table's own block and a cell as a named value of that line, so whatever
//! holds a line against the lists and looks its names up does the same for a row.

mod slip;
#[cfg(test)]
mod tests;

pub(crate) use slip::TableSlip;

use crate::Fault;
use crate::fault::What;
use crate::kdl::{Node, Slip, Value, plain_number};
use crate::lists::{Kind, Line, Need, ROW, Slot, lists};

/// The rows of a file that holds this `table`, or the first fault of each row.
pub(crate) fn read(text: &str, table: &'static str) -> Result<Vec<Node>, Vec<Fault>> {
    let row = lists().row(table);
    let mut nodes = Vec::new();
    let mut faults = Vec::new();
    for (number, line) in (1..).zip(text.split_terminator('\n')) {
        if line.contains('\r') {
            // One message is enough: the lines behind it end so, too.
            faults.push(Fault::new(number, Slip::CarriageReturn));
            break;
        }
        let read = if number == 1 {
            head(line, row).map(|()| None)
        } else {
            node(number, line, row).map(Some)
        };
        match read {
            Ok(node) => nodes.extend(node),
            Err(what) => faults.push(Fault::new(number, what)),
        }
    }
    if text.is_empty() {
        faults.push(Fault::new(1, no_head(row)));
    }
    if faults.is_empty() {
        Ok(nodes)
    } else {
        Err(faults)
    }
}

fn head(line: &str, row: &'static Line) -> Result<(), What> {
    let names = row.named.iter().map(|column| column.name);
    if line.split('\t').eq(names) {
        Ok(())
    } else {
        Err(no_head(row).into())
    }
}

fn no_head(row: &'static Line) -> TableSlip {
    TableSlip::Head(row.named.iter().map(|column| column.name).collect())
}

/// Cells at a row's end may be left out when they are empty.
fn node(number: u32, line: &str, row: &'static Line) -> Result<Node, What> {
    let mut cells = line.split('\t');
    let mut named = Vec::new();
    for column in &row.named {
        if let Some(value) = cell(cells.next().unwrap_or_default(), column)? {
            named.push((column.name.to_owned(), value));
        }
    }
    if cells.next().is_some() {
        return Err(TableSlip::MoreThanTheHead(row.named.len()).into());
    }
    Ok(Node {
        line: number,
        word: ROW.to_owned(),
        values: Vec::new(),
        named,
        block: None,
    })
}

/// The value in a cell of this `column`; None: it is empty.
fn cell(written: &str, column: &'static Slot) -> Result<Option<Value>, TableSlip> {
    let column_name = column.name;
    if written.is_empty() {
        return match column.need {
            Need::One => Err(TableSlip::Empty(column_name)),
            Need::AtMostOne | Need::Many => Ok(None),
        };
    }
    if let Some(letter) = written.chars().find(|letter| is_unseen(*letter)) {
        return Err(TableSlip::Unseen {
            column: column_name,
            letter,
        });
    }
    if written.trim() != written {
        return Err(TableSlip::SpaceAround(column_name));
    }
    Ok(Some(value(written, &column.kind)))
}

/// A letter that nobody can see in the table, apart from the plain space.
fn is_unseen(letter: char) -> bool {
    letter != ' ' && letter.is_whitespace()
        || letter.is_control()
        || matches!(letter, '\u{AD}' | '\u{200B}'..='\u{200F}' | '\u{2060}'..='\u{2064}' | '\u{FEFF}')
}

/// What `written` would be as a value of this `kind` in a line; whether it is one is not asked here.
fn value(written: &str, kind: &Kind) -> Value {
    if kind.is_quoted() {
        return Value::Text(written.to_owned());
    }
    let number = plain_number(written).filter(|_| matches!(kind, Kind::Number(..)));
    number.map_or_else(|| Value::Word(written.to_owned()), Value::Number)
}
