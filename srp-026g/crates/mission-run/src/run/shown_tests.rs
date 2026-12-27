//! A short scene with the camera as the story plays it: its blacks and shots one after another, skipped, or as captions
//! only, and heard as done when it is over.

use std::time::Duration;

use mission::Seconds;
use mission::story::{Deed, Step};
use mission::words::WornThing;
use mission_rule::View;

use super::Gathered;
use super::Camera;
use crate::black::{BLACK_AT_MOST_MS, LeftBlack};
use super::super::meadow::{Bell, Play, name};

const STAGE: &str = "
    on entered {
        show chat
    }
    on done=chat {
        set ended 1
    }
    on enter=orchard {
        win
    }
    on use=tree prompt=\"Leave\" if=\"rung == 99 and tolled == 99 and ended == 99\" {
        set rung 0
        set tolled 0
        set ended 0
        win
    }";

const CHAT: &str = "
    mark at=bridge
    needs calm-within=30 together=10 wait=5
    actors baker
    shot close=baker for=3 {
        say baker \"First.\"
        add rung 1
    }
    shot with=baker side=beside for=3 through=black {
        at 1 {
            add tolled 10
        }
        say baker \"Second.\" {
            at-share 50 {
                add tolled 1
            }
        }
    }
    captions-only {
        say baker \"First.\"
        say baker \"Second.\"
    }";

/// So long each line of these tests is read.
const LINE: Duration = Duration::from_secs(2);

fn play() -> Play {
    let bell = Bell {
        head: "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99\nfact ended 0 min=0 max=99",
        stages: &[("low", STAGE)],
        cutscene: Some(("chat", CHAT)),
        ..Bell::default()
    };
    Play::of(&bell)
}

/// The story and its short scene go on to this time in rounds of a tenth, every line and shot timed as it comes.
fn goes_on_to(play: &mut Play, seconds: f64) {
    let until = (seconds * 10.0).round() as u32;
    let begins = u32::try_from(play.run.state().time.as_millis() / 100).unwrap() + 1;
    for tenth in begins..=until {
        let now = Duration::from_millis(100) * tenth;
        play.round(now, Vec::new());
        let came = play.run.show_goes_on(now, &play.world);
        play.round.append(came);
        let shots: Vec<_> = play.run.shots_to_time().map(|_| Duration::from_secs(3)).collect();
        play.run.time_shots(now, shots);
        let came = play.run.show_goes_on(now, &play.world);
        play.round.append(came);
        let lines: Vec<_> = play.run.lines_to_time().map(|_| LINE).collect();
        play.run.time_lines(now, lines);
    }
}

fn camera(play: &Play) -> Option<Camera> {
    play.run.camera().map(|(_, camera)| camera)
}

fn said(play: &Play) -> usize {
    let is_said = |deed: &&Deed| matches!(deed, Deed::Say { .. });
    play.round.deeds.iter().filter(is_said).count()
}

fn gathered(play: &mut Play, have_gathered: bool) {
    let now = play.run.state().time;
    let came = play.run.gathered(have_gathered.then(Gathered::default), now, &play.world);
    play.round.append(came);
}

#[test]
fn it_waits_for_the_players_to_gather() {
    let mut play = play();
    assert_eq!(play.run.gathering(), Some((&name("chat"), Duration::from_secs(5))));
    goes_on_to(&mut play, 3.0);
    assert_eq!((camera(&play), said(&play), play.fact("ended")), (None, 0, 0));
}

