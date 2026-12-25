//! The words of a mission's verdict: the game's own, from its dictionaries, where the panel's time warnings have
//! theirs.

use mission::Language;

use super::super::run::{End, Loss};
use super::dictionary::game_word;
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

/// What a player of this language reads at the end: that the mission is won, or lost and why.
pub(super) fn verdict(end: &End, language: Option<Language>, moment: Moment) -> String {
    match end {
        End::Won => game_word(language, WON).to_owned(),
        End::Lost(Loss::TimeLimit) => game_word(language, LOST_BY_TIME).to_owned(),
        End::Lost(Loss::SquadDown) => game_word(language, LOST_ALL_DOWN).to_owned(),
        End::Lost(Loss::Told(why)) => format!("{}. {}", game_word(language, LOST), filled_in(why, language, moment)),
    }
}

#[cfg(test)]
mod tests {
    use mission::Language;

    use super::{LOST, LOST_ALL_DOWN, LOST_BY_TIME, WON, game_word};

    #[test]
    fn every_dictionary_has_the_verdicts_words() {
        let languages = std::iter::once(None).chain(Language::ALL.into_iter().map(Some));
        for language in languages {
            for key in [WON, LOST, LOST_BY_TIME, LOST_ALL_DOWN] {
                let said = game_word(language, key);
                assert!(!said.is_empty() && said != key, "{language:?} {key}: {said:?}");
            }
        }
        assert_eq!((game_word(None, WON), game_word(None, LOST)), ("Victory", "Defeat"));
        assert_eq!(game_word(Some(Language::German), LOST_BY_TIME), "Niederlage. Die Zeit ist um");
    }

    /// The story's reason follows the word for a loss as the time's own line has it: no blank at an end of a word,
    /// and both lines of a loss begin alike.
    #[test]
    fn a_loss_begins_alike_by_the_time_and_by_the_story() {
        let languages = std::iter::once(None).chain(Language::ALL.into_iter().map(Some));
        for language in languages {
            for key in [WON, LOST, LOST_BY_TIME, LOST_ALL_DOWN] {
                let said = game_word(language, key);
                assert_eq!(said, said.trim(), "{language:?} {key}");
            }
            for key in [LOST_BY_TIME, LOST_ALL_DOWN] {
                let line = game_word(language, key);
                assert!(line.starts_with(&format!("{}.", game_word(language, LOST))), "{language:?}: {line:?}");
            }
        }
    }
}
