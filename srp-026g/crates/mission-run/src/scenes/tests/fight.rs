//! A talk and a fight near it, as the panel of the one who plays is told.

use super::{OPENS, PLAYER, Show, TALK, talking};

/// The baker's place in the match.
const BAKER: usize = 7;

/// A show of the baker's talk with this `on-fight` line, or none, that has just begun.
fn with_on_fight(line: &str) -> Show {
    let talk = TALK.replace("on-fight ignore", line);
    Show::of_mission(talking(&talk, "")).0
}

/// What comes of the talk at this second, with these places threatened from then on.
fn threatens(show: &mut Show, second: f64, places: &[usize]) -> Vec<String> {
    show.threatened = places.iter().copied().collect();
    show.at(second)
}

#[test]
fn a_talk_closes_in_a_fight_and_says_again_the_line_that_was_being_said() {
    let mut show = with_on_fight("on-fight pause resume=\"Where was I?\"");
    show.says(3.0, "P 1 1");
    // The first of the two lines of "Why ring it?".
    show.says(6.0, "P 1 2");
    assert_eq!(threatens(&mut show, 6.5, &[PLAYER]), ["T -|"]);
    assert_eq!(show.says(6.6, "P 1 0"), [""; 0]);
    assert_eq!(threatens(&mut show, 7.0, &[]), [""; 0]);
    assert_eq!(show.at(11.5), [""; 0]);
    // It has been quiet for five seconds: a new number for the picks, and the way back into what he said.
    assert_eq!(show.at(11.7), ["T 2 loner|Villager", "S - loner 1 3|Villager|Where was I?"]);
    assert_eq!(show.says(12.0, "P 2 0"), ["S - loner 2 3|Villager|It is noon."]);
    assert_eq!(show.says(13.0, "P 2 0")[0], "S - loner 3 3|Villager|They are hungry.");
}

#[test]
fn a_talk_that_waited_at_its_list_comes_back_to_the_list() {
    // A talk that does not say what a fight does is paused.
    let mut show = with_on_fight("");
    show.says(3.0, "P 1 1");
    assert_eq!(threatens(&mut show, 4.0, &[BAKER]), ["T -|"]);
    assert_eq!(threatens(&mut show, 4.1, &[]), [""; 0]);
    let told = show.at(9.0);
    assert_eq!(
        told[..4],
        [
            "T 2 loner|Villager",
            "Q|Who are you?",
            "S - loner 1 1|Villager|The baker.",
            "A 1 g 4|Who are you?",
        ]
    );
}

#[test]
fn a_talk_that_a_fight_stops_is_cut_for_good() {
    let mut show = with_on_fight("on-fight stop");
    let told = threatens(&mut show, 0.5, &[BAKER]);
    assert_eq!(told[0], "T -|");
    assert!(told.iter().any(|line| line.ends_with("He turns away.")), "{told:?}");
    let later = threatens(&mut show, 20.0, &[]);
    assert!(!later.iter().any(|line| line.starts_with('T')), "{later:?}");
}

#[test]
fn a_talk_does_not_open_while_its_speaker_is_threatened() {
    let talk = TALK.replace("on-fight ignore", "on-fight pause resume=\"So.\"");
    let mut show = Show::threatened_from_the_start(talking(&talk, ""), &[BAKER]);
    assert_eq!(show.says(0.0, "L en"), [""; 0]);
    assert_eq!(threatens(&mut show, 3.0, &[]), [""; 0]);
    // It was never open: it begins with its greeting, not with what is said on coming back.
    let told = show.at(8.0);
    assert_eq!(told[..2], [OPENS, "S - loner 1 1|Villager|Ring it for me."]);
}

#[test]
fn a_talk_that_heeds_no_fight_goes_on_through_one() {
    let mut show = with_on_fight("on-fight ignore");
    assert_eq!(threatens(&mut show, 0.5, &[PLAYER, BAKER]), [""; 0]);
    assert_eq!(show.says(3.0, "P 1 1")[0], "Q|Who are you?");
}
