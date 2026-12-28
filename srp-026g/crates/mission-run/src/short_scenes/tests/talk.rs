//! A talk inside a short scene, with one, two and three players: whose press counts, what each panel is told, and when
//! the scene goes on.

use super::*;

const SCENE: &str = "
    mark at=bridge
    needs calm-within=30 together=10 wait=5
    actors baker
    shot close=baker for=3 {
        talk questions
    }
    shot with=baker side=beside for=3 {
        say baker \"Off you go.\"
    }
    captions-only {
        say baker \"Another time.\"
    }";

const QUESTIONS: &str = "
    staged first-press for=30 idle=12
    topic who \"Who are you?\" {
        shot with=baker side=beside for=4 {
            say baker \"A baker.\"
        }
    }
    topic oven \"Is the oven lit?\" {
        say baker \"Since dawn.\"
    }
    topic key \"Who has the key?\" if=\"asked(oven) == 1\" {
        say baker \"I do.\"
    }
    done \"Nothing else.\"";

/// The place of the topic's shot among the scene's: after the two of its run.
const TOPIC_SHOT: usize = 2;

fn staged(players: &[usize]) -> Show {
    let stage = "
    on entered {
        show chat
    }
    on done=questions {
        hint \"Heard.\"
    }
    on enter=orchard {
        win
    }";
    let bell = Bell {
        stages: &[("low", stage)],
        cutscene: Some(("chat", SCENE)),
        talk: Some(("questions", QUESTIONS)),
        humans: Some((1, 3)),
        ..Bell::default()
    };
    let near: Vec<(usize, f64)> = players.iter().map(|&place| (place, 2.0)).collect();
    let mut show = Show::in_mission(drawn(bell.compiled()), &near);
    show.goes_on_to(3.0);
    show
}

/// The number that the newest list of this player's panel takes picks under, and its rows. None: no list came up since
/// this was last asked.
fn list(show: &mut Show, to: usize) -> Option<(u32, Vec<String>)> {
    let lines = show.lines(to, "");
    let number = lines.iter().rev().find_map(|line| line.strip_prefix("T ")?.split(' ').next()?.parse().ok())?;
    Some((number, lines.into_iter().filter(|line| line.starts_with("A ")).collect()))
}

fn press(show: &mut Show, from: usize, list: u32, row: usize) {
    show.says(from, &format!("P {list} {row}"));
}

fn shot(show: &Show) -> Option<usize> {
    match show.camera {
        Some(Camera::Shot { shot, .. }) => Some(shot),
        _ => None,
    }
}

/// Goes on until the list is up again for this player, by this second at the latest.
fn list_again(show: &mut Show, to: usize, by: f64) -> (u32, Vec<String>) {
    let mut at = show.at.as_secs_f64();
    loop {
        at += 0.1;
        assert!(at <= by, "no list by {by} s");
        show.goes_on_to(at);
        if let Some(list) = list(show, to) {
            return list;
        }
    }
}

#[test]
fn alone_the_answer_plays_in_its_shot_and_the_asked_row_is_grey_after_it() {
    let mut show = staged(&[0]);
    let (first, rows) = list(&mut show, 0).expect("the list");
    assert_eq!(rows, ["A 1 w 3 *|Who are you?", "A 2 w 3|Is the oven lit?", "A 3 w 3|Nothing else."]);
    assert_eq!(shot(&show), Some(0), "the scene waits in its shot");
    press(&mut show, 0, first, 1);
    assert_eq!(show.lines(0, "C "), ["C 0*|Who are you?"]);
    show.goes_on_to(4.5);
    assert_eq!(shot(&show), Some(TOPIC_SHOT));
    // a press on the list that has gone is dropped
    press(&mut show, 0, first, 2);
    assert_eq!(show.lines(0, "C "), [""; 0]);
    let (second, rows) = list_again(&mut show, 0, 12.0);
    assert!(second > first);
    assert_eq!(rows, ["A 1 g 3|Who are you?", "A 2 w 3 *|Is the oven lit?", "A 3 w 3|Nothing else."]);
    assert_eq!(shot(&show), Some(0), "back to the picture in which he was asked");
    // the asked one cannot be asked again
    press(&mut show, 0, second, 1);
    assert_eq!(show.lines(0, "C "), [""; 0]);
    press(&mut show, 0, second, 3);
    show.goes_on_to(show.at.as_secs_f64() + 0.3);
    assert_eq!(shot(&show), Some(1), "alone, done ends it at once");
    assert!(show.lines(0, "H").iter().any(|line| line.contains("Heard.")));
}

