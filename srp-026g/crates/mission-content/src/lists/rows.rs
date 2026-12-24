use std::fmt;

/// A row of `schema.txt` that does not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BadRow {
    /// Counted from 1.
    pub line: u32,
    pub why: String,
}

impl fmt::Display for BadRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "schema.txt:{}: {}", self.line, self.why)
    }
}

/// A row that is neither empty nor a comment, cut into its fields.
pub(super) struct Row {
    pub line: u32,
    pub kind: &'static str,
    /// The fields after the kind.
    pub fields: Vec<&'static str>,
}

pub(super) fn rows(text: &'static str) -> Vec<Row> {
    let written = (1..)
        .zip(text.lines())
        .filter(|(_, row)| !row.trim().is_empty() && !row.starts_with('#'));
    let row = |(line, row): (u32, &'static str)| {
        let mut fields = row.split('|').map(str::trim);
        Row {
            line,
            kind: fields.next().unwrap_or_default(),
            fields: fields.collect(),
        }
    };
    written.map(row).collect()
}

impl Row {
    /// The fields, when there are as many as this kind of row has.
    pub fn fields<const N: usize>(&self) -> Result<[&'static str; N], String> {
        let fields = <[&'static str; N]>::try_from(self.fields.as_slice());
        fields.map_err(|_| {
            format!(
                "a '{}' has {N} fields after its kind, this one {}",
                self.kind,
                self.fields.len()
            )
        })
    }
}
