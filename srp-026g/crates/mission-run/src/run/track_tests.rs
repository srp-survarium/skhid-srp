//! The side tracks: what runs beside the stages, from when it is switched on until it is switched off.

use mission::story::Happening;
use mission::{Name, Who};

use super::super::meadow::{Bell, Play, name};

/// The mission begins in `low`, leaves it for `high` at the bank, and is never won: its way out asks and sets every fact,
/// so that each test may use either of them.
const HIGH: &str = "
    on use=tree prompt=\"Leave\" if=\"rung == 99 and tolled == 99\" {
        set rung 0
        set tolled 0
        win
    }";

fn play(head: &str, low: &str, track: &str) -> Play {
    let low = format!("{low}\n    on enter=bank {{\n        goto high\n    }}");
    Play::of(&Bell {
        head: &format!("fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99\n{head}"),
        stages: &[("low", &low), ("high", HIGH)],
        tracks: &[("side", track)],
        ..Bell::default()
    })
}

#[test]
fn a_track_of_the_head_goes_on_over_a_change_of_stage() {
    let track = "
    on entered {
        add rung 1
        timer toll 10
    }
    on enter=orchard {
        add rung 10
    }
    on timer=toll {
        add tolled 1
    }";
    let mut play = play("tracks side", "", track);
    play.enter(1, "orchard");
    play.enter(2, "bank");
    assert_eq!(play.run.state().stage, name("high"));
    play.enter(3, "orchard");
    play.wait_until(10);
    assert_eq!((play.fact("rung"), play.fact("tolled")), (11, 1), "not entered again, its rule spent, its clock kept");
}

#[test]
fn a_track_that_is_switched_off_loses_its_clocks_and_begins_anew_when_switched_on() {
    let low = "
    on enter=orchard again=0 {
        track side on
    }
    on enter=shed again=0 {
        track side off
    }";
    let track = "
    on entered {
        add rung 1
        timer toll 10
    }
    on timer=toll {
        add tolled 1
    }";
    let mut play = play("", low, track);
    assert_eq!(play.fact("rung"), 0, "nothing has switched it on");
    play.enter(1, "orchard");
    play.enter(2, "orchard");
    assert_eq!(play.fact("rung"), 1, "it is on already");
    play.enter(3, "shed");
    play.wait_until(12);
    assert_eq!(play.fact("tolled"), 0);
    play.enter(13, "orchard");
    assert_eq!(play.fact("rung"), 2);
}

/// The stage's rules are asked first, then the track's: it sees the fact as they left it.
#[test]
fn a_tracks_rules_are_asked_after_those_of_the_stage() {
    let low = "
    on enter=orchard {
        set rung 1
    }";
    let track = "
    on enter=orchard if=\"rung == 1\" {
        set tolled 1
    }";
    let mut play = play("tracks side", low, track);
    play.enter(1, "orchard");
    assert_eq!(play.fact("tolled"), 1);
}

#[test]
fn a_track_that_switches_itself_off_does_nothing_more() {
    let track = "
    on enter=orchard again=0 {
        add rung 1
        track side off
        timer toll 1
    }
    on enter=orchard again=0 {
        add rung 10
    }
    on timer=toll again=0 {
        add tolled 1
    }";
    let mut play = play("tracks side", "", track);
    play.enter(1, "orchard");
    play.wait_until(5);
    assert_eq!((play.fact("rung"), play.fact("tolled")), (1, 0));
    assert_eq!(play.run.state().tracks, Vec::<Name>::new());
}

/// A death lasts: a track that is switched on after it counts it, but for a rule that says from now on.
#[test]
fn a_death_before_a_track_is_on_counts_unless_the_rule_says_from_now_on() {
    let low = "
    on enter=orchard {
        track side on
    }";
    let track = "
    on killed=baker {
        add rung 1
    }
    on killed=baker from-now=#true {
        add tolled 1
    }";
    let mut play = play("", low, track);
    play.world.dead.push(name("baker"));
    play.enter(1, "orchard");
    assert_eq!((play.fact("rung"), play.fact("tolled")), (1, 0));
    play.happens(std::time::Duration::from_secs(2), Happening::Killed(Who::Character(name("baker"))));
    assert_eq!((play.fact("rung"), play.fact("tolled")), (1, 1));
}

/// What the story remembers is put back with what of the track it had: that it is on, and its clock.
#[test]
fn the_kept_copy_holds_the_tracks() {
    let track = "
    on entered {
        timer toll 10
    }
    on timer=toll {
        add tolled 1
    }";
    let low = "
    on enter=orchard {
        track side off
    }";
    let mut play = play("tracks side", low, track);
    let kept = play.run.state().clone();
    play.enter(1, "orchard");
    assert_eq!(play.run.state().tracks, Vec::<Name>::new());
    play.run.put_back(kept);
    assert_eq!(play.run.state().tracks, [name("side")]);
    play.wait_until(10);
    assert_eq!(play.fact("tolled"), 1);
}

/// The head's tracks have not begun when the mission's start is kept.
#[test]
fn a_restart_to_the_missions_start_begins_the_heads_tracks_again() {
    let track = "
    on entered {
        add rung 1
    }";
    let mut play = play("tracks side", "", track);
    let kept = play.round.checkpoint.take().expect("the mission's start").kept;
    play.run.put_back(kept);
    play.run.resume(&play.world);
    assert_eq!((play.run.state().tracks.clone(), play.fact("rung")), (vec![name("side")], 1));
}
