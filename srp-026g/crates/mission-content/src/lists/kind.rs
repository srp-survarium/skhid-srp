use std::fmt;

/// What stands in a slot.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Kind {
    /// A name given here to a new thing.
    New(Thing),
    /// The name of a thing of one of these kinds.
    NameOf(Vec<Thing>),
    /// One or more of this kind in one quoted text, parted by spaces.
    Names(Box<Kind>),
    /// A word of this list.
    Word(&'static str),
    /// A name of the game's own data, of this kind.
    Game(&'static str),
    /// A line a player reads, in every language with so many letters at the most.
    Text {
        most: Option<usize>,
    },
    /// In quotes, and never shown to a player.
    Quoted,
    Number(Unit, Range),
    /// Two numbers in one quoted text, the lower one first.
    Span,
    Bool,
    /// A cell with an `x` or nothing.
    Flag,
    Condition,
    /// A fact, or in quotes a reading that gives a whole number or a per cent.
    Counted,
    /// A character, a group, a side or the word `humans`.
    Who,
    /// A character or the word `radio`.
    Actor,
    /// A point, a character, a crate, `thing:<name>` or the word `nearest-human`.
    Place,
    /// A faction or the word `friend`.
    Speaker,
    /// A stage or one of the words `restart` and `fail`.
    DeadEnd,
}

/// Before the name of a thing that stands for the place where it is.
pub(crate) const THING: &str = "thing:";

/// What a name can be the name of, as the lists call it: `point`, `stage`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Thing(pub &'static str);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unit {
    /// A whole number.
    Whole,
    Plain,
    Seconds,
    Metres,
    Degrees,
    Percent,
}

/// The bounds of a number, both of them allowed values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Range {
    pub least: Option<f64>,
    pub most: Option<f64>,
}

impl Kind {
    /// The kinds of things whose names may stand here; empty for a value that is no name. A place may also be
    /// [`THING`] and the name of a thing.
    pub fn things(&self) -> &[Thing] {
        match self {
            Kind::NameOf(things) => things,
            Kind::Counted => &[Thing("fact")],
            Kind::Who => &[Thing("character"), Thing("group"), Thing("side")],
            Kind::Actor => &[Thing("character")],
            Kind::Place => &[Thing("point"), Thing("character"), Thing("crate")],
            Kind::Speaker => &[Thing("faction")],
            Kind::DeadEnd => &[Thing("stage")],
            Kind::Names(kind) => kind.things(),
            Kind::New(_)
            | Kind::Word(_)
            | Kind::Game(_)
            | Kind::Text { .. }
            | Kind::Quoted
            | Kind::Number(..)
            | Kind::Span
            | Kind::Bool
            | Kind::Flag
            | Kind::Condition => &[],
        }
    }

    /// The words of the language that may stand here in place of a name.
    pub fn words(&self) -> &'static [&'static str] {
        match self {
            Kind::Who => &["humans"],
            Kind::Actor => &["radio"],
            Kind::Place => &["nearest-human"],
            Kind::Speaker => &["friend"],
            Kind::DeadEnd => &["restart", "fail"],
            Kind::Names(kind) => kind.words(),
            Kind::New(_)
            | Kind::NameOf(_)
            | Kind::Word(_)
            | Kind::Game(_)
            | Kind::Text { .. }
            | Kind::Quoted
            | Kind::Number(..)
            | Kind::Span
            | Kind::Bool
            | Kind::Flag
            | Kind::Condition
            | Kind::Counted => &[],
        }
    }

    /// Whether it stands in quotes in a line.
    pub fn is_quoted(&self) -> bool {
        match self {
            Kind::Text { .. }
            | Kind::Quoted
            | Kind::Condition
            | Kind::Game(_)
            | Kind::Span
            | Kind::Names(_) => true,
            Kind::New(_)
            | Kind::NameOf(_)
            | Kind::Word(_)
            | Kind::Number(..)
            | Kind::Bool
            | Kind::Flag
            | Kind::Counted
            | Kind::Who
            | Kind::Actor
            | Kind::Place
            | Kind::Speaker
            | Kind::DeadEnd => false,
        }
    }

    /// As `schema.txt` writes it; a word that is nothing else is a kind of thing.
    pub(super) fn read(written: &'static str) -> Option<Kind> {
        if let Some((outer, inner)) = written
            .strip_suffix(')')
            .and_then(|written| written.split_once('('))
        {
            return match outer {
                "def" => thing(inner).map(Kind::New),
                "one" => inner
                    .split('/')
                    .map(thing)
                    .collect::<Option<_>>()
                    .map(Kind::NameOf),
                "names" => Kind::read(inner)
                    .filter(|kind| {
                        matches!(kind, Kind::Game(_) | Kind::Word(_)) || !kind.things().is_empty()
                    })
                    .map(|kind| Kind::Names(Box::new(kind))),
                "game" => thing(inner).map(|Thing(data)| Kind::Game(data)),
                _ => None,
            };
        }
        if let Some(list) = written.strip_prefix('@') {
            return Some(Kind::Word(list));
        }
        if let Some(most) = written.strip_prefix("text[..") {
            let most = most.strip_suffix(']')?.parse().ok()?;
            return Some(Kind::Text { most: Some(most) });
        }
        let (word, range) = match written
            .strip_suffix(']')
            .and_then(|written| written.split_once('['))
        {
            Some((word, range)) => (word, Some(Range::read(range)?)),
            None => (written, None),
        };
        if let Some(unit) = Unit::read(word) {
            return Some(Kind::Number(unit, range.unwrap_or(unit.range())));
        }
        if range.is_some() {
            return None;
        }
        Some(match word {
            "text" => Kind::Text { most: None },
            "string" => Kind::Quoted,
            "span" => Kind::Span,
            "bool" => Kind::Bool,
            "flag" => Kind::Flag,
            "cond" => Kind::Condition,
            "counted" => Kind::Counted,
            "who" => Kind::Who,
            "actor" => Kind::Actor,
            "place" => Kind::Place,
            "speaker" => Kind::Speaker,
            "dead-end" => Kind::DeadEnd,
            _ => Kind::NameOf(vec![thing(word)?]),
        })
    }
}

