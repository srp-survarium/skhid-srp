//! Every line, value and number of a file against the closed lists.

mod misuse;
#[cfg(test)]
mod tests;

pub(crate) use misuse::{Misuse, Not, Unlike};

use std::mem;

use mission::{Name, Text};

use crate::Fault;
use crate::condition::{Asked, Written};
use crate::forms::Format;
use crate::kdl::{Node, Number, Value, plain_number};
use crate::lists::{
    Block, Event, Kind, Line, Need, Range, Slot, State, THING, Thing, Times, Unit, lists,
};
use crate::read::{Checked, Held};
use crate::shown_text::letters;

/// Holds the lines of a file of this `format` against the lists; `block` is what the lists call them. One
/// fault for each line at the most, in the order of the lines.
pub(crate) fn check(
    nodes: Vec<Node>,
    block: &'static str,
    format: Format,
) -> Result<Checked, Vec<Fault>> {
    let mut check = Check {
        format,
        faults: Vec::new(),
        values: Vec::new(),
        inside: None,
    };
    check.lines(&nodes, block, 1);
    check.faults.sort_by_key(|fault| fault.line);
    if check.faults.is_empty() {
        // A block is looked at before the line that opens it.
        check.values.sort_by_key(|held| held.line);
        Ok(Checked::new(nodes, block, check.values))
    } else {
        Err(check.faults)
    }
}

struct Check {
    format: Format,
    faults: Vec<Fault>,
    values: Vec<Held>,
    /// The name that the line around the block gives.
    inside: Option<Name>,
}

impl Check {
    fn lines(&mut self, nodes: &[Node], block: &'static str, line: u32) {
        let forms = lists().block(block);
        let mut all_known = true;
        for node in nodes {
            let checked = match forms.iter().find(|form| form.word == node.word) {
                Some(form) => self.line(node, form),
                None => {
                    all_known = false;
                    Err(Misuse::NotHere {
                        word: node.word.clone(),
                        block,
                    })
                }
            };
            self.faults
                .extend(checked.err().map(|misuse| Fault::new(node.line, misuse)));
        }
        for form in forms {
            let mut standing = nodes.iter().filter(|node| node.word == form.word);
            match (form.times, standing.next(), standing.next()) {
                // Beside a line nobody knows, the missing one is most likely that line, misspelt.
                (Times::Once | Times::AtLeastOnce, None, _) if all_known => {
                    self.faults.push(Fault::new(
                        line,
                        Misuse::Lacks {
                            block,
                            word: form.word,
                        },
                    ));
                }
                (Times::Once | Times::AtMostOnce, Some(first), Some(second)) => {
                    let twice = Misuse::Twice {
                        word: form.word,
                        first: first.line,
                    };
                    self.faults.push(Fault::new(second.line, twice));
                }
                _ => {}
            }
        }
    }

    /// The faults inside the line's block are kept; that of the line itself is given back.
    fn line(&mut self, node: &Node, form: &'static Line) -> Result<(), Misuse> {
        self.allowed(form.state, || format!("the line '{}'", form.word))?;
        match (&form.block, &node.block) {
            (Block::None, Some(_)) => return Err(unlike(form, Unlike::Block)),
            (Block::Must(_) | Block::Names(_), None) => return Err(unlike(form, Unlike::NoBlock)),
            (Block::May(block) | Block::Must(block), Some(nodes)) => {
                let outer = mem::replace(&mut self.inside, given_name(node, form));
                self.lines(nodes, block, node.line);
                self.inside = outer;
            }
            (Block::Names(kind), Some(nodes)) => self.names(nodes, form.word, kind),
            (Block::None | Block::May(_), None) => {}
        }
        let event = if form.on_event {
            Some(self.event(node, form)?)
        } else {
            None
        };
        self.values(node, form, event)?;
        self.named(node, form, event)
    }

    /// Lines that are a name each and nothing else, in the block of a line `word`.
    fn names(&mut self, nodes: &[Node], word: &'static str, kind: &'static Kind) {
        for node in nodes {
            let alone = node.values.is_empty() && node.named.is_empty() && node.block.is_none();
            if alone && Name::new(&node.word).is_some() {
                let name = Value::Word(node.word.clone());
                self.keep(node.line, word, None, kind, name);
            } else {
                self.faults
                    .push(Fault::new(node.line, Misuse::NoSingleName));
            }
        }
    }

