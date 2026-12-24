//! The first line of every file: which forms of the language it may use.

use std::fmt;

use crate::Fault;
use crate::kdl::{Node, Number, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// `format 1`: the built forms and no others. A release reads this one.
    One,
    /// `format proposed`: a file that tries forms nothing is built for yet.
    Proposed,
}

/// Why a file has no format this reader knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoFormat {
    /// The file does not begin with a format.
    Missing,
    Unknown(String),
}

/// Takes the format off the nodes of a file.
pub fn take(nodes: &mut Vec<Node>) -> Result<Format, Fault> {
    let Some(Node {
        line,
        word,
        values,
        named,
        block: None,
    }) = nodes.first()
    else {
        return Err(Fault::new(1, NoFormat::Missing));
    };
    let format = match values.as_slice() {
        [value] if word == "format" && named.is_empty() => match value {
            Value::Number(Number::Whole(1)) => Ok(Format::One),
            Value::Word(word) if word == "proposed" => Ok(Format::Proposed),
            other => Err(NoFormat::Unknown(other.to_string())),
        },
        _ => Err(NoFormat::Missing),
    };
    let format = format.map_err(|no_format| Fault::new(*line, no_format))?;
    nodes.remove(0);
    Ok(format)
}

impl fmt::Display for NoFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoFormat::Missing => f.write_str("a file begins with its format: 'format 1'"),
            NoFormat::Unknown(format) => write!(
                f,
                "no reader knows the format '{format}' (known: 1 proposed)"
            ),
        }
    }
}
