//! A scene in the world as the story plays it: once, by those who hold its posts, to its end or cut with its stage.

use std::time::Duration;

use mission::story::Deed;
use mission::words::GoPace;
use mission::{Played, Who};

use super::super::meadow::{Bell, Play, name};

/// The stage `low` plays the scene `chat` as it begins and once more at the orchard, and leaves at the bank.
const LOW: &str = "
    on entered {
        play chat
    }
    on enter=orchard {
        play chat
    }
    on done=chat {
        add rung 1
    }
    on enter=bank {
        goto high
    }";

const HIGH: &str = "
    on use=tree prompt=\"Leave\" if=\"rung == 99 and tolled == 99\" {
        set rung 0
        set tolled 0
        win
    }";

const CHAT: &str = "
    role keeper holder-of=door if-nobody=skip
    cleanup {
        set tolled 9
    }
    add tolled 1
    wait 5
    add tolled 1";

/// The man who holds the post `door`.
const KEEPER: usize = 3;

fn play(scene: &str, is_held: bool) -> Play {
    let bell = Bell {
        head: "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99",
        stages: &[("low", LOW), ("high", HIGH)],
        scene: Some(("chat", scene)),
        ..Bell::default()
    };
    Play::with_posts(&bell, is_held.then_some(("door", KEEPER)))
}

fn chat() -> Played {
    Played::Scene(name("chat"))
}

fn releases(play: &Play) -> usize {
    let is_release = |deed: &&Deed| **deed == Deed::Release(Who::Character(name("keeper")));
    play.round.deeds.iter().filter(is_release).count()
}

#[test]
fn a_scene_plays_once_and_its_end_is_heard() {
    let mut play = play(CHAT, true);
    assert_eq!((play.fact("tolled"), play.fact("rung")), (1, 0));
    assert_eq!(play.run.parts().get(&name("keeper")), Some(&KEEPER));
    assert_eq!(play.run.playing_now().collect::<Vec<_>>(), [&chat()]);
    play.wait_until(6);
    assert_eq!((play.fact("tolled"), play.fact("rung")), (2, 1));
    assert_eq!(releases(&play), 1);
    play.enter(7, "orchard");
    assert_eq!((play.fact("tolled"), play.fact("rung")), (2, 1));
}

#[test]
fn a_scene_with_an_empty_post_is_skipped_and_nothing_waits_for_it() {
    let play = play(CHAT, false);
    assert_eq!((play.fact("tolled"), play.fact("rung")), (0, 1));
    assert_eq!(releases(&play), 0);
}

#[test]
fn a_scene_that_its_stage_ends_is_cut_and_cleans_up() {
    let mut play = play(CHAT, true);
    play.enter(1, "bank");
    assert_eq!((play.fact("tolled"), play.fact("rung")), (9, 0));
    assert_eq!(releases(&play), 1);
    assert_eq!(play.run.playing_now().count(), 0);
}

#[test]
fn a_do_in_a_scene_is_a_part_of_it() {
    let scene = "
    do {
        wait 8
        set tolled 3
    }
    set tolled 1";
    let mut play = play(scene, true);
    play.wait_until(5);
    assert_eq!((play.fact("tolled"), play.fact("rung")), (1, 0));
    play.wait_until(9);
    assert_eq!((play.fact("tolled"), play.fact("rung")), (3, 1));
}

#[test]
fn a_held_scene_waits_and_says_its_last_line_again() {
    let scene = "
    role keeper holder-of=door if-nobody=skip
    say keeper \"Anything on the road?\"
    set tolled 1";
    let mut play = play(scene, true);
    play.run.time_lines(Duration::ZERO, [Duration::from_secs(2)]);
    play.run.hold(&chat(), Duration::ZERO);
    play.wait_until(4);
    assert_eq!(play.fact("tolled"), 0);
    let said = |play: &Play| {
        let is_said = |deed: &&Deed| matches!(deed, Deed::Say { .. });
        play.round.deeds.iter().filter(is_said).count()
    };
    assert_eq!(said(&play), 1);
    play.run.take_up(&chat(), None, Duration::from_secs(4));
    play.wait_until(5);
    assert_eq!(said(&play), 2);
    play.run.time_lines(Duration::from_secs(5), [Duration::from_secs(1)]);
    play.wait_until(7);
    assert_eq!((play.fact("tolled"), play.fact("rung")), (1, 1));
}

#[test]
fn a_scene_broken_off_cleans_up_and_is_not_done() {
    let mut play = play(CHAT, true);
    let broken = play.run.break_off(&chat(), Duration::from_secs(1), &play.world);
    play.round.append(broken);
    play.wait_until(8);
    assert_eq!((play.fact("tolled"), play.fact("rung")), (9, 0));
    assert_eq!(releases(&play), 1);
}

#[test]
fn a_scene_whose_actor_dies_is_cut_and_goes_where_on_dead_says() {
    let scene = "
    actors baker
    on-dead stop goto=high
    cleanup {
        set tolled 9
    }
    wait 5
    add tolled 1";
    let mut play = play(scene, false);
    play.world.dead.push(name("baker"));
    play.wait_until(8);
    assert_eq!((play.fact("tolled"), play.fact("rung")), (9, 0));
    assert_eq!(play.run.state().stage.as_str(), "high");
}

/// The baker walks to the weir and has ten seconds for it.
const WALK: &str = "
    actors baker
    go baker to=weir timeout=10 pace=run {
        on-timeout {
            set tolled 9
        }
    }
    add tolled 1";

#[test]
fn a_go_waits_until_the_man_is_there() {
    let mut play = play(WALK, false);
    let sent = Deed::Go { who: name("baker"), to: name("weir"), pace: Some(GoPace::Run) };
    assert!(play.round.deeds.contains(&sent), "{:?}", play.round.deeds);
    play.wait_until(4);
    assert_eq!(play.fact("tolled"), 0);
    play.run.arrived(&name("baker"), &name("weir"));
    play.wait_until(5);
    assert_eq!((play.fact("tolled"), play.fact("rung")), (1, 1));
}

#[test]
fn a_go_that_takes_too_long_does_what_on_timeout_says_first() {
    let mut play = play(WALK, false);
    play.wait_until(9);
    assert_eq!(play.fact("tolled"), 0);
    play.wait_until(11);
    assert_eq!(play.fact("tolled"), 10);
}

#[test]
fn a_held_walk_keeps_the_time_that_it_had_left() {
    let mut play = play(WALK, false);
    play.wait_until(4);
    play.run.hold(&chat(), Duration::from_secs(4));
    play.wait_until(20);
    play.run.take_up(&chat(), None, Duration::from_secs(20));
    play.wait_until(25);
    assert_eq!(play.fact("tolled"), 0);
    play.wait_until(27);
    assert_eq!(play.fact("tolled"), 10);
}

const ASKING: &str = "
    role keeper holder-of=door if-nobody=skip
    ask case keeper \"Open the case for me?\" vote=#true no-result=keep {
        answer use \"Use it.\" {
            add tolled 1
        }
        answer keep \"Keep it.\" {
            add tolled 2
        }
    }";

#[test]
fn a_held_scenes_question_leaves_and_comes_back() {
    let mut play = play(ASKING, true);
    let asked = |play: &Play| play.run.choice().map(|ask| ask.question.clone());
    assert_eq!(asked(&play), Some(name("case")));
    play.run.hold(&chat(), Duration::ZERO);
    assert_eq!(asked(&play), None);
    play.run.take_up(&chat(), None, Duration::from_secs(4));
    play.wait_until(4);
    assert_eq!(asked(&play), Some(name("case")));
}
