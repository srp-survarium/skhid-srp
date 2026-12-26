//! What a word stands for where a name is asked for.

use mission::cutscene::player_number;
use mission::Name;

use super::{Alias, Names, Naming, Origin, Stands, TIMER};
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

    /// Every `thing` that is given in the block of the line that names `outer`.
    pub fn all_inside(self, outer: &str, thing: Thing) -> impl Iterator<Item = &'a Name> {
        let all = self.names.given.iter();
        let inside = move |origin: &Origin| {
            let inside = origin.inside.as_ref();
            inside.is_some_and(|name| name.as_str() == outer)
        };
        all.filter(move |((own, _), origins)| *own == thing && origins.iter().any(inside))
            .map(|((_, name), _)| name)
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
        // A short scene's actors are players and have no line of the cast; `rules::players` says where they may be.
        if player_number(&name).is_some() && things.contains(&Thing("character")) {
            return Ok(Found::Named(Thing("character"), name));
        }
        let own = |thing: &&Thing| {
            let mut origins = self.names.origins(**thing, &name).iter();
            origins.any(|origin| self.sees(origin))
        };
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

    /// Files that several missions read know nothing of the one that reads them now.
    fn sees(self, origin: &Origin) -> bool {
        matches!(self.from, Layer::Mission(_)) || !matches!(origin.layer, Layer::Mission(_))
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
