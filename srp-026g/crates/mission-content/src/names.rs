//! The names of a mission. Each is given once for its kind, in the mission, its map and the shared files
//! together. By the lists each kind is given in one of the three, and no file asks for a kind of a narrower
//! one, so a name can neither hide another nor be out of sight.

mod naming;
#[cfg(test)]
mod tests;

pub use naming::Naming;

use std::collections::{BTreeMap, BTreeSet};

use crate::Name;
use crate::files::{File, FileFault, Layer};
use crate::kdl::Value;
use crate::lists::{Kind, THING, Thing, lists};
use crate::mission::Mission;
use crate::read::Held;

/// Where a name is given.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Place {
    file: String,
    line: u32,
}

pub(crate) struct Names {
    given: BTreeMap<(Thing, Name), Place>,
    /// The things an alias stands for, one for each option that gives it.
    aliases: BTreeMap<Name, Vec<Name>>,
}

/// The names of the game's own data, by their kind: sounds, models, clips.
pub trait GameNames {
    fn has(&self, kind: &str, name: &str) -> bool;
}

const ALIAS: Thing = Thing("alias");
const ANSWER: Thing = Thing("answer");
const FACT: Thing = Thing("fact");
const GROUP: Thing = Thing("group");
const OPTION: Thing = Thing("option");
const SIDE: Thing = Thing("side");
/// A clock is named by every line that starts it, and ends with its stage.
const TIMER: Thing = Thing("timer");

impl Names {
    /// The names that `files` give; `mission` has the aliases.
    pub fn of(files: &[File], mission: &Mission) -> Result<Names, Vec<FileFault>> {
        let mut names = Names {
            given: BTreeMap::new(),
            aliases: BTreeMap::new(),
        };
        let mut faults = Vec::new();
        let mut told = BTreeSet::new();
        for file in files {
            for (line, thing, name) in file.checked.values.iter().filter_map(given) {
                if let Err(naming) = names.give(file, line, thing, name) {
                    faults.push(file.fault(line, naming));
                }
            }
        }
        for file in files {
            for (line, thing, name) in file.checked.values.iter().filter_map(given) {
                // Every option of a variant gives the same alias: one fault, one message.
                let naming = names
                    .confused(thing, &name)
                    .filter(|_| told.insert((thing, name)));
                if let Some(naming) = naming {
                    faults.push(file.fault(line, naming));
                }
            }
        }
        for alias in mission
            .variants
            .iter()
            .flat_map(|variant| &variant.options)
            .flat_map(|option| &option.aliases)
        {
            names
                .aliases
                .entry(alias.name.clone())
                .or_default()
                .push(alias.names.clone());
        }
        if faults.is_empty() {
            Ok(names)
        } else {
            Err(faults)
        }
    }

    fn give(&mut self, file: &File, line: u32, thing: Thing, name: Name) -> Result<(), Naming> {
        if reserved(thing, &name) {
            return Err(Naming::Reserved { thing, name });
        }
        if thing == ALIAS {
            return Ok(());
        }
        match self.given.get(&(thing, name.clone())) {
            Some(first) if thing != TIMER => Err(Naming::Twice {
                thing,
                name,
                first: first.to_string(),
            }),
            _ => {
                self.given.insert(
                    (thing, name),
                    Place {
                        file: file.path.clone(),
                        line,
                    },
                );
                Ok(())
            }
        }
    }

    /// What else a name given to `thing` could be taken for.
    fn confused(&self, thing: Thing, name: &Name) -> Option<Naming> {
        let given = |other: Thing| {
            self.given
                .get(&(other, name.clone()))
                .map(|place| (other, place.to_string()))
        };
        let taken = match thing {
            FACT if compared(name) => return Some(Naming::FactLikeAWord(name.clone())),
            FACT => given(OPTION).or_else(|| given(ANSWER)),
            SIDE => given(GROUP),
            ALIAS => self
                .given
                .iter()
                .find(|((_, other), _)| other == name)
                .map(|((thing, _), place)| (*thing, place.to_string())),
            _ => None,
        };
        taken.map(|(other, place)| Naming::Confused {
            thing,
            name: name.clone(),
            other,
            place,
        })
    }