#[test]
fn its_blacks_and_shots_follow_one_another_and_its_end_is_heard() {
    let mut play = play();
    gathered(&mut play, true);
    let shot = |shot| Some(Camera::Shot { shot, lasts: Duration::from_secs(3) });
    let black = |next| Some(Camera::Black { next });
    for (second, seen, rung, tolled) in [
        (0.5, Some(Camera::Own), 0, 0),
        (1.5, black(Some(0)), 0, 0),
        (3.0, shot(0), 0, 0),
        (5.0, shot(0), 1, 0),
        (6.0, black(Some(1)), 1, 0),
        (7.4, shot(1), 1, 0),
        (8.5, shot(1), 1, 11),
        (10.8, black(None), 1, 11),
    ] {
        goes_on_to(&mut play, second);
        assert_eq!((camera(&play), play.fact("rung"), play.fact("tolled")), (seen, rung, tolled), "at {second}");
        assert_eq!(play.fact("ended"), 0, "at {second}");
    }
    goes_on_to(&mut play, 13.0);
    assert_eq!((camera(&play), play.fact("ended"), said(&play)), (None, 1, 2));
}

#[test]
fn without_the_players_it_is_captions_only_and_nobody_is_held() {
    let mut play = play();
    gathered(&mut play, false);
    goes_on_to(&mut play, 0.5);
    assert_eq!((camera(&play), said(&play), play.fact("ended")), (None, 1, 0));
    goes_on_to(&mut play, 5.0);
    assert_eq!((camera(&play), said(&play), play.fact("ended")), (None, 2, 1));
    assert_eq!((play.fact("rung"), play.fact("tolled")), (0, 0));
}

#[test]
fn a_skip_does_what_the_rest_of_it_changes_without_its_lines() {
    let mut play = play();
    gathered(&mut play, true);
    goes_on_to(&mut play, 1.5);
    play.run.skip(Duration::from_millis(1_500), &play.world);
    goes_on_to(&mut play, 1.6);
    assert_eq!(camera(&play), Some(Camera::Black { next: None }));
    assert_eq!((play.fact("rung"), play.fact("tolled"), said(&play)), (1, 11, 0));
    goes_on_to(&mut play, 3.5);
    assert_eq!((camera(&play), play.fact("ended")), (None, 1));
}

#[test]
fn a_skip_asks_the_question_of_the_rest_once_the_players_play_again() {
    const ASKS: &str = "add rung 1
        do {
            ask toll baker \"Do you pay?\" vote=#false no-result=stay {
                answer pay \"Yes.\" {
                }
                answer stay \"No.\" {
                }
            }
        }";
    let chat = CHAT.replace("add rung 1", ASKS);
    let bell = Bell {
        head: "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99\nfact ended 0 min=0 max=99",
        stages: &[("low", STAGE)],
        cutscene: Some(("chat", &chat)),
        ..Bell::default()
    };
    let mut play = Play::of(&bell);
    gathered(&mut play, true);
    goes_on_to(&mut play, 1.5);
    play.run.skip(Duration::from_millis(1_500), &play.world);
    goes_on_to(&mut play, 1.6);
    assert_eq!(camera(&play), Some(Camera::Black { next: None }));
    assert!(play.run.choice().is_none(), "asked on a black screen");
    assert_eq!((play.fact("rung"), play.fact("tolled")), (1, 11), "what it changes is done all the same");
    goes_on_to(&mut play, 6.0);
    assert_eq!(camera(&play), None);
    assert!(play.run.choice().is_some(), "the question is lost");
}

#[test]
fn a_question_among_a_shots_steps_holds_the_shot_and_one_inside_a_do_runs_beside_it() {
    const QUESTION: &str = "ask toll baker \"Do you pay?\" vote=#false no-result=stay {
            answer pay \"Yes.\" {
            }
            answer stay \"No.\" {
            }
        }";
    for (steps, is_held) in [(QUESTION.to_owned(), true), (format!("do {{\n{QUESTION}\n}}"), false)] {
        let chat = CHAT.replace("add rung 1", &steps);
        let bell = Bell {
            head: "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99\nfact ended 0 min=0 max=99",
            stages: &[("low", STAGE)],
            cutscene: Some(("chat", &chat)),
            ..Bell::default()
        };
        let mut play = Play::of(&bell);
        gathered(&mut play, true);
        // Its first shot is one of 3 s: by now the next one has long come, if nothing holds it.
        goes_on_to(&mut play, 9.0);
        assert!(play.run.choice().is_some(), "nothing is asked");
        let is_on_the_first = matches!(camera(&play), Some(Camera::Shot { shot: 0, .. }));
        assert_eq!(is_on_the_first, is_held, "{:?}", camera(&play));
    }
}

