use std::time::Duration;

use mission::Who;
use mission::story::Happening;

use super::super::super::meadow::{Bell, Play, name, with_a_foe};

const STAGE: &str = "
    on enter=orchard {
        goto later
    }";
const LATER: &str = "
    on enter=bank {
        win
    }";

fn play(remarks: &str) -> Play {
    let bell = Bell {
        stages: &[("first", STAGE), ("later", LATER)],
        remarks,
        ..Bell::default()
    };
    Play::begin(with_a_foe(bell.compiled()))
}

/// The lines of the remarks that have come due.
fn said(play: &Play) -> Vec<String> {
    let lines = play.round.remarks.iter();
    lines.map(|said| said.line.written().to_owned()).collect()
}

/// A player comes into the bank anew at this second.
fn comes(play: &mut Play, second: u64) {
    let at = Duration::from_secs(second);
    play.happens(at, Happening::Enter { area: name("bank"), who: Who::Humans });
}

#[test]
fn a_remark_is_made_once_on_its_event() {
    let mut play = play("remark view baker enter=bank {\n    line \"Look.\"\n}");
    comes(&mut play, 1);
    comes(&mut play, 30);
    assert_eq!(said(&play), ["Look."]);
    assert_eq!(play.round.remarks[0].speaker, name("baker"));
}

#[test]
fn a_remark_that_is_made_again_never_takes_the_same_line_twice_in_a_row() {
    let mut play = play(
        "remark wait baker enter=bank again=10 {\n    line \"One.\"\n    line \"Two.\"\n    line \"Three.\"\n}",
    );
    for second in 1..400 {
        comes(&mut play, second);
    }
    let said = said(&play);
    assert_eq!(said.len(), 40, "not sooner than its time");
    assert!(said.windows(2).all(|pair| pair[0] != pair[1]), "{said:?}");
    for line in ["One.", "Two.", "Three."] {
        assert!(said.iter().any(|said| said == line), "{line} is drawn too");
    }
}

#[test]
fn a_calm_remark_waits_for_the_fight_to_be_over() {
    let mut play = play(
        "remark calm_one baker enter=bank calm=#true {\n    line \"Calm.\"\n}\n\
         remark any baker enter=bank {\n    line \"Any.\"\n}",
    );
    play.world.fighting.push(name("villagers"));
    comes(&mut play, 1);
    assert_eq!(said(&play), ["Any."]);
    play.world.fighting.clear();
    comes(&mut play, 20);
    assert_eq!(said(&play), ["Any.", "Calm."], "a fight does not use it up");
}

#[test]
fn a_remark_hears_a_story_that_stands_still_in_any_stage() {
    let mut play = play("remark slow baker no-progress=60 {\n    line \"We cannot wait.\"\n}");
    play.happens(Duration::from_secs(5), Happening::Enter { area: name("orchard"), who: Who::Humans });
    play.wait_until(64);
    assert_eq!(said(&play), [""; 0]);
    play.wait_until(200);
    assert_eq!(said(&play), ["We cannot wait."]);
}

#[test]
fn a_dead_man_makes_no_remark() {
    let mut play = play("remark view baker enter=bank {\n    line \"Look.\"\n}");
    play.world.dead.push(name("baker"));
    comes(&mut play, 1);
    assert_eq!(said(&play), [""; 0]);
}

#[test]
fn a_remark_that_warns_of_an_ambush_is_marked_as_such() {
    let remarks = "remark view baker enter=bank {\n    line \"Look.\"\n}\nremark quiet baker enter=shed again=5 {\n    line \"Too quiet.\"\n}";
    let ambush = "ambush den group=villagers {\n    post at=bridge face=tree\n    kill area=bank\n    spring near=4\n    tell remark=quiet\n}";
    let stages = [("first", "\n    on enter=orchard {\n        spring den\n    }\n    on use=far_shed prompt=\"Leave\" {\n        goto later\n    }"), ("later", LATER)];
    let bell = Bell { stages: &stages, remarks, ambush, ..Bell::default() };
    let mut play = Play::begin(with_a_foe(bell.compiled()));
    for (second, area) in [(1, "bank"), (2, "shed")] {
        play.happens(Duration::from_secs(second), Happening::Enter { area: name(area), who: Who::Humans });
    }
    let tells: Vec<bool> = play.round.remarks.iter().map(|said| said.is_tell).collect();
    assert_eq!(tells, [false, true]);
}

#[test]
fn a_remark_of_each_line_once_says_every_line_and_is_then_silent_over_a_restart_too() {
    let mut play = play(
        "remark wait baker enter=bank again=10 each-once=#true {\n    line \"One.\"\n    line \"Two.\"\n}",
    );
    let start = play.run.state().clone();
    // The lines are used up only as they are said: one that is dropped is drawn again.
    comes(&mut play, 1);
    let first = play.round.remarks.pop().expect("due");
    play.run.has_said(&first.name, first.index);
    play.run.put_back(start);
    for second in (20..200).step_by(20) {
        comes(&mut play, second);
        for said in std::mem::take(&mut play.round.remarks) {
            assert_ne!(said.line, first.line, "said before the restart");
            play.run.has_said(&said.name, said.index);
        }
    }
    comes(&mut play, 300);
    assert_eq!(said(&play), [""; 0]);
}
