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

    /// How many forms a line with a number has in this language (`LANGUAGE.md` 6.13).
    pub fn forms(self) -> usize {
        match self.plurals() {
            Plurals::OneOrOther => 2,
            Plurals::Portuguese | Plurals::SouthSlavic => 3,
            Plurals::EastSlavic | Plurals::Polish | Plurals::Czech => 4,
        }
    }

    /// Which of those forms says this number, by the rules of Unicode's CLDR.
    pub fn form_of(self, number: i64) -> usize {
        let number = number.unsigned_abs();
        match self.plurals() {
            Plurals::OneOrOther => one_or_other(number),
            Plurals::Portuguese => portuguese(number),
            Plurals::SouthSlavic | Plurals::EastSlavic => slavic_by_the_last_digits(number),
            Plurals::Polish => polish(number),
            Plurals::Czech => czech(number),
        }
    }

    /// Whether the first form is said of other numbers than 1 too, so that it has to say the number.
    pub fn first_form_is_of_more_than_one(self) -> bool {
        matches!(
            self.plurals(),
            Plurals::Portuguese | Plurals::SouthSlavic | Plurals::EastSlavic
        )
    }

    fn plurals(self) -> Plurals {
        match self {
            Language::German | Language::Hungarian | Language::Finnish => Plurals::OneOrOther,
            Language::Portuguese => Plurals::Portuguese,
            Language::Croatian | Language::Serbian => Plurals::SouthSlavic,
            Language::Ukrainian | Language::Russian | Language::Belarusian => Plurals::EastSlavic,
            Language::Polish => Plurals::Polish,
            Language::Czech => Plurals::Czech,
        }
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

/// The families of languages that form their plurals alike.
enum Plurals {
    /// one, other
    OneOrOther,
    /// one, many, other
    Portuguese,
    /// one, few, other
    SouthSlavic,
    /// one, few, many, other: "other" is for fractions, which no line says.
    EastSlavic,
    /// The same four.
    Polish,
    /// one, few, many, other: here "many" is for fractions.
    Czech,
}

fn one_or_other(number: u64) -> usize {
    usize::from(number != 1)
}

/// The game's Portuguese is Brazilian: 0 is one too, and "many" is for whole millions.
fn portuguese(number: u64) -> usize {
    match number {
        0 | 1 => 0,
        millions if millions % 1_000_000 == 0 => 1,
        _ => 2,
    }
}

fn is_few(number: u64) -> bool {
    (2..=4).contains(&(number % 10)) && !(12..=14).contains(&(number % 100))
}

/// 1, 21 and 101 are one; 2 to 4 and 22 to 24 are few.
fn slavic_by_the_last_digits(number: u64) -> usize {
    match number {
        one if one % 10 == 1 && one % 100 != 11 => 0,
        few if is_few(few) => 1,
        _ => 2,
    }
}

/// Only 1 is one.
fn polish(number: u64) -> usize {
    match number {
        1 => 0,
        few if is_few(few) => 1,
        _ => 2,
    }
}

fn czech(number: u64) -> usize {
    match number {
        1 => 0,
        2..=4 => 1,
        _ => 3,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;

    use super::*;

    /// By this name each language of the client's texts says which it is, and the missions' panel asks for it.
    const OWN_CODE: &str = "st_srp_hud_language\t";

    #[test]
    fn the_languages_are_those_of_the_clients_texts() {
        let folder = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../client-patches/localization"
        );
        let files = fs::read_dir(folder)
            .unwrap()
            .map(|file| file.unwrap().path());
        let tables = files.filter(|path| path.extension().is_some_and(|ending| ending == "tsv"));
        let mut told: BTreeMap<String, String> = tables
            .map(|path| {
                let language = path.file_stem().unwrap().to_str().unwrap().to_owned();
                let texts = fs::read_to_string(&path).unwrap();
                let mut codes = texts.lines().filter_map(|row| row.strip_prefix(OWN_CODE));
                (language, codes.next().unwrap().to_owned())
            })
            .collect();
        assert_eq!(told.remove("english").as_deref(), Some("en"));
        let own = Language::ALL.map(|language| {
            let name = format!("{language:?}").to_lowercase();
            (name, language.code().to_owned())
        });
        assert_eq!(told, own.into());
    }

    /// Which form each family says of the numbers where the families part.
    #[test]
    fn each_family_of_languages_picks_its_own_form() {
        const NUMBERS: [i64; 12] = [0, 1, 2, 4, 5, 11, 12, 21, 22, 25, 101, 111];
        for (language, forms, picked) in [
            (Language::German, 2, [1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]),
            (
                Language::Portuguese,
                3,
                [0, 0, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2],
            ),
            (Language::Croatian, 3, [2, 0, 1, 1, 2, 2, 2, 0, 1, 2, 0, 2]),
            (Language::Ukrainian, 4, [2, 0, 1, 1, 2, 2, 2, 0, 1, 2, 0, 2]),
            (Language::Polish, 4, [2, 0, 1, 1, 2, 2, 2, 2, 1, 2, 2, 2]),
            (Language::Czech, 4, [3, 0, 1, 1, 3, 3, 3, 3, 3, 3, 3, 3]),
        ] {
            assert_eq!(
                (
                    language.forms(),
                    NUMBERS.map(|number| language.form_of(number))
                ),
                (forms, picked),
                "{}",
                language.code()
            );
        }
        assert_eq!(Language::Portuguese.form_of(2_000_000), 1);
    }
}