#[test]
fn its_protected_are_kept_from_harm_while_it_plays_as_captions_too() {
    let chat = CHAT.replace("actors baker", "actors baker\n    protect baker");
    let bell = Bell {
        head: "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99\nfact ended 0 min=0 max=99",
        stages: &[("low", STAGE)],
        cutscene: Some(("chat", &chat)),
        ..Bell::default()
    };
    let mut play = Play::of(&bell);
    assert!(play.run.protected().is_empty(), "it still waits");
    gathered(&mut play, false);
    goes_on_to(&mut play, 0.5);
    assert_eq!(play.run.protected().into_iter().collect::<Vec<_>>(), [name("baker")]);
    goes_on_to(&mut play, 5.0);
    assert!(play.run.protected().is_empty(), "it is over");
}

#[test]
fn one_whose_actor_dies_while_it_waits_stops_and_is_not_done() {
    let mut play = play();
    goes_on_to(&mut play, 1.0);
    play.world.dead.push(name("baker"));
    goes_on_to(&mut play, 2.0);
    assert_eq!((play.run.gathering(), play.fact("ended")), (None, 0));
}

#[test]
fn on_dead_takes_the_story_to_its_stage_from_the_captions() {
    let chat = CHAT.replace("actors baker", "actors baker\n    on-dead goto=after");
    let bell = Bell {
        head: "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99\nfact ended 0 min=0 max=99",
        stages: &[("low", STAGE), ("after", "\n    on entered {\n        set rung 7\n    }\n    on enter=orchard {\n        win\n    }")],
        cutscene: Some(("chat", &chat)),
        ..Bell::default()
    };
    let mut play = Play::of(&bell);
    gathered(&mut play, false);
    goes_on_to(&mut play, 0.5);
    play.world.dead.push(name("baker"));
    goes_on_to(&mut play, 1.0);
    assert_eq!((play.fact("rung"), play.fact("ended"), said(&play)), (7, 0, 1));
}

#[test]
fn a_restart_while_it_waits_for_its_part_asks_for_it_anew() {
    let chat = CHAT.replace("actors baker", "actors baker\n    role keeper holder-of=door if-nobody=skip");
    let stage = STAGE.replace("show chat", "checkpoint here at=meadow_start\n        show chat");
    let bell = Bell {
        head: "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99\nfact ended 0 min=0 max=99",
        stages: &[("low", &stage)],
        cutscene: Some(("chat", &chat)),
        ..Bell::default()
    };
    let mut mission = bell.compiled();
    mission.head.restarts = 1;
    let mut play = Play::begin(mission);
    let kept = play.round.checkpoint.take().expect("the stage's checkpoint").kept;
    goes_on_to(&mut play, 2.0);
    play.run.put_back(kept);
    assert_eq!(play.run.gathering(), None, "the checkpoint stands before it");
    let again = play.run.resume(&play.world);
    play.round.append(again);
    assert!(play.run.gathering().is_some());
    assert!(play.run.uncast(&play.world).is_some());
    play.world.holders.insert(name("door"), 7);
    assert_eq!(play.run.uncast(&play.world), None);
    gathered(&mut play, true);
    assert_eq!(play.run.parts().get(&name("keeper")), Some(&7));
}

