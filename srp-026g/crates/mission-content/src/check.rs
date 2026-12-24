//! Every line, value and number of a file against the closed lists.

mod misuse;
#[cfg(test)]
mod tests;

pub use misuse::{Misuse, Not, Unlike};

use crate::forms::Format;
use crate::kdl::{Node, Number, Value, plain_number};
use crate::lists::{Block, Event, Kind, Line, Need, Range, Slot, State, Times, Unit, lists};
use crate::read::Lines;
use crate::{Fault, Name};

/// Holds the `nodes` of a `block` that begins at `line` against the lists, in a file of this `format`: one
/// fault for each line at the most, in the order of the lines.
pub(crate) fn check<'a>(
    nodes: &'a [Node],
    block: &'static str,
    format: Format,
    line: u32,
) -> Result<Lines<'a>, Vec<Fault>> {
    let mut check = Check {
        format,
        faults: Vec::new(),
    };
    check.lines(nodes, block, line);
    check.faults.sort_by_key(|fault| fault.line);
    if check.faults.is_empty() {
        Ok(Lines::checked(nodes, block))
    } else {
        Err(check.faults)
    }
}

struct Check {
    format: Format,
    faults: Vec<Fault>,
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
        match (form.block, &node.block) {
            (Block::None, Some(_)) => return Err(unlike(form, Unlike::Block)),
            (Block::Must(_) | Block::Names(_), None) => return Err(unlike(form, Unlike::NoBlock)),
            (Block::May(block) | Block::Must(block), Some(nodes)) => {
                self.lines(nodes, block, node.line)
            }
            (Block::Names(_), Some(nodes)) => self.names(nodes),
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

    /// Lines that are a name each and nothing else.
    fn names(&mut self, nodes: &[Node]) {
        for node in nodes {
            if Name::new(&node.word).is_none()
                || !node.values.is_empty()
                || !node.named.is_empty()
                || node.block.is_some()
            {
                self.faults
                    .push(Fault::new(node.line, Misuse::NoSingleName));
            }
        }
    }

    /// The one event a rule names: a word alone, or a named value.
    fn event(
        &self,
        node: &Node,
        form: &'static Line,
    ) -> Result<(&'static str, &'static Event), Misuse> {
        let words = node.values.iter().filter_map(bare_event);
        let named = node.named.iter().filter_map(|(key, _)| lists().event(key));
        let events: Vec<_> = words.chain(named).collect();
        match events.as_slice() {
            [(name, event)] => {
                self.allowed(event.state, || format!("the event '{name}'"))?;
                Ok((name, event))
            }
            [(first, _), (second, _)] if [first, second].contains(&&"when") => {
                Err(Misuse::WhenForIf)
            }
            _ => Err(unlike(form, Unlike::Events(events.len()))),
        }
    }

    fn values(
        &self,
        node: &Node,
        form: &'static Line,
        event: Option<(&str, &Event)>,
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
                self.value(form.word, None, &slot.kind, value)?;
            }
        }
        if values.next().is_some() {
            Err(unlike(form, Unlike::TooMany))
        } else {
            Ok(())
        }
    }

    fn named(
        &self,
        node: &Node,
        form: &'static Line,
        event: Option<(&'static str, &'static Event)>,
    ) -> Result<(), Misuse> {
        let of_event = event.map_or(&[][..], |(_, event)| &event.named);
        for (key, value) in &node.named {
            if let Some((
                name,
                Event {
                    value: Some(kind), ..
                },
            )) = event
                && name == key
            {
                self.value(form.word, Some(name), kind, value)?;
                continue;
            }
            let slot = form
                .named
                .iter()
                .chain(of_event)
                .find(|slot| slot.name == key);
            let slot = slot.ok_or_else(|| unlike(form, Unlike::NoSuchKey(key.clone())))?;
            self.allowed(slot.state, || format!("'{} {key}='", form.word))?;
            self.value(form.word, Some(slot.name), &slot.kind, value)?;
        }
        let lacking = |slot: &&Slot| {
            slot.need == Need::One && node.named.iter().all(|(key, _)| key != slot.name)
        };
        match form.named.iter().chain(of_event).find(lacking) {
            Some(slot) => Err(unlike(form, Unlike::LacksKey(slot.name))),
            None => Ok(()),
        }
    }

    fn value(
        &self,
        word: &'static str,
        key: Option<&'static str>,
        kind: &'static Kind,
        value: &Value,
    ) -> Result<(), Misuse> {
        if let Kind::Word(list) = kind {
            let written = value.to_string();
            if let Some(word) = lists().words(list).iter().find(|word| word.word == written) {
                return self.allowed(word.state, || format!("'{written}' of {list}"));
            }
        }
        is(value, kind).map_err(|not| Misuse::Value { word, key, not })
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
fn bare_event(value: &Value) -> Option<(&'static str, &'static Event)> {
    let Value::Word(word) = value else {
        return None;
    };
    lists()
        .event(word)
        .filter(|(_, event)| event.value.is_none())
}

fn unlike(form: &'static Line, unlike: Unlike) -> Misuse {
    Misuse::Unlike {
        word: form.word,
        unlike,
        form: form.to_string(),
    }
}

/// Whether `value` is written as its kind is. Whether a name is given anywhere is not asked here.
fn is(value: &Value, kind: &'static Kind) -> Result<(), Not> {
    let written = || value.to_string();
    match (value, kind) {
        (Value::Text(text), Kind::Span) => span(text).ok_or_else(|| Not::ASpan(written())),
        (Value::Text(text), Kind::Names(kind)) => names(text, kind),
        // A fact is counted by its bare name, a reading in quotes.
        (
            Value::Text(_),
            Kind::Text | Kind::Quoted | Kind::Condition | Kind::Game(_) | Kind::Counted,
        ) => Ok(()),
        (Value::Text(_), _) => Err(Not::Bare(written())),
        (
            _,
            Kind::Text
            | Kind::Quoted
            | Kind::Condition
            | Kind::Game(_)
            | Kind::Span
            | Kind::Names(_),
        ) => Err(Not::Quoted(written())),
        (_, Kind::Word(list)) => Err(Not::OneOf {
            value: written(),
            list,
        }),
        (Value::Bool(_), Kind::Bool) => Ok(()),
        (_, Kind::Bool) => Err(Not::ABool(written())),
        (Value::Number(Number::Decimal(_)), Kind::Number(Unit::Whole, _)) => {
            Err(Not::AWholeNumber(written()))
        }
        (Value::Number(number), Kind::Number(_, range)) => within(*range, *number),
        (_, Kind::Number(Unit::Whole, _)) => Err(Not::AWholeNumber(written())),
        (_, Kind::Number(..)) => Err(Not::ANumber(written())),
        (Value::Word(word), kind) if name(word, kind) => Ok(()),
        _ => Err(Not::AName(written())),
    }
}

/// Whether `word` is a name or a word that `kind` has beside names. The other words, like `humans`, are
/// written as names are.
fn name(word: &str, kind: &Kind) -> bool {
    match kind {
        Kind::Place if word == "nearest-human" => true,
        Kind::Place => Name::new(word.strip_prefix("thing:").unwrap_or(word)).is_some(),
        _ => Name::new(word).is_some(),
    }
}

fn names(text: &str, kind: &'static Kind) -> Result<(), Not> {
    if text.trim().is_empty() {
        return Err(Not::Empty);
    }
    // The names of the game's data have letters of their own.
    let strange = |word: &&str| !matches!(kind, Kind::Game(_)) && !name(word, kind);
    match text.split_whitespace().find(strange) {
        Some(word) => Err(Not::AName(word.to_owned())),
        None => Ok(()),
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
