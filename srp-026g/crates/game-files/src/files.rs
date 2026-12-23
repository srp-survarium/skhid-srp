// SPDX-License-Identifier: GPL-3.0-or-later
//! Where bytes come from. The host opens files; this crate never does.

use std::fmt;

use thiserror::Error;

/// A file of the game's archives: not empty, lower case, `/` between folders, no empty or dotted folder name, neither
/// `/` at the start nor at the end. Every path of the archives has this form, so one that does not is of no file.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Path(String);

#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[error("`{0}` cannot be a path of the game's archives")]
pub struct PathError(pub String);

impl Path {
    pub fn new(path: impl Into<String>) -> Result<Self, PathError> {
        let path = path.into();
        let names_a_file = path.split('/').all(|part| !matches!(part, "" | "." | ".."));
        let stray = |c: char| c.is_uppercase() || c.is_control() || c == '\\';
        if names_a_file && !path.contains(stray) {
            Ok(Self(path))
        } else {
            Err(PathError(path))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What the archive's table says of a file without reading it. Two files with the same stamp hold the same bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Stamp {
    pub size: u32,
    /// The table's CRC-32 of the bytes.
    pub checksum: u32,
}

/// The game's files, by the last archive that has each.
pub trait Files {
    /// `None`: no archive has it.
    fn stamp(&self, path: &Path) -> Option<Stamp>;

    /// The file's bytes, in `into`, whose earlier content is gone.
    fn read<'buffer>(
        &mut self,
        path: &Path,
        into: &'buffer mut Vec<u8>,
    ) -> Result<&'buffer [u8], ReadError>;
}

#[derive(Debug, Error)]
pub enum ReadError {
    #[error("{0}: no archive has it")]
    NoSuchFile(Path),
    #[error("{path}: {why}")]
    Failed {
        path: Path,
        why: Box<dyn std::error::Error + Send + Sync>,
    },
}
