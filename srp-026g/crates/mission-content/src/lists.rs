//! The closed lists of the language: every file, line, value, event, reading and word a mission may use. A
//! file that uses anything else is refused.
//!
//! What a form is stands in `schema.txt` alone, whose head says how to read it; [`Lists::read`] reads it, and
//! tells a row that does not fit with its line. What a form does is an enum of [`crate::forms`].

mod build;
mod kind;
mod rows;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fmt;
use std::sync::LazyLock;

pub(crate) use kind::{Kind, Range, THING, Thing, Unit};
pub(crate) use rows::BadRow;

/// The lists this crate is built with.
pub(crate) fn lists() -> &'static Lists {
    static LISTS: LazyLock<Lists> = LazyLock::new(|| {
        Lists::read(include_str!("../schema.txt")).unwrap_or_else(|rows| {
            let rows: Vec<String> = rows.iter().map(BadRow::to_string).collect();
            panic!("the crate's lists do not read:\n{}", rows.join("\n"))
        })
    });
    &LISTS
}

#[derive(Default)]
pub(crate) struct Lists {
    files: Vec<File>,
    /// What may stand in a file or a block, by its name.
    blocks: BTreeMap<&'static str, Vec<Line>>,
    events: BTreeMap<&'static str, Event>,
    readings: BTreeMap<&'static str, Reading>,
    words: BTreeMap<&'static str, Vec<Word>>,
}

/// Whether anything is built for a form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    Built,
    /// Written down and tried; a release does not read it. `later`: what will be built with it.
    Proposed {
        later: &'static str,
    },
}

/// A kind of file, known by its path.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct File {
    /// From the missions' folder; a `*` stands for one name.
    pub path: &'static str,
    pub state: State,
    pub holds: Holds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Holds {
    /// Lines, those of this block.
    Lines(&'static str),
    /// Rows of cells, each of them the one line of the block that is called like this table.
    Table(&'static str),
}

/// The word of the line that a row of a table is.
pub(crate) const ROW: &str = "row";

/// A line of a block.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Line {
    pub word: &'static str,
    pub state: State,
    pub times: Times,
    /// The values, in their order.
    pub values: Vec<Slot>,
    /// The named values.
    pub named: Vec<Slot>,
    /// The line names one event besides, and takes that event's named values.
    pub on_event: bool,
    pub block: Block,
}

impl Line {
    /// Whether the two are one line of the language, however often the block of each lets it stand.
    pub fn is_same_line(&self, other: &Line) -> bool {
        let Line { word, state, times: _, values, named, on_event, block } = other;
        self.word == *word && self.state == *state && self.values == *values && self.named == *named
            && self.on_event == *on_event && self.block == *block
    }

    fn kinds(&self) -> impl Iterator<Item = &Kind> {
        let block = match &self.block {
            Block::Names(kind) => Some(kind),
            Block::None | Block::May(_) | Block::Must(_) => None,
        };
        let slots = self.values.iter().chain(&self.named);
        slots.map(|slot| &slot.kind).chain(block)
    }
}

/// The form of the line, for a message: its word, then `<...>` for what stands in each place, in square
/// brackets what may be left out. `start at=<respawn-group>`
impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.word)?;
        if self.on_event {
            f.write_str(" EVENT")?;
        }
        for slot in &self.values {
            slot.need.around(f, |f| slot.kind.fmt(f))?;
        }
        for slot in &self.named {
            slot.need
                .around(f, |f| write!(f, "{}={}", slot.name, slot.kind))?;
        }
        f.write_str(match self.block {
            Block::None => "",
            Block::May(_) => " [{ ... }]",
            Block::Must(_) | Block::Names(_) => " { ... }",
        })
    }
}

