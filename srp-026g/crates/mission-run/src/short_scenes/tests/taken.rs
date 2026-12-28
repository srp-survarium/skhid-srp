//! A short scene that takes one thing away for each of its players, in shots of their own: however many play it, and
//! whether they watch it, skip it
//! or only get its captions, as many things are left as nobody took.

use super::*;

/// Four lamps stand for four things: the first two are taken with any squad, the others with a second and a third.
const THINGS: &str = "
    effect first lamp at=bridge on=#true
    effect second lamp at=bridge on=#true
    effect third lamp at=bridge on=#true
    effect fourth lamp at=bridge on=#true";

const SCENE: &str = "
    mark at=bridge
    needs calm-within=30 together=10 wait=5
    players most=3
    actors baker
    shot close=baker for=3 {
        switch first off
    }
    shot close=baker for=3 {
        switch second off
    }
    shot close=baker for=3 players-from=2 {
        switch third off
    }
    shot close=baker for=3 players-from=3 {
        switch fourth off
    }
    captions-only {
        switch first off
        switch second off
        if \"humans() >= 2\" {
            switch third off
        }
        if \"humans() >= 3\" {
            switch fourth off
        }
    }";

const STAGE: &str = "
    on entered {
        show chat
    }
    on enter=orchard {
        win
    }";

/// The story with so many players, each so far from the scene's mark.
fn show_of(players: usize, metres: f64) -> Show {
    let bell = Bell {
        things: THINGS,
        stages: &[("low", STAGE)],
        cutscene: Some(("chat", SCENE)),
        humans: Some((1, 3)),
        ..Bell::default()
    };
    let places: Vec<(usize, f64)> = (0..players).map(|place| (place, metres)).collect();
    Show::in_mission(drawn(bell.compiled()), &places)
}

fn left(show: &Show) -> Vec<String> {
    let on = show.play.effects().filter(|&(_, _, is_on)| is_on);
    on.map(|(name, _, _)| name.to_string()).collect()
}

/// What nobody takes, with one, two and three players.
const LEFT: [(usize, &[&str]); 3] = [(1, &["fourth", "third"]), (2, &["fourth"]), (3, &[])];

#[test]
fn what_is_left_is_the_same_whether_it_is_watched_or_skipped() {
    for (players, unused) in LEFT {
        for step_ms in [20, 25] {
            let mut watched = show_of(players, 2.0);
            watched.steps_on_to(20.0, step_ms);
            assert_eq!(watched.camera, None);
            assert_eq!(left(&watched), unused, "{players} watched");

            let mut skipped = show_of(players, 2.0);
            skipped.steps_on_to(1.0, step_ms);
            assert!(skipped.camera.is_some(), "it is on");
            for place in 0..players {
                skipped.says(place, "X");
            }
            skipped.steps_on_to(8.0, step_ms);
            assert_eq!(skipped.camera, None);
            assert_eq!(left(&skipped), unused, "{players} skipped");
        }
    }
}

/// A fight holds the scene off until it gives up and only says its captions: what it takes away is written there too.
#[test]
fn as_many_things_are_left_when_only_the_captions_are_said() {
    for (players, unused) in LEFT {
        for step_ms in [20, 25] {
            // The fight is on before the players come to the mark.
            let mut show = show_of(players, 20.0);
            show.ground.is_foe_alarmed = true;
            show.ground.metres.values_mut().for_each(|metres| *metres = 2.0);
            show.steps_on_to(8.0, step_ms);
            assert_eq!(show.camera, None);
            assert_eq!(left(&show), unused, "{players} captions");
        }
    }
}