fn thing(word: &'static str) -> Option<Thing> {
    let letters = |c: char| c.is_ascii_lowercase() || c == '-';
    (!word.is_empty() && word.chars().all(letters)).then_some(Thing(word))
}

impl Unit {
    fn read(word: &str) -> Option<Unit> {
        Some(match word {
            "int" => Unit::Whole,
            "number" => Unit::Plain,
            "seconds" => Unit::Seconds,
            "metres" => Unit::Metres,
            "degrees" => Unit::Degrees,
            "percent" => Unit::Percent,
            _ => return None,
        })
    }

    /// The range of a number that the lists give none.
    fn range(self) -> Range {
        match self {
            Unit::Whole | Unit::Plain | Unit::Degrees => Range {
                least: None,
                most: None,
            },
            Unit::Seconds | Unit::Metres => Range {
                least: Some(0.0),
                most: None,
            },
            Unit::Percent => Range {
                least: Some(0.0),
                most: Some(100.0),
            },
        }
    }
}

impl Range {
    pub fn has(self, number: f64) -> bool {
        self.least.is_none_or(|least| least <= number)
            && self.most.is_none_or(|most| number <= most)
    }

    /// `1..`, `0..4`
    fn read(written: &str) -> Option<Range> {
        let (least, most) = written.split_once("..")?;
        let bound = |bound: &str| {
            if bound.is_empty() {
                Some(None)
            } else {
                bound.parse().ok().map(Some)
            }
        };
        Some(Range {
            least: bound(least)?,
            most: bound(most)?,
        })
    }
}

/// What stands in a line's form for a value of this kind: `NAME`, `<stage>`, `<seconds, 0.1 and up>`.
impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Kind::New(_) => f.write_str("NAME"),
            Kind::NameOf(things) => {
                let things: Vec<&str> = things.iter().map(|Thing(thing)| *thing).collect();
                write!(f, "<{}>", things.join(" or "))
            }
            Kind::Names(kind) => write!(f, "\"{kind} ...\""),
            Kind::Word(list) => write!(f, "<{list}>"),
            Kind::Game(data) => write!(f, "\"<{data} of the game>\""),
            Kind::Text { most: None } => f.write_str("\"text\""),
            Kind::Text { most: Some(most) } => write!(f, "\"text, at most {most} letters\""),
            Kind::Quoted => f.write_str("\"string\""),
            Kind::Number(unit, range) => {
                f.write_str(match unit {
                    Unit::Whole => "<whole number",
                    Unit::Plain => "<number",
                    Unit::Seconds => "<seconds",
                    Unit::Metres => "<metres",
                    Unit::Degrees => "<degrees",
                    Unit::Percent => "<percent",
                })?;
                match range {
                    Range {
                        least: None,
                        most: None,
                    } => Ok(()),
                    Range {
                        least: Some(least),
                        most: None,
                    } => write!(f, ", {least} and up"),
                    Range {
                        least: None,
                        most: Some(most),
                    } => write!(f, ", {most} at the most"),
                    Range {
                        least: Some(least),
                        most: Some(most),
                    } => write!(f, ", {least} to {most}"),
                }?;
                f.write_str(">")
            }
            Kind::Span => f.write_str("\"low high\""),
            Kind::Bool => f.write_str("#true|#false"),
            Kind::Flag => f.write_str("x"),
            Kind::Condition => f.write_str("\"condition\""),
            Kind::Counted => f.write_str("<counted>"),
            Kind::Who => f.write_str("<who>"),
            Kind::Actor => f.write_str("<actor>"),
            Kind::Place => f.write_str("<place>"),
            Kind::Speaker => f.write_str("<speaker>"),
            Kind::DeadEnd => f.write_str("<dead-end>"),
        }
    }
}
