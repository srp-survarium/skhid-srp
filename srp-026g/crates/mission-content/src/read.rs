//! Lines that [`crate::check`] has held against the lists, read into typed values.
//!
//! A file can do nothing wrong here any more. To ask for a line or a value that the lists do not have is a
//! fault of this crate, and panics.

mod value;

pub(crate) use value::Read;

use mission::Name;

use crate::kdl::{Node, Value};
use crate::lists::{Block, Kind, Line, Need, Slot, Times, lists};

/// The lines of a file, all of them as the lists say.
#[derive(Debug)]
pub(crate) struct Checked {
    nodes: Vec<Node>,
    block: &'static str,
    /// Every value of the file, from top to bottom.
    pub values: Vec<Held>,
}

/// A value of a line, with the kind the lists give it.
#[derive(Debug)]
pub(crate) struct Held {
    pub line: u32,
    /// The name that the line around its block gives.
    pub inside: Option<Name>,
    pub kind: &'static Kind,
    pub value: Value,
}

/// The lines of a file or a block.
#[derive(Clone, Copy)]
pub(crate) struct Lines<'a> {
    nodes: &'a [Node],
    block: &'static str,
}

/// One line.
#[derive(Clone, Copy)]
pub(crate) struct Given<'a> {
    pub node: &'a Node,
    form: &'static Line,
}

impl Checked {
    /// What the lists call the lines of this file.
    pub fn block(&self) -> &'static str {
        self.block
    }

    /// For [`crate::check`] alone, when it has found `nodes` to be as the lists say for this `block`.
    pub fn new(nodes: Vec<Node>, block: &'static str, values: Vec<Held>) -> Checked {
        Checked {
            nodes,
            block,
            values,
        }
    }

    pub fn lines(&self) -> Lines<'_> {
        Lines {
            nodes: &self.nodes,
            block: self.block,
        }
    }
}

impl<'a> Lines<'a> {
    pub fn once(self, word: &str) -> Given<'a> {
        let line = self.standing(word, &[Times::Once]).next();
        line.unwrap_or_else(|| panic!("a checked block '{}' has no '{word}'", self.block))
    }

    pub fn at_most_once(self, word: &str) -> Option<Given<'a>> {
        self.standing(word, &[Times::AtMostOnce]).next()
    }

    pub fn all(self, word: &str) -> impl Iterator<Item = Given<'a>> {
        self.standing(word, &[Times::Any, Times::AtLeastOnce])
    }

    /// The lines of all these `words`, as the file orders them.
    pub fn in_order(self, words: &[&str]) -> impl Iterator<Item = Given<'a>> {
        let mut lines: Vec<Given> = words.iter().flat_map(|word| self.all(word)).collect();
        lines.sort_by_key(|line| line.node.line);
        lines.into_iter()
    }

    /// The lines of this `word`, which by the lists stand one of these `times` in the block.
    fn standing(self, word: &str, times: &[Times]) -> impl Iterator<Item = Given<'a>> {
        let fits = |form: &&Line| form.word == word && times.contains(&form.times);
        let form = lists().block(self.block).iter().find(fits);
        let form = form.unwrap_or_else(|| {
            panic!(
                "the lists have no '{word}' in '{}' that stands {times:?}",
                self.block
            )
        });
        #[cfg(test)]
        asked::note(form, None);
        self.nodes
            .iter()
            .filter(|node| node.word == form.word)
            .map(move |node| Given { node, form })
    }
}

