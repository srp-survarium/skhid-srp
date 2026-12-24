//! A condition as it is written: its comparisons and what joins them. Whether its names are given is not asked
//! here.

use std::fmt;
use std::iter::Peekable;
use std::vec::IntoIter;

use super::Comparison;
use crate::check::fits_name;
use crate::forms::ReadingKind;
use crate::kdl::{Number, plain_number};
use crate::lists::{Kind, Reading, lists};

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
    /// Something else than a reading that gives a number, where one is to be counted.
    NotCounted,
}

const JOINS: [&str; 2] = ["and", "or"];

impl Written {
    pub fn read(text: &str) -> Result<Written, Unread> {
        let mut words = Words::of(text);
        let written = words.joined()?;
        words.end(written)
    }
}

impl Asked {
    /// The one reading of a value that is counted.
    pub fn counted(text: &str) -> Result<Asked, Unread> {
        let mut words = Words::of(text);
        match words.side()? {
            Side::Reading(asked) if matches!(asked.form.gives, Kind::Number(..)) => {
                words.end(asked)
            }
            _ => Err(Unread::NotCounted),
        }
    }
}

/// The words and signs of a condition that are still to be read.
struct Words<'a>(Peekable<IntoIter<&'a str>>);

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
        Words(words.into_iter().peekable())
    }

    fn end<T>(mut self, read: T) -> Result<T, Unread> {
        match self.0.next() {
            Some(word) => Err(Unread::Stray(word.to_owned())),
            None => Ok(read),
        }
    }

    /// Parts with one `and` or one `or` between any two of them.
    fn joined(&mut self) -> Result<Written, Unread> {
        let mut parts = vec![self.part()?];
        let first = self.0.next_if(|word| JOINS.contains(word));
        let mut join = first;
        while let Some(word) = join {
            if first != Some(word) {
                return Err(Unread::Mixed);
            }
            parts.push(self.part()?);
            join = self.0.next_if(|word| JOINS.contains(word));
        }
        Ok(match first {
            None => parts.remove(0),
            Some("and") => Written::All(parts),
            Some(_) => Written::Any(parts),
        })
    }

    fn part(&mut self) -> Result<Written, Unread> {
        if self.0.next_if_eq(&"not").is_some() {
            return Ok(Written::Not(Box::new(self.part()?)));
        }
        if self.0.next_if_eq(&"(").is_some() {
            let inner = self.joined()?;
            return match self.0.next() {
                Some(")") => Ok(inner),
                Some(word) => Err(Unread::Stray(word.to_owned())),
                None => Err(Unread::NotClosed),
            };
        }
        self.compared()
    }

    fn compared(&mut self) -> Result<Written, Unread> {
        let left = self.side()?;
        let is = match self.0.next() {
            Some("=") => return Err(Unread::SingleEquals),
            sign => sign.and_then(Comparison::of).ok_or(Unread::NoComparison)?,
        };
        let right = self.side()?;
        let more = self.0.peek().copied().and_then(Comparison::of);
        if more.is_some() {
            return Err(Unread::Chained);
        }
        Ok(Written::Compared { left, is, right })
    }

    fn side(&mut self) -> Result<Side, Unread> {
        let word = self.0.next();
        let value = word.filter(|word| {
            let begins = |c: char| c.is_alphanumeric() || c == '-';
            word.starts_with(begins) && !JOINS.contains(word) && *word != "not"
        });
        let word = value.ok_or_else(|| Unread::NoValue(word.map(str::to_owned)))?;
        if self.0.next_if_eq(&"(").is_some() {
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
        Ok(Asked { kind, form, about })
    }

    /// Names with commas between them, and the closing bracket.
    fn about(&mut self) -> Result<Vec<&'a str>, Unread> {
        if self.0.next_if_eq(&")").is_some() {
            return Ok(Vec::new());
        }
        let mut names = Vec::new();
        loop {
            names.push(self.0.next().ok_or(Unread::NotClosed)?);
            match self.0.next() {
                Some(",") => {}
                Some(")") => return Ok(names),
                Some(word) => return Err(Unread::Stray(word.to_owned())),
                None => return Err(Unread::NotClosed),
            }
        }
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
                "in quotes stands one reading that gives a number, and nothing else",
            ),
        }
    }
}
