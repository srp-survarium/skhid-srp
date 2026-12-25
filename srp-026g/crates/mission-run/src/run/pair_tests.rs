//! The `pair` step: the story waits until two have made their motion, at most as long as the step says.

use std::time::Duration;

use mission::story::{Deed, Partners};

use super::super::meadow::{Bell, PLANS, Play, name};

fn hands_over() -> Play {
    let low = "
    on entered {
        do {
            encounter defence
            pair baker miller timeout=10
            set rung 1
        }
    }
    on enter=bank {
        set rung 2
    }
    on enter=orchard if=\"rung == 2\" {
        win
    }";
    Play::of(&Bell {
        head: "fact rung 0 min=0 max=9",
        stages: &[("low", low)],
        encounter: Some(("defence", PLANS)),
        ..Bell::default()
    })
}

fn men(first: &str, second: &str) -> Partners {
    Partners::Men([name(first), name(second)])
}

/// How often the match has been asked for the motion.
fn asked(play: &Play) -> usize {
    let pairs = play.round.deeds.iter().filter(|deed| matches!(deed, Deed::Pair(pairing) if pairing.partners == men("baker", "miller")));
    pairs.count()
}

#[test]
fn the_story_goes_on_once_the_two_have_made_their_motion() {
    let mut play = hands_over();
    play.wait_until(3);
    assert_eq!((asked(&play), play.fact("rung")), (1, 0));
    play.run.pair_is_over(&men("miller", "baker"), Duration::from_secs(3));
    play.wait_until(4);
    assert_eq!(play.fact("rung"), 0, "the word of another pair");
    play.run.pair_is_over(&men("baker", "miller"), Duration::from_secs(4));
    play.wait_until(5);
    assert_eq!(play.fact("rung"), 1);
}

#[test]
fn the_story_goes_on_at_the_steps_timeout_at_the_latest() {
    let mut play = hands_over();
    play.wait_until(9);
    assert_eq!(play.fact("rung"), 0);
    play.wait_until(11);
    assert_eq!(play.fact("rung"), 1);
}

#[test]
fn a_restart_asks_for_the_motion_again_and_finds_no_half_of_it() {
    let mut play = hands_over();
    play.wait_until(2);
    let kept = play.run.state().as_kept(play.run.state().time, None);
    play.run.put_back(kept);
    play.wait_until(3);
    assert_eq!((asked(&play), play.fact("rung")), (2, 0));
}
