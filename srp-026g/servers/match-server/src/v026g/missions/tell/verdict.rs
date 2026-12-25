//! The words of a mission's verdict: the game's own, from its dictionaries, where the panel's time warnings have
//! theirs.

use mission::Language;

use super::super::run::{End, Loss};
use super::Moment;
use super::words::filled_in;

/// For so many seconds after its verdict a mission's players read it, and then their match ends.
pub const VERDICT_SECONDS: u64 = 7;

/// The keys of the game's words: the plates of its results screen, and Artifact Hunt's losses by the time and of a
/// whole team.
const WON: &str = "st_victory";
const LOST: &str = "st_defeat";
const LOST_BY_TIME: &str = "st_artefact_hunt_lost_time_out";
const LOST_ALL_DOWN: &str = "st_artefact_hunt_lost_wiped";

macro_rules! dictionary {
    ($file:literal) => {
        include_str!(concat!("../../../../../../client-patches/localization/", $file, ".tsv"))
    };
}

/// The game's dictionary of this language: a line a word, its key and a tab before it.
fn dictionary(language: Option<Language>) -> &'static str {
    match language {
        None => dictionary!("english"),
        Some(Language::Belarusian) => dictionary!("belarusian"),
        Some(Language::Croatian) => dictionary!("croatian"),
        Some(Language::Czech) => dictionary!("czech"),
        Some(Language::Finnish) => dictionary!("finnish"),
        Some(Language::German) => dictionary!("german"),
        Some(Language::Hungarian) => dictionary!("hungarian"),
        Some(Language::Polish) => dictionary!("polish"),
        Some(Language::Portuguese) => dictionary!("portuguese"),
        Some(Language::Russian) => dictionary!("russian"),
        Some(Language::Serbian) => dictionary!("serbian"),
        Some(Language::Ukrainian) => dictionary!("ukrainian"),
    }
}

/// The game's word under this key; the key itself where the dictionary has none, which the tests rule out.
fn word(language: Option<Language>, key: &'static str) -> &'static str {
    let mut lines = dictionary(language).lines();
    lines.find_map(|line| line.strip_prefix(key)?.strip_prefix('\t')).unwrap_or(key)
}

/// What a player of this language reads at the end: that the mission is won, or lost and why.
pub(super) fn verdict(end: &End, language: Option<Language>, moment: Moment) -> String {
    match end {
        End::Won => word(language, WON).to_owned(),
        End::Lost(Loss::TimeLimit) => word(language, LOST_BY_TIME).to_owned(),
        End::Lost(Loss::SquadDown) => word(language, LOST_ALL_DOWN).to_owned(),
        End::Lost(Loss::Told(why)) => format!("{}. {}", word(language, LOST), filled_in(why, language, moment)),
    }
}

#[cfg(test)]
mod tests {
    use mission::Language;

    use super::{LOST, LOST_ALL_DOWN, LOST_BY_TIME, WON, word};

    #[test]
    fn every_dictionary_has_the_verdicts_words() {
        let languages = std::iter::once(None).chain(Language::ALL.into_iter().map(Some));
        for language in languages {
            for key in [WON, LOST, LOST_BY_TIME, LOST_ALL_DOWN] {
                let said = word(language, key);
                assert!(!said.is_empty() && said != key, "{language:?} {key}: {said:?}");
            }
        }
        assert_eq!((word(None, WON), word(None, LOST)), ("Victory", "Defeat"));
        assert_eq!(word(Some(Language::German), LOST_BY_TIME), "Niederlage. Die Zeit ist um");
    }

    /// The story's reason follows the word for a loss as the time's own line has it: no blank at an end of a word,
    /// and both lines of a loss begin alike.
    #[test]
    fn a_loss_begins_alike_by_the_time_and_by_the_story() {
        let languages = std::iter::once(None).chain(Language::ALL.into_iter().map(Some));
        for language in languages {
            for key in [WON, LOST, LOST_BY_TIME, LOST_ALL_DOWN] {
                let said = word(language, key);
                assert_eq!(said, said.trim(), "{language:?} {key}");
            }
            for key in [LOST_BY_TIME, LOST_ALL_DOWN] {
                let line = word(language, key);
                assert!(line.starts_with(&format!("{}.", word(language, LOST))), "{language:?}: {line:?}");
            }
        }
    }
}
