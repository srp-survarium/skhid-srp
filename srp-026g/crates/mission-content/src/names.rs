//! The names of a mission. Each is given once for its kind, in the mission, its map and the shared files
//! together, and once for all the kinds that one value can take. By the lists each kind is given in one of the
//! three, and no file asks for a kind of a narrower one, so a name can neither hide another nor be out of
//! sight.

mod naming;
mod seen;
mod stands;
#[cfg(test)]
mod tests;

pub use naming::Naming;
pub(crate) use seen::{Found, Seen};
pub(crate) use stands::{IfDead, Stands};

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use mission::cutscene::player_number;
use mission::Name;

use crate::condition::{Asked, Written, condition, counted};
use crate::fault::What;
use crate::files::{File, FileFault, Layer, Part};
use crate::game::GameData;
use crate::kdl::Value;
use crate::lists::{Kind, Thing, lists};
use crate::read::Held;
use crate::shown_text;

/// Where a name is given.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Origin {
    file: String,
    layer: Layer,
    line: u32,
    /// The name that the line around it gives, as a variant is around its options.
    inside: Option<Name>,
}

pub(crate) struct Names {
    /// One origin each; for a clock, every line that starts it.
    given: BTreeMap<(Thing, Name), Vec<Origin>>,
    aliases: BTreeMap<Name, Alias>,
}

/// What an alias stands for. Every option names a thing of the same kind; this is the one of the first.
struct Alias {
    thing: Thing,
    name: Name,
}

const ALIAS: Thing = Thing("alias");
const ANSWER: Thing = Thing("answer");
const FACT: Thing = Thing("fact");
const OPTION: Thing = Thing("option");
/// A clock. Every line that starts it names it, and it ends with the stage or the chapter of that line.
const TIMER: Thing = Thing("timer");

impl Names {
    /// The names that `files` give.
    pub fn of(files: &[File]) -> Result<Names, Vec<FileFault>> {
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
                    layer: file.layer.clone(),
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
        for file in files {
            if let Layer::Mission(Part::Head(_)) = file.layer {
                names.aliases = names.aliases(file)?;
            }
        }
        Ok(names)
    }

    /// The aliases that the options in the mission's `head` give. One that stands for something nobody names is
    /// left out: that is told where it asks for the name.
    fn aliases(&self, head: &File) -> Result<BTreeMap<Name, Alias>, Vec<FileFault>> {
        let mut aliases: BTreeMap<Name, Alias> = BTreeMap::new();
        let mut faults = Vec::new();
        let names = Seen::new(self, &head.layer);
        let variants = head.checked.lines().once("mission").block().all("variant");
        let options = variants.flat_map(|line| line.block().all("option"));
        for line in options.flat_map(|line| line.block().all("let")) {
            let name: Name = line.one("is");
            let Ok(Found::Named(thing, name)) = names.find(line.kind("is"), name.as_str()) else {
                continue;
            };
            let alias = line.one("alias");
            match aliases.get(&alias) {
                Some(first) if first.thing != thing => {
                    let kinds = Naming::AliasOfTwoKinds {
                        alias,
                        first: (first.thing, first.name.clone()),
                        other: (thing, name),
                    };
                    faults.push(head.fault(line.node.line, kinds));
                }
                Some(_) => {}
                None => drop(aliases.insert(alias, Alias { thing, name })),
            }
        }
        if faults.is_empty() {
            Ok(aliases)
        } else {
            Err(faults)
        }
    }

