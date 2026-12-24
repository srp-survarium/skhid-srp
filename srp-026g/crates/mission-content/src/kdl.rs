//! The reader of the missions' files. They are KDL 2, and of KDL 2 only a small part: one node a line, its
//! word, its values and its named values; a block that opens at the end of its node's line and closes on a
//! line of its own; a text on one line; plain numbers. Everything else is refused, and each slip a hand is
//! known to make has a message of its own ([`Slip`]).

mod line;
#[cfg(test)]
mod peer;
mod slip;
#[cfg(test)]
mod tests;

pub(crate) use slip::Slip;

use std::fmt;

use crate::Fault;
use line::Line;

/// A line of a file with the block it opens.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Node {
    /// Counted from 1.
    pub line: u32,
    pub word: String,
    pub values: Vec<Value>,
    /// In the order they are written; no key stands twice.
    pub named: Vec<(String, Value)>,
    pub block: Option<Vec<Node>>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
    /// Without quotes: a name, or a word of the language.
    Word(String),
    /// In quotes, with its escapes undone.
    Text(String),
    Number(Number),
    Bool(bool),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Number {
    Whole(i64),
    /// Written with a point.
    Decimal(f64),
}

impl Number {
    pub fn get(self) -> f64 {
        match self {
            Number::Whole(whole) => whole as f64,
            Number::Decimal(decimal) => decimal,
        }
    }
}

/// As it stands in a file.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Word(word) => f.write_str(word),
            Value::Text(text) => {
                write!(f, "\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
            }
            Value::Number(Number::Whole(whole)) => whole.fmt(f),
            Value::Number(Number::Decimal(decimal)) => decimal.fmt(f),
            Value::Bool(bool) => write!(f, "#{bool}"),
        }
    }
}

/// A number that is written plainly.
pub(crate) fn plain_number(word: &str) -> Option<Number> {
    line::number(word).ok()
}

/// The nodes of a file, without those that `/-` switches off.
///
/// The faults of its lines are found together, one for each line. The blocks are looked at only when every
/// line reads: a faulty line may be the one that should have opened or closed one.
pub(crate) fn read(text: &str) -> Result<Vec<Node>, Vec<Fault>> {
    let mut lines = Vec::new();
    let mut faults = Vec::new();
    let text = text.trim_start_matches('\u{FEFF}');
    for (number, line) in (1..).zip(text.split_terminator('\n')) {
        let line = if line.contains('\r') {
            Err(Slip::CarriageReturn)
        } else {
            line::read(number, line)
        };
        match line {
            Ok(line) => lines.push((number, line)),
            Err(slip) => {
                let runs_on = slip.runs_on();
                faults.push(Fault::new(number, slip));
                if runs_on {
                    break;
                }
            }
        }
    }
    if !faults.is_empty() {
        return Err(faults);
    }
    let nodes = tree(lines).map_err(|fault| vec![fault])?;
    #[cfg(test)]
    peer::assert_agrees(text, &nodes);
    Ok(nodes)
}

/// How many blocks may stand inside each other.
const DEEPEST: usize = 16;

/// A node whose block is still open, and whether `/-` stands before it.
struct Open {
    node: Node,
    off: bool,
}

fn tree(lines: Vec<(u32, Line)>) -> Result<Vec<Node>, Fault> {
    let mut top = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    for (number, line) in lines {
        let done = match line {
            Line::Empty => continue,
            Line::Node { node, .. } if node.block.is_some() && open.len() == DEEPEST => {
                return Err(Fault::new(node.line, Slip::TooDeep));
            }
            Line::Node { node, off } if node.block.is_some() => {
                open.push(Open { node, off });
                continue;
            }
            Line::Node { node, off } => Open { node, off },
            Line::Close => open
                .pop()
                .ok_or_else(|| Fault::new(number, Slip::NothingToClose))?,
        };
        if !done.off {
            let block = open.last_mut().and_then(|outer| outer.node.block.as_mut());
            block.unwrap_or(&mut top).push(done.node);
        }
    }
    match open.pop() {
        Some(Open { node, .. }) => Err(Fault::new(node.line, Slip::BlockNotClosed(node.word))),
        None => Ok(top),
    }
}
