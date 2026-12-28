//! A question of the story's put inside a short scene: who votes on it, by which time, and what a skip does with it.

use super::*;

const SCENE: &str = "
    mark at=bridge
    needs calm-within=30 together=10 wait=5
    actors baker
    shot close=baker for=3 {
        ask toll baker \"Will you pay?\" vote=#true near=10 no-result=refuse {
            answer pay \"Pay him.\" {
                say baker \"In you go.\"
            }
            answer refuse \"Walk past.\" {
                say baker \"Suit yourself.\"
            }
        }
    }
    shot with=baker side=beside for=3 {
        say baker \"Off you go.\"
    }
    captions-only {
        say baker \"Another time.\"
    }";

fn asked(players: &[usize]) -> Show {
    let stage = "
    on entered {
        show chat
    }
    on done=chat {
        hint \"Go now.\"
    }
    on enter=orchard {
        win
    }";
    let bell = Bell {
        stages: &[("low", stage)],
        cutscene: Some(("chat", SCENE)),
        humans: Some((1, 3)),
        ..Bell::default()
    };
    let near: Vec<(usize, f64)> = players.iter().map(|&place| (place, 2.0)).collect();
    let mut show = Show::in_mission(drawn(bell.compiled()), &near);
    show.goes_on_to(3.0);
    show
}

/// The number that the question takes this panel's picks under.
fn number(show: &mut Show, to: usize) -> u32 {
    let opened = show.lines(to, "T ");
    let line = opened.last().expect("the question");
    line["T ".len()..].split(' ').next().and_then(|number| number.parse().ok()).expect("a number")
}

fn press(show: &mut Show, from: usize, number: u32, row: usize) {
    show.says(from, &format!("P {number} {row}"));
}

/// Goes on until the scene says one of the two answers' lines, and gives it.
fn answered(show: &mut Show, step_ms: u64) -> (String, f64) {
    loop {
        let at = show.at.as_secs_f64();
        assert!(at < 60.0, "no answer");
        show.steps_on_to(at + step_ms as f64 / 1000.0, step_ms);
        if let Some(said) = show.lines(0, "S ").iter().find(|line| line.ends_with("|In you go.") || line.ends_with("|Suit yourself.")) {
            return (said.rsplit('|').next().unwrap_or_default().to_owned(), show.at.as_secs_f64());
        }
    }
}

#[test]
fn alone_the_first_press_is_the_answer_and_the_scene_goes_on() {
    let mut show = asked(&[0]);
    let question = number(&mut show, 0);
    assert_eq!(show.lines(0, "V "), [""; 0], "alone there is no vote");
    press(&mut show, 0, question, 1);
    let (said, at) = answered(&mut show, 100);
    assert_eq!(said, "In you go.");
    assert!(at < 4.0, "{at}");
    show.goes_on_to(20.0);
    assert!(show.camera.is_none() && show.lines(0, "H").iter().any(|line| line.contains("Go now.")));
}

#[test]
fn of_two_the_owner_decides_a_split_vote() {
    let mut show = asked(&[0, 3]);
    let question = number(&mut show, 3);
    press(&mut show, 3, question, 1);
    press(&mut show, 0, question, 2);
    assert_eq!(answered(&mut show, 100).0, "Suit yourself.");
}

#[test]
fn of_three_the_most_votes_win_and_one_who_walked_off_in_the_scene_votes_too() {
    let mut show = asked(&[0, 3, 4]);
    let question = number(&mut show, 4);
    show.ground.metres.insert(4, 40.0);
    press(&mut show, 0, question, 2);
    press(&mut show, 3, question, 1);
    press(&mut show, 4, question, 1);
    assert_eq!(answered(&mut show, 100).0, "In you go.");
}

#[test]
fn of_three_a_player_who_leaves_is_voted_without() {
    let mut show = asked(&[0, 3, 4]);
    let question = number(&mut show, 0);
    press(&mut show, 0, question, 1);
    press(&mut show, 3, question, 1);
    show.ground.metres.remove(&4);
    show.play.panel_leaves(4);
    let (said, at) = answered(&mut show, 100);
    assert_eq!(said, "In you go.");
    assert!(at < 6.0, "{at}");
}

#[test]
fn with_no_press_its_time_ends_it_by_the_scenes_clock() {
    for step_ms in [20, 25] {
        let mut show = asked(&[0, 3]);
        assert!(show.lines(0, "V o").len() == 1, "the vote runs");
        let (said, at) = answered(&mut show, step_ms);
        assert_eq!(said, "Suit yourself.");
        // open from 2.4 s: 15 s and the reading of the question, and then the second in which the answer stays lit
        assert!((19.0..23.0).contains(&at), "{step_ms} ms: {at}");
    }
}

#[test]
fn a_skip_never_skips_it_it_is_asked_in_the_world() {
    let mut show = asked(&[0]);
    number(&mut show, 0);
    show.says(0, "X");
    show.goes_on_to(3.3);
    assert!(show.is_skipped());
    assert_eq!(show.lines(0, "T "), ["T -|"], "not on a black screen");
    show.goes_on_to(6.0);
    assert!(show.camera.is_none());
    // near the speaker, as any question in the world
    let question = number(&mut show, 0);
    press(&mut show, 0, question, 1);
    assert_eq!(answered(&mut show, 100).0, "In you go.");
    show.goes_on_to(20.0);
    assert!(show.lines(0, "H").iter().any(|line| line.contains("Go now.")), "the scene is done after it");
}