#[test]
fn a_restart_casts_a_part_that_may_be_missing_from_who_is_there_then() {
    let parts = "actors baker\n    role keeper holder-of=door if-nobody=skip\n    role helper holder-of=stove if-nobody=without";
    let chat = CHAT.replace("actors baker", parts);
    let stage = STAGE.replace("show chat", "checkpoint here at=meadow_start\n        show chat");
    let bell = Bell {
        head: "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99\nfact ended 0 min=0 max=99",
        stages: &[("low", &stage)],
        cutscene: Some(("chat", &chat)),
        ..Bell::default()
    };
    let mut mission = bell.compiled();
    mission.head.restarts = 1;
    let mut play = Play::begin(mission);
    let kept = play.round.checkpoint.take().expect("the stage's checkpoint").kept;
    play.world.holders.insert(name("door"), 7);
    play.world.holders.insert(name("stove"), 8);
    gathered(&mut play, true);
    assert_eq!(play.run.parts().get(&name("helper")), Some(&8));
    play.run.put_back(kept);
    let again = play.run.resume(&play.world);
    play.round.append(again);
    play.world.holders.remove(&name("stove"));
    assert_eq!(play.run.uncast(&play.world), None, "it does not wait for the helper");
    gathered(&mut play, true);
    assert_eq!(play.run.parts().get(&name("helper")), None);
    assert_eq!(play.run.parts().get(&name("keeper")), Some(&7));
}

#[test]
fn it_is_shown_once() {
    let mut play = play();
    gathered(&mut play, false);
    goes_on_to(&mut play, 5.0);
    let again = [Step::Show(name("chat"))];
    let now = play.run.state().time;
    let came = play.run.take(&again, now, &play.world);
    play.round.append(came);
    assert_eq!(play.run.gathering(), None);
}

#[test]
fn one_whose_stage_ends_lets_the_players_go_and_is_not_done() {
    let mut play = play();
    gathered(&mut play, true);
    goes_on_to(&mut play, 3.0);
    play.enter(4, "orchard");
    goes_on_to(&mut play, 5.0);
    assert_eq!((camera(&play), play.fact("ended")), (None, 0));
}

#[test]
fn a_scene_that_is_skipped_takes_its_music_with_it() {
    let chat = CHAT.replace("for=3 {\n", "for=3 {\n        music \"theme_main\"\n");
    let bell = Bell {
        head: "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99\nfact ended 0 min=0 max=99",
        stages: &[("low", STAGE)],
        cutscene: Some(("chat", &chat)),
        ..Bell::default()
    };
    let mut play = Play::of(&bell);
    gathered(&mut play, true);
    // The first shot comes out of black.
    goes_on_to(&mut play, 3.0);
    let tracks = |play: &Play| {
        let music = |deed: &&Deed| matches!(deed, Deed::Music { .. } | Deed::MusicOff { .. });
        play.round.deeds.iter().filter(music).cloned().collect::<Vec<_>>()
    };
    assert_eq!(tracks(&play), [Deed::Music { track: name("theme_main"), fade: None }]);
    play.run.skip(Duration::from_millis(3_000), &play.world);
    goes_on_to(&mut play, 3.1);
    assert_eq!(tracks(&play)[1..], [Deed::MusicOff { fade: Some(Seconds(0.5)) }]);
}

/// The scene with a teleport at the head of its second shot, which comes out of black.
fn teleporting() -> Play {
    let scene = CHAT.replace("through=black {", "through=black {\n        teleport baker at=\"bridge\"");
    let bell = Bell {
        head: "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99\nfact ended 0 min=0 max=99",
        stages: &[("low", STAGE)],
        cutscene: Some(("chat", &scene)),
        ..Bell::default()
    };
    Play::of(&bell)
}

fn teleports(play: &Play) -> usize {
    play.round.deeds.iter().filter(|deed| matches!(deed, Deed::Teleport { .. })).count()
}

