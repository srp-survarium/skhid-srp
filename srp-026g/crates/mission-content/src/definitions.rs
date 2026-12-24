//! The lines that define things, over all the files that hold them.

use std::collections::BTreeMap;

use mission::Name;

use crate::Fault;
use crate::files::{File, FileFault};
use crate::read::{Given, Lines};

/// Reads definitions out of `files` and gathers what is wrong with them.
pub(crate) struct Definitions<'a> {
    files: &'a [File],
    faults: Vec<FileFault>,
}

impl<'a> Definitions<'a> {
    pub fn new(files: &'a [File]) -> Definitions<'a> {
        Definitions {
            files,
            faults: Vec::new(),
        }
    }

    /// What `read` makes of every line `word` in the files that hold this `block`, by the name the line gives.
    pub fn all<T>(
        &mut self,
        block: &str,
        word: &str,
        read: impl Fn(Given<'a>) -> T,
    ) -> BTreeMap<Name, T> {
        self.sound(block, word, |line| Ok(read(line)))
    }

    /// The same for lines that can be wrong in a way the lists do not see; those are left out.
    pub fn sound<T>(
        &mut self,
        block: &str,
        word: &str,
        read: impl Fn(Given<'a>) -> Result<T, Fault>,
    ) -> BTreeMap<Name, T> {
        let mut definitions = BTreeMap::new();
        for file in self
            .files
            .iter()
            .filter(|file| file.checked.block() == block)
        {
            for line in file.checked.lines().all(word) {
                match read(line) {
                    Ok(definition) => drop(definitions.insert(line.one("id"), definition)),
                    Err(fault) => self.faults.push(file.with(fault)),
                }
            }
        }
        definitions
    }

    /// The blocks of the lines `word`, by the names the lines give.
    pub fn blocks(&self, block: &str, word: &str) -> BTreeMap<Name, Lines<'a>> {
        let files = self.files.iter();
        let files = files.filter(|file| file.checked.block() == block);
        files
            .flat_map(|file| file.checked.lines().all(word))
            .map(|line| (line.one("id"), line.block()))
            .collect()
    }

    /// Everything that was wrong.
    pub fn finish(self) -> Result<(), Vec<FileFault>> {
        if self.faults.is_empty() {
            Ok(())
        } else {
            Err(self.faults)
        }
    }
}
