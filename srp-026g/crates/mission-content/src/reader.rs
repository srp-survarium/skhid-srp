use mission::condition::{Condition, Quantity};

use crate::condition::{Asked, Written, condition, counted};
use crate::lists::Kind;
use crate::names::{Seen, Stands};
use crate::read::{Given, Lines, Mention};
use crate::{Fault, Unfit};

/// Reads the lines of one file when every name in them is known to be given, and gathers what is wrong.
///
/// What the language has and a compiled mission has no place for yet is asked for as `not_yet`: it is never
/// left out in silence.
pub(crate) struct Reader<'a> {
    names: Seen<'a>,
    faults: Vec<Fault>,
    /// The steps that are read are those of a short scene's shot.
    in_shot: bool,
}

impl<'a> Reader<'a> {
    pub fn new(names: Seen<'a>) -> Reader<'a> {
        Reader {
            names,
            faults: Vec::new(),
            in_shot: false,
        }
    }

    /// Reads with `read` what stands in a short scene's shot.
    pub fn in_shot<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        let was = std::mem::replace(&mut self.in_shot, true);
        let value = read(self);
        self.in_shot = was;
        value
    }

    pub fn is_in_shot(&self) -> bool {
        self.in_shot
    }

    /// What the word in a slot that is never left out stands for.
    pub fn one<T: Stands>(&self, line: Given, slot: &str) -> T {
        self.stands(line, slot, line.one(slot))
    }

    pub fn at_most_one<T: Stands>(&self, line: Given, slot: &str) -> Option<T> {
        let mention = line.at_most_one(slot);
        mention.map(|mention| self.stands(line, slot, mention))
    }

    /// What each word stands for in a slot that holds several.
    pub fn several<T: Stands>(&self, line: Given, slot: &str) -> Vec<T> {
        let Kind::Names(kind) = line.kind(slot) else {
            panic!("'{slot}' of '{}' holds one name", line.word());
        };
        let mentions: Option<Vec<Mention>> = line.at_most_one(slot);
        let mentions = mentions.into_iter().flatten();
        mentions
            .map(|Mention(word)| self.read(kind, &word))
            .collect()
    }

    fn stands<T: Stands>(&self, line: Given, slot: &str, Mention(word): Mention) -> T {
        self.read(line.kind(slot), &word)
    }

    fn read<T: Stands>(&self, kind: &Kind, word: &str) -> T {
        let stands = self.names.read(kind, word);
        stands.unwrap_or_else(|why| panic!("a name that was looked up: {why}"))
    }

    pub fn condition(&self, written: &Written) -> Condition {
        let condition = condition(written, self.names);
        condition.unwrap_or_else(|why| panic!("a condition that was looked at: {why}"))
    }

    /// What a reading that is counted asks.
    pub fn counted(&self, reading: &str) -> Quantity {
        let quantity = counted(&Asked::checked(reading), self.names);
        quantity.unwrap_or_else(|why| panic!("a reading that was looked at: {why}"))
    }

    pub fn fault(&mut self, fault: Fault) {
        self.faults.push(fault);
    }

    /// A line of a kind that is not compiled yet.
    pub fn not_yet(&mut self, line: Given) {
        line.pass();
        let form = Unfit::NotYet(line.word().to_owned());
        self.fault(Fault::new(line.node.line, form));
    }

    /// Kinds of line that are not compiled yet, if they stand here.
    pub fn not_yet_lines(&mut self, lines: Lines, words: &[&str]) {
        for line in lines.pass(words) {
            self.not_yet(line);
        }
    }

    /// Named values that are not compiled yet, if the line has them.
    pub fn not_yet_values(&mut self, line: Given, slots: &[&str]) {
        for slot in slots.iter().filter(|slot| line.has(slot)) {
            let form = Unfit::NotYet(format!("{} {slot}=", line.word()));
            self.fault(Fault::new(line.node.line, form));
        }
    }

    pub fn finish(self) -> Vec<Fault> {
        self.faults
    }
}
