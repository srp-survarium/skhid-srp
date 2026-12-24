//! What a word stands for where a name is asked for.

use super::{Alias, Names, Naming, Origin, TIMER};
use crate::Name;
use crate::files::{Layer, Part};
use crate::lists::{Kind, THING, Thing};

/// The names as one file sees them.
#[derive(Clone, Copy)]
pub(crate) struct Seen<'a> {
    names: &'a Names,
    from: &'a Layer,
}

/// What a word stands for.
#[derive(Debug)]
pub(crate) enum Found {
    /// A word of the language that may stand in place of a name.
    Word(&'static str),
    /// The name may be an alias of such a thing.
    Named(Thing, Name),
}

/// A type that a word is read as where a name is asked for.
pub(crate) trait Stands: Sized {
    /// Whether it can be everything that this kind takes.
    fn reads(kind: &Kind) -> bool;
    /// None for something that this type is not.
    fn of(found: Found) -> Option<Self>;
}

/// A character, a group, a side or all players.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Who {
    Humans,
    Character(Name),
    Company(Company),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Company {
    Group(Name),
    Side(Name),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// Where the player is who is nearest to whatever the place is for.
    NearestHuman,
    Point(Name),
    Character(Name),
    Crate(Name),
    Thing(Name),
}

impl<'a> Seen<'a> {
    pub fn new(names: &'a Names, from: &'a Layer) -> Seen<'a> {
        Seen { names, from }
    }

    /// A `word` that stands for something of this `kind`. To read it as a type that cannot be everything the
    /// kind takes is a fault of this crate, and panics.
    pub fn read<T: Stands>(self, kind: &Kind, word: &str) -> Result<T, Naming> {
        assert!(
            T::reads(kind),
            "the lists' {kind} is read as something else"
        );
        let found = self.find(kind, word)?;
        Ok(T::of(found).unwrap_or_else(|| panic!("'{word}' does not read as the lists' {kind}")))
    }

    /// The one `thing` that is called `word`.
    pub fn one(self, thing: Thing, word: &str) -> Option<Name> {
        Name::new(word).filter(|name| !self.names.origins(thing, name).is_empty())
    }

    /// The `thing` that is called `word` and is given in the block of the line that names `outer`.
    pub fn inside(self, outer: &Name, thing: Thing, word: &str) -> Option<Name> {
        Name::new(word).filter(|name| {
            let mut origins = self.names.origins(thing, name).iter();
            origins.any(|origin| origin.inside.as_ref() == Some(outer))
        })
    }

    /// What a `word` that fits this `kind` stands for.
    pub fn find(self, kind: &Kind, word: &str) -> Result<Found, Naming> {
        if let Some(word) = kind.words().iter().find(|own| **own == word) {
            return Ok(Found::Word(word));
        }
        let (things, words, name) = match word.strip_prefix(THING) {
            Some(thing) if *kind == Kind::Place => (&[Thing("thing")][..], &[][..], thing),
            _ => (kind.things(), kind.words(), word),
        };
        let name = Name::new(name).unwrap_or_else(|| panic!("a checked name '{name}' is none"));
        let own = |thing: &&Thing| !self.names.origins(**thing, &name).is_empty();
        if let Some(thing) = things.iter().find(own) {
            return self.lasting(*thing, name);
        }
        match self.alias(&name) {
            Some(alias) if things.contains(&alias.thing) => Ok(Found::Named(alias.thing, name)),
            Some(alias) => Err(Naming::AliasOfAnother {
                alias: name,
                thing: alias.thing,
                name: alias.name.clone(),
                things: things.to_vec(),
            }),
            None => Err(Naming::NoSuch {
                things: things.to_vec(),
                words,
                name,
            }),
        }
    }

    fn alias(self, name: &Name) -> Option<&'a Alias> {
        match self.from {
            Layer::Mission(Part::Stage { .. } | Part::Chapter(_) | Part::Other) => {
                self.names.aliases.get(name)
            }
            // An alias does not stand for another one.
            Layer::Mission(Part::Head(_)) | Layer::Shared | Layer::Map(_) => None,
        }
    }

    /// The `thing` of this name, unless it is a clock that has ended whenever this file asks for it.
    fn lasting(self, thing: Thing, name: Name) -> Result<Found, Naming> {
        let starts = self.names.origins(thing, &name);
        let lasts = |start: &Origin| start.layer.lasts_beside(self.from);
        if thing != TIMER || starts.iter().any(lasts) {
            return Ok(Found::Named(thing, name));
        }
        Err(Naming::ClockIsOver {
            start: starts[0].to_string(),
            clock: name,
        })
    }
}

impl Stands for Name {
    fn reads(kind: &Kind) -> bool {
        matches!(kind, Kind::NameOf(things) if things.len() == 1)
    }

    fn of(found: Found) -> Option<Name> {
        match found {
            Found::Named(_, name) => Some(name),
            Found::Word(_) => None,
        }
    }
}

impl Stands for Company {
    fn reads(kind: &Kind) -> bool {
        *kind == Kind::NameOf(vec![Thing("group"), Thing("side")])
    }

    fn of(found: Found) -> Option<Company> {
        match found {
            Found::Named(Thing("group"), name) => Some(Company::Group(name)),
            Found::Named(Thing("side"), name) => Some(Company::Side(name)),
            _ => None,
        }
    }
}

impl Stands for Who {
    fn reads(kind: &Kind) -> bool {
        *kind == Kind::Who
    }

    fn of(found: Found) -> Option<Who> {
        match found {
            Found::Word("humans") => Some(Who::Humans),
            Found::Named(Thing("character"), name) => Some(Who::Character(name)),
            found => Company::of(found).map(Who::Company),
        }
    }
}

impl Stands for Place {
    fn reads(kind: &Kind) -> bool {
        *kind == Kind::Place
    }

    fn of(found: Found) -> Option<Place> {
        match found {
            Found::Word("nearest-human") => Some(Place::NearestHuman),
            Found::Named(Thing("point"), name) => Some(Place::Point(name)),
            Found::Named(Thing("character"), name) => Some(Place::Character(name)),
            Found::Named(Thing("crate"), name) => Some(Place::Crate(name)),
            Found::Named(Thing("thing"), name) => Some(Place::Thing(name)),
            _ => None,
        }
    }
}