#[test]
fn the_answer_begins_a_beat_after_the_pick_and_no_press_is_taken_in_it() {
    for step_ms in [20, 25] {
        // the shortest beat, before an answer in its own shot; and a question that takes longer to read
        for (row, beat) in [(1, 1.2), (2, 1.4)] {
            let mut show = staged(&[0, 3]);
            let (first, _) = list(&mut show, 0).expect("the list");
            let picked = show.at.as_secs_f64();
            show.spoken_lines(0);
            show.spoken_lines(3);
            press(&mut show, 0, first, row);
            let q0 = show.spoken_lines(0);
            let q3 = show.spoken_lines(3);
            assert!(q0.iter().any(|line| line.starts_with("V 0|player/")), "{step_ms} ms, row {row}: {q0:?}");
            assert!(q3.iter().any(|line| line.starts_with("V 0|player/")), "{step_ms} ms, row {row}: {q3:?}");
            show.lines(0, "");
            show.steps_on_to(picked + beat - 0.1, step_ms);
            press(&mut show, 3, first, 3);
            assert_eq!(shot(&show), Some(0), "{step_ms} ms: still the picture in which he was asked");
            let early = show.lines(0, "");
            assert!(!early.iter().any(|line| line.starts_with("S ") || line.starts_with("V ")), "{early:?}");
            show.steps_on_to(picked + beat + 0.1, step_ms);
            let answer = show.lines(0, "");
            assert!(answer.iter().any(|line| line.starts_with("S ")), "{step_ms} ms, row {row}: {answer:?}");
        }
    }
}

#[test]
fn of_two_the_first_press_wins_and_done_is_each_ones_own() {
    let mut show = staged(&[0, 3]);
    let (first, _) = list(&mut show, 0).expect("the list");
    // both at one moment: the one that the server hears first
    press(&mut show, 3, first, 2);
    press(&mut show, 0, first, 1);
    assert_eq!(show.lines(0, "C "), ["C 3|Is the oven lit?"]);
    assert_eq!(show.lines(3, "C ").last().map(String::as_str), Some("C 3*|Is the oven lit?"));
    // a topic with no shot keeps the camera, and what it brings about shows after the answer
    let (second, rows) = list_again(&mut show, 0, 12.0);
    assert_eq!(rows[..3], ["A 1 w 4 *|Who are you?", "A 2 g 4|Is the oven lit?", "A 3 w 4|Who has the key?"]);
    press(&mut show, 0, second, 4);
    assert_eq!(show.lines(0, "V p"), ["V p 4 0*|"]);
    assert_eq!(show.lines(0, "C w"), ["C w 3|"]);
    assert_eq!(show.lines(3, "V p"), ["V p 4 0|"]);
    assert_eq!(show.lines(3, "C w"), [""; 0]);
    // the other still asks, and both hear it
    press(&mut show, 3, second, 1);
    assert_eq!(show.lines(0, "C "), ["C 3|Who are you?"]);
    let (third, rows) = list_again(&mut show, 0, 30.0);
    assert_eq!(rows[3], "A 4 g 4|Nothing else.", "done stays done");
    assert_eq!(shot(&show), Some(0));
    press(&mut show, 3, third, 4);
    show.goes_on_to(show.at.as_secs_f64() + 0.3);
    assert_eq!(shot(&show), Some(1));
    assert_eq!(show.lines(3, "C ").last().map(String::as_str), Some("C -|"));
}

#[test]
fn of_three_a_player_who_leaves_is_waited_for_no_more() {
    let mut show = staged(&[0, 3, 4]);
    let (first, _) = list(&mut show, 0).expect("the list");
    press(&mut show, 0, first, 3);
    press(&mut show, 3, first, 3);
    show.goes_on_to(4.0);
    assert_eq!(shot(&show), Some(0));
    assert_eq!(show.lines(0, "C w"), ["C w 3,4|", "C w 4|"]);
    show.ground.metres.remove(&4);
    show.play.panel_leaves(4);
    // the rest of the shot's own time, and no longer
    show.goes_on_to(6.0);
    assert_eq!(shot(&show), Some(1));
}

