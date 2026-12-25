use std::fmt;

use mission::text::Garbled;

use crate::condition::Unread;
use crate::lists::lists;

/// A line that the closed lists do not allow as it stands.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Misuse {
    /// The lists have no such line in this block.
    NotHere { word: String, block: &'static str },
    /// A line without which its block is not whole.
    Lacks {
        block: &'static str,
        word: &'static str,
    },
    /// A line that stands once at the most, for the second time; `first` is the line of the first.
    Twice { word: &'static str, first: u32 },
    /// The line has not the parts of its `form`.
    Unlike {
        word: &'static str,
        unlike: Unlike,
        form: String,
    },
    /// A value that is not of its kind; `key` is that of a named value.
    Value {
        word: &'static str,
        key: Option<&'static str>,
        not: Not,
    },
    /// A key that the line had once.
    Gone {
        word: &'static str,
        key: &'static str,
        /// What to write now.
        instead: &'static str,
    },
    /// `when=` beside another event, where `if=` was meant.
    WhenForIf,
    /// A block of names holds something else.
    NoSingleName,
    /// A form that nothing is built for, in a file of format 1; `later`: what will be built with it.
    Proposed { form: String, later: &'static str },
}

/// How a line differs from its form.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Unlike {
    TooFew,
    TooMany,
    NoSuchKey(String),
    LacksKey(&'static str),
    NoBlock,
    Block,
    /// So many events, in place of one.
    Events(usize),
}

/// What a value is not, with the value as it is written.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Not {
    AName(String),
    AWholeNumber(String),
    ANumber(String),
    ABool(String),
    AFlag(String),
    ASpan(String),
    /// No word of this list.
    OneOf {
        value: String,
        list: &'static str,
    },
    /// A text without its quotes.
    Quoted(String),
    /// A name or a number in quotes.
    Bare(String),
    /// Quotes with no name between them.
    Empty,
    /// Neither a condition nor, where one may be counted, a reading.
    ACondition(Unread),
    /// No line that a player can read.
    AShownText(Garbled),
    /// More letters than its place on the screen has.
    TooLong {
        letters: usize,
        most: usize,
    },
    Under {
        value: String,
        least: f64,
    },
    Over {
        value: String,
        most: f64,
    },
}

impl fmt::Display for Misuse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Misuse::NotHere { word, block } => write!(f, "'{word}' may not stand in a block '{block}'"),
            Misuse::Lacks { block, word } => write!(f, "the block '{block}' needs a line '{word}'"),
            Misuse::Twice { word, first } => write!(f, "'{word}' stands twice (first at line {first})"),
            Misuse::Unlike { word, unlike, form } => {
                match unlike {
                    Unlike::TooFew => write!(f, "{word} needs more values"),
                    Unlike::TooMany => write!(f, "{word} has a value too many"),
                    Unlike::NoSuchKey(key) => write!(f, "{word} has no {key}="),
                    Unlike::LacksKey(key) => write!(f, "{word} needs {key}="),
                    Unlike::NoBlock => write!(f, "{word} needs a block"),
                    Unlike::Block => write!(f, "{word} has no block"),
                    Unlike::Events(events) => write!(f, "{word} names exactly one event, this one {events}"),
                }?;
                write!(f, " (it is written: {form})")
            }
            Misuse::Value { word, key: None, not } => write!(f, "{word}: {not}"),
            Misuse::Value { word, key: Some(key), not } => write!(f, "{word} {key}=: {not}"),
            Misuse::Gone { word, key, instead } => write!(f, "{word} {key}= is gone: {instead}"),
            Misuse::WhenForIf => {
                f.write_str("'when=' is an event of its own (\"on when=...\"); a condition beside an event is if=")
            }
            Misuse::NoSingleName => f.write_str("each line of this block is one name and nothing else"),
            Misuse::Proposed { form, later } => {
                write!(f, "{form} is proposed: a file of format 1 may not use it (built later: {later})")
            }
        }
    }
}

impl fmt::Display for Not {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Not::AName(value) => {
                write!(
                    f,
                    "'{value}' cannot be a name: a name is made of small letters, digits and _, "
                )?;
                f.write_str("and begins with a letter")
            }
            Not::AWholeNumber(value) => write!(f, "'{value}' is no whole number"),
            Not::ANumber(value) => write!(f, "'{value}' is no number"),
            Not::ABool(value) => write!(f, "'{value}' is neither #true nor #false"),
            Not::AFlag(value) => write!(f, "'{value}' is neither an x nor left empty"),
            Not::ASpan(value) => write!(
                f,
                "{value} is no span: two numbers in quotes, the lower one first"
            ),
            Not::OneOf { value, list } => {
                let words: Vec<&str> = lists().words(list).iter().map(|word| word.word).collect();
                write!(f, "'{value}' is none of {list}: {}", words.join(" "))
            }
            Not::Quoted(value) => write!(
                f,
                "'{value}' stands without quotes: it is written in quotes"
            ),
            Not::Bare(value) => write!(
                f,
                "{value} stands in quotes: a name or a number is never quoted, only a text is"
            ),
            Not::ACondition(why) => why.fmt(f),
            Not::AShownText(why) => why.fmt(f),
            Not::TooLong { letters, most } => {
                write!(f, "{letters} letters, and the screen holds {most}")
            }
            Not::Empty => f.write_str("there is no name between the quotes"),
            Not::Under { value, least } => {
                write!(f, "{value} is under {least}, the least this may be")
            }
            Not::Over { value, most } => write!(f, "{value} is over {most}, the most this may be"),
        }
    }
}
