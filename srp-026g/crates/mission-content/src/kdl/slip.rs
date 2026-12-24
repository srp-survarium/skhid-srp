use std::fmt;

use mission::MOST_DIGITS;

use super::DEEPEST;

/// A line that is not of the kind the language allows: the slips a hand is known to make, and what else
/// KDL 2 has and the language has not.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Slip {
    // The line.
    /// A line that ends as Windows ends it.
    CarriageReturn,
    /// `on enter=yard { goto camp }`
    OpenNotLast,
    /// `{` on the line after its node.
    OpenAlone,
    /// `} else {`
    CloseNotAlone,
    /// A `}` with no block open.
    NothingToClose,
    /// A block that is still open at the file's end, by its node's word.
    BlockNotClosed(String),
    /// Too many blocks inside each other.
    TooDeep,
    /// `/-` alone, or before a value.
    OffNotBeforeANode,
    /// A line that begins with a value or a sign.
    NoWord,
    /// `title "One"; about "Two"`
    Semicolon,
    /// `\` at a line's end.
    CarriedOn,
    /// `/* ... */`
    BlockComment,

    // The values.
    /// `restarts: 2`
    Colon(String),
    /// `restarts = 2`
    WordWithEquals(String),
    /// `difficulties easy, normal`
    Comma,
    /// `start at=`
    NoValue(String),
    /// `start =yard`
    NoKey,
    /// `start at=yard at=road`
    NamedTwice(String),
    /// `title"The Errand"`
    NoSpaceAfter(String),
    /// `(u8)5`
    TypeNote,
    /// `if alert(camp) == calm`
    BareCondition,
    /// `#` that begins neither `#true` nor `#false`.
    Hash,
    /// `true`
    BareBool(String),
    /// `#null`, `#inf`, `#nan`, with the `#` or without.
    NoSuchValue(String),

    // Texts.
    TextNotClosed,
    /// `"""`
    LongText,
    /// `#"..."#`
    RawText,
    /// `'...'` or a printed quote.
    OtherQuotes(char),
    /// A backslash before anything but a quote and a backslash.
    Escape(char),
    /// `"He said "no" to me"`, by the text that ended.
    MoreAfterText(String),

    // Names and numbers.
    /// A letter that is not plain Latin, or a blank that is not a space.
    NotLatin(char),
    Character(char),
    Capital(String),
    /// `_camp`
    NoLetterFirst(String),
    /// `10s`, `1st_look`
    NumberWithLetters(String),
    /// `0x19`
    OtherBase(String),
    /// `1_000`
    UnderscoreInNumber(String),
    /// `+5`, `.5`, `007`
    NotPlainNumber(String),
    /// `0.1234567890123456`
    LongNumber(String),
}

impl Slip {
    /// Whether the next lines say nothing new: they most likely have it, too, or what began on this line may go
    /// on over them, and they read as nonsense.
    pub(super) fn runs_on(&self) -> bool {
        matches!(
            self,
            Slip::CarriageReturn
                | Slip::TextNotClosed
                | Slip::LongText
                | Slip::RawText
                | Slip::BlockComment
        )
    }
}

