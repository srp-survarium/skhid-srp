//! The lines that define things, over all the files that hold them.

use std::collections::BTreeMap;
use std::rc::Rc;

use mission::Name;

use crate::Fault;
use crate::files::{File, FileFault};
use crate::names::{Names, Seen};
use crate::read::{Given, Lines};
use crate::reader::Reader;

/// Reads definitions out of `files` and gathers what is wrong with them.
pub(crate) struct Definitions<'a> {
    files: &'a [File],
    names: &'a Names,
    faults: Vec<FileFault>,
    /// Who speaks in each talk, by the talk's name: what a rule that begins one waits to see.
    speakers: Rc<BTreeMap<Name, Name>>,
}

impl<'a> Definitions<'a> {
    /// Every name that the files ask for is one of `names`.
    pub fn new(files: &'a [File], names: &'a Names) -> Definitions<'a> {
        Definitions {
            files,
            names,
            faults: Vec::new(),
            speakers: Rc::default(),
        }
    }

    /// Looks up who speaks in each talk. To be done before the rules are read.
    pub fn learn_speakers(&mut self) {
        self.speakers = Rc::new(self.all("talk-file", "talk", |line| line.one("with")));
    }

    /// What `read` makes of the lines of each file that holds this `block`.
    pub fn files<T>(
        &mut self,
        block: &str,
        read: impl Fn(&mut Reader<'a>, Lines<'a>) -> T,
    ) -> Vec<T> {
        self.each_file(block, |reader, file| read(reader, file.checked.lines()))
    }

    /// The same for the lines of every file, whatever it is a file of.
    pub fn every_file<T>(&mut self, read: impl Fn(&mut Reader<'a>, Lines<'a>) -> T) -> Vec<T> {
        self.each_of(|_| true, |reader, file| read(reader, file.checked.lines()))
    }

    /// The same for files that say something by their names, too.
    pub fn each_file<T>(
        &mut self,
        block: &str,
        read: impl Fn(&mut Reader<'a>, &'a File) -> T,
    ) -> Vec<T> {
        self.each_of(|file| file.checked.block() == block, read)
    }

    fn each_of<T>(
        &mut self,
        is_read: impl Fn(&File) -> bool,
        read: impl Fn(&mut Reader<'a>, &'a File) -> T,
    ) -> Vec<T> {
        let files = self.files.iter();
        let files = files.filter(|file| is_read(file));
        let mut all = Vec::new();
        for file in files {
            let mut reader = Reader::new(Seen::new(self.names, &file.layer));
            reader.speakers = Rc::clone(&self.speakers);
            all.push(read(&mut reader, file));
            let faults = reader.finish().into_iter();
            self.faults.extend(faults.map(|fault| file.with(fault)));
        }
        all
    }

    /// What `read` makes of every line `word` in the files that hold this `block`, by the name the line gives.
    pub fn told<T>(
        &mut self,
        block: &str,
        word: &str,
        read: impl Fn(&mut Reader<'a>, Given<'a>) -> T,
    ) -> BTreeMap<Name, T> {
        let definitions = self.files(block, |reader, lines| {
            let named = |line: Given<'a>| (line.one("id"), read(reader, line));
            lines.any(word).map(named).collect::<Vec<_>>()
        });
        definitions.into_iter().flatten().collect()
    }

    /// The same for lines that speak of nobody.
    pub fn all<T>(
        &mut self,
        block: &str,
        word: &str,
        read: impl Fn(Given<'a>) -> T,
    ) -> BTreeMap<Name, T> {
        self.told(block, word, |_, line| read(line))
    }

    /// The same for lines that can be wrong in a way the lists do not see; those are left out.
    pub fn sound<T>(
        &mut self,
        block: &str,
        word: &str,
        read: impl Fn(Given<'a>) -> Result<T, Fault>,
    ) -> BTreeMap<Name, T> {
        let read = |reader: &mut Reader<'a>, line| read(line).map_err(|fault| reader.fault(fault));
        let definitions = self.told(block, word, read).into_iter();
        definitions
            .filter_map(|(name, read)| Some((name, read.ok()?)))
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
