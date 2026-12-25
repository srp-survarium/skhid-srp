//! The choices of a story: a sequence waits for the answer, goes on with its steps, and the answer is remembered.

use super::super::meadow::{Bell, Play, name};

const ASK: &str = "
            ask case baker \"Open the case for me?\" vote=#true no-result=keep {
                answer use \"Use it.\" {
                    set used 1
                }
                answer keep \"Keep it.\" {
                    set used 2
                }
            }";

/// A way out of the last stage that asks both facts: a fact that nothing asks about is refused.
const WAY_OUT: &str = "
    on use=tree prompt=\"Leave\" if=\"used == 9 and asked_back == 9\" {
        set used 0
        set asked_back 0
        win
    }";

fn play(low: &str, high: &str) -> Play {
    let high = format!("{high}{WAY_OUT}");
    Play::of(&Bell {
        head: "fact used 0 min=0 max=9\nfact asked_back 0 min=0 max=9",
        stages: &[("low", low), ("high", &high)],
        ..Bell::default()
    })
}

fn choose(play: &mut Play, answer: &str) {
    let now = play.run.state().time;
    let round = play.run.choose(&name("case"), &name(answer), now, &play.world);
    play.round.append(round);
}

const AT_ONCE: &str = "
    on enter=bank {
        goto high
    }";

#[test]
fn a_sequence_waits_for_the_answer_and_goes_on_with_its_steps() {
    let low = format!(
        "
    on entered {{
        do {{{ASK}
            set asked_back 1
        }}
    }}
    on when=\"answer(case) == use\" {{
        set asked_back 2
    }}{AT_ONCE}"
    );
    let mut play = play(&low, "\n    on enter=orchard {\n        win\n    }");
    assert_eq!(play.run.choice().map(|ask| ask.question.clone()), Some(name("case")));
    play.wait_until(120);
    assert_eq!((play.fact("used"), play.fact("asked_back")), (0, 0));
    choose(&mut play, "use");
    assert_eq!(play.run.choice(), None);
    assert_eq!(play.fact("used"), 1);
    play.wait_until(121);
    assert_eq!(play.fact("asked_back"), 2);
}

#[test]
fn a_checkpoint_keeps_the_answer_and_a_question_that_waits() {
    let low = format!("\n    on entered {{\n        do {{{ASK}\n        }}\n    }}{AT_ONCE}");
    let high = "
    on entered {
        checkpoint gate at=meadow_start
    }
    on when=\"answer(case) == keep\" {
        set asked_back 1
    }";
    let mut play = play(&low, high);
    choose(&mut play, "keep");
    play.enter(1, "bank");
    let mark = play.round.checkpoint.take().expect("the checkpoint");
    play.run.put_back(mark.kept);
    play.wait_until(3);
    assert_eq!(play.fact("asked_back"), 1);
}

#[test]
fn a_question_is_cut_with_its_stage() {
    let low = format!("\n    on entered {{\n        do {{{ASK}\n        }}\n    }}{AT_ONCE}");
    let mut play = play(&low, "\n    on enter=orchard {\n        win\n    }");
    play.enter(1, "bank");
    assert_eq!(play.run.choice(), None);
}
