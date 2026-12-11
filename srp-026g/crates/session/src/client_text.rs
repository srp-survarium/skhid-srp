//! Text a client sent: the user name it signs in with ([`UserName`]), and
//! how any such text goes into a log line ([`Escaped`]).

#![forbid(unsafe_code)]

use std::fmt;

use unicode_general_category::{GeneralCategory, get_general_category};

/// The longest user name the client sends: its `m_account_email` buffer is
/// 100 bytes, zero-terminated (`../srp-021d/docs/notes/login.md`).
pub const MAX_USER_NAME_LEN: usize = 99;

/// A character that prints nothing of its own: a control character
/// (Unicode category Cc: NUL, tab, CR, LF ...), a format character (Cf:
/// zero-width and bidirectional marks) or a line or paragraph separator
/// (Zl, Zp). No name holds one, and no log line gets one raw.
pub fn is_unprintable(c: char) -> bool {
    matches!(
        get_general_category(c),
        GeneralCategory::Control
            | GeneralCategory::Format
            | GeneralCategory::LineSeparator
            | GeneralCategory::ParagraphSeparator
    )
}

/// The user name an account signs in with, as the client sent it (an email
/// or not), trimmed: UTF-8, 1 to [`MAX_USER_NAME_LEN`] bytes, no
/// [`is_unprintable`] character and no replacement character. Its
/// `Display` is the name itself, safe in a log line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserName(String);

/// Why a user name is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserNameError {
    NotUtf8,
    Empty,
    TooLong,
    /// The first character no name may hold.
    Unprintable(char),
}

impl fmt::Display for UserNameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotUtf8 => f.write_str("not UTF-8"),
            Self::Empty => f.write_str("empty"),
            Self::TooLong => write!(f, "over {MAX_USER_NAME_LEN} bytes"),
            Self::Unprintable(c) => write!(f, "has the character {}", c.escape_unicode()),
        }
    }
}

impl UserName {
    /// The user name field of a sign-in.
    pub fn parse(bytes: &[u8]) -> Result<Self, UserNameError> {
        std::str::from_utf8(bytes)
            .map_err(|_| UserNameError::NotUtf8)?
            .parse()
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// What the account is found by: the name in lower case, so `Stepan`,
    /// `stepan ` and `STEPAN` are one account wherever they sign in from.
    pub fn key(&self) -> String {
        self.0.to_lowercase()
    }

    /// What other players are first shown: the part before an `@`, which
    /// may be empty.
    pub fn shown(&self) -> &str {
        self.0.split('@').next().unwrap_or_default()
    }
}

impl std::str::FromStr for UserName {
    type Err = UserNameError;

    fn from_str(text: &str) -> Result<Self, UserNameError> {
        if let Some(c) = text
            .chars()
            .find(|&c| is_unprintable(c) || c == char::REPLACEMENT_CHARACTER)
        {
            return Err(UserNameError::Unprintable(c));
        }
        let name = text.trim();
        if name.is_empty() {
            return Err(UserNameError::Empty);
        }
        if name.len() > MAX_USER_NAME_LEN {
            return Err(UserNameError::TooLong);
        }
        Ok(Self(name.to_owned()))
    }
}

impl fmt::Display for UserName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Text a client sent, for a log line: as it is, but each
/// [`is_unprintable`] character written as its escape (`\n`, `\t`,
/// `\u{202e}`), so the text stays on its line and shows what it holds.
pub struct Escaped<'a>(pub &'a str);

impl fmt::Display for Escaped<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut rest = self.0;
        while let Some(at) = rest.find(is_unprintable) {
            f.write_str(&rest[..at])?;
            let c = rest[at..].chars().next().unwrap_or_default();
            write!(f, "{}", c.escape_debug())?;
            rest = &rest[at + c.len_utf8()..];
        }
        f.write_str(rest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_names_are_taken_trimmed() {
        for (sent, name) in [
            ("player@example.com", "player@example.com"),
            ("Сталкер", "Сталкер"),
            ("  Stepan Petrovich ", "Stepan Petrovich"),
            ("o'neil$.x_y-z@w", "o'neil$.x_y-z@w"),
            ("名前", "名前"),
        ] {
            assert_eq!(sent.parse::<UserName>().unwrap().as_str(), name);
        }
        let longest = "я".repeat(MAX_USER_NAME_LEN / 2);
        assert!(UserName::parse(longest.as_bytes()).is_ok());
        let name: UserName = "Stepan@Mail.ru".parse().unwrap();
        assert_eq!((name.key().as_str(), name.shown()), ("stepan@mail.ru", "Stepan"));
        assert_eq!("@x".parse::<UserName>().unwrap().shown(), "");
    }

    #[test]
    fn unprintable_bytes_and_invalid_utf8_are_refused() {
        use UserNameError::*;
        for (sent, refusal) in [
            (&b""[..], Empty),
            (b"   ", Empty),
            (b"a\0b", Unprintable('\0')),
            (b"a\nb", Unprintable('\n')),
            (b"a\r", Unprintable('\r')),
            (b"\ta", Unprintable('\t')),
            (b"a\x7f", Unprintable('\x7f')),
            ("a\u{85}".as_bytes(), Unprintable('\u{85}')),
            ("a\u{200b}b".as_bytes(), Unprintable('\u{200b}')),
            ("a\u{202e}b".as_bytes(), Unprintable('\u{202e}')),
            ("\u{feff}a".as_bytes(), Unprintable('\u{feff}')),
            ("a\u{2028}b".as_bytes(), Unprintable('\u{2028}')),
            ("a\u{2029}b".as_bytes(), Unprintable('\u{2029}')),
            ("a\u{fffd}".as_bytes(), Unprintable('\u{fffd}')),
            (b"a\xff", NotUtf8),
            // An encoded surrogate is no UTF-8.
            (b"a\xed\xa0\x80", NotUtf8),
            (b"\xd0", NotUtf8),
        ] {
            assert_eq!(UserName::parse(sent), Err(refusal), "{sent:?}");
        }
        let long = "x".repeat(MAX_USER_NAME_LEN + 1);
        assert_eq!(UserName::parse(long.as_bytes()), Err(TooLong));
    }

    #[test]
    fn escaped_text_stays_on_one_line() {
        let line = format!("Sign-in of {} from 203.0.113.1", Escaped("a\nb\r\tc\u{202e}d\u{2028}"));
        assert_eq!(line, "Sign-in of a\\nb\\r\\tc\\u{202e}d\\u{2028} from 203.0.113.1");
        assert_eq!(line.lines().count(), 1);
        assert!(!line.chars().any(is_unprintable));
        // Ordinary text is written as it is.
        assert_eq!(Escaped("Сталкер 'x' \\n").to_string(), "Сталкер 'x' \\n");
    }
}
