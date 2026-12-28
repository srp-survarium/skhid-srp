//! A condition as it is written: its comparisons and what joins them. Whether its names are given is not asked
//! here.

use std::fmt;
use std::iter::Peekable;
use std::vec::IntoIter;

use mission::condition::Comparison;

use crate::check::fits_name;
use crate::forms::ReadingKind;
use crate::kdl::{Number, plain_number};
use crate::lists::{Kind, Reading, Unit, lists};

#[derive(Debug)]
pub(crate) enum Written {
    All(Vec<Written>),
    Any(Vec<Written>),
    Not(Box<Written>),
    Compared {
        left: Side,
        is: Comparison,
        right: Side,
    },
}

/// One side of a comparison.
#[derive(Debug)]
pub(crate) enum Side {
    Number(Number),
    /// A fact, or a word that a reading gives.
    Word(String),
    Reading(Asked),
}

/// A reading with the names it is asked about, as many as its form in the lists has.
#[derive(Debug)]
pub(crate) struct Asked {
    name: String,
    pub kind: ReadingKind,
    pub form: &'static Reading,
    pub about: Vec<String>,
}

/// Why a condition does not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unread {
    /// What stands where a value has to stand; None at the end.
    NoValue(Option<String>),
    NoComparison,
    SingleEquals,
    /// `a < b < c`
    Chained,
    /// `and` beside `or`.
    Mixed,
    NotClosed,
    /// Something that cannot stand where it stands.
    Stray(String),
    NoReading(String),
    /// The reading is asked about so many names, and this is not how many there are.
    Names {
        reading: String,
        takes: usize,
    },
    NoName(String),
    /// Something else than a reading that gives a whole number or a per cent, where one is to be counted.
    NotCounted,
    /// Too many brackets and `not` inside each other.
    TooDeep,
}

const JOINS: [&str; 2] = ["and", "or"];

/// How many brackets and `not` may stand inside each other.
const DEEPEST: usize = 8;

impl Written {
    pub fn read(text: &str) -> Result<Written, Unread> {
        let mut words = Words::of(text);
        let written = words.joined()?;
        words.end(written)
    }

    /// One that [`crate::check`] has read already.
    pub fn checked(text: &str) -> Written {
        Written::read(text).unwrap_or_else(|why| panic!("a checked condition: {why}"))
    }

    fn sides(&self) -> Vec<&Side> {
        match self {
            Written::All(parts) | Written::Any(parts) => {
                parts.iter().flat_map(Written::sides).collect()
            }
            Written::Not(part) => part.sides(),
            Written::Compared { left, right, .. } => vec![left, right],
        }
    }

    pub fn readings(&self) -> Vec<&Asked> {
        let readings = self.sides().into_iter().filter_map(|side| match side {
            Side::Reading(asked) => Some(asked),
            Side::Number(_) | Side::Word(_) => None,
        });
        readings.collect()
    }

    /// Its facts, and the words that readings are compared with.
    pub fn words(&self) -> Vec<&str> {
        let words = self.sides().into_iter().filter_map(|side| match side {
            Side::Word(word) => Some(word.as_str()),
            Side::Number(_) | Side::Reading(_) => None,
        });
        words.collect()
    }
}

impl Asked {
    /// The one reading of a value that is counted.
    pub fn counted(text: &str) -> Result<Asked, Unread> {
        let mut words = Words::of(text);
        match words.side()? {
            Side::Reading(asked) if is_counted(&asked.form.gives) => words.end(asked),
            _ => Err(Unread::NotCounted),
        }
    }

    /// One that is counted, and that [`crate::check`] has read already.
    pub fn checked(text: &str) -> Asked {
        Asked::counted(text).unwrap_or_else(|why| panic!("a checked reading: {why}"))
    }

    /// What it is asked about, with the kinds the lists have for it.
    pub fn names(&self) -> Vec<(&'static Kind, String)> {
        self.form
            .of
            .iter()
            .zip(self.about.iter().cloned())
            .collect()
    }
}

fn comparison(sign: &str) -> Option<Comparison> {
    Some(match sign {
        "==" => Comparison::Equal,
        "!=" => Comparison::Unequal,
        "<" => Comparison::Less,
        "<=" => Comparison::AtMost,
        ">" => Comparison::More,
        ">=" => Comparison::AtLeast,
        _ => return None,
    })
}

/// Whether a task can show the number as `3 / 6`.
fn is_counted(gives: &Kind) -> bool {
    matches!(gives, Kind::Number(Unit::Whole | Unit::Percent, _))
}

/// The words and signs of a condition that are still to be read.
struct Words<'a> {
    left: Peekable<IntoIter<&'a str>>,
    /// In how many brackets and `not` the next one stands.
    depth: usize,
}

