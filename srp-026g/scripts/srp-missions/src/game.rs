//! The game's own data, as lists in two files.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use mission_content::GameData;

use crate::check::Refusal;
use crate::folder::read;

pub struct Listed {
    /// Each a kind, a tab and the name.
    names: BTreeSet<String>,
    /// The letters of the match screen and their widths.
    letters: BTreeMap<char, u32>,
}

/// A line in the file of letters that gives none.
#[derive(Debug)]
pub struct NoLetter {
    file: PathBuf,
    line: usize,
}

impl Listed {
    pub fn read(names: &Path, letters: &Path) -> Result<Listed, Refusal> {
        let names = read(names)?.lines().map(str::to_owned).collect();
        let text = read(letters)?;
        let lines = (1..).zip(text.lines());
        let lines = lines.filter(|(_, line)| !line.starts_with('#'));
        let letters = lines.map(|(line, written)| {
            letter(written).ok_or_else(|| NoLetter {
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

impl fmt::Display for NoLetter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: this is no letter: its number, a tab and its width",
            self.file.display(),
            self.line
        )
    }
}