#[test]
fn twelve_seconds_with_no_press_end_it_counted_from_when_the_list_is_back() {
    for step_ms in [20, 25] {
        let mut show = staged(&[0, 3]);
        let (first, _) = list(&mut show, 0).expect("the list");
        show.steps_on_to(10.0, step_ms);
        press(&mut show, 0, first, 2);
        let (_, _) = list_again(&mut show, 0, 25.0);
        let back = show.at.as_secs_f64();
        show.steps_on_to(back + 11.8, step_ms);
        assert_eq!(shot(&show), Some(0), "{step_ms} ms");
        show.steps_on_to(back + 12.3, step_ms);
        assert_eq!(shot(&show), Some(1), "{step_ms} ms");
    }
}

#[test]
fn after_its_whole_time_no_question_is_taken_and_a_begun_answer_is_heard() {
    let mut show = staged(&[0]);
    let (first, _) = list(&mut show, 0).expect("the list");
    let opened = 2.5;
    // Done presses of nobody else: the list is kept up by no one's silence until just before the whole time is over.
    show.goes_on_to(opened + 9.0);
    press(&mut show, 0, first, 2);
    let (second, _) = list_again(&mut show, 0, 30.0);
    show.goes_on_to(show.at.as_secs_f64() + 9.0);
    press(&mut show, 0, second, 3);
    let (third, _) = list_again(&mut show, 0, opened + 29.0);
    show.goes_on_to(opened + 29.5);
    press(&mut show, 0, third, 1);
    show.goes_on_to(opened + 31.0);
    assert_eq!(shot(&show), Some(TOPIC_SHOT), "it is heard to its end");
    show.goes_on_to(opened + 36.0);
    assert_eq!(list(&mut show, 0), None);
    assert!(matches!(shot(&show), Some(1) | None));
}

#[test]
fn a_skip_drops_the_questions_and_the_talk_counts_as_held() {
    let mut show = staged(&[0, 3]);
    show.lines(3, "");
    show.says(0, "X");
    show.goes_on_to(3.3);
    assert!(show.is_skipped());
    assert_eq!(show.lines(3, "T"), ["T -|"]);
    show.goes_on_to(8.0);
    assert_eq!((show.camera, list(&mut show, 3)), (None, None));
}

#[test]
fn a_new_panel_is_shown_the_list_and_a_restart_takes_it_away() {
    let mut show = staged(&[0]);
    let kept = show.play.keep();
    let (first, _) = list(&mut show, 0).expect("the list");
    show.play.panel_leaves(0);
    show.says(0, "L en");
    let (again, rows) = list(&mut show, 0).expect("the list, for the new panel");
    assert_eq!((again, rows.len()), (first, 3));
    show.play.put_back(kept);
    show.goes_on_to(3.3);
    let told = show.lines(0, "T");
    assert_eq!(told.first().map(String::as_str), Some("T -|"), "{told:?}");
}

#[test]
fn asking_the_last_remaining_topic_does_not_flash_the_list_camera() {
    let mut show = staged(&[0]);
    let (first, _) = list(&mut show, 0).expect("the list");
    // Ask oven (unlocks key), then key, then who (last visible topic, with a shot).
    press(&mut show, 0, first, 2);
    let (second, _) = list_again(&mut show, 0, 12.0);
    press(&mut show, 0, second, 3);
    let (third, _) = list_again(&mut show, 0, 20.0);
    press(&mut show, 0, third, 1);
    let picked = show.at.as_secs_f64();
    show.steps_on_to(picked + 1.5, 25);
    assert_eq!(shot(&show), Some(TOPIC_SHOT), "last topic plays its own shot");
    // After the topic's shot ends, it must NOT flash back to shot 0 (the list picture) before moving on.
    let mut saw_list_cam = false;
    let mut at = show.at.as_secs_f64();
    while at < picked + 6.5 {
        at += 0.05;
        show.goes_on_to(at);
        if shot(&show) == Some(0) {
            saw_list_cam = true;
            break;
        }
    }
    assert!(!saw_list_cam, "last topic flashed back to the list camera shot 0");
}
