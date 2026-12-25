//! What the stages of a folder share, and what the end of the fight changes in the story.

use std::time::Duration;

use mission::story::{Deed, Happening, Order, Step, Timing};
use mission::{Seconds, Who};

use super::super::meadow::{Bell, Chapter, Play, name};
use super::{End, Task};

/// What every chapter here holds beside its own lines: the bell's task as its goal, and a way out that is never taken,
/// which asks and sets the facts, so that each test may use either of them.
const ALWAYS: &str = "
    goal ring_it
    on use=tree prompt=\"Leave\" if=\"rung == 99 and tolled == 99\" {
        set rung 0
        set tolled 0
        win
    }";

/// The mission of these stages, the `shared` ones of them in the folder of the chapter `tower`.
fn play(chapter: &str, shared: &[&str], stages: &[(&str, &str)]) -> Play {
    Play::of(&Bell {
        head: "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99",
        tasks: "objective ring_it order=1 {\n    goal \"Ring the bell.\"\n}",
        stages,
        chapter: Some(Chapter {
            name: "tower",
            lines: &format!("{chapter}{ALWAYS}"),
            stages: shared,
        }),
        ..Bell::default()
    })
}

#[test]
fn a_chapters_rules_are_asked_before_those_of_its_stage() {
    let chapter = "
    on enter=orchard {
        set rung 1
    }";
    let low = "
    on enter=orchard if=\"rung == 1\" {
        set tolled 1
    }";
    let mut play = play(chapter, &["low"], &[("low", low)]);
    play.enter(1, "orchard");
    assert_eq!(play.fact("tolled"), 1);
}

/// The chapter goes on from `low` to `high`: it is not entered again, and a rule of it that has fired stays spent.
#[test]
fn what_a_chapter_has_fired_and_its_clocks_stay_from_stage_to_stage() {
    let chapter = "
    on entered {
        add rung 1
        timer toll 10
    }
    on enter=orchard again=0 {
        add rung 10
    }
    on enter=orchard {
        add tolled 1
    }
    on timer=toll {
        add tolled 10
    }";
    let low = "
    on enter=bank {
        goto high
    }";
    let high = "
    on enter=orchard {
        add rung 50
    }";
    let mut play = play(chapter, &["low", "high"], &[("low", low), ("high", high)]);
    play.enter(1, "orchard");
    play.enter(2, "bank");
    assert_eq!(play.run.state().stage, name("high"));
    play.enter(3, "orchard");
    play.wait_until(10);
    assert_eq!((play.fact("rung"), play.fact("tolled")), (71, 11));
}

#[test]
fn a_chapter_that_is_left_and_entered_again_begins_anew() {
    let chapter = "
    on entered {
        add rung 1
        timer toll 10
    }
    on timer=toll {
        add tolled 1
    }";
    let low = "
    on enter=bank {
        goto away
    }";
    let away = "
    on enter=orchard {
        goto low
    }";
    let mut play = play(chapter, &["low"], &[("low", low), ("away", away)]);
    play.enter(5, "bank");
    play.wait_until(12);
    assert_eq!((play.fact("rung"), play.fact("tolled")), (1, 0), "its clock ended with it");
    play.world.inside.clear();
    play.enter(20, "orchard");
    play.wait_until(30);
    assert_eq!((play.fact("rung"), play.fact("tolled")), (2, 1));
}

/// A stage's clock is heard by the chapter's rules while the stage lasts, and ends with it.
#[test]
fn a_stages_clock_ends_with_its_stage_inside_a_chapter_too() {
    let chapter = "
    on timer=toll again=0 {
        add tolled 1
    }";
    let low = "
    on entered {
        timer toll 5
    }
    on enter=bank {
        goto high
    }";
    let high = "
    on enter=orchard {
        timer toll 5
    }";
    let mut play = play(chapter, &["low", "high"], &[("low", low), ("high", high)]);
    play.enter(1, "bank");
    play.wait_until(9);
    assert_eq!(play.fact("tolled"), 0);
    play.enter(10, "orchard");
    play.wait_until(15);
    assert_eq!(play.fact("tolled"), 1);
}

#[test]
fn a_stage_without_a_goal_has_its_chapters() {
    let low = "
    on enter=bank {
        win
    }";
    let mut play = play("", &["low"], &[("low", low)]);
    assert_eq!(play.run.state().tasks[&name("ring_it")], Task::Open);
    play.enter(1, "bank");
    assert_eq!(play.run.state().tasks[&name("ring_it")], Task::Done);
}

