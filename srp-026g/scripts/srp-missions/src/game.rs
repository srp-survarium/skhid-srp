//! The game's own data, as lists in two files.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use mission_content::GameData;

use crate::folder::{Unusable, read};

pub struct Listed {
    /// Each a kind, a tab and the name.
    names: BTreeSet<String>,
    /// The letters of the match screen and their widths.
    letters: BTreeMap<char, u32>,
}

/// Why the two lists do not read.
#[derive(Debug)]
pub enum NoLists {
    Unusable(Unusable),
    /// A line in the file of letters that gives none.
    NoLetter {
        file: PathBuf,
        line: usize,
    },
}

impl Listed {
    pub fn read(names: &Path, letters: &Path) -> Result<Listed, NoLists> {
        let names = read(names)?.lines().map(str::to_owned).collect();
        let text = read(letters)?;
        let lines = (1..).zip(text.lines());
        let lines = lines.filter(|(_, line)| !line.starts_with('#'));
        let letters = lines.map(|(line, written)| {
            letter(written).ok_or_else(|| NoLists::NoLetter {
                file: letters.to_owned(),
                line,
            })
        });
        Ok(Listed {
            names,
            letters: letters.collect::<Result<_, _>>()?,
        })
    }
}

/// `0041<tab>1186`; what stands behind a second tab is for people.
fn letter(line: &str) -> Option<(char, u32)> {
    let mut cells = line.split('\t');
    let number = u32::from_str_radix(cells.next()?, 16).ok()?;
    Some((char::from_u32(number)?, cells.next()?.parse().ok()?))
}

impl GameData for Listed {
    fn has(&self, kind: &str, name: &str) -> bool {
        self.names.contains(&format!("{kind}\t{name}"))
    }

    fn width(&self, letter: char) -> Option<u32> {
        self.letters.get(&letter).copied()
    }
}

impl From<Unusable> for NoLists {
    fn from(unusable: Unusable) -> NoLists {
        NoLists::Unusable(unusable)
    }
}

impl fmt::Display for NoLists {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoLists::Unusable(unusable) => unusable.fmt(f),
            NoLists::NoLetter { file, line } => write!(
                f,
                "{}:{line}: this is no letter: its number, a tab and its width",
                file.display()
            ),
        }
    }
}
