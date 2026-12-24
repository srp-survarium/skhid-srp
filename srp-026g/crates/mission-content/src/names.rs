//! The names of a mission. Each is given once for its kind, in the mission, its map and the shared files
//! together. By the lists each kind is given in one of the three, and no file asks for a kind of a narrower
//! one, so a name can neither hide another nor be out of sight.

mod naming;
mod seen;
#[cfg(test)]
mod tests;

pub use naming::Naming;
pub use seen::{Company, Place, Who};
pub(crate) use seen::{Seen, Stands};

use std::collections::{BTreeMap, BTreeSet};

use crate::Name;
use crate::condition::{Asked, Condition, Quantity, Written};
use crate::fault::What;
use crate::files::{File, FileFault};
use crate::kdl::Value;
use crate::lists::{Kind, Thing, lists};
use crate::mission::Mission;
use crate::read::Held;

/// Where a name is given.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Origin {
    file: String,
    line: u32,
    /// The name that the line around it gives, as a variant is around its options.
    inside: Option<Name>,
}

pub(crate) struct Names {
    given: BTreeMap<(Thing, Name), Origin>,
    /// The things an alias stands for, one for each option that gives it. One that does not exist is left
    /// out: it is told where the alias is given.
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
            for (held, thing, name) in file.checked.values.iter().filter_map(given) {
                let origin = Origin {
                    file: file.path.clone(),
                    line: held.line,
                    inside: held.inside.clone(),
                };
                if let Err(naming) = names.give(origin, thing, name) {
                    faults.push(file.fault(held.line, naming));
                }
            }
        }
        for file in files {
            for (held, thing, name) in file.checked.values.iter().filter_map(given) {
                // Every option of a variant gives the same alias: one fault, one message.
                let naming = names
                    .confused(thing, &name)
                    .filter(|_| told.insert((thing, name)));
                if let Some(naming) = naming {
                    faults.push(file.fault(held.line, naming));
                }
            }
        }
        if !faults.is_empty() {
            return Err(faults);
        }
        let options = mission.variants.iter().flat_map(|variant| &variant.options);
        for alias in options.flat_map(|option| &option.aliases) {
            if names.given.keys().any(|(_, name)| *name == alias.names) {
                let stands_for = names.aliases.entry(alias.name.clone()).or_default();
                stands_for.push(alias.names.clone());
            }
        }
        Ok(names)
    }

    /// Names of these things; an outer name is that of the line around its block.
    #[cfg(test)]
    pub fn made_of(things: &[(&'static str, &str, Option<&str>)]) -> Names {
        let name = |word: &str| Name::new(word).unwrap();
        let given = things.iter().map(|(thing, word, outer)| {
            let origin = Origin {
                file: String::new(),
                line: 1,
                inside: outer.map(name),
            };
            ((Thing(thing), name(word)), origin)
        });
        Names {
            given: given.collect(),
            aliases: BTreeMap::new(),
        }
    }

    fn give(&mut self, origin: Origin, thing: Thing, name: Name) -> Result<(), Naming> {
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
                self.given.insert((thing, name), origin);
                Ok(())
            }
        }
    }

    /// What else a name given to `thing` could be taken for.
    fn confused(&self, thing: Thing, name: &Name) -> Option<Naming> {
        let given = |other: Thing| {
            self.given
                .get(&(other, name.clone()))
                .map(|origin| (other, origin.to_string()))
        };
        let taken = match thing {
            FACT if compared(name) => return Some(Naming::FactLikeAWord(name.clone())),
            FACT => given(OPTION).or_else(|| given(ANSWER)),
            SIDE => given(GROUP),
            ALIAS => self
                .given
                .iter()
                .find(|((_, other), _)| other == name)
                .map(|((thing, _), origin)| (*thing, origin.to_string())),
            _ => None,
        };
        taken.map(|(other, place)| Naming::Confused {
            thing,
            name: name.clone(),
            other,
            place,
        })
    }

    /// What is wrong where the lines of `files` ask for a name.
    pub fn faults(&self, files: &[File], game: &dyn GameNames) -> Vec<FileFault> {
        let mut faults = Vec::new();
        for file in files {
            let names = Seen::new(self, file.layer);
            for held in &file.checked.values {
                let asked = ask(held.kind, &held.value, names, game);
                faults.extend(asked.err().map(|what| file.fault(held.line, what)));
            }
        }
        faults
    }

    fn origin(&self, thing: Thing, name: &Name) -> Option<&Origin> {
        self.given.get(&(thing, name.clone()))
    }

    fn stands_for(&self, alias: &Name) -> &[Name] {
        self.aliases.get(alias).map_or(&[], Vec::as_slice)
    }
}

fn ask(kind: &Kind, value: &Value, names: Seen, game: &dyn GameNames) -> Result<(), What> {
    match (kind, value) {
        (Kind::Names(kind), Value::Text(text)) => text
            .split_whitespace()
            .try_for_each(|word| ask_word(kind, word, names, game).map_err(What::from)),
        (Kind::Condition, Value::Text(text)) => {
            let written = Written::read(text);
            let written = written.unwrap_or_else(|why| panic!("a checked condition: {why}"));
            Condition::of(&written, names).map(drop)
        }
        (Kind::Counted, Value::Text(text)) => {
            let asked = Asked::counted(text);
            let asked = asked.unwrap_or_else(|why| panic!("a checked reading: {why}"));
            Ok(Quantity::of(&asked, names).map(drop)?)
        }
        (_, Value::Word(word) | Value::Text(word)) => Ok(ask_word(kind, word, names, game)?),
        _ => Ok(()),
    }
}

fn ask_word(kind: &Kind, word: &str, names: Seen, game: &dyn GameNames) -> Result<(), Naming> {
    match kind {
        Kind::Game(data) if !game.has(data, word) => Err(Naming::NotInTheGame {
            data,
            name: word.to_owned(),
        }),
        kind if kind.things().is_empty() => Ok(()),
        kind => names.find(kind, word).map(drop),
    }
}

/// A value that gives a name, with the name and what it is given to.
fn given(held: &Held) -> Option<(&Held, Thing, Name)> {
    match (held.kind, &held.value) {
        (Kind::New(thing), Value::Word(word)) => Some((held, *thing, Name::new(word)?)),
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

impl std::fmt::Display for Origin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.file, self.line)
    }
}
