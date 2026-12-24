use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use mission::map::Position;
use mission::words::Bark;
use mission::{Drawn, Mission, Name};

use super::super::meadow::{Bell, Meadow, drawn, with_a_foe};
use super::super::run::End;
use super::super::tell::{Around, Does};
use super::super::watch::{Eye, Player, Press, Sight};
use super::{Due, InPlay, Scene};

/// The only player, at place 3 of the match. The bridge is at (5, 0, 0).
const PLAYER: usize = 3;

struct Nobody;

impl Around for Nobody {
    fn place_of(&self, _: &Name) -> Option<usize> {
        None
    }

    fn distance(&self, _: usize, _: &Name) -> Option<f64> {
        None
    }

    fn away(&self, _: usize, _: Position) -> Option<f64> {
        None
    }
}

/// The player goes to the bank, then rings the bell at the bridge.
fn bell() -> Arc<Drawn> {
    drawn(bells())
}

fn bells() -> Mission {
    let walk = "
    goal find_bridge marker=bridge
    on enter=bank {
        objective done find_bridge
        hint \"Hold the key.\"
        goto ring
    }";
    let ring = "
    on use=bridge hold=2 prompt=\"Ring\" {
        say radio \"Well rung.\"
        win
    }";
    let bell = Bell {
        tasks: "objective find_bridge order=1 {
    goal \"Find the bridge.\"
}",
        stages: &[("walk", walk), ("ring", ring)],
        ..Bell::default()
    };
    bell.compiled()
}

/// The player stands so far to the east and looks at the bridge, with these presses of his use key.
fn with_scene<T>(at: Duration, east: f64, presses: &[Press], does: impl FnOnce(&Scene) -> T) -> T {
    with_done(at, east, presses, &[], does)
}

/// The same, and the mission's people have done this.
fn with_done<T>(at: Duration, east: f64, presses: &[Press], done: &[Does], does: impl FnOnce(&Scene) -> T) -> T {
    let bridge = Position { x: 5.0, y: 0.0, z: 0.0 };
    let eye = Position { x: east, y: 1.5, z: 0.0 };
    let far = (bridge.x - eye.x).hypot(eye.y);
    let player = Player {
        feet: Position { y: 0.0, ..eye },
        eye: Eye {
            at: eye,
            ahead: Position { x: (bridge.x - eye.x) / far, y: -eye.y / far, z: 0.0 },
        },
        presses: presses.to_vec(),
    };
    does(&Scene {
        sight: Sight {
            at,
            players: BTreeMap::from([(PLAYER, player)]),
            characters: BTreeMap::new(),
            is_clear: &|_, _| true,
        },
        world: &Meadow::default(),
        around: &Nobody,
        done,
    })
}

fn begun() -> InPlay {
    let begun = with_scene(Duration::ZERO, 20.0, &[], |scene| InPlay::begin(bell(), scene));
    begun.unwrap_or_else(|why| panic!("{why}")).0
}

fn lines(due: &Due) -> Vec<&str> {
    due.told.iter().map(|told| told.line.as_str()).collect()
}

#[test]
fn what_an_enemy_does_is_read_in_the_round_in_which_it_is_seen() {
    let foe = drawn(with_a_foe(bells()));
    let begun = with_scene(Duration::ZERO, 20.0, &[], |scene| InPlay::begin(foe, scene));
    let (mut play, _) = begun.unwrap_or_else(|why| panic!("{why}"));
    with_scene(Duration::ZERO, 20.0, &[], |scene| play.panel_says(PLAYER, "L en", scene));
    let raises = Does {
        man: 0,
        what: Bark::SawYou,
        at: Position { x: 5.0, y: 0.0, z: -1.25 },
        caused_by: Some(PLAYER),
    };
    let due = with_done(Duration::from_secs(1), 20.0, &[], &[raises], |scene| play.round(scene));
    assert_eq!(lines(&due), ["E alarm 500,0,-125|Villager"]);
}

/// What the player does reaches the story, and what comes of it reaches his panel, in the same round.
#[test]
fn a_mission_goes_from_its_first_goal_to_its_end() {
    let secs = Duration::from_secs;
    let mut play = begun();
    let shown = with_scene(secs(1), 20.0, &[], |scene| {
        play.round(scene);
        play.panel_says(PLAYER, "L en", scene)
    });
    let shown: Vec<_> = shown.told.iter().map(|told| (told.to, told.line.as_str())).collect();
    assert_eq!(shown, [(PLAYER, "G 0 - 500,0,0|Find the bridge."), (PLAYER, "N 599 r|"), (PLAYER, "U - -|")]);

    let at_the_bank = with_scene(secs(2), 4.5, &[], |scene| play.round(scene));
    assert_eq!(lines(&at_the_bank), ["G 0 - -|", "U own 2|Ring", "H 2|Hold the key."]);
    assert_eq!(at_the_bank.end, None);

    let held = [Press { down: secs(3), up: None }];
    let begins = with_scene(secs(3), 4.5, &held, |scene| play.round(scene));
    assert_eq!((lines(&begins), &begins.end), (vec![], &None));
    let rung = with_scene(secs(5), 4.5, &held, |scene| play.round(scene));
    assert_eq!(lines(&rung), ["U - -|", "S 2 - v||Well rung."]);
    assert_eq!(rung.end, Some(End::Won));

    let after = with_scene(secs(6), 4.5, &held, |scene| play.round(scene));
    assert_eq!((after.end, after.deeds), (None, vec![]), "a mission ends once");
}
