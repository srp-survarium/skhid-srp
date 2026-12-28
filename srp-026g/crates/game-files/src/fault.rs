// SPDX-License-Identifier: GPL-3.0-or-later
//! What can be wrong with a file, and where in it.

use thiserror::Error;

use crate::Path;

/// A file that does not hold what its format says.
#[derive(Clone, Debug, PartialEq, Error)]
#[error("{file}: {at}: {fault}")]
pub struct ParseError {
    pub file: Path,
    /// The field, as the file nests them: `render_visuals[12].position`. In a file without names, the part of it.
    pub at: String,
    pub fault: Fault,
}

#[derive(Clone, Debug, PartialEq, Error)]
pub enum Fault {
    #[error("{length} bytes at {offset} run past the file's end")]
    PastEnd { offset: u64, length: usize },
    #[error("is missing")]
    Missing,
    #[error("is {found}, not {wanted}")]
    WrongType {
        found: &'static str,
        wanted: &'static str,
    },
    #[error("a value of the unknown type {0}")]
    UnknownType(u16),
    #[error("the unknown key `{0}`")]
    UnknownKey(String),
    #[error("{0} is no finite number")]
    NotFinite(f32),
    /// A name that should be one of a closed set.
    #[error("the unknown {what} `{name}`")]
    UnknownName { what: &'static str, name: String },
    /// A number that should be one of a closed set.
    #[error("the unknown {what} {number}")]
    UnknownNumber { what: &'static str, number: i64 },
    /// The game reads the value, and it is the same in all of its files. What another would do nobody has read.
    #[error("another value than in every file of the game")]
    NeverSeen,
    #[error("{found} {what}, not {wanted}")]
    Count {
        what: &'static str,
        found: usize,
        wanted: usize,
    },
    #[error("more than {most} {what}")]
    TooMany { what: &'static str, most: usize },
    #[error("{0}")]
    Name(#[from] crate::PathError),
    #[error("`{0}` is named and not there")]
    Unresolved(String),
    #[error("`{0}` is more than one")]
    Several(String),
    #[error("`{0}` belongs to something else already")]
    Taken(String),
    #[error("a chunk {0} twice")]
    ChunkTwice(u32),
    #[error("no chunk {0}")]
    NoChunk(u32),
    #[error("index {index} of {vertices} vertices")]
    IndexOutOfRange { index: u16, vertices: usize },
    #[error("not a DDS file")]
    NotDds,
    #[error("{width} x {height} x {depth} texels with {mips} mips")]
    Size {
        width: u32,
        height: u32,
        depth: u32,
        mips: u32,
    },
    #[error("a pixel format that no file of the game has: {0}")]
    PixelFormat(String),
    #[error("a shape that no file of the game has: caps {0:#x}")]
    Shape(u32),
    /// The game takes the last byte for the sRGB switch (0x3BD25F). A file that ends with its last mip has none, and
    /// the game then reads a texel for it.
    #[error("the byte after the last mip, 0 or 1 for sRGB, is missing")]
    NoSrgbByte,
}

/// A fault on its way out of the nested parsers. Each one it passes adds where it is.
#[derive(Debug)]
pub(crate) struct Wrong {
    /// From the inside out.
    steps: Vec<Step>,
    fault: Fault,
}

#[derive(Debug)]
enum Step {
    Key(String),
    Index(usize),
}

pub(crate) type Parsed<T> = Result<T, Wrong>;

impl From<Fault> for Wrong {
    fn from(fault: Fault) -> Self {
        Self {
            steps: Vec::new(),
            fault,
        }
    }
}

impl Wrong {
    pub(crate) fn under(mut self, key: &str) -> Self {
        self.steps.push(Step::Key(key.to_owned()));
        self
    }

    pub(crate) fn at(mut self, index: usize) -> Self {
        self.steps.push(Step::Index(index));
        self
    }

    pub(crate) fn of(self, file: &Path) -> ParseError {
        let mut at = String::new();
        for step in self.steps.iter().rev() {
            match step {
                Step::Key(key) => {
                    if !at.is_empty() {
                        at.push('.');
                    }
                    at.push_str(key);
                }
                Step::Index(index) => at.push_str(&format!("[{index}]")),
            }
        }
        if at.is_empty() {
            at.push_str("the file");
        }
        ParseError {
            file: file.clone(),
            at,
            fault: self.fault,
        }
    }
}