impl fmt::Display for Slip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Slip::CarriageReturn => f.write_str(
                "the lines end as Windows ends them, with CR LF: a mission's files have LF alone, for with the other the same lines have another hash. Set the editor, or git, to LF",
            ),
            Slip::OpenNotLast => {
                f.write_str("one node a line: a block's '{' ends its node's line, and what it holds begins on the next")
            }
            Slip::OpenAlone => {
                f.write_str("a block's '{' stands at the end of its node's line, not on a line of its own")
            }
            Slip::CloseNotAlone => f.write_str("a block closes with a '}' on a line of its own"),
            Slip::NothingToClose => f.write_str("a '}' with no block open"),
            Slip::BlockNotClosed(word) => write!(f, "the block of this '{word}' is not closed"),
            Slip::TooDeep => write!(f, "more than {DEEPEST} blocks stand inside each other"),
            Slip::OffNotBeforeANode => {
                f.write_str("'/-' switches a whole node off: it stands before the node's word, on the same line")
            }
            Slip::NoWord => f.write_str("a line begins with its word"),
            Slip::Semicolon => f.write_str("one node a line: ';' is no part of the language"),
            Slip::CarriedOn => f.write_str("a line is not carried on with '\\': a node stands on one line"),
            Slip::BlockComment => f.write_str("'/* */' is no part of the language: a comment begins with '//'"),

            Slip::Colon(word) => {
                write!(f, "'{word}:' with a colon: a line is a word and its values, 'restarts 2'; ")?;
                f.write_str("a named value is 'key=value'")
            }
            Slip::WordWithEquals(word) => {
                write!(f, "'{word}' begins the line and takes no '=': a line is a word and its values, 'restarts 2'")
            }
            Slip::Comma => {
                f.write_str("values are parted by spaces, not by commas, and a number has a point: 0.5")
            }
            Slip::NoValue(key) => write!(f, "'{key}=' has no value"),
            Slip::NoKey => f.write_str("a '=' stands between a key and its value: key=value"),
            Slip::NamedTwice(key) => write!(f, "'{key}=' stands twice"),
            Slip::NoSpaceAfter(word) => write!(f, "a space is missing after '{word}'"),
            Slip::TypeNote => {
                f.write_str("a type note '(...)' is no part of the language; a condition stands in double quotes")
            }
            Slip::BareCondition => {
                f.write_str("a condition stands in double quotes: if \"alert(camp) == calm\"")
            }
            Slip::Hash => f.write_str("a '#' begins only #true and #false; a comment begins with '//'"),
            Slip::BareBool(word) => write!(f, "'{word}': yes and no are written #true and #false"),
            Slip::NoSuchValue(word) => write!(f, "'{word}' is no value of the language"),

            Slip::TextNotClosed => f.write_str("a text's quote is not closed: a text stands on one line"),
            Slip::LongText => f.write_str("a text over several lines is no part of the language: \"...\" on one line"),
            Slip::RawText => f.write_str("a raw text is no part of the language: \"...\", with \\\" and \\\\ inside"),
            Slip::OtherQuotes(quote) => {
                write!(f, "a text stands in plain double quotes: \"...\"; this line has {quote}")
            }
            Slip::Escape(letter) => {
                write!(f, "'\\{letter}' in a text: only \\\" and \\\\ are written with a backslash")
            }
            Slip::MoreAfterText(text) => {
                write!(f, "the text \"{text}\" ends here and more follows: a quote inside a text is written \\\"")
            }

            Slip::NotLatin(letter) => {
                f.write_str("outside a text only plain Latin letters and spaces stand: this line has ")?;
                let code = u32::from(*letter);
                if letter.is_whitespace() || letter.is_control() || !letter.is_alphanumeric() {
                    write!(f, "the character U+{code:04X}")
                } else {
                    write!(f, "'{letter}' (U+{code:04X}), which may look like one and is not")
                }
            }
            Slip::Character(character) => write!(f, "'{character}' has no meaning outside a text"),
            Slip::Capital(word) => write!(f, "'{word}' has a capital: outside a text all letters are small"),
            Slip::NoLetterFirst(word) => write!(f, "'{word}' does not begin with a letter"),
            Slip::NumberWithLetters(word) => {
                write!(f, "'{word}' is no number and no name: a number has no unit, a name begins with a letter")
            }
            Slip::OtherBase(word) => write!(f, "'{word}': a number is written in tens: 25"),
            Slip::UnderscoreInNumber(word) => write!(f, "'{word}': a number has no '_': 1000"),
            Slip::NotPlainNumber(word) => write!(f, "'{word}': a number is written plainly: 25, -3, 0.5"),
            Slip::LongNumber(word) => write!(f, "'{word}': a number has {MOST_DIGITS} digits at the most, those behind the point among them"),
        }
    }
}