#[test]
fn a_teleport_is_done_in_the_black_before_its_shot_and_a_skip_does_it_too() {
    let mut play = teleporting();
    gathered(&mut play, true);
    goes_on_to(&mut play, 1.5);
    assert_eq!(teleports(&play), 0, "not while the first shot is on");
    let mut now = 1.5;
    while teleports(&play) == 0 {
        now += 0.1;
        assert!(now < 12.0, "it is never done");
        goes_on_to(&mut play, now);
    }
    assert_eq!(camera(&play), Some(Camera::Black { next: Some(1) }));

    let mut skipped = teleporting();
    gathered(&mut skipped, true);
    goes_on_to(&mut skipped, 1.5);
    skipped.run.skip(Duration::from_millis(1500), &skipped.world);
    goes_on_to(&mut skipped, 6.0);
    assert_eq!((teleports(&skipped), camera(&skipped)), (1, None));
}

#[test]
fn a_scene_that_is_captions_only_moves_nobody_by_its_shots() {
    let mut play = teleporting();
    gathered(&mut play, false);
    goes_on_to(&mut play, 8.0);
    assert_eq!(teleports(&play), 0);
}

const ARMING: &str = "
    mark at=bridge
    needs calm-within=30 together=10 wait=5
    actors baker
    shot close=baker for=3 {
        say baker \"First.\"
    }
    shot with=baker side=beside for=3 {
        at 2 {
            night-vision on who=baker put-on=#true
        }
    }
    captions-only {
        night-vision on who=baker put-on=#true
    }";

fn arming() -> Play {
    let bell = Bell {
        head: "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99\nfact ended 0 min=0 max=99",
        stages: &[("low", STAGE)],
        cutscene: Some(("chat", ARMING)),
        ..Bell::default()
    };
    Play::of(&bell)
}

fn baker_sees_in_the_dark(play: &Play) -> bool {
    play.run.has_night_vision(play.run.mission.cast.man(&name("baker")))
}

#[test]
fn a_mans_goggles_are_his_from_their_moment_in_the_shot_and_not_before() {
    let mut play = arming();
    gathered(&mut play, true);
    goes_on_to(&mut play, 5.0);
    assert!(!baker_sees_in_the_dark(&play), "the shot of the put-on has not reached it");
    goes_on_to(&mut play, 10.0);
    assert!(baker_sees_in_the_dark(&play));
}

#[test]
fn a_skip_before_the_put_on_still_gives_the_man_his_goggles() {
    let mut play = arming();
    gathered(&mut play, true);
    goes_on_to(&mut play, 1.5);
    assert!(!baker_sees_in_the_dark(&play));
    play.run.skip(Duration::from_millis(1_500), &play.world);
    goes_on_to(&mut play, 3.5);
    assert!(baker_sees_in_the_dark(&play));
}

#[test]
fn a_scene_that_is_captions_only_gives_the_man_his_goggles_too() {
    let mut play = arming();
    gathered(&mut play, false);
    goes_on_to(&mut play, 1.0);
    assert!(baker_sees_in_the_dark(&play));
}

#[test]
fn a_shot_pushes_a_mans_goggles_up_a_later_one_lowers_them_and_a_skip_keeps_the_last_word() {
    const END: &str = "    captions-only {";
    let at_a_cut = |step: &str| format!("    shot close=baker for=3 {{\n        {step}\n    }}\n{END}");
    let lifted = ARMING.replace(END, &at_a_cut("night-vision off who=baker"));
    let lowered = lifted.replace(END, &at_a_cut("night-vision on who=baker put-on=#true"));
    for (chat, is_up_at_the_end) in [(&lifted, true), (&lowered, false)] {
        for is_skipped in [false, true] {
            let bell = Bell {
                head: "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99\nfact ended 0 min=0 max=99",
                stages: &[("low", STAGE)],
                cutscene: Some(("chat", chat)),
                ..Bell::default()
            };
            let mut play = Play::of(&bell);
            gathered(&mut play, true);
            if is_skipped {
                goes_on_to(&mut play, 1.5);
                play.run.skip(Duration::from_millis(1_500), &play.world);
            }
            goes_on_to(&mut play, 25.0);
            let man = play.run.mission.cast.man(&name("baker"));
            assert_eq!(play.run.has_goggles_up(man), is_up_at_the_end, "skipped: {is_skipped}");
            assert!(play.run.has_night_vision(man), "his pair is his all the same");
        }
    }
}

