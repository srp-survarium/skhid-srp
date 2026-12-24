use std::fmt;

use serde::{Deserialize, Serialize};

/// The name an author gives a thing: small Latin letters, digits and `_`, beginning with a letter.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Name(String);

impl Name {
    pub fn new(word: &str) -> Option<Name> {
        let begins = word.starts_with(|c: char| c.is_ascii_lowercase());
        let goes_on = word
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        (begins && goes_on).then(|| Name(word.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<Name> for String {
    fn from(name: Name) -> String {
        name.0
    }
}

impl TryFrom<String> for Name {
    type Error = String;

    fn try_from(word: String) -> Result<Name, String> {
        Name::new(&word).ok_or_else(|| format!("'{word}' is no name"))
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::Name;

    #[test]
    fn a_name_is_small_letters_digits_and_underscores_after_a_letter() {
        for word in ["a", "mill_way_3"] {
            assert_eq!(Name::new(word).unwrap().as_str(), word);
        }
        for word in [
            "",
            "_camp",
            "3_camps",
            "Camp",
            "west-way",
            "thing:case",
            "\u{441}amp",
        ] {
            assert_eq!(Name::new(word), None, "{word}");
        }
    }
}