impl<'a> Words<'a> {
    fn of(text: &'a str) -> Words<'a> {
        let alone = |c: char| "(),".contains(c);
        let sign = |c: char| "=!<>".contains(c);
        let mut words = Vec::new();
        let mut rest = text.trim_start();
        while let Some(first) = rest.chars().next() {
            let ends = |c: char| c.is_whitespace() || alone(c) || sign(c) != sign(first);
            let end = if alone(first) {
                first.len_utf8()
            } else {
                rest.find(ends).unwrap_or(rest.len())
            };
            let (word, after) = rest.split_at(end);
            words.push(word);
            rest = after.trim_start();
        }
        Words {
            left: words.into_iter().peekable(),
            depth: 0,
        }
    }

    fn end<T>(mut self, read: T) -> Result<T, Unread> {
        match self.left.next() {
            Some(word) => Err(Unread::Stray(word.to_owned())),
            None => Ok(read),
        }
    }

    /// Parts with one `and` or one `or` between any two of them.
    fn joined(&mut self) -> Result<Written, Unread> {
        let mut parts = vec![self.part()?];
        let first = self.left.next_if(|word| JOINS.contains(word));
        let mut join = first;
        while let Some(word) = join {
            if first != Some(word) {
                return Err(Unread::Mixed);
            }
            parts.push(self.part()?);
            join = self.left.next_if(|word| JOINS.contains(word));
        }
        Ok(match first {
            None => parts.remove(0),
            Some("and") => Written::All(parts),
            Some(_) => Written::Any(parts),
        })
    }

    /// What `read` reads one bracket or one `not` further in.
    fn inside(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<Written, Unread>,
    ) -> Result<Written, Unread> {
        if self.depth == DEEPEST {
            return Err(Unread::TooDeep);
        }
        self.depth += 1;
        let inner = read(self)?;
        self.depth -= 1;
        Ok(inner)
    }

    fn part(&mut self) -> Result<Written, Unread> {
        if self.left.next_if_eq(&"not").is_some() {
            return Ok(Written::Not(Box::new(self.inside(Words::part)?)));
        }
        if self.left.next_if_eq(&"(").is_some() {
            let inner = self.inside(Words::joined)?;
            return match self.left.next() {
                Some(")") => Ok(inner),
                Some(word) => Err(Unread::Stray(word.to_owned())),
                None => Err(Unread::NotClosed),
            };
        }
        self.compared()
    }

    fn compared(&mut self) -> Result<Written, Unread> {
        let left = self.side()?;
        let is = match self.left.next() {
            Some("=") => return Err(Unread::SingleEquals),
            sign => sign.and_then(comparison).ok_or(Unread::NoComparison)?,
        };
        let right = self.side()?;
        let more = self.left.peek().copied().and_then(comparison);
        if more.is_some() {
            return Err(Unread::Chained);
        }
        Ok(Written::Compared { left, is, right })
    }

    fn side(&mut self) -> Result<Side, Unread> {
        let word = self.left.next();
        let value = word.filter(|word| {
            let begins = |c: char| c.is_alphanumeric() || c == '-';
            word.starts_with(begins) && !JOINS.contains(word) && *word != "not"
        });
        let word = value.ok_or_else(|| Unread::NoValue(word.map(str::to_owned)))?;
        if self.left.next_if_eq(&"(").is_some() {
            return self.reading(word).map(Side::Reading);
        }
        if let Some(number) = plain_number(word) {
            return Ok(Side::Number(number));
        }
        if word.starts_with(char::is_alphabetic) {
            Ok(Side::Word(word.to_owned()))
        } else {
            Err(Unread::Stray(word.to_owned()))
        }
    }

    /// The reading `name`, behind its opening bracket.
    fn reading(&mut self, name: &str) -> Result<Asked, Unread> {
        let about = self.about()?;
        let (Some(form), Some(kind)) = (lists().reading(name), ReadingKind::of(name)) else {
            return Err(Unread::NoReading(name.to_owned()));
        };
        if about.len() != form.of.len() {
            return Err(Unread::Names {
                reading: name.to_owned(),
                takes: form.of.len(),
            });
        }
        let strange = |(word, kind): &(&&str, &Kind)| !fits_name(word, kind);
        if let Some((word, _)) = about.iter().zip(&form.of).find(strange) {
            return Err(Unread::NoName(word.to_string()));
        }
        let about = about.into_iter().map(str::to_owned).collect();
        Ok(Asked {
            name: name.to_owned(),
            kind,
            form,
            about,
        })
    }

    /// Names with commas between them, and the closing bracket.
    fn about(&mut self) -> Result<Vec<&'a str>, Unread> {
        if self.left.next_if_eq(&")").is_some() {
            return Ok(Vec::new());
        }
        let mut names = Vec::new();
        loop {
            names.push(self.left.next().ok_or(Unread::NotClosed)?);
            match self.left.next() {
                Some(",") => {}
                Some(")") => return Ok(names),
                Some(word) => return Err(Unread::Stray(word.to_owned())),
                None => return Err(Unread::NotClosed),
            }
        }
    }
}

impl fmt::Display for Asked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}({})", self.name, self.about.join(", "))
    }
}

impl fmt::Display for Unread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unread::NoValue(None) => f.write_str("a value is missing at the end"),
            Unread::NoValue(Some(word)) => write!(f, "a value is wanted where '{word}' stands"),
            Unread::NoComparison => f.write_str(
                "a comparison is wanted: a value, one of == != < <= > >=, and a value",
            ),
            Unread::SingleEquals => f.write_str("two values are compared with '==', not with '='"),
            Unread::Chained => {
                f.write_str("a comparison has two sides: join two comparisons with 'and'")
            }
            Unread::Mixed => f.write_str(
                "'and' and 'or' stand side by side: put brackets round the part that belongs together",
            ),
            Unread::TooDeep => write!(
                f,
                "more than {DEEPEST} brackets and 'not' stand inside each other: say it more simply"
            ),
            Unread::NotClosed => f.write_str("a bracket is not closed"),
            Unread::Stray(word) => write!(f, "'{word}' may not stand here"),
            Unread::NoReading(name) => write!(f, "no reading named '{name}'"),
            Unread::Names { reading, takes: 0 } => write!(f, "{reading}() takes no name"),
            Unread::Names { reading, takes: 1 } => write!(f, "{reading}() takes one name"),
            Unread::Names { reading, takes } => {
                write!(f, "{reading}() takes {takes} names, with a comma between them")
            }
            Unread::NoName(word) => write!(f, "'{word}' cannot be a name"),
            Unread::NotCounted => f.write_str(
                "in quotes stands one reading that gives a whole number or a per cent, and nothing else",
            ),
        }
    }
}
