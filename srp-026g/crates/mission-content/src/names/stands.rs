//! Whom and what a word can stand for, as types.

use mission::shared::SaidBy;
use mission::trial::Pick;
use mission::{Arrival, Company, Member, Name, Played, Speaker, Spot, Whereabouts, Who};

use super::Found;
use crate::lists::{Kind, Thing};

/// A type that a word is read as where a name is asked for.
pub(crate) trait Stands: Sized {
    /// Whether it can be everything that this kind takes.
    fn reads(kind: &Kind) -> bool;
    /// None for something that this type is not.
    fn of(found: Found) -> Option<Self>;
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

/// Types for the name of a thing of one of several kinds.
macro_rules! one_of {
    ($($type:ident { $($thing:literal => $variant:ident),* })*) => {
        $(impl Stands for $type {
            fn reads(kind: &Kind) -> bool {
                let known = |thing: &Thing| [$($thing),*].contains(&thing.0);
                matches!(kind, Kind::NameOf(things) if things.iter().all(known))
            }

            fn of(found: Found) -> Option<$type> {
                match found {
                    $(Found::Named(Thing($thing), name) => Some($type::$variant(name)),)*
                    _ => None,
                }
            }
        })*
    };
}

one_of! {
    Company { "group" => Group, "side" => Side }
    Member { "character" => Character, "group" => Group }
    Spot { "point" => Point, "character" => Character, "crate" => Crate, "thing" => Thing }
    Arrival { "point" => Point, "site" => Site }
    Played { "talk" => Talk, "scene" => Scene, "cutscene" => Cutscene }
    Pick { "topic" => Topic, "answer" => Answer }
}

impl Stands for Who {
    fn reads(kind: &Kind) -> bool {
        // Also a place of the lists that takes no "humans": it asks for one of those that can be somebody.
        let somebody = |thing: &Thing| ["character", "group", "side"].contains(&thing.0);
        *kind == Kind::Who || matches!(kind, Kind::NameOf(things) if things.iter().all(somebody))
    }

    fn of(found: Found) -> Option<Who> {
        match found {
            Found::Word("humans") => Some(Who::Humans),
            Found::Named(Thing("character"), name) => Some(Who::Character(name)),
            found => Company::of(found).map(Who::Company),
        }
    }
}

impl Stands for Whereabouts {
    fn reads(kind: &Kind) -> bool {
        *kind == Kind::Place
    }

    fn of(found: Found) -> Option<Whereabouts> {
        match found {
            Found::Word("nearest-human") => Some(Whereabouts::NearestHuman),
            found => Spot::of(found).map(Whereabouts::At),
        }
    }
}

impl Stands for Speaker {
    fn reads(kind: &Kind) -> bool {
        *kind == Kind::Actor
    }

    fn of(found: Found) -> Option<Speaker> {
        match found {
            Found::Word("radio") => Some(Speaker::Radio),
            Found::Named(Thing("character"), name) => Some(Speaker::Character(name)),
            _ => None,
        }
    }
}

impl Stands for SaidBy {
    fn reads(kind: &Kind) -> bool {
        *kind == Kind::Speaker
    }

    fn of(found: Found) -> Option<SaidBy> {
        match found {
            Found::Word("friend") => Some(SaidBy::Friend),
            Found::Named(Thing("faction"), name) => Some(SaidBy::Faction(name)),
            _ => None,
        }
    }
}

/// Where the story goes on after a death, or a word for its end.
pub(crate) enum IfDead {
    Restart,
    Fail,
    Stage(Name),
}

impl Stands for IfDead {
    fn reads(kind: &Kind) -> bool {
        *kind == Kind::DeadEnd
    }

    fn of(found: Found) -> Option<IfDead> {
        match found {
            Found::Word("restart") => Some(IfDead::Restart),
            Found::Word("fail") => Some(IfDead::Fail),
            Found::Named(Thing("stage"), name) => Some(IfDead::Stage(name)),
            _ => None,
        }
    }
}
