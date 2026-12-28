//! The first line of every file: which forms of the language it may use.

use std::fmt;

use crate::Fault;
use crate::forms::Format;
use crate::kdl::Node;
use crate::lists::lists;

/// Why a file has no format this reader knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NoFormat {
    /// The file does not begin with a format.
    Missing,
    Unknown(String),
}

/// The format in the first of a file's nodes, with its line.
pub(crate) fn read(nodes: &[Node]) -> Result<(u32, Format), Fault> {
    let first = nodes
        .first()
        .filter(|node| node.word == "format" && node.named.is_empty() && node.block.is_none());
    let Some((line, [format])) = first.map(|node| (node.line, node.values.as_slice())) else {
        return Err(Fault::new(1, NoFormat::Missing));
    };
    let format = format.to_string();
    match Format::of(&format) {
        Some(format) => Ok((line, format)),
        None => Err(Fault::new(line, NoFormat::Unknown(format))),
    }
}

impl fmt::Display for NoFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoFormat::Missing => f.write_str("a file begins with its format: 'format 1'"),
            NoFormat::Unknown(format) => {
                let known: Vec<&str> = lists()
                    .words("format")
                    .iter()
                    .map(|word| word.word)
                    .collect();
                write!(
                    f,
                    "no reader knows the format '{format}' (known: {})",
                    known.join(" ")
                )
            }
        }
    }
}