    /// The one event a rule names: a word alone, or a named value.
    fn event(&self, node: &Node, form: &'static Line) -> Result<&'static Line, Misuse> {
        let words = node.values.iter().filter_map(bare_event);
        let named = node.named.iter().filter_map(|(key, _)| lists().event(key));
        let events: Vec<_> = words.chain(named).collect();
        match events.as_slice() {
            [event] => {
                let line = &event.line;
                self.allowed(line.state, || format!("the event '{}'", line.word))?;
                Ok(line)
            }
            [first, second] if [first.line.word, second.line.word].contains(&"when") => {
                Err(Misuse::WhenForIf)
            }
            _ => Err(unlike(form, Unlike::Events(events.len()))),
        }
    }

    fn values(
        &mut self,
        node: &Node,
        form: &'static Line,
        event: Option<&'static Line>,
    ) -> Result<(), Misuse> {
        let is_event = |value: &&Value| event.is_some() && bare_event(value).is_some();
        let mut values = node.values.iter().filter(|value| !is_event(value));
        for slot in &form.values {
            let most = if slot.need == Need::Many {
                usize::MAX
            } else {
                1
            };
            let mut taken = values.by_ref().take(most).peekable();
            if taken.peek().is_none() && slot.need != Need::AtMostOne {
                return Err(unlike(form, Unlike::TooFew));
            }
            for value in taken {
                self.value(node.line, form.word, None, &slot.kind, value)?;
            }
        }
        if values.next().is_some() {
            Err(unlike(form, Unlike::TooMany))
        } else {
            Ok(())
        }
    }

    fn named(
        &mut self,
        node: &Node,
        form: &'static Line,
        event: Option<&'static Line>,
    ) -> Result<(), Misuse> {
        let of_event = event.map_or(&[][..], |event| &event.named);
        for (key, value) in &node.named {
            let slot = form
                .named
                .iter()
                .chain(of_event)
                .find(|slot| slot.name == key);
            let slot = slot.ok_or_else(|| {
                gone(form.word, key).unwrap_or_else(|| unlike(form, Unlike::NoSuchKey(key.clone())))
            })?;
            self.allowed(slot.state, || format!("'{} {key}='", form.word))?;
            self.value(node.line, form.word, Some(slot.name), &slot.kind, value)?;
        }
        let lacking = |slot: &&Slot| {
            slot.need == Need::One && node.named.iter().all(|(key, _)| key != slot.name)
        };
        match form.named.iter().chain(of_event).find(lacking) {
            Some(slot) => Err(unlike(form, Unlike::LacksKey(slot.name))),
            None => Ok(()),
        }
    }

    /// Keeps a value that is of its kind.
    fn value(
        &mut self,
        line: u32,
        word: &'static str,
        key: Option<&'static str>,
        kind: &'static Kind,
        value: &Value,
    ) -> Result<(), Misuse> {
        is(value, kind).map_err(|not| Misuse::Value { word, key, not })?;
        if let Kind::Word(list) = kind {
            let written = value.to_string();
            let word = lists().words(list).iter().find(|word| word.word == written);
            word.map_or(Ok(()), |word| {
                self.allowed(word.state, || format!("'{written}' of {list}"))
            })?;
        }
        self.keep(line, word, key, kind, value.clone());
        Ok(())
    }

    fn keep(
        &mut self,
        line: u32,
        word: &'static str,
        key: Option<&'static str>,
        kind: &'static Kind,
        value: Value,
    ) {
        self.values.push(Held {
            line,
            inside: self.inside.clone(),
            word,
            key,
            kind,
            value,
        });
    }

    /// A file of format 1 uses built forms only.
    fn allowed(&self, state: State, form: impl Fn() -> String) -> Result<(), Misuse> {
        match (state, self.format) {
            (State::Proposed { later }, Format::One) => Err(Misuse::Proposed {
                form: form(),
                later,
            }),
            (State::Built, _) | (_, Format::Proposed) => Ok(()),
        }
    }
}

/// The event that `value` names, if it is one that is written as a word alone.
fn bare_event(value: &Value) -> Option<&'static Event> {
    let Value::Word(word) = value else {
        return None;
    };
    lists().event(word).filter(|event| event.is_bare())
}

/// Keys that lines of the language had and have no longer: the lines, the key, and what to write now.
const GONE: &[(&[&str], &str, &str)] = &[(
    &["topic", "job"],
    "closed",
    "a question that cannot be asked yet is not shown. Take closed=\"...\" out: if= alone says when it appears",
)];

fn gone(word: &'static str, key: &str) -> Option<Misuse> {
    let of_line = |(words, gone, _): &&(&[&str], &str, &str)| words.contains(&word) && *gone == key;
    let &(_, key, instead) = GONE.iter().find(of_line)?;
    Some(Misuse::Gone { word, key, instead })
}

fn unlike(form: &'static Line, unlike: Unlike) -> Misuse {
    Misuse::Unlike {
        word: form.word,
        unlike,
        form: form.to_string(),
    }
}

