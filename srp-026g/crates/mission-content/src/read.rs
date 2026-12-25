//! Lines that [`crate::check`] has held against the lists, read into typed values.
//!
//! A file can do nothing wrong here any more. To ask for a line or a value that the lists do not have is a
//! fault of this crate, and panics.

#[cfg(test)]
mod tests;
mod value;

pub(crate) use value::{Mention, Read};

use mission::Name;

use crate::forms::StepKind;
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
    /// The word of its line.
    pub word: &'static str,
    /// Its name there; None: it has none.
    pub key: Option<&'static str>,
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
    #[cfg(test)]
    pub fn of(nodes: &'a [Node], block: &'static str) -> Lines<'a> {
        Lines { nodes, block }
    }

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

    /// All lines but those of these `words`, as the file orders them.
    pub fn without(self, words: &[&str]) -> impl Iterator<Item = Given<'a>> {
        self.every().filter(move |line| !words.contains(&line.word()))
    }

    /// All lines, as the file orders them.
    pub fn every(self) -> impl Iterator<Item = Given<'a>> {
        let forms = lists().block(self.block);
        self.nodes.iter().map(move |node| {
            let form = forms.iter().find(|form| form.word == node.word);
            let form = form.unwrap_or_else(|| panic!("a checked block has '{}'", node.word));
            #[cfg(test)]
            asked::note(form, None);
            Given { node, form }
        })
    }

    /// All lines, and those in their blocks.
    pub fn deep(self) -> Vec<Given<'a>> {
        let mut deep = Vec::new();
        for line in self.every() {
            deep.push(line);
            deep.extend(line.inner().into_iter().flat_map(Lines::deep));
        }
        deep
    }

    /// The lines of all these `words`, as the file orders them.
    pub fn in_order(self, words: &[&str]) -> impl Iterator<Item = Given<'a>> {
        let mut lines: Vec<Given> = words.iter().flat_map(|word| self.any(word)).collect();
        lines.sort_by_key(|line| line.node.line);
        lines.into_iter()
    }

    /// Leaves out the lines of all these `words`, and gives those that are there.
    pub fn pass(self, words: &[&str]) -> impl Iterator<Item = Given<'a>> {
        #[cfg(test)]
        for form in lists().block(self.block) {
            if words.contains(&form.word) {
                asked::pass(form);
            }
        }
        self.in_order(words)
    }

    /// The lines of this `word`, however often they may stand.
    pub fn any(self, word: &str) -> impl Iterator<Item = Given<'a>> {
        let times = [
            Times::Once,
            Times::AtMostOnce,
            Times::AtLeastOnce,
            Times::Any,
        ];
        self.standing(word, &times)
    }

    /// The lines of this `word`, which by the lists stand one of these `times` in the block.
    fn standing(self, word: &str, times: &[Times]) -> impl Iterator<Item = Given<'a>> + use<'a> {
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

    /// The event a rule names, as if it were a line of its own.
    pub fn event(self) -> Given<'a> {
        assert!(self.form.on_event, "'{}' names no event", self.form.word);
        let words = self.node.values.iter().filter_map(|value| match value {
            Value::Word(word) => Some(word),
            _ => None,
        });
        let keys = self.node.named.iter().map(|(key, _)| key);
        let event = words.chain(keys).find_map(|word| lists().event(word));
        let event = event.unwrap_or_else(|| panic!("a checked '{}' has an event", self.form.word));
        #[cfg(test)]
        asked::note(&event.line, None);
        Given {
            node: self.node,
            form: &event.line,
        }
    }

    /// The lines in the block of the line; None: it is one that opens no block of lines.
    pub fn inner(self) -> Option<Lines<'a>> {
        match self.form.block {
            Block::May(_) | Block::Must(_) => Some(self.block()),
            Block::None | Block::Names(_) => None,
        }
    }

    /// What the line does if it is a step.
    pub fn step(self) -> Option<StepKind> {
        let is_step = lists().block("steps").iter().any(|step| step.is_same_line(self.form));
        StepKind::of(self.form.word).filter(|_| is_step)
    }

    /// Leaves out what else there is in the line: it is told as a whole.
    pub fn pass(self) {
        #[cfg(test)]
        asked::pass(self.form);
    }

    /// Whether the lists give this named value to the line itself, and not to its event.
    pub fn is_own(self, slot: &str) -> bool {
        self.form.named.iter().any(|own| own.name == slot)
    }

    /// Whether this named value is given.
    pub fn has(self, slot: &str) -> bool {
        #[cfg(test)]
        asked::note(self.form, Some(slot));
        self.kind(slot);
        self.node.named.iter().any(|(key, _)| key == slot)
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

    /// In place of a slot: nobody will ask for the values of this line.
    const PASSED: &str = "";

    pub fn pass(form: &'static Line) {
        note(form, None);
        note(form, Some(PASSED));
    }

    pub fn note(form: &'static Line, slot: Option<&str>) {
        ASKED.with_borrow_mut(|asked| asked.insert(key(form, slot)));
    }

    /// The lines and values of `block`, of the blocks inside it and of the events, that nobody has asked for
    /// and nobody has passed. What stands inside such a line, or inside one that was passed, is not told.
    pub fn missed(block: &'static str) -> Vec<String> {
        let mut missed = Vec::new();
        let mut blocks = vec![block];
        let mut events = false;
        let mut place = 0;
        while let Some(block) = blocks.get(place).copied() {
            place += 1;
            for form in lists().block(block) {
                if missed_of(block, form, &mut missed) {
                    events |= form.on_event;
                    if let Block::May(inner) | Block::Must(inner) = form.block
                        && !blocks.contains(&inner)
                    {
                        blocks.push(inner);
                    }
                }
            }
        }
        if events {
            for event in lists().events() {
                missed_of("event", &event.line, &mut missed);
            }
        }
        missed
    }

    /// Whether somebody reads the line `form`. If nobody does, or for a value of it that nobody has asked for,
    /// a word in `missed`.
    fn missed_of(home: &str, form: &'static Line, missed: &mut Vec<String>) -> bool {
        let asked = |slot| ASKED.with_borrow(|asked| asked.contains(&key(form, slot)));
        if !asked(None) {
            missed.push(format!("{home}: {}", form.word));
            return false;
        }
        if asked(Some(PASSED)) {
            return false;
        }
        let slots = form.values.iter().chain(&form.named);
        for slot in slots.filter(|slot| !asked(Some(slot.name))) {
            missed.push(format!("{home}: {} {}", form.word, slot.name));
        }
        true
    }
}