#[test]
fn after_the_end_of_the_fight_no_wave_comes_nothing_is_wrecked_and_a_squad_that_lies_is_saved() {
    let low = "
    on enter=bank {
        end-fight
    }";
    let mut play = play("", &["low"], &[("low", low)]);
    let wave = Deed::Wave {
        wave: 0,
        group: name("villagers"),
        from: vec![name("bridge")],
        after: None,
        entry_wait: mission::Seconds(20.0),
        wait_at_most: mission::Seconds(30.0),
        timing: Timing::Now,
        order: None,
        count: 1,
        per_player: None,
    };
    let wreck = Deed::Order {
        who: Who::Character(name("baker")),
        order: Order::Wreck { target: name("bell"), seconds: Some(mission::Seconds(6.0)) },
    };
    let send = [Step::Deed(wave.clone()), Step::Deed(wreck.clone())];
    let sent = |play: &mut Play| {
        let now = play.run.state().time;
        play.run.take(&send, now, &play.world).deeds
    };
    assert_eq!(sent(&mut play), [wave, wreck]);
    play.enter(1, "bank");
    assert_eq!(play.round.deeds, [Deed::EndFight]);
    assert_eq!(sent(&mut play), []);
    play.world.squad = (2, 0);
    play.wait_until(2);
    assert_eq!(play.run.state().end, None::<End>);
    assert_eq!(play.run.state().time, Duration::from_secs(2));
}

/// Goes back to the checkpoint that the round came to, as the match does when the squad is down.
fn restart(play: &mut Play) {
    let kept = play.round.checkpoint.take().expect("a checkpoint").kept;
    play.run.put_back(kept);
    play.world.inside.clear();
    play.round = play.run.resume(&play.world);
}

#[test]
fn a_restart_at_a_stages_checkpoint_does_not_enter_its_chapter_again() {
    let chapter = "
    on entered {
        add rung 1
    }";
    let low = "
    on entered {
        checkpoint ford at=meadow_start
        add tolled 1
    }";
    let mut play = play(chapter, &["low"], &[("low", low)]);
    restart(&mut play);
    assert_eq!((play.fact("rung"), play.fact("tolled")), (1, 1));
}

#[test]
fn a_restart_at_a_chapters_own_checkpoint_enters_it_again() {
    let chapter = "
    on entered {
        checkpoint ford at=meadow_start
        add rung 1
    }";
    let mut play = play(chapter, &["low"], &[("low", "")]);
    restart(&mut play);
    assert_eq!(play.fact("rung"), 1);
}

/// The chapter looks back after its stage's checkpoint was met, so a restart has to look back again.
#[test]
fn what_a_chapter_waited_for_after_a_checkpoint_is_done_again_by_a_restart() {
    let chapter = format!(
        "
    on destroyed=bell {{
        add tolled 1
    }}{ALWAYS}"
    );
    let gate = "
    on enter=bank {
        goto low
    }";
    let low = "
    on entered {
        checkpoint ford at=meadow_start
    }";
    let mut play = Play::of(&Bell {
        head: "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99",
        tasks: "objective ring_it order=1 {\n    goal \"Ring the bell.\"\n}",
        things: "target bell at=\"tree\" title=\"The bell\" lives=1",
        stages: &[("gate", gate), ("low", low)],
        chapter: Some(Chapter {
            name: "tower",
            lines: &chapter,
            stages: &["low"],
        }),
        ..Bell::default()
    });
    play.happens(Duration::from_secs(1), Happening::Damaged(name("bell")));
    play.enter(2, "bank");
    assert_eq!(play.fact("tolled"), 1);
    restart(&mut play);
    assert_eq!(play.fact("tolled"), 1);
}

#[test]
fn the_dead_fade_by_the_stages_word_and_else_by_its_chapters() {
    let chapter = "
    corpses fade=20";
    let low = "
    on enter=bank {
        goto flood
    }";
    let flood = "
    corpses fade=5
    on enter=orchard {
        goto away
    }";
    // Every stage needs a way out.
    let away = "
    on enter=bank {
        goto low
    }";
    let mut play = play(chapter, &["low", "flood"], &[("low", low), ("flood", flood), ("away", away)]);
    assert_eq!(play.run.corpses_fade(), Some(Seconds(20.0)), "its chapter's");
    play.enter(1, "bank");
    assert_eq!(play.run.corpses_fade(), Some(Seconds(5.0)), "its own");
    // The players have left the bank: the stage that follows looks back at where they are.
    play.world.inside.clear();
    play.enter(2, "orchard");
    assert_eq!(play.run.corpses_fade(), None, "a stage that has no word of them, outside the chapter");
}

#[test]
fn a_restart_takes_the_word_of_the_dead_back_with_the_stage() {
    let quiet = "
    on entered {
        checkpoint ford at=meadow_start
    }
    on enter=bank {
        goto flood
    }";
    let flood = "
    corpses fade=5
    on enter=orchard {
        win
    }";
    let mut play = Play::of(&Bell {
        stages: &[("quiet", quiet), ("flood", flood)],
        ..Bell::default()
    });
    let kept = play.round.checkpoint.take().expect("the stage's checkpoint").kept;
    play.enter(1, "bank");
    assert_eq!(play.run.corpses_fade(), Some(Seconds(5.0)));
    play.run.put_back(kept);
    play.world.inside.clear();
    play.run.resume(&play.world);
    assert_eq!(play.run.corpses_fade(), None);
}