    /// Names of these things; an outer name is that of the line around its block.
    #[cfg(test)]
    pub fn made_of(things: &[(&'static str, &str, Option<&str>)]) -> Names {
        let name = |word: &str| Name::new(word).unwrap();
        let given = things.iter().map(|(thing, word, outer)| {
            let origin = Origin {
                file: String::new(),
                layer: Layer::Shared,
                line: 1,
                inside: outer.map(name),
            };
            ((Thing(thing), name(word)), vec![origin])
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
        for other in mistakable().get(&thing).into_iter().flatten() {
            if let Some(first) = self.origins(*other, &name).first() {
                return Err(Naming::Confused {
                    thing,
                    name,
                    other: *other,
                    place: first.to_string(),
                });
            }
        }
        match self.origins(thing, &name).first() {
            Some(first) if thing != TIMER => Err(Naming::Twice {
                thing,
                name,
                first: first.to_string(),
            }),
            _ => {
                self.given.entry((thing, name)).or_default().push(origin);
                Ok(())
            }
        }
    }

    /// What else a name given to `thing` could be taken for.
    fn confused(&self, thing: Thing, name: &Name) -> Option<Naming> {
        let given = |other: Thing| {
            let first = self.origins(other, name).first();
            first.map(|origin| (other, origin.to_string()))
        };
        let taken = match thing {
            FACT if compared(name) => return Some(Naming::FactLikeAWord(name.clone())),
            FACT => given(OPTION).or_else(|| given(ANSWER)),
            ALIAS => self
                .given
                .iter()
                .find(|((_, other), _)| other == name)
                .map(|((thing, _), origins)| (*thing, origins[0].to_string())),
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
    pub fn faults(&self, files: &[File], game: &dyn GameData) -> Vec<FileFault> {
        let mut faults = Vec::new();
        for file in files {
            let names = Seen::new(self, &file.layer);
            for held in &file.checked.values {
                let asked = ask(held.kind, &held.value, names, game);
                faults.extend(asked.err().map(|what| file.fault(held.line, what)));
            }
        }
        faults
    }

    fn origins(&self, thing: Thing, name: &Name) -> &[Origin] {
        let origins = self.given.get(&(thing, name.clone()));
        origins.map_or(&[], Vec::as_slice)
    }
}

fn ask(kind: &'static Kind, value: &Value, names: Seen, game: &dyn GameData) -> Result<(), What> {
    match (kind, value) {
        (Kind::Condition, Value::Text(text)) => condition(&Written::checked(text), names).map(drop),
        (Kind::Counted, Value::Text(text)) => Ok(counted(&Asked::checked(text), names).map(drop)?),
        _ => {
            let mut words = words(kind, value).into_iter();
            words.try_for_each(|(kind, word)| Ok(ask_word(kind, &word, names, game)?))
        }
    }
}

/// The words of a value that may be names, each with the kind it has to be of; of a condition, those that its
/// readings are asked about, and of a line that players read, those in its braces.
pub(crate) fn words(kind: &'static Kind, value: &Value) -> Vec<(&'static Kind, String)> {
    match (kind, value) {
        (Kind::Names(kind), Value::Text(text) | Value::Word(text)) => {
            let words = text.split_whitespace();
            words.map(|word| (&**kind, word.to_owned())).collect()
        }
        (Kind::Condition, Value::Text(text)) => {
            let written = Written::checked(text);
            let readings = written.readings().into_iter();
            readings.flat_map(Asked::names).collect()
        }
        (Kind::Counted, Value::Text(text)) => Asked::checked(text).names(),
        (Kind::Text { .. }, Value::Text(text)) => {
            let text = shown_text::checked(text);
            let asked = text.numbers().map(shown_text::asks);
            asked.map(|(kind, name)| (kind, name.to_string())).collect()
        }
        (_, Value::Word(word) | Value::Text(word)) => vec![(kind, word.clone())],
        _ => Vec::new(),
    }
}

fn ask_word(kind: &Kind, word: &str, names: Seen, game: &dyn GameData) -> Result<(), Naming> {
    match kind {
        Kind::Game(data) if !game.has(data, word) => Err(Naming::NotInTheGame {
            data,
            name: word.to_owned(),
        }),
        kind if kind.things().is_empty() => Ok(()),
        kind => names.find(kind, word).map(drop),
    }
}

/// For each kind of thing, the others whose names can stand where its own can: a value could not tell two of
/// one name apart.
fn mistakable() -> &'static BTreeMap<Thing, BTreeSet<Thing>> {
    static MISTAKABLE: LazyLock<BTreeMap<Thing, BTreeSet<Thing>>> = LazyLock::new(|| {
        let mut mistakable: BTreeMap<Thing, BTreeSet<Thing>> = BTreeMap::new();
        let kinds = lists().kinds().chain(shown_text::asked());
        for things in kinds.map(Kind::things) {
            for thing in things {
                let others = things.iter().filter(|other| *other != thing);
                mistakable.entry(*thing).or_default().extend(others);
            }
        }
        mistakable
    });
    &MISTAKABLE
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
    // A short scene's actors go by their own names.
    let is_an_actors = thing == Thing("character") && player_number(name).is_some();
    beside_names.iter().any(means) || (thing == ANSWER && name.as_str() == "none") || is_an_actors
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