    /// The names that the lines of `files` ask for and nothing gives.
    pub fn missing(&self, files: &[File], game: &dyn GameNames) -> Vec<FileFault> {
        let mut faults = Vec::new();
        for file in files {
            for held in &file.checked.values {
                let asked = self.ask(file.layer, held.kind, &held.value, game);
                faults.extend(asked.err().map(|naming| file.fault(held.line, naming)));
            }
        }
        faults
    }

    fn ask(
        &self,
        from: Layer,
        kind: &Kind,
        value: &Value,
        game: &dyn GameNames,
    ) -> Result<(), Naming> {
        match (kind, value) {
            (Kind::Names(kind), Value::Text(text)) => text
                .split_whitespace()
                .try_for_each(|word| self.ask_word(from, kind, word, game)),
            (_, Value::Word(word) | Value::Text(word)) => self.ask_word(from, kind, word, game),
            _ => Ok(()),
        }
    }

    fn ask_word(
        &self,
        from: Layer,
        kind: &Kind,
        word: &str,
        game: &dyn GameNames,
    ) -> Result<(), Naming> {
        if let Kind::Game(data) = kind {
            let known = game.has(data, word);
            return if known {
                Ok(())
            } else {
                Err(Naming::NotInTheGame {
                    data,
                    name: word.to_owned(),
                })
            };
        }
        let (things, words, word) = match word.strip_prefix(THING) {
            Some(thing) if *kind == Kind::Place => (&[Thing("thing")][..], &[][..], thing),
            _ => (kind.things(), kind.words(), word),
        };
        // A reading in quotes, where a fact could stand, is no name either.
        let Some(name) = Name::new(word) else {
            return Ok(());
        };
        if things.is_empty() || words.contains(&word) || self.has(things, &name) {
            return Ok(());
        }
        let Some(stands_for) = self.aliases.get(&name).filter(|_| from == Layer::Mission) else {
            return Err(Naming::NoSuch {
                things: things.to_vec(),
                words,
                name,
            });
        };
        // One that nothing gives is told where the alias is given.
        let is_given = |other: &&Name| self.given.keys().any(|(_, name)| name == *other);
        match stands_for
            .iter()
            .filter(is_given)
            .find(|other| !self.has(things, other))
        {
            Some(other) => Err(Naming::AliasOfAnother {
                alias: name,
                other: other.clone(),
                things: things.to_vec(),
            }),
            None => Ok(()),
        }
    }

    fn has(&self, things: &[Thing], name: &Name) -> bool {
        things
            .iter()
            .any(|thing| self.given.contains_key(&(*thing, name.clone())))
    }
}

/// The name that a value gives, with its line and what it is the name of.
fn given(held: &Held) -> Option<(u32, Thing, Name)> {
    match (held.kind, &held.value) {
        (Kind::New(thing), Value::Word(word)) => Some((held.line, *thing, Name::new(word)?)),
        _ => None,
    }
}

/// Whether the language has a meaning of its own for `name` where a `thing` is asked for.
fn reserved(thing: Thing, name: &Name) -> bool {
    let beside_names = [Kind::Who, Kind::Actor, Kind::Speaker, Kind::DeadEnd];
    let means =
        |kind: &Kind| kind.things().contains(&thing) && kind.words().contains(&name.as_str());
    // What a question's answer is compared with while it has none.
    beside_names.iter().any(means) || (thing == ANSWER && name.as_str() == "none")
}

/// Whether conditions compare with this word, or are built with it.
fn compared(name: &Name) -> bool {
    let word = name.as_str();
    let of_a_list = |kind: &Kind| match kind {
        Kind::Word(list) => lists().words(list).iter().any(|other| other.word == word),
        _ => false,
    };
    ["and", "or", "not", "none"].contains(&word)
        || lists()
            .readings()
            .any(|(reading, form)| reading == word || of_a_list(&form.gives))
}

impl std::fmt::Display for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.file, self.line)
    }
}
