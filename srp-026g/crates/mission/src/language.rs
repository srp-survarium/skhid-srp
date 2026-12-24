use std::fmt;

use serde::{Deserialize, Serialize};

/// A language of the game besides English, in which the missions are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(into = "&'static str", try_from = "String")]
pub enum Language {
    Belarusian,
    Croatian,
    Czech,
    Finnish,
    German,
    Hungarian,
    Polish,
    Portuguese,
    Russian,
    Serbian,
    Ukrainian,
}

impl Language {
    pub const ALL: [Language; 11] = [
        Language::Belarusian,
        Language::Croatian,
        Language::Czech,
        Language::Finnish,
        Language::German,
        Language::Hungarian,
        Language::Polish,
        Language::Portuguese,
        Language::Russian,
        Language::Serbian,
        Language::Ukrainian,
    ];

    /// The language that the game calls so.
    pub fn of(code: &str) -> Option<Language> {
        let mut all = Language::ALL.into_iter();
        all.find(|language| language.code() == code)
    }

    /// The two letters by which the game calls it.
    pub fn code(self) -> &'static str {
        match self {
            Language::Belarusian => "be",
            Language::Croatian => "hr",
            Language::Czech => "cs",
            Language::Finnish => "fi",
            Language::German => "de",
            Language::Hungarian => "hu",
            Language::Polish => "pl",
            Language::Portuguese => "pt",
            Language::Russian => "ru",
            Language::Serbian => "sr",
            Language::Ukrainian => "uk",
        }
    }
}

impl From<Language> for &'static str {
    fn from(language: Language) -> &'static str {
        language.code()
    }
}

impl TryFrom<String> for Language {
    type Error = String;

    fn try_from(code: String) -> Result<Language, String> {
        Language::of(&code).ok_or_else(|| format!("the game has no language '{code}'"))
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}
