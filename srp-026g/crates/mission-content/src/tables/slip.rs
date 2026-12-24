use std::fmt;

/// A row that is not as a table has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TableSlip {
    /// The first row is not these names.
    Head(Vec<&'static str>),
    /// More cells than so many.
    MoreThanTheHead(usize),
    /// The cell of this column, which no row goes without.
    Empty(&'static str),
    /// A space before or behind what stands in the cell of this column.
    SpaceAround(&'static str),
    Unseen {
        column: &'static str,
        letter: char,
    },
}

impl fmt::Display for TableSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TableSlip::Head(columns) => write!(
                f,
                "a table begins with the names of its columns and a tab between them: {}",
                columns.join(" ")
            ),
            TableSlip::MoreThanTheHead(columns) => {
                write!(f, "more cells than the {columns} columns of the table")
            }
            TableSlip::Empty(column) => {
                write!(f, "the cell '{column}' is empty, and every row has one")
            }
            TableSlip::SpaceAround(column) => {
                write!(f, "the cell '{column}' begins or ends with a space")
            }
            TableSlip::Unseen { column, letter } => write!(
                f,
                "the cell '{column}' holds a letter that nobody sees: U+{:04X}",
                u32::from(*letter)
            ),
        }
    }
}