/// The same scene with places for players among its actors.
fn play_with_places() -> Play {
    let scene = CHAT.replacen("mark at=bridge", "players most=3\n    mark at=bridge", 1);
    let bell = Bell {
        head: "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99\nfact ended 0 min=0 max=99",
        stages: &[("low", STAGE)],
        cutscene: Some(("chat", &scene)),
        humans: Some((1, 3)),
        ..Bell::default()
    };
    Play::of(&bell)
}

#[test]
fn players_who_are_actors_go_from_their_controls_into_the_black_without_their_own_pictures() {
    for (tick, actors) in [(25, 1), (20, 1), (25, 3), (20, 3)] {
        let mut play = play_with_places();
        let now = play.run.state().time;
        let gathered = Gathered { actors: (0..actors).collect(), ..Gathered::default() };
        let came = play.run.gathered(Some(gathered), now, &play.world);
        play.round.append(came);
        let (mut own, mut black, mut shot) = (0_u64, None, None);
        for nth in 1..400_u64 {
            let at = now + Duration::from_millis(nth * tick);
            let came = play.run.show_goes_on(at, &play.world);
            play.round.append(came);
            let shots: Vec<_> = play.run.shots_to_time().map(|_| Duration::from_secs(3)).collect();
            play.run.time_shots(at, shots);
            match camera(&play) {
                Some(Camera::Own) => own += tick,
                Some(Camera::Black { .. }) => black = black.or(Some(nth * tick)),
                Some(Camera::Shot { .. }) => shot = shot.or(Some(nth * tick)),
                None => {}
            }
            if shot.is_some() {
                break;
            }
        }
        let (black, shot) = (black.expect("a black"), shot.expect("a shot"));
        println!("{tick} ms ticks, {actors} actors: own picture without controls {own} ms, black from {black} ms, first shot at {shot} ms");
        assert_eq!((own, black), (0, tick));
        assert!((1_500..=1_500 + 2 * tick).contains(&shot), "the first shot at {shot} ms");
    }
}

#[test]
fn a_skip_in_the_opening_black_of_a_scene_with_actors_stays_black_to_the_end_of_it() {
    for tick in [25, 20] {
        let mut play = play_with_places();
        let now = play.run.state().time;
        let gathered = Gathered { actors: vec![0], ..Gathered::default() };
        let came = play.run.gathered(Some(gathered), now, &play.world);
        play.round.append(came);
        let skipped = now + Duration::from_millis(500);
        let came = play.run.show_goes_on(skipped, &play.world);
        play.round.append(came);
        assert!(matches!(camera(&play), Some(Camera::Black { next: Some(_) })), "{:?}", camera(&play));
        play.run.skip(skipped, &play.world);
        let mut left = LeftBlack::Waits { until: BLACK_AT_MOST_MS };
        let over = (1..400_u32).find(|nth| {
            let came = play.run.show_goes_on(skipped + Duration::from_millis(u64::from(nth * tick)), &play.world);
            play.round.append(came);
            let picture = camera(&play);
            assert!(matches!(picture, None | Some(Camera::Black { next: None })), "{picture:?}");
            let (next, gives_back) = left.lifted(nth * tick, false, picture, Some(View::BLACK));
            assert!(!gives_back, "the scene's end frees them, nothing else");
            left = next;
            picture.is_none()
        });
        let after = over.expect("over") * tick;
        println!("{tick} ms ticks: skipped in the opening black: free again after {after} ms");
        assert_eq!(left, LeftBlack::Nothing);
    }
}

