//! A line of text that somebody speaks, as a game is to play it: beside its caption the game is told which
//! recording says it and where it is heard from. A game that has no such recording shows the text alone.

use mission::{Speaker, Text, TextHash};

use super::{Moment, words::filled_in};

/// The most letters of its first words that a recording's name keeps.
const FIRST_WORDS: usize = 20;
/// The letters of the digest of the whole line that end its name.
const DIGEST: usize = 8;

/// A recording's name, under its speaker's folder: the first words of the English line and a digest of all of
/// it, so that a line whose words change has another name.
fn file_of(who: &str, english: &str) -> String {
    let lower = english.to_ascii_lowercase();
    let mut name = String::new();
    for word in lower.split(|letter: char| !letter.is_ascii_alphanumeric()).filter(|word| !word.is_empty()) {
        if name.len() + word.len() >= FIRST_WORDS {
            break;
        }
        name.push_str(word);
        name.push('_');
    }
    let digest = TextHash::of(english).to_string();
    format!("{who}/{name}{}", &digest[..DIGEST])
}

/// The line for the panel of the player at `to`: `V <place>|<recording>`. The place is the match's place of a
/// speaker who is near enough to be heard from where he stands, `within` so many metres; `-` for one who comes by radio.
pub(crate) fn play_line(speaker: &Speaker, line: &Text, to: usize, within: f64, moment: Moment) -> String {
    let (who, place) = match speaker {
        Speaker::Radio => ("radio".to_owned(), None),
        Speaker::Station(name) => (name.to_string(), None),
        Speaker::Character(name) => {
            let is_near = moment.around.distance(to, name).is_some_and(|metres| metres <= within);
            (name.to_string(), is_near.then(|| moment.around.place_of(name)).flatten())
        }
    };
    let place = place.map_or_else(|| "-".to_owned(), |place| place.to_string());
    format!("V {place}|{}", file_of(&who, &filled_in(line, None, moment)))
}

/// The line for a staged-talk question spoken by the asking player during the beat before the answer shot.
pub(crate) fn play_player_line(asker: Option<usize>, line: &Text, moment: Moment) -> String {
    let place = asker.map_or_else(|| "-".to_owned(), |place| place.to_string());
    format!("V {place}|{}", file_of("player", &filled_in(line, None, moment)))
}

#[cfg(test)]
mod tests {
    use super::*;

    // the tool that makes the recordings names them by the same rule: these are its names too
    #[test]
    fn a_recording_is_named_by_its_speaker_its_first_words_and_all_of_its_line() {
        assert_eq!(file_of("hawk", "Here. The relay goes in the nave."), "hawk/here_the_relay_goes_2b16b84d");
        assert_eq!(file_of("radio", "Unbelievably extraordinarily so."), "radio/unbelievably_85b22d13");
    }
}
