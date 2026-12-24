//! The closed lists: every line a file may hold, what the line takes and what its block holds. A file that
//! uses anything else is refused ([`crate::check`]).

mod mission;

use std::fmt;

pub use mission::MISSION_FILE;

/// A file or a block, and the lines that may stand in it.
pub struct Context {
    /// As a message names it: "a mission".
    pub name: &'static str,
    pub lines: &'static [Line],
}

pub struct Line {
    pub word: &'static str,
    pub times: Times,
    /// The values, in their order. Only the last one may be [`Need::Many`].
    pub values: &'static [Slot],
    /// The named values.
    pub named: &'static [Slot],
    pub block: Block,
}

/// How often a line stands in its block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Times {
    Once,
    AtMostOnce,
    Any,
}

pub enum Block {
    None,
    May(&'static Context),
    Must(&'static Context),
}

/// One value of a line, or one named value. No line gives two of its slots one name.
pub struct Slot {
    pub name: &'static str,
    pub kind: Kind,
    pub need: Need,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    One,
    AtMostOne,
    /// One or more.
    Many,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// A name given here to a new thing.
    New,
    /// The name of a thing of one of these kinds.
    NameOf(&'static [Thing]),
    /// A line a player reads.
    Text,
    /// In quotes, and never shown to a player.
    Quoted,
    /// `least`: none for a number of any size.
    Whole {
        least: Option<i64>,
    },
    Seconds {
        least: f64,
    },
    Metres {
        least: f64,
    },
}

/// What a name can be the name of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thing {
    Area,
    Camera,
    Difficulty,
    Group,
    Point,
    RespawnGroup,
    Route,
    Scene,
    Site,
    Stage,
    Track,
}

impl fmt::Display for Thing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Thing::Area => "area",
            Thing::Camera => "camera",
            Thing::Difficulty => "difficulty",
            Thing::Group => "group",
            Thing::Point => "point",
            Thing::RespawnGroup => "respawn-group",
            Thing::Route => "route",
            Thing::Scene => "scene",
            Thing::Site => "site",
            Thing::Stage => "stage",
            Thing::Track => "track",
        })
    }
}

/// As the language's paper writes it: `start at=<respawn-group>`.
impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.word)?;
        for slot in self.values {
            slot.need.around(f, |f| slot.kind.fmt(f))?;
        }
        for slot in self.named {
            slot.need
                .around(f, |f| write!(f, "{}={}", slot.name, slot.kind))?;
        }
        match self.block {
            Block::None => Ok(()),
            Block::May(_) => f.write_str(" [{ ... }]"),
            Block::Must(_) => f.write_str(" { ... }"),
        }
    }
}

impl Need {
    /// Writes a slot with what says how often it stands.
    fn around(
        self,
        f: &mut fmt::Formatter<'_>,
        slot: impl FnOnce(&mut fmt::Formatter<'_>) -> fmt::Result,
    ) -> fmt::Result {
        f.write_str(if self == Need::AtMostOne { " [" } else { " " })?;
        slot(f)?;
        f.write_str(match self {
            Need::One => "",
            Need::AtMostOne => "]",
            Need::Many => " ...",
        })
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Kind::New => f.write_str("NAME"),
            Kind::NameOf(things) => {
                let things: Vec<String> = things.iter().map(Thing::to_string).collect();
                write!(f, "<{}>", things.join(" or "))
            }
            Kind::Text => f.write_str("\"text\""),
            Kind::Quoted => f.write_str("\"string\""),
            Kind::Whole { least: None } => f.write_str("<whole number>"),
            Kind::Whole { least: Some(least) } => write!(f, "<whole number, {least} and up>"),
            Kind::Seconds { least } => write!(f, "<seconds, {least} and up>"),
            Kind::Metres { least } => write!(f, "<metres, {least} and up>"),
        }
    }
}
