//! A scene with a part waits for somebody to hold its post: it starts then, or is given up.

use super::*;

/// The scene with a part that whoever holds the post `door` plays.
const CAST: &str = "
    mark at=bridge
    needs calm-within=30 together=10 wait=60
    actors baker
    role keeper holder-of=door if-nobody=skip
    shot close=keeper for=3 {
        say keeper \"Here.\"
    }
    captions-only {
        say keeper \"Another time.\"
    }";

const SHOWS_ONE: &str = "
    on entered {
        show chat
    }
    on done=chat {
        hint \"Go now.\"
    }
    on enter=orchard {
        win
    }";

const SHOWS_TWO: &str = "
    on entered {
        show chat
        show talk
    }
    on done=chat {
        hint \"Go now.\"
    }
    on done=talk {
        hint \"And again.\"
    }
    on enter=orchard {
        win
    }";

fn casting(chat: &str, second: Option<(&str, &str)>) -> Arc<Drawn> {
    let stage = if second.is_some() { SHOWS_TWO } else { SHOWS_ONE };
    let bell = Bell { stages: &[("low", stage)], cutscene: Some(("chat", chat)), second, ..Bell::default() };
    drawn(bell.compiled())
}

/// One player at the mark, with nobody at the post, and looks so far apart.
fn waiting(mission: Arc<Drawn>, tick_ms: u64) -> Show {
    let mut show = Show::in_mission(mission, &[(0, 2.0)]);
    show.step_ms = tick_ms;
    show
}

fn man(show: &mut Show) {
    show.ground.holders.insert(Name::new("door").unwrap(), 0);
}

fn heard(show: &mut Show, words: &str) -> usize {
    show.lines(0, "H").iter().filter(|line| line.contains(words)).count()
}

const TICKS: [u64; 2] = [25, 20];

#[test]
fn one_whose_part_is_held_at_once_starts_at_once() {
    for tick in TICKS {
        let mut show = waiting(casting(CAST, None), tick);
        man(&mut show);
        show.goes_on_to(0.1);
        assert_eq!(show.camera, Some(Camera::Own), "at {tick} ms");
    }
}

#[test]
fn one_whose_part_is_held_later_starts_then_and_nothing_hears_it_done_before() {
    for tick in TICKS {
        let mut show = waiting(casting(CAST, None), tick);
        show.goes_on_to(3.0);
        assert_eq!((show.camera, heard(&mut show, "Go now.")), (None, 0), "at {tick} ms");
        man(&mut show);
        show.goes_on_to(3.1);
        assert_eq!((show.camera, heard(&mut show, "Go now.")), (Some(Camera::Own), 0), "at {tick} ms");
        show.goes_on_to(30.0);
        assert_eq!((show.camera, heard(&mut show, "Go now.")), (None, 1), "at {tick} ms");
    }
}

#[test]
fn one_whose_part_is_never_held_is_given_up_after_its_time_and_is_done() {
    for tick in TICKS {
        for (chat, seconds) in [(CAST.to_owned(), 15.0), (CAST.replace("actors baker", "actors baker\n    role other holder-of=door"), 15.0)] {
            let mut show = waiting(casting(&chat, None), tick);
            show.goes_on_to(seconds - 0.1);
            assert_eq!(heard(&mut show, "Go now."), 0, "at {tick} ms");
            show.goes_on_to(seconds + 0.1);
            assert_eq!((show.camera, heard(&mut show, "Go now.")), (None, 1), "at {tick} ms");
            let warned = show.noted.iter().filter(|note| note.contains("skipped: part") && note.contains("on door"));
            assert_eq!(warned.count(), 1, "{:?}", show.noted);
        }
    }
}

#[test]
fn one_whose_holder_dies_before_the_players_come_is_given_up() {
    for tick in TICKS {
        let mut show = waiting(casting(CAST, None), tick);
        show.ground.metres.insert(0, 50.0);
        man(&mut show);
        show.goes_on_to(2.0);
        show.ground.holders.clear();
        show.goes_on_to(14.9);
        assert_eq!(heard(&mut show, "Go now."), 0, "at {tick} ms");
        show.ground.metres.insert(0, 2.0);
        show.goes_on_to(15.2);
        assert_eq!((show.camera, heard(&mut show, "Go now.")), (None, 1), "at {tick} ms");
    }
}

