use std::fmt;

use mission::Name;

use crate::lists::Thing;

/// What is wrong with a name where it is given or asked for. A place is `file:line`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Naming {
    Twice {
        thing: Thing,
        name: Name,
        first: String,
    },
    /// The language has a meaning of its own for the word.
    Reserved {
        thing: Thing,
        name: Name,
    },
    /// A condition compares with this word: a level, a relation, a reading.
    FactLikeAWord(Name),
    /// A file could mean either of two things with one name.
    Confused {
        thing: Thing,
        name: Name,
        other: Thing,
        place: String,
    },
    /// Nothing of these kinds has the name; `words` could stand in its place.
    NoSuch {
        things: Vec<Thing>,
        words: &'static [&'static str],
        name: Name,
    },
    /// The alias stands for something that is none of these `things`.
    AliasOfAnother {
        alias: Name,
        thing: Thing,
        name: Name,
        things: Vec<Thing>,
    },
    /// The alias stands for things of two kinds, by the option that is drawn.
    AliasOfTwoKinds {
        alias: Name,
        first: (Thing, Name),
        other: (Thing, Name),
    },
    /// Every line that starts the clock belongs to another stage or chapter, which is over by then.
    ClockIsOver {
        clock: Name,
        start: String,
    },
    NotInTheGame {
        data: &'static str,
        name: String,
    },
}

impl fmt::Display for Naming {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Naming::Twice { thing, name, first } => {
                write!(f, "the {thing} '{name}' is named twice (first at {first})")
            }
            Naming::Reserved { thing, name } => {
                write!(
                    f,
                    "'{name}' has a meaning of its own in the language and cannot be the name of a {thing}"
                )
            }
            Naming::FactLikeAWord(name) => {
                write!(
                    f,
                    "the fact '{name}' is named like a word that conditions compare: "
                )?;
                write!(f, "\"... == {name}\" would mean the fact")
            }
            Naming::Confused {
                thing,
                name,
                other,
                place,
            } => {
                write!(
                    f,
                    "the {thing} '{name}' is named like the {other} at {place}: a file could mean either"
                )
            }
            Naming::NoSuch {
                things,
                words: [],
                name,
            } if things.len() == 1 => {
                write!(f, "no {} named '{name}'", things[0])
            }
            Naming::NoSuch {
                things,
                words,
                name,
            } => {
                write!(f, "'{name}' is {}", none_of(things))?;
                words
                    .iter()
                    .try_for_each(|word| write!(f, " and not '{word}'"))
            }
            Naming::AliasOfAnother {
                alias,
                thing,
                name,
                things,
            } => {
                write!(
                    f,
                    "'{alias}' stands for the {thing} '{name}', and that is {}",
                    none_of(things)
                )
            }
            Naming::AliasOfTwoKinds {
                alias,
                first: (first_thing, first),
                other: (thing, name),
            } => {
                write!(
                    f,
                    "'{alias}' stands for the {thing} '{name}' here and for the {first_thing} '{first}' in another option: "
                )?;
                f.write_str("an alias is of one kind, whatever is drawn")
            }
            Naming::ClockIsOver { clock, start } => {
                write!(
                    f,
                    "the clock '{clock}' never runs here: it ends with the stage or chapter that starts it, at {start}"
                )
            }
            Naming::NotInTheGame { data, name } => {
                write!(f, "the game's data has no {data} named '{name}'")
            }
        }
    }
}

/// `no point, no crate`
fn none_of(things: &[Thing]) -> String {
    let things: Vec<String> = things.iter().map(|thing| format!("no {thing}")).collect();
    things.join(", ")
}

impl fmt::Display for Thing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
