//! Every line, value and number of a file against the closed lists, and what the lines then say.

mod misuse;

pub use misuse::{Misuse, Not, Unlike};

use crate::kdl::{Node, Number, Value};
use crate::lists::{Block, Context, Kind, Line, Need, Times};
use crate::{Fault, Metres, Name, Seconds};

type Slots = Vec<(&'static str, Vec<Is>)>;

/// The lines of a file or a block, all of them as the lists say.
pub struct Lines(Vec<Given>);

/// A line that is as the lists say.
pub struct Given {
    pub line: u32,
    /// Empty where the line has no block.
    pub block: Lines,
    form: &'static Line,
    /// The values of each slot of the form, by the slot's name.
    slots: Slots,
}

/// A value of the kind its slot wants.
pub enum Is {
    Name(Name),
    Text(String),
    Whole(i64),
    Seconds(Seconds),
    Metres(Metres),
}

/// Holds the `nodes` of a `context`, whose own line is `line`, against the lists: one fault for each line at
/// the most.
pub fn check(nodes: &[Node], context: &'static Context, line: u32) -> Result<Lines, Vec<Fault>> {
    let mut faults = Vec::new();
    let lines = lines(nodes, context, line, &mut faults);
    faults.sort_by_key(|fault| fault.line);
    if faults.is_empty() {
        Ok(lines)
    } else {
        Err(faults)
    }
}

fn lines(nodes: &[Node], context: &'static Context, line: u32, faults: &mut Vec<Fault>) -> Lines {
    let mut given = Vec::new();
    let mut all_known = true;
    for node in nodes {
        let read = match context.lines.iter().find(|form| form.word == node.word) {
            Some(form) => read(node, form, faults),
            None => {
                all_known = false;
                Err(Misuse::NotHere {
                    word: node.word.clone(),
                    context: context.name,
                })
            }
        };
        match read {
            Ok(line) => given.push(line),
            Err(misuse) => faults.push(Fault::new(node.line, misuse)),
        }
    }
    for form in context.lines {
        let standing: Vec<u32> = nodes
            .iter()
            .filter(|node| node.word == form.word)
            .map(|node| node.line)
            .collect();
        match (form.times, standing.as_slice()) {
            // Beside a line nobody knows, the missing one is most likely that line, misspelt.
            (Times::Once, []) if all_known => {
                faults.push(Fault::new(
                    line,
                    Misuse::Lacks {
                        context: context.name,
                        word: form.word,
                    },
                ));
            }
            (Times::Once | Times::AtMostOnce, [first, second, ..]) => {
                faults.push(Fault::new(
                    *second,
                    Misuse::Twice {
                        word: form.word,
                        first: *first,
                    },
                ));
            }
            _ => {}
        }
    }
    Lines(given)
}

/// The line of `node`; the faults inside its block go to `faults`.
fn read(node: &Node, form: &'static Line, faults: &mut Vec<Fault>) -> Result<Given, Misuse> {
    let block = match (&form.block, &node.block) {
        (Block::None, Some(_)) => return Err(unlike(form, Unlike::Block)),
        (Block::Must(_), None) => return Err(unlike(form, Unlike::NoBlock)),
        (Block::May(context) | Block::Must(context), Some(nodes)) => {
            lines(nodes, context, node.line, faults)
        }
        (Block::None | Block::May(_), None) => Lines(Vec::new()),
    };
    let mut slots = values(node, form)?;
    slots.extend(named(node, form)?);
    Ok(Given {
        line: node.line,
        block,
        form,
        slots,
    })
}

fn values(node: &Node, form: &'static Line) -> Result<Slots, Misuse> {
    let mut slots = Vec::new();
    let mut values = node.values.iter();
    for slot in form.values {
        let most = if slot.need == Need::Many {
            usize::MAX
        } else {
            1
        };
        let taken: Vec<&Value> = values.by_ref().take(most).collect();
        if taken.is_empty() && slot.need != Need::AtMostOne {
            return Err(unlike(form, Unlike::TooFew));
        }
        slots.push((slot.name, of_kind(form, None, slot.kind, &taken)?));
    }
    if values.next().is_some() {
        return Err(unlike(form, Unlike::TooMany));
    }
    Ok(slots)
}

fn named(node: &Node, form: &'static Line) -> Result<Slots, Misuse> {
    let known = |key: &str| form.named.iter().any(|slot| slot.name == key);
    if let Some((key, _)) = node.named.iter().find(|(key, _)| !known(key)) {
        return Err(unlike(form, Unlike::NoSuchKey(key.clone())));
    }
    let mut slots = Vec::new();
    for slot in form.named {
        let value = node
            .named
            .iter()
            .find(|(key, _)| key == slot.name)
            .map(|(_, value)| value);
        if value.is_none() && slot.need != Need::AtMostOne {
            return Err(unlike(form, Unlike::LacksKey(slot.name)));
        }
        slots.push((
            slot.name,
            of_kind(form, Some(slot.name), slot.kind, value.as_slice())?,
        ));
    }
    Ok(slots)
}

fn unlike(form: &'static Line, unlike: Unlike) -> Misuse {
    Misuse::Unlike {
        word: form.word,
        unlike,
        form: form.to_string(),
    }
}

/// The `values` of one slot; `key` is that of a named one.
fn of_kind(
    form: &'static Line,
    key: Option<&'static str>,
    kind: Kind,
    values: &[&Value],
) -> Result<Vec<Is>, Misuse> {
    let values: Result<_, Not> = values.iter().map(|value| is(value, kind)).collect();
    values.map_err(|not| Misuse::Value {
        word: form.word,
        key,
        not,
    })
}

fn is(value: &Value, kind: Kind) -> Result<Is, Not> {
    let written = || value.to_string();
    match (kind, value) {
        (Kind::Text | Kind::Quoted, Value::Text(text)) => Ok(Is::Text(text.clone())),
        (Kind::Text | Kind::Quoted, _) => Err(Not::Quoted(written())),
        (_, Value::Text(_)) => Err(Not::Bare(written())),
        (Kind::New | Kind::NameOf(_), Value::Word(word)) => Name::new(word)
            .map(Is::Name)
            .ok_or_else(|| Not::AName(written())),
        (Kind::New | Kind::NameOf(_), _) => Err(Not::AName(written())),
        (Kind::Whole { least }, Value::Number(Number::Whole(whole))) => match least {
            Some(least) if *whole < least => Err(Not::Under {
                value: written(),
                least: least as f64,
            }),
            _ => Ok(Is::Whole(*whole)),
        },
        (Kind::Whole { .. }, _) => Err(Not::AWholeNumber(written())),
        (Kind::Seconds { least }, Value::Number(number)) => {
            at_least(least, *number).map(|seconds| Is::Seconds(Seconds(seconds)))
        }
        (Kind::Metres { least }, Value::Number(number)) => {
            at_least(least, *number).map(|metres| Is::Metres(Metres(metres)))
        }
        (Kind::Seconds { .. } | Kind::Metres { .. }, _) => Err(Not::ANumber(written())),
    }
}

fn at_least(least: f64, number: Number) -> Result<f64, Not> {
    if number.get() < least {
        Err(Not::Under {
            value: Value::Number(number).to_string(),
            least,
        })
    } else {
        Ok(number.get())
    }
}

impl Lines {
    /// The line that stands once.
    pub fn once(&self, word: &str) -> &Given {
        self.at_most_once(word)
            .unwrap_or_else(|| panic!("the lists do not ask for a line '{word}'"))
    }

    pub fn at_most_once(&self, word: &str) -> Option<&Given> {
        self.all(word).next()
    }

    pub fn all(&self, word: &str) -> impl Iterator<Item = &Given> {
        self.0.iter().filter(move |line| line.form.word == word)
    }
}

impl Given {
    /// The value of a slot that is never left out.
    pub fn one<T: Read>(&self, slot: &str) -> T {
        self.at_most_one(slot)
            .unwrap_or_else(|| panic!("the lists let '{}' go without '{slot}'", self.form.word))
    }

    pub fn at_most_one<T: Read>(&self, slot: &str) -> Option<T> {
        self.all(slot).pop()
    }

    pub fn all<T: Read>(&self, slot: &str) -> Vec<T> {
        let word = self.form.word;
        let values = self
            .slots
            .iter()
            .find(|(name, _)| *name == slot)
            .map(|(_, values)| values);
        let values = values.unwrap_or_else(|| panic!("the lists give '{word}' no '{slot}'"));
        let read = |value| {
            T::read(value)
                .unwrap_or_else(|| panic!("the lists give '{slot}' of '{word}' another kind"))
        };
        values.iter().map(read).collect()
    }
}

/// A type that a value of the lists is read as.
pub trait Read: Sized {
    /// None for a value of another kind.
    fn read(value: &Is) -> Option<Self>;
}

impl Read for Name {
    fn read(value: &Is) -> Option<Name> {
        if let Is::Name(name) = value {
            Some(name.clone())
        } else {
            None
        }
    }
}

impl Read for String {
    fn read(value: &Is) -> Option<String> {
        if let Is::Text(text) = value {
            Some(text.clone())
        } else {
            None
        }
    }
}

impl Read for i64 {
    fn read(value: &Is) -> Option<i64> {
        if let Is::Whole(whole) = value {
            Some(*whole)
        } else {
            None
        }
    }
}

impl Read for Seconds {
    fn read(value: &Is) -> Option<Seconds> {
        if let Is::Seconds(seconds) = value {
            Some(*seconds)
        } else {
            None
        }
    }
}

impl Read for Metres {
    fn read(value: &Is) -> Option<Metres> {
        if let Is::Metres(metres) = value {
            Some(*metres)
        } else {
            None
        }
    }
}
