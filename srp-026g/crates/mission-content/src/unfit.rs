use std::fmt;

use mission::words::PostKind;
use mission::{Fact, Humans, Name};

/// What the lists allow and a mission cannot be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unfit {
    Humans(Humans),
    FactBounds(Fact),
    FactStart(Fact),
    /// The option does not give an alias that another option of its variant gives.
    LacksAlias {
        option: Name,
        alias: Name,
    },
    /// An alias that this option or another variant has given already, at the line `first`.
    AliasTwice {
        alias: Name,
        first: u32,
    },
    /// A profile that is copied, over its bases, from itself.
    BaseOfItself(Name),
    /// A kind of person whose group would be fighting from the beginning.
    StartsRaised,
    /// Something else than a circle round a point or a polygon of three corners or more.
    Ground,
    /// A post of this kind without the place it needs, or with another.
    PostPlace(PostKind),
    /// `min-distance=` at a point where nobody appears.
    DistanceOfNoEntry,
}

impl fmt::Display for Unfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unfit::Humans(Humans { least, most }) => {
                write!(
                    f,
                    "humans {least} {most}: one to three players, the least first"
                )
            }
            Unfit::FactBounds(Fact { name, min, max, .. }) => {
                write!(
                    f,
                    "the fact '{name}': its least ({min}) is above its most ({max})"
                )
            }
            Unfit::FactStart(Fact {
                name,
                start,
                min,
                max,
            }) => {
                write!(
                    f,
                    "the fact '{name}' starts at {start}, outside its range {min} to {max}"
                )
            }
            Unfit::LacksAlias { option, alias } => {
                write!(
                    f,
                    "the option '{option}' does not give the alias '{alias}', and another option of its variant does"
                )
            }
            Unfit::AliasTwice { alias, first } => {
                write!(
                    f,
                    "the alias '{alias}' is given twice (first at line {first}): once in each option of one variant"
                )
            }
            Unfit::BaseOfItself(name) => {
                write!(f, "the profile '{name}' is its own base")
            }
            Unfit::StartsRaised => f.write_str("a group starts calm or wary, never fighting"),
            Unfit::Ground => f.write_str(
                "a circle has at= and r= and no corners; a polygon has three corners or more, and no at= and r=",
            ),
            Unfit::PostPlace(PostKind::Inside) => {
                f.write_str("the holder of an 'inside' post has no body: it has no at= and no route=")
            }
            Unfit::PostPlace(PostKind::Walk) => {
                f.write_str("a man walks a 'walk' post: it has route= and no at=")
            }
            Unfit::PostPlace(_) => f.write_str("a man stays at this post: it has at= and no route="),
            Unfit::DistanceOfNoEntry => {
                f.write_str("min-distance= is for a point where a body may appear: entry=#true")
            }
        }
    }
}