impl<'a> Given<'a> {
    pub fn block(self) -> Lines<'a> {
        let (Block::May(block) | Block::Must(block)) = self.form.block else {
            panic!("the lists give '{}' no block of lines", self.form.word);
        };
        Lines {
            nodes: self.node.block.as_deref().unwrap_or_default(),
            block,
        }
    }

    pub fn word(self) -> &'static str {
        self.form.word
    }

    /// The names in the block of a line whose block is a list of names.
    pub fn names(self) -> Vec<Name> {
        let is_list = matches!(&self.form.block, Block::Names(kind) if Name::reads(kind));
        assert!(
            is_list,
            "the lists give '{}' no list of names",
            self.form.word
        );
        let nodes = self.node.block.as_deref().unwrap_or_default();
        let name = |node: &Node| Name::new(&node.word);
        let names: Option<Vec<Name>> = nodes.iter().map(name).collect();
        names.unwrap_or_else(|| panic!("a checked list of '{}' holds no names", self.form.word))
    }

    /// The kind the lists give the `slot`.
    pub fn kind(self, slot: &str) -> &'static Kind {
        let mut slots = self.form.values.iter().chain(&self.form.named);
        let slot_of = slots.find(|own| own.name == slot);
        let word = self.form.word;
        &slot_of
            .unwrap_or_else(|| panic!("the lists have no '{slot}' of '{word}'"))
            .kind
    }

    /// The value of a slot that is never left out.
    pub fn one<T: Read>(self, slot: &str) -> T {
        let value = self.values(slot, Need::One).pop();
        value.unwrap_or_else(|| panic!("a checked '{}' has no '{slot}'", self.form.word))
    }

    pub fn at_most_one<T: Read>(self, slot: &str) -> Option<T> {
        self.values(slot, Need::AtMostOne).pop()
    }

    /// A flag that is not raised when it is left out.
    pub fn flag(self, slot: &str) -> bool {
        self.at_most_one(slot).unwrap_or(false)
    }

    pub fn many<T: Read>(self, slot: &str) -> Vec<T> {
        self.values(slot, Need::Many)
    }

    /// The values of the `slot`, which by the lists has this `need` and a kind that a `T` is read from.
    fn values<T: Read>(self, slot: &str, need: Need) -> Vec<T> {
        #[cfg(test)]
        asked::note(self.form, Some(slot));
        let fits = |own: &Slot| own.name == slot && own.need == need && T::reads(&own.kind);
        let word = self.form.word;
        let read = |value| {
            T::read(value).unwrap_or_else(|| panic!("a checked '{slot}' of '{word}' does not read"))
        };
        if let Some(place) = self.form.values.iter().position(fits) {
            let most = if need == Need::Many { usize::MAX } else { 1 };
            return self
                .node
                .values
                .iter()
                .skip(place)
                .take(most)
                .map(read)
                .collect();
        }
        assert!(
            self.form.named.iter().any(fits),
            "the lists have no '{slot}' of '{word}' that is read like this"
        );
        self.node
            .named
            .iter()
            .filter(|(key, _)| key == slot)
            .map(|(_, value)| read(value))
            .collect()
    }
}

/// What has been asked for in this thread: a test holds it against the lists, so that no line and no value
/// of a file is left out by those who read it.
#[cfg(test)]
pub(crate) mod asked {
    use std::cell::RefCell;
    use std::collections::BTreeSet;

    use crate::lists::{Block, Line, lists};

    thread_local! {
        /// Forms by their address, with a slot or without.
        static ASKED: RefCell<BTreeSet<(usize, Option<String>)>> = const { RefCell::new(BTreeSet::new()) };
    }

    fn key(form: &'static Line, slot: Option<&str>) -> (usize, Option<String>) {
        (std::ptr::from_ref(form).addr(), slot.map(str::to_owned))
    }

    pub fn note(form: &'static Line, slot: Option<&str>) {
        ASKED.with_borrow_mut(|asked| asked.insert(key(form, slot)));
    }

    /// The lines and values of `block`, and of the blocks inside it, that nobody has asked for.
    pub fn missed(block: &'static str) -> Vec<String> {
        let asked = |form, slot| ASKED.with_borrow(|asked| asked.contains(&key(form, slot)));
        let mut missed = Vec::new();
        for form in lists().block(block) {
            if !asked(form, None) {
                missed.push(format!("{block}: {}", form.word));
                continue;
            }
            for slot in form
                .values
                .iter()
                .chain(&form.named)
                .filter(|slot| !asked(form, Some(slot.name)))
            {
                missed.push(format!("{block}: {} {}", form.word, slot.name));
            }
            if let Block::May(inner) | Block::Must(inner) = form.block {
                missed.extend(self::missed(inner));
            }
        }
        missed
    }
}
