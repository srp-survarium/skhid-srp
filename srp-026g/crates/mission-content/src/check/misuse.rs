use std::fmt;

/// A line that the closed lists do not allow as it stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Misuse {
    /// The lists have no such line in this place.
    NotHere { word: String, context: &'static str },
    /// A line without which its block is not whole.
    Lacks {
        context: &'static str,
        word: &'static str,
    },
    /// A line that stands once, for the second time; `first` is the line of the first.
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
}

/// How a line differs from its form.
#[derive(Clone, Debug, PartialEq)]
pub enum Unlike {
    TooFew,
    TooMany,
    NoSuchKey(String),
    LacksKey(&'static str),
    NoBlock,
    Block,
}

/// What a value is not, with the value as it is written.
#[derive(Clone, Debug, PartialEq)]
pub enum Not {
    AName(String),
    AWholeNumber(String),
    ANumber(String),
    /// A text without its quotes.
    Quoted(String),
    /// A name or a number in quotes.
    Bare(String),
    Under {
        value: String,
        least: f64,
    },
}

impl fmt::Display for Misuse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Misuse::NotHere { word, context } => write!(f, "'{word}' may not stand in {context}"),
            Misuse::Lacks { context, word } => write!(f, "{context} needs a line '{word}'"),
            Misuse::Twice { word, first } => {
                write!(f, "'{word}' stands twice (first at line {first})")
            }
            Misuse::Unlike { word, unlike, form } => {
                match unlike {
                    Unlike::TooFew => write!(f, "{word} needs more values"),
                    Unlike::TooMany => write!(f, "{word} has a value too many"),
                    Unlike::NoSuchKey(key) => write!(f, "{word} has no {key}="),
                    Unlike::LacksKey(key) => write!(f, "{word} needs {key}="),
                    Unlike::NoBlock => write!(f, "{word} needs a block"),
                    Unlike::Block => write!(f, "{word} has no block"),
                }?;
                write!(f, " (it is written: {form})")
            }
            Misuse::Value {
                word,
                key: None,
                not,
            } => write!(f, "{word}: {not}"),
            Misuse::Value {
                word,
                key: Some(key),
                not,
            } => write!(f, "{word} {key}=: {not}"),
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
            Not::Quoted(value) => write!(f, "'{value}' stands without quotes: a text is quoted"),
            Not::Bare(value) => write!(
                f,
                "{value} stands in quotes: a name or a number is never quoted, only a text is"
            ),
            Not::Under { value, least } => {
                write!(f, "{value} is under {least}, the least this may be")
            }
        }
    }
}
