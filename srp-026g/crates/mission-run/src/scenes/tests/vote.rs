//! The vote under a job's brief, as the panels of those who play it are told. The place 0 is the room's owner.

use super::Show;

/// Each player has said his language, and the job has been picked: its brief is up at second 3.
fn briefed(players: &[(usize, f64)]) -> (Show, Vec<(usize, String)>) {
    briefed_by(0, players)
}

/// The same, the job picked by the player at `picker`.
fn briefed_by(picker: usize, players: &[(usize, f64)]) -> (Show, Vec<(usize, String)>) {
    let (mut show, ()) = Show::of(players);
    for &(place, _) in players {
        show.hears(place, 0.0, "L en");
    }
    // The job is listed once the baker has been asked who he is, and his answer is gone through.
    show.hears(picker, 1.0, "P 1 1");
    show.hears(picker, 1.0, "P 1 0");
    let told = show.hears(picker, 3.0, "P 1 3");
    (show, told)
}

fn to(place: usize, told: &[(usize, String)]) -> Vec<&str> {
    let his = told.iter().filter(|(to, _)| *to == place);
    his.map(|(_, line)| line.as_str()).collect()
}

/// The lines of the vote among them.
fn vote_to(place: usize, told: &[(usize, String)]) -> Vec<&str> {
    let lines = to(place, told).into_iter();
    lines.filter(|line| line.starts_with('V')).collect()
}

#[test]
fn two_near_vote_under_the_brief_and_the_owners_pick_starts() {
    let (mut show, told) = briefed(&[(0, 2.0), (1, 4.0)]);
    // Nine words take 3.15 s to read, so the vote is open 18.15 s.
    assert_eq!(vote_to(0, &told), ["V o 182 182 0* 2|"]);
    assert_eq!(vote_to(1, &told), ["V o 182 182 0 2|"]);
    let told = show.hears(1, 4.0, "P 1 1");
    assert_eq!(vote_to(0, &told), ["V p 1 1|"]);
    assert_eq!(vote_to(1, &told), ["V p 1 1*|"]);
    let told = show.hears(0, 5.0, "P 1 1");
    assert_eq!(vote_to(0, &told), ["V x 1|", "V p 1 1,0*|"]);
    // The answer that won stays lit for a second, and picks change nothing by then.
    assert_eq!(vote_to(0, &show.hears(0, 5.5, "P 1 2")), [""; 0]);
    let told = show.round(6.0);
    assert_eq!(to(1, &told), ["V -|", "S - loner 1 1|Villager|Off you go."]);
}

#[test]
fn the_squad_waits_for_who_is_not_near_and_the_owner_may_vote_without_him() {
    let (mut show, told) = briefed(&[(0, 2.0), (1, 4.0), (2, 50.0)]);
    assert_eq!(vote_to(0, &told), ["V w 2 3 - 2|"]);
    assert_eq!(to(2, &told), ["V a @7|"]);
    // The pick given now counts when the vote opens.
    let told = show.hears(1, 4.0, "P 1 1");
    assert_eq!(vote_to(0, &told), ["V p 1 1|"]);
    let told = show.round(63.0);
    assert_eq!(vote_to(0, &told), ["V w 2 3 0* 2|"]);
    assert_eq!(vote_to(1, &told), ["V w 2 3 0 2|"]);
    // The third answer is the owner's alone to give.
    assert_eq!(show.hears(1, 64.0, "P 1 3"), []);
    let told = show.hears(0, 64.0, "P 1 3");
    assert_eq!(vote_to(0, &told), ["V o 182 182 0* 2|"]);
    assert_eq!(to(2, &told), ["V -|"]);
}

#[test]
fn any_of_those_near_may_vote_without_an_owner_who_is_away() {
    let (mut show, told) = briefed_by(1, &[(0, 50.0), (1, 4.0), (2, 5.0)]);
    assert_eq!(vote_to(2, &told), ["V w 2 3 - 0|"]);
    let told = show.round(63.0);
    assert_eq!(vote_to(1, &told), ["V w 2 3 * 0|"]);
    assert_eq!(vote_to(2, &told), ["V w 2 3 * 0|"]);
}

#[test]
fn whoever_comes_near_hears_the_talk_and_the_vote_opens() {
    let (mut show, _) = briefed(&[(0, 2.0), (1, 50.0)]);
    show.metres.insert(1, 3.0);
    let told = show.round(10.0);
    let his = to(1, &told);
    let talk = ["T 1 loner|Villager", "Q|I will ring it.", "S - loner 1 1|Villager|Mind the rope."];
    assert_eq!(his[..3], talk);
    assert_eq!(vote_to(1, &told), ["V o 182 182 0 2|"]);
}

#[test]
fn whoever_walks_away_while_the_squad_waits_is_waited_for() {
    let (mut show, _) = briefed(&[(0, 2.0), (1, 4.0), (2, 50.0)]);
    show.metres.insert(1, 30.0);
    let told = show.round(10.0);
    assert_eq!(to(1, &told), ["T -|", "V a @7|"]);
    assert_eq!(vote_to(0, &told), ["V w 1 3 - 1,2|"]);
}

#[test]
fn going_back_while_the_squad_waits_is_done_at_once() {
    let (mut show, _) = briefed(&[(0, 2.0), (1, 50.0)]);
    let told = show.hears(0, 4.0, "P 1 2");
    assert_eq!(to(1, &told), ["V -|"]);
    let lines = to(0, &told);
    assert_eq!(lines[..3], ["V -|", "S - loner 1 1|Villager|Mind the rope.", "A 1 g 4|Who are you?"]);
}

#[test]
fn nobodys_pick_in_time_takes_the_bar_away_and_the_next_pick_asks_anew() {
    let (mut show, _) = briefed(&[(0, 2.0), (1, 4.0)]);
    let told = show.round(30.0);
    assert_eq!(vote_to(0, &told), ["V -|"]);
    let told = show.hears(1, 31.0, "P 1 1");
    assert_eq!(vote_to(1, &told), ["V o 182 182 0 2|", "V p 1 1*|"]);
}