#[test]
fn an_alarm_while_a_part_is_waited_for_gives_the_scene_up_for_good() {
    for tick in TICKS {
        let mut show = waiting(casting(CAST, None), tick);
        show.goes_on_to(2.0);
        show.ground.is_foe_alarmed = true;
        show.goes_on_to(2.2);
        assert_eq!((show.camera, heard(&mut show, "Go now.")), (None, 1), "at {tick} ms");
        assert!(show.noted.iter().any(|note| note.contains("the men are alarmed")), "{:?}", show.noted);
        show.ground.is_foe_alarmed = false;
        man(&mut show);
        show.goes_on_to(5.0);
        assert_eq!(show.camera, None, "at {tick} ms");
    }
}

#[test]
fn the_words_of_cast_wait_say_how_long() {
    let chat = CAST.to_owned();
    let bell = Bell { stages: &[("low", SHOWS_ONE)], cutscene: Some(("chat", &chat)), ..Bell::default() };
    let mut mission = bell.compiled();
    let cutscene = mission.cutscenes.get_mut(&Name::new("chat").unwrap()).unwrap();
    assert_eq!(cutscene.cast_wait, mission::Seconds(15.0));
    cutscene.cast_wait = mission::Seconds(4.0);
    let mut show = waiting(drawn(mission), 25);
    show.goes_on_to(4.1);
    assert_eq!(heard(&mut show, "Go now."), 1);
}

#[test]
fn two_that_are_shown_one_after_the_other_each_wait_for_their_own_parts() {
    let second = CAST.replace("keeper", "warden");
    for tick in TICKS {
        let mut show = waiting(casting(CAST, Some(("talk", &second))), tick);
        show.goes_on_to(3.0);
        assert_eq!((heard(&mut show, "Go now."), show.camera), (0, None), "at {tick} ms");
        man(&mut show);
        show.goes_on_to(40.0);
        let mut told = show.lines(0, "H");
        told.retain(|line| line.contains("Go now.") || line.contains("And again."));
        assert_eq!(told.len(), 2, "at {tick} ms: {told:?}");
    }
}

/// The keeper must be there; the helper may be missing, and the scene has a form for both.
const TWO_FORMS: &str = "
    mark at=bridge
    needs calm-within=30 together=10 wait=60
    actors baker
    role keeper holder-of=door if-nobody=skip
    role helper holder-of=stove if-nobody=without
    shot close=keeper there=helper for=3 {
        say helper \"Two of us.\"
    }
    shot close=keeper missing=helper for=3 {
        say keeper \"Alone here.\"
    }
    shot close=keeper for=3 {
        if \"there(helper) == 1\" {
            say helper \"Still both.\"
        }
    }";

#[test]
fn a_part_that_may_be_missing_gives_the_scene_its_form_with_one_player_and_with_three() {
    let players: [&[(usize, f64)]; 2] = [&[(0, 2.0)], &[(0, 2.0), (1, 2.0), (2, 2.0)]];
    for (tick, players) in TICKS.into_iter().flat_map(|tick| players.map(|players| (tick, players))) {
        for has_helper in [true, false] {
            let mut show = Show::in_mission(casting(TWO_FORMS, None), players);
            show.step_ms = tick;
            man(&mut show);
            if has_helper {
                show.ground.holders.insert(Name::new("stove").unwrap(), 0);
            }
            show.goes_on_to(30.0);
            let lines = show.lines(0, "");
            let count = |words: &str| lines.iter().filter(|line| line.contains(words)).count();
            let said = (count("Two of us."), count("Alone here."), count("Still both."));
            let expected = if has_helper { (1, 0, 1) } else { (0, 1, 0) };
            assert_eq!(said, expected, "at {tick} ms, {} players, helper {has_helper}: {lines:?}", players.len());
            assert_eq!(count("Go now."), 1, "the scene is done either way");
        }
    }
}

#[test]
fn a_scene_does_not_wait_for_a_part_that_may_be_missing() {
    for tick in TICKS {
        let mut show = waiting(casting(TWO_FORMS, None), tick);
        show.goes_on_to(1.0);
        assert_eq!(show.camera, None, "it waits for the keeper at {tick} ms");
        man(&mut show);
        show.goes_on_to(1.2);
        assert!(show.camera.is_some(), "at {tick} ms");
    }
}

/// The match says who holds the posts of this list: one that is left out leaves its part empty, and the scene skipped.
#[test]
fn the_posts_that_the_match_is_to_hold_are_those_of_short_scenes_too() {
    let mission = casting(TWO_FORMS, None);
    let posts: Vec<&str> = mission.mission.part_posts().map(Name::as_str).collect();
    assert!(posts.contains(&"door") && posts.contains(&"stove"), "{posts:?}");
}