/// How often a line stands in its block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Times {
    Once,
    AtMostOnce,
    AtLeastOnce,
    Any,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Block {
    None,
    /// May be left out.
    May(&'static str),
    Must(&'static str),
    /// Names of this kind, each on a line of its own.
    Names(Kind),
}

/// One value of a line, or one named value. No line gives two of its slots one name.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Slot {
    pub name: &'static str,
    pub state: State,
    pub kind: Kind,
    pub need: Need,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Need {
    One,
    AtMostOne,
    /// One or more; only the last of a line's values.
    Many,
}

impl Need {
    /// Writes a slot with what says how often it stands.
    fn around(
        self,
        f: &mut fmt::Formatter<'_>,
        slot: impl FnOnce(&mut fmt::Formatter<'_>) -> fmt::Result,
    ) -> fmt::Result {
        f.write_str(if self == Need::AtMostOne { " [" } else { " " })?;
        slot(f)?;
        f.write_str(match self {
            Need::One => "",
            Need::AtMostOne => "]",
            Need::Many => " ...",
        })
    }
}

/// What a rule can wait for.
#[derive(Debug, PartialEq)]
pub(crate) struct Event {
    /// The event as if it were a line of its own: `on enter=meadow who=baker` has the named values of `on` and
    /// those of this line, the event's own value among them, named like the event.
    pub line: Line,
    /// It leaves something that lasts, which a rule finds when it becomes live.
    pub lasting: bool,
}

impl Event {
    /// Whether it is written as its bare word.
    pub fn is_bare(&self) -> bool {
        let mut named = self.line.named.iter();
        named.all(|slot| slot.name != self.line.word)
    }
}

/// What a condition can ask.
#[derive(Debug, PartialEq)]
pub(crate) struct Reading {
    pub state: State,
    pub of: Vec<Kind>,
    pub gives: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Word {
    pub word: &'static str,
    pub state: State,
}

impl Lists {
    #[cfg(test)]
    pub fn files(&self) -> &[File] {
        &self.files
    }

    /// The kind of the file at `path`, from the missions' folder.
    pub fn file(&self, path: &str) -> Option<&File> {
        self.files.iter().find(|file| fits(file.path, path))
    }

    /// The lines of a file or a block that the lists name.
    pub fn block(&self, name: &str) -> &[Line] {
        &self.blocks[name]
    }

    /// What a row of this `table` is: its columns are the named values.
    pub fn row(&self, table: &str) -> &Line {
        &self.block(table)[0]
    }

    pub fn event(&self, name: &str) -> Option<&Event> {
        self.events.get(name)
    }

    pub fn reading(&self, name: &str) -> Option<&Reading> {
        self.readings.get(name)
    }

    pub fn events(&self) -> impl Iterator<Item = &Event> {
        self.events.values()
    }

    pub fn readings(&self) -> impl Iterator<Item = (&'static str, &Reading)> {
        self.readings.iter().map(|(name, reading)| (*name, reading))
    }

    /// The words of a list that a [`Kind::Word`] names.
    pub fn words(&self, list: &str) -> &[Word] {
        &self.words[list]
    }

    /// The lines of every file and block.
    pub fn lines(&self) -> impl Iterator<Item = &Line> {
        self.blocks.values().flatten()
    }

    /// The kind of every value that a line, an event or a reading takes.
    pub fn kinds(&self) -> impl Iterator<Item = &Kind> {
        let lines = self.lines().flat_map(Line::kinds);
        let events = self.events().flat_map(|event| event.line.kinds());
        let readings = self.readings.values().flat_map(|reading| &reading.of);
        lines.chain(events).chain(readings)
    }
}

/// Whether `path` is one of the paths `pattern` stands for.
fn fits(pattern: &str, path: &str) -> bool {
    let fits = |(pattern, name): (&str, &str)| match pattern.strip_prefix('*') {
        Some(ending) => name.len() > ending.len() && name.ends_with(ending),
        None => name == pattern,
    };
    pattern.split('/').count() == path.split('/').count()
        && pattern.split('/').zip(path.split('/')).all(fits)
}