const LOADING: &str = "
    mark at=bridge
    needs calm-within=30 together=10 wait=5
    actors baker
    shot close=baker for=3 {
        wear on who=baker thing=goggles-bag
    }
    shot with=baker side=beside for=3 {
        at 2 {
            wear off who=baker
        }
    }
    captions-only {
        wear on who=baker thing=goggles-bag
    }";

fn loading() -> Play {
    let bell = Bell {
        head: "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99\nfact ended 0 min=0 max=99",
        stages: &[("low", STAGE)],
        cutscene: Some(("chat", LOADING)),
        ..Bell::default()
    };
    Play::of(&bell)
}

fn baker_wears(play: &Play) -> Option<WornThing> {
    play.run.wears(play.run.mission.cast.man(&name("baker")))
}

#[test]
fn a_man_wears_the_bag_from_the_step_that_puts_it_on_him_to_the_step_that_takes_it_off() {
    let mut play = loading();
    gathered(&mut play, true);
    assert_eq!(baker_wears(&play), None);
    goes_on_to(&mut play, 4.0);
    assert_eq!(baker_wears(&play), Some(WornThing::GogglesBag));
    goes_on_to(&mut play, 10.0);
    assert_eq!(baker_wears(&play), None);
}

#[test]
fn a_skip_leaves_the_bag_where_the_scene_would_have_left_it() {
    let mut play = loading();
    gathered(&mut play, true);
    goes_on_to(&mut play, 1.5);
    play.run.skip(Duration::from_millis(1_500), &play.world);
    goes_on_to(&mut play, 3.5);
    assert_eq!(baker_wears(&play), None, "both steps of the shots are done by a skip");
}

#[test]
fn a_scene_that_is_captions_only_puts_the_bag_on_him_too() {
    let mut play = loading();
    gathered(&mut play, false);
    goes_on_to(&mut play, 1.0);
    assert_eq!(baker_wears(&play), Some(WornThing::GogglesBag));
}

/// What `after` does is not done while the last shot is still seen: it waits until the black stands.
#[test]
fn what_after_does_waits_until_the_black_stands() {
    let chat = CHAT.replace("    captions-only {", "    after {\n        add tolled 30\n    }\n    captions-only {");
    let bell = Bell {
        head: "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99\nfact ended 0 min=0 max=99",
        stages: &[("low", STAGE)],
        cutscene: Some(("chat", &chat)),
        ..Bell::default()
    };
    let mut play = Play::of(&bell);
    gathered(&mut play, true);
    let mut now = 8.0;
    goes_on_to(&mut play, now);
    while camera(&play) != Some(Camera::Black { next: None }) {
        now += 0.1;
        assert!(now < 14.0, "the last black never comes");
        goes_on_to(&mut play, now);
    }
    assert_eq!(play.fact("tolled"), 11, "done as the black is ordered");
    goes_on_to(&mut play, now + 1.0);
    assert_eq!(play.fact("tolled"), 41);
}

#[test]
fn a_skip_does_not_wait_for_walks_acts_or_pairs_of_remaining_shots() {
    let chat = CHAT.replace(
        "        at 1 {\n            add tolled 10\n        }",
        "        at 1 {\n            go baker to=bridge timeout=8\n            add tolled 10\n        }",
    );
    let bell = Bell {
        head: "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99\nfact ended 0 min=0 max=99",
        stages: &[("low", STAGE)],
        cutscene: Some(("chat", &chat)),
        ..Bell::default()
    };
    let mut play = Play::of(&bell);
    gathered(&mut play, true);
    goes_on_to(&mut play, 1.5);
    play.run.skip(Duration::from_millis(1_500), &play.world);
    goes_on_to(&mut play, 3.5);
    assert_eq!((camera(&play), play.fact("ended")), (None, 1));
    assert_eq!((play.fact("rung"), play.fact("tolled")), (1, 11));
}
