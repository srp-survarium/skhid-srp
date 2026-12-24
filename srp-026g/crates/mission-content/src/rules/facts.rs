//! A fact is set by some step and asked somewhere, and every step can do what it says.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use mission::{Fact, Name};

use super::{Breach, conditions, shown_texts};
use crate::files::{File, FileFault, Sources};
use crate::forms::StepKind;
use crate::kdl::Value;
use crate::lists::Kind;
use crate::shown_text::Number;

/// A fact that the story has no use for as it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FactMisuse {
    /// A step gives it a value that it cannot have.
    SetOutside {
        fact: Fact,
        value: i64,
    },
    /// A step moves it by nothing, or by more than its whole range.
    AddsInVain {
        fact: Fact,
        by: i64,
    },
    /// It is asked at this place, and keeps its first value for ever.
    NeverSet {
        fact: Fact,
        asked: String,
    },
    NeverAsked(Fact),
}

/// A step that changes a fact.
struct Change<'a> {
    file: &'a File,
    line: u32,
    fact: &'a Fact,
    does: Does,
}

enum Does {
    Set(i64),
    Add(i64),
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let changes = changes(sources);
    let in_vain = changes.iter().filter_map(|change| {
        let misuse = change.misuse()?;
        Some(change.file.fault(change.line, Breach::Fact(misuse)))
    });
    let changed: BTreeSet<_> = changes.iter().map(|change| &change.fact.name).collect();
    let asked = asked(sources);
    let head = sources.head_file();
    let facts = head.checked.lines().once("mission").block().all("fact");
    let unused = facts.zip(&sources.head().facts).filter_map(|(line, fact)| {
        let misuse = match asked.get(fact.name.as_str()) {
            None => FactMisuse::NeverAsked(fact.clone()),
            Some(asked) if !changed.contains(&fact.name) => FactMisuse::NeverSet {
                fact: fact.clone(),
                asked: asked.clone(),
            },
            Some(_) => return None,
        };
        Some(head.fault(line.node.line, Breach::Fact(misuse)))
    });
    in_vain.chain(unused).collect()
}

fn changes(sources: &Sources) -> Vec<Change<'_>> {
    let mut changes = Vec::new();
    for file in sources.own_files() {
        for line in file.checked.lines().deep() {
            let does = match line.step() {
                Some(StepKind::Set) => Does::Set(line.one("value")),
                Some(StepKind::Add) => Does::Add(line.one("n")),
                _ => continue,
            };
            let name: Name = line.one("f");
            let mut facts = sources.head().facts.iter();
            let fact = facts.find(|fact| fact.name == name);
            changes.push(Change {
                file,
                line: line.node.line,
                fact: fact.unwrap_or_else(|| panic!("the fact '{name}' was looked up and is gone")),
                does,
            });
        }
    }
    changes
}

/// The words that conditions, counts and lines for players ask for, with the first place of each; a fact is
/// one of them if anything asks for it.
fn asked(sources: &Sources) -> BTreeMap<String, String> {
    let mut asked = BTreeMap::new();
    for file in sources.own_files() {
        let mut ask = |word: &str, line: u32| {
            let first = asked.entry(word.to_owned());
            first.or_insert_with(|| format!("{}:{line}", file.path));
        };
        for (line, _, written) in conditions(file) {
            written.words().into_iter().for_each(|word| ask(word, line));
        }
        for (line, text) in shown_texts(file) {
            for number in text.numbers() {
                if let Number::Now(name) = number {
                    ask(name.as_str(), line);
                }
            }
        }
        for held in &file.checked.values {
            if let (Kind::Counted, Value::Word(fact)) = (held.kind, &held.value) {
                ask(fact, held.line);
            }
        }
    }
    asked
}

impl Change<'_> {
    fn misuse(&self) -> Option<FactMisuse> {
        let fact = self.fact;
        match self.does {
            Does::Set(value) if !(fact.min..=fact.max).contains(&value) => {
                Some(FactMisuse::SetOutside {
                    fact: fact.clone(),
                    value,
                })
            }
            Does::Add(by) if by == 0 || by.unsigned_abs() > fact.max.abs_diff(fact.min) => {
                Some(FactMisuse::AddsInVain {
                    fact: fact.clone(),
                    by,
                })
            }
            Does::Set(_) | Does::Add(_) => None,
        }
    }
}

impl fmt::Display for FactMisuse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FactMisuse::SetOutside {
                fact: Fact { name, min, max, .. },
                value,
            } => write!(
                f,
                "'{name}' cannot become {value}: its range is {min} to {max}"
            ),
            FactMisuse::AddsInVain {
                fact: Fact { name, min, max, .. },
                by,
            } => write!(
                f,
                "'{name}' cannot change by {by}: its range is {min} to {max}"
            ),
            FactMisuse::NeverSet {
                fact: Fact { name, start, .. },
                asked,
            } => write!(
                f,
                "no step ever sets the fact '{name}', which is asked at {asked}: it stays {start}"
            ),
            FactMisuse::NeverAsked(Fact { name, .. }) => {
                write!(f, "nothing ever asks the fact '{name}'")
            }
        }
    }
}
