//! A choice of the story, as the panels of those who make it are told. The place 0 is the room's owner.

use super::*;

/// The baker asks in the second second, and the story says by a hint which answer it was given.
fn asking(is_voted: bool) -> Arc<Drawn> {
    let stage = format!(
        "
    on entered {{
        timer late 100
        do {{
            wait 1
            ask case baker \"Open the case for me?\" vote=#{is_voted} near=10 no-result=keep {{
                answer use \"Use it.\" {{
                    hint \"Used.\"
                }}
                answer keep \"Keep it.\" {{
                    hint \"Kept.\"
                }}
            }}
        }}
    }}
    on timer=late {{
        goto after
    }}"
    );
    let bell = Bell {
        stages: &[("asking", &stage), ("after", "\n    on enter=bank {\n        win\n    }")],
        ..Bell::default()
    };
    drawn(bell.compiled())
}

/// The question is up for these players, who have said their language.
fn asked(is_voted: bool, players: &[(usize, f64)]) -> (Show, Vec<(usize, String)>) {
    let mut show = Show::with(asking(is_voted), players);
    for &(place, _) in players {
        show.hears(place, 0.0, "L en");
    }
    let told = show.round(1.0);
    (show, told)
}

fn to(place: usize, told: &[(usize, String)]) -> Vec<&str> {
    let his = told.iter().filter(|(to, _)| *to == place);
    his.map(|(_, line)| line.as_str()).collect()
}

/// Whether the story was given the answer whose hint says this.
fn says(told: &[(usize, String)], hint: &str) -> bool {
    let end = format!("|{hint}");
    told.iter().any(|(_, line)| line.starts_with("H ") && line.ends_with(&end))
}

const QUESTION: [&str; 4] = [
    "T 1 loner|Villager",
    "S - loner 1 1|Villager|Open the case for me?",
    "A 1 w 2 *|Use it.",
    "A 2 w 2|Keep it.",
];

#[test]
fn the_question_stands_as_the_speakers_words_with_the_answers_under_it() {
    let (_, told) = asked(true, &[(0, 2.0), (1, 4.0)]);
    let his = to(1, &told);
    assert_eq!(his[..4], QUESTION);
    // Five words take 1.75 s to read, so the vote is open 16.75 s.
    assert_eq!(his[4], "V o 168 168 0 2|");
}

#[test]
fn the_most_votes_win() {
    let (mut show, _) = asked(true, &[(0, 2.0), (1, 4.0), (2, 5.0)]);
    show.hears(0, 2.0, "P 1 1");
    show.hears(1, 2.0, "P 1 2");
    let told = show.hears(2, 2.0, "P 1 2");
    assert!(to(1, &told).contains(&"V x 2|"), "{told:?}");
    let told = show.round(3.0);
    assert_eq!(to(1, &told)[..2], ["V -|", "T -|"]);
    assert!(says(&told, "Kept.") && !says(&told, "Used."), "{told:?}");
}

#[test]
fn the_owner_decides_a_tie() {
    let (mut show, _) = asked(true, &[(0, 2.0), (1, 4.0)]);
    show.hears(1, 2.0, "P 1 2");
    let told = show.hears(0, 2.0, "P 1 1");
    assert!(to(1, &told).contains(&"V x 1|"), "{told:?}");
    assert!(says(&show.round(3.0), "Used."));
}

#[test]
fn nobodys_pick_in_time_takes_the_answer_that_the_question_names() {
    let (mut show, _) = asked(true, &[(0, 2.0), (1, 4.0)]);
    assert_eq!(show.round(17.0), []);
    let told = show.round(18.0);
    assert!(to(0, &told).contains(&"V x 2|"), "{told:?}");
    assert!(says(&show.round(19.0), "Kept."));
}

#[test]
fn a_player_who_leaves_takes_his_pick_and_is_waited_for_no_more() {
    let (mut show, _) = asked(true, &[(0, 2.0), (1, 4.0), (2, 5.0)]);
    show.hears(2, 2.0, "P 1 2");
    // Not the owner: with two left, the owner's pick alone would already be the answer.
    show.hears(1, 2.0, "P 1 1");
    show.dead.insert(2);
    let told = show.round(3.0);
    assert_eq!(vote_of(&to(0, &told)), ["V o 148 168 0* 2|", "V p 2 -|"]);
    let told = show.hears(0, 4.0, "P 1 1");
    assert!(to(0, &told).contains(&"V x 1|"), "{told:?}");
    assert!(says(&show.round(5.0), "Used."));
}

fn vote_of<'a>(lines: &[&'a str]) -> Vec<&'a str> {
    lines.iter().copied().filter(|line| line.starts_with('V')).collect()
}

#[test]
fn the_squad_waits_for_who_is_not_near_the_speaker() {
    let (mut show, told) = asked(true, &[(0, 2.0), (1, 15.0)]);
    assert_eq!(vote_of(&to(0, &told)), ["V w 1 2 - 1|"]);
    assert_eq!(to(1, &told), ["V a @7|"]);
    assert_eq!(show.round(60.0), []);
    show.metres.insert(1, 9.0);
    let told = show.round(61.0);
    assert_eq!(to(1, &told)[..4], QUESTION);
}

#[test]
fn without_a_vote_the_first_pick_decides() {
    let (mut show, told) = asked(false, &[(0, 2.0), (1, 4.0)]);
    assert_eq!(to(1, &told), QUESTION);
    let told = show.hears(1, 2.0, "P 1 1");
    assert_eq!(to(0, &told)[0], "T -|");
    assert!(says(&told, "Used."), "{told:?}");
}

#[test]
fn without_a_vote_the_time_runs_from_when_somebody_hears_it() {
    let (mut show, _) = asked(false, &[(0, 15.0)]);
    assert_eq!(show.round(40.0), []);
    show.metres.insert(0, 3.0);
    assert_eq!(show.at(41.0)[..4], QUESTION);
    assert_eq!(show.round(57.0), []);
    assert!(says(&show.round(58.0), "Kept."));
}

#[test]
fn a_speaker_who_is_gone_leaves_the_answer_of_a_time_that_ended() {
    let (mut show, _) = asked(true, &[(0, 2.0), (1, 4.0)]);
    show.is_baker_gone = true;
    let told = show.round(2.0);
    assert!(to(0, &told).contains(&"T -|") && says(&told, "Kept."), "{told:?}");
}

#[test]
fn a_question_whose_stage_ends_leaves_the_panels_unanswered() {
    let (mut show, _) = asked(true, &[(0, 2.0), (1, 15.0)]);
    let told = show.round(101.0);
    assert_eq!(to(0, &told), ["V -|", "T -|"]);
    assert!(!says(&told, "Kept.") && !says(&told, "Used."), "{told:?}");
}