/// The name that a line gives, as a variant's line does.
fn given_name(node: &Node, form: &Line) -> Option<Name> {
    let gives = |slot: &Slot| matches!(slot.kind, Kind::New(_));
    let place = form.values.iter().position(gives)?;
    match node.values.get(place)? {
        Value::Word(word) => Name::new(word),
        _ => None,
    }
}

/// Whether `value` is written as its kind is. Whether a name is given anywhere is not asked here.
fn is(value: &Value, kind: &'static Kind) -> Result<(), Not> {
    let written = || value.to_string();
    match (value, kind) {
        (Value::Text(text), Kind::Span) => span(text).ok_or_else(|| Not::ASpan(written())),
        (Value::Text(text), Kind::Names(kind)) => names(text, kind),
        // One route stands without quotes where several may be named: so every patrol was written before.
        (Value::Word(_), Kind::Names(kind)) if kind.things() == [Thing("route")] => is(value, kind),
        (Value::Text(text), Kind::Condition) => {
            Written::read(text).map(drop).map_err(Not::ACondition)
        }
        // A fact is counted by its bare name, a reading in quotes.
        (Value::Text(text), Kind::Counted) => {
            Asked::counted(text).map(drop).map_err(Not::ACondition)
        }
        (Value::Text(text), Kind::Text { most }) => shown_text(text, *most),
        (Value::Text(_), Kind::Quoted | Kind::Game(_)) => Ok(()),
        (Value::Text(_), _) => Err(Not::Bare(written())),
        (_, kind) if kind.is_quoted() => Err(Not::Quoted(written())),
        (_, Kind::Word(list))
            if lists()
                .words(list)
                .iter()
                .any(|word| word.word == written()) =>
        {
            Ok(())
        }
        (_, Kind::Word(list)) => Err(Not::OneOf {
            value: written(),
            list,
        }),
        (Value::Bool(_), Kind::Bool) => Ok(()),
        (_, Kind::Bool) => Err(Not::ABool(written())),
        (Value::Word(word), Kind::Flag) if word == "x" => Ok(()),
        (_, Kind::Flag) => Err(Not::AFlag(written())),
        (Value::Number(Number::Decimal(_)), Kind::Number(Unit::Whole, _)) => {
            Err(Not::AWholeNumber(written()))
        }
        (Value::Number(number), Kind::Number(_, range)) => within(*range, *number),
        (_, Kind::Number(Unit::Whole, _)) => Err(Not::AWholeNumber(written())),
        (_, Kind::Number(..)) => Err(Not::ANumber(written())),
        (Value::Word(word), kind) if fits_name(word, kind) => Ok(()),
        _ => Err(Not::AName(written())),
    }
}

/// Whether `word` is a name or a word that `kind` has beside names.
pub(crate) fn fits_name(word: &str, kind: &Kind) -> bool {
    let bare = if *kind == Kind::Place {
        word.strip_prefix(THING).unwrap_or(word)
    } else {
        word
    };
    kind.words().contains(&word) || Name::new(bare).is_some()
}

fn names(text: &str, kind: &'static Kind) -> Result<(), Not> {
    if text.trim().is_empty() {
        return Err(Not::Empty);
    }
    if let Kind::Word(_) = kind {
        let mut words = text.split_whitespace();
        return words.try_for_each(|word| is(&Value::Word(word.to_owned()), kind));
    }
    // The names of the game's data have letters of their own.
    let strange = |word: &&str| !matches!(kind, Kind::Game(_)) && !fits_name(word, kind);
    match text.split_whitespace().find(strange) {
        Some(word) => Err(Not::AName(word.to_owned())),
        None => Ok(()),
    }
}

fn shown_text(written: &str, most: Option<usize>) -> Result<(), Not> {
    let letters = letters(&Text::read(written).map_err(Not::AShownText)?);
    match most {
        Some(most) if letters > most => Err(Not::TooLong { letters, most }),
        _ => Ok(()),
    }
}

/// `low high`
fn span(text: &str) -> Option<()> {
    let numbers: Vec<Number> = text
        .split_whitespace()
        .map(plain_number)
        .collect::<Option<_>>()?;
    matches!(numbers.as_slice(), [low, high] if low.get() <= high.get()).then_some(())
}

fn within(range: Range, number: Number) -> Result<(), Not> {
    let value = || Value::Number(number).to_string();
    match range {
        Range {
            least: Some(least), ..
        } if number.get() < least => Err(Not::Under {
            value: value(),
            least,
        }),
        Range {
            most: Some(most), ..
        } if number.get() > most => Err(Not::Over {
            value: value(),
            most,
        }),
        _ => Ok(()),
    }
}
