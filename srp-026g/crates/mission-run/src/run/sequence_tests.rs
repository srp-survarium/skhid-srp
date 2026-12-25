//! The sequences: the steps of a `do`, which wait, run beside their rule and are cut with what they belong to.

use std::time::Duration;

use super::super::meadow::{Bell, Play, name};

/// The mission begins in `low` and leaves it for `high` at the bank. Its way out asks and sets every fact, so that each
/// test may use either of them.
const HIGH: &str = "
    on use=tree prompt=\"Leave\" if=\"rung == 99 and tolled == 99\" {
        set rung 0
        set tolled 0
        win
    }";

fn play(low: &str, track: &str) -> Play {
    let low = format!("{low}\n    on enter=bank {{\n        goto high\n    }}");
    let head = "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99";
    let head = if track.is_empty() {
        head.to_owned()
    } else {
        format!("{head}\ntracks side")
    };
    let tracks = [("side", track)];
    Play::of(&Bell {
        head: &head,
        stages: &[("low", &low), ("high", HIGH)],
        tracks: if track.is_empty() { &[] } else { &tracks },
        ..Bell::default()
    })
}

#[test]
fn a_sequence_runs_beside_its_rule_and_waits_its_time() {
    let low = "
    on entered {
        do {
            set rung 1
            wait 5
            set rung 2
        }
        set tolled 1
    }";
    let mut play = play(low, "");
    assert_eq!((play.fact("rung"), play.fact("tolled")), (1, 1));
    play.wait_until(4);
    assert_eq!(play.fact("rung"), 1);
    play.wait_until(6);
    assert_eq!(play.fact("rung"), 2);
}

#[test]
fn a_branch_of_a_sequence_may_wait() {
    let low = "
    on entered {
        do {
            if \"rung == 0\" {
                wait 5
                set tolled 1
            }
            set rung 1
        }
    }";
    let mut play = play(low, "");
    assert_eq!((play.fact("tolled"), play.fact("rung")), (0, 0));
    play.wait_until(6);
    assert_eq!((play.fact("tolled"), play.fact("rung")), (1, 1));
}

#[test]
fn a_line_is_waited_for_as_long_as_it_is_read() {
    let low = "
    on entered {
        do {
            say porter \"Stay on the bridge.\"
            set rung 1
        }
    }";
    let mut play = play(low, "");
    play.wait_until(20);
    assert_eq!(
        play.fact("rung"),
        0,
        "nobody has said how long the line is read"
    );
    assert_eq!(play.run.lines_to_time().count(), 1);
    play.run
        .time_lines(Duration::from_secs(20), [Duration::from_secs(3)]);
    play.wait_until(22);
    assert_eq!(play.fact("rung"), 0);
    play.wait_until(24);
    assert_eq!(play.fact("rung"), 1);
}

#[test]
fn an_act_is_waited_for_until_its_mark_or_else_to_its_end() {
    let low = "
    on entered {
        do {
            act porter pick
            set rung 1
            act porter bow
            set rung 2
        }
    }";
    let mut play = play(low, "");
    play.wait_until(1);
    assert_eq!(play.fact("rung"), 0);
    play.wait_until(3);
    assert_eq!(play.fact("rung"), 1, "its mark is at 2 s");
    play.wait_until(5);
    assert_eq!(play.fact("rung"), 1, "the next one lasts 4 s");
    play.wait_until(7);
    assert_eq!(play.fact("rung"), 2);
}

#[test]
fn a_gesture_and_a_turn_are_not_waited_for() {
    let low = "
    on entered {
        do {
            face porter at=nearest-human
            gesture porter nod
            set rung 1
        }
    }";
    assert_eq!(play(low, "").fact("rung"), 1);
}

#[test]
fn steps_at_a_share_of_a_lines_time_are_taken_then_beside_what_follows() {
    let low = "
    on entered {
        do {
            say porter \"Stay on the bridge.\" {
                at-share 50 {
                    set tolled 1
                }
            }
            set rung 1
        }
    }";
    let mut play = play(low, "");
    assert_eq!(play.run.lines_to_time().count(), 2);
    play.run.time_lines(Duration::ZERO, [Duration::from_secs(10), Duration::from_secs(10)]);
    play.wait_until(4);
    assert_eq!((play.fact("tolled"), play.fact("rung")), (0, 0));
    play.wait_until(6);
    assert_eq!((play.fact("tolled"), play.fact("rung")), (1, 0));
    play.wait_until(11);
    assert_eq!(play.fact("rung"), 1);
}

#[test]
fn a_sequence_is_cut_with_its_stage() {
    let low = "
    on entered {
        do {
            wait 5
            set rung 1
        }
    }";
    let mut play = play(low, "");
    play.enter(1, "bank");
    play.wait_until(8);
    assert_eq!(play.fact("rung"), 0);
}

#[test]
fn a_goto_in_a_sequence_leaves_the_stage_and_the_rest_of_it() {
    let low = "
    on entered {
        do {
            wait 2
            goto high
            set rung 1
        }
    }";
    let mut play = play(low, "");
    play.wait_until(3);
    assert_eq!(play.run.state().stage, name("high"));
    assert_eq!(play.fact("rung"), 0);
}

#[test]
fn a_tracks_sequence_goes_on_over_a_change_of_stage() {
    let low = "
    on enter=orchard {
        set tolled 1
    }";
    let track = "
    on entered {
        do {
            wait 5
            set rung 1
        }
    }";
    let mut play = play(low, track);
    play.enter(1, "bank");
    play.wait_until(6);
    assert_eq!(play.fact("rung"), 1);
}

#[test]
fn a_sequence_is_kept_with_the_story_where_it_stood() {
    let low = "
    on entered {
        do {
            wait 5
            add rung 1
        }
    }";
    let mut play = play(low, "");
    play.wait_until(2);
    let kept = play.run.state().as_kept(play.run.state().time, None);
    play.wait_until(6);
    assert_eq!(play.fact("rung"), 1);
    play.run.put_back(kept);
    assert_eq!(play.fact("rung"), 0);
    play.wait_until(6);
    assert_eq!(play.fact("rung"), 1);
}
