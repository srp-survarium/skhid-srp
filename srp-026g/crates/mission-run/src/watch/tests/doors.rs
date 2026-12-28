//! The use key at a door, and what the story hears of it.

use mission::story::DoorWord;

use super::*;
use crate::meadow::WAY_OUT;
use crate::doors::{DoorNow, Turn};
use crate::run::UseDoes;

/// The hinge of the meadow's one leaf is at (5, 0, 2); shut, it goes a metre east.
const LEAF: Position = Position { x: 5.5, y: 0.0, z: 2.0 };
/// Open, it goes a metre north.
const LEAF_OPEN: Position = Position { x: 5.0, y: 0.0, z: 2.5 };

/// A player two metres before the shut leaf, who looks at its handle.
fn before_it() -> Player {
    looks_at_handle(LEAF)
}

/// A player two metres south of a leaf that has its middle here, who looks at its handle.
fn looks_at_handle(leaf: Position) -> Player {
    let eye = Position { x: leaf.x, y: 1.5, z: leaf.z - 2.0 };
    let (up, ahead) = (1.0 - eye.y, leaf.z - eye.z);
    let far = up.hypot(ahead);
    Player {
        feet: Position { x: eye.x, y: 0.0, z: eye.z },
        eye: Eye { at: eye, ahead: Position { x: 0.0, y: up / far, z: ahead / far } },
        medkit: false,
        aims: false,
        health: 1.0,
        presses: Vec::new(),
    }
}

/// A story with a door that has these settings, and a key somewhere else.
fn with_a_door(settings: &str) -> Watched {
    let things = format!("door hut at=bridge {settings}\nthing latch key at=\"tree\" title=\"The key\"");
    let wait = "
    on opened=hut who=humans {
        win
    }";
    let mission = Bell { things: &things, stages: &[("wait", wait)], ..Bell::default() }.compiled();
    Watched { play: Play::begin(mission), ..Watched::new() }
}

/// What the key offers a player who looks at the leaf where it stands.
fn offers_of(watched: &mut Watched) -> Vec<Turn> {
    let is_open = watched.play.world.doors.get(&name("hut")).is_some_and(|now| now.open);
    let player = looks_at_handle(if is_open { LEAF_OPEN } else { LEAF });
    watched.with_sight(0, &[(0, player)], |_, play, sight| {
        let offered = offered(sight, &play.run, &play.world);
        let turns = offered.values().filter_map(|offer| match offer {
            Offer::Use(one) => match one.does {
                UseDoes::Turns(_, turn) => Some(turn),
                _ => None,
            },
            Offer::Word(..) => None,
        });
        turns.collect()
    })
}

fn stands(watched: &mut Watched, open: bool, locked: bool) {
    watched.play.world.doors.insert(name("hut"), DoorNow { open, locked });
}

#[test]
fn a_door_is_offered_to_open_or_to_shut_by_how_it_stands() {
    let mut watched = with_a_door("");
    assert_eq!(offers_of(&mut watched), [Turn::Open]);
    stands(&mut watched, true, false);
    assert_eq!(offers_of(&mut watched), [Turn::Shut]);
}

#[test]
fn a_locked_door_says_so_until_its_key_is_found() {
    let mut watched = with_a_door("locked=#true key=latch");
    stands(&mut watched, false, true);
    assert_eq!(offers_of(&mut watched), [Turn::Locked]);
    let presses = [Press { down: Duration::from_millis(100), up: None }];
    let mut player = before_it();
    player.presses = presses.to_vec();
    let seen = watched.with_sight(200, &[(0, player)], |watch, play, sight| watch.look(sight, &play.run, &play.world));
    assert!(seen.turned.is_empty() && seen.happened.iter().all(|one| !matches!(one.what, Happening::Opened { .. })));
    let found = Happening::Use { spot: Spot::Thing(name("latch")), hold: Some(Seconds(3.0)) };
    watched.play.happens(Duration::from_secs(1), found);
    assert_eq!(offers_of(&mut watched), [Turn::Open]);
}

#[test]
fn a_door_of_other_sides_is_locked_to_the_players() {
    let mut watched = with_a_door("for=\"locals\"");
    assert_eq!(offers_of(&mut watched), [Turn::Open], "the players are of the locals");
    let mut mission = Bell { things: "door hut at=bridge", stages: &[("wait", WAY_OUT)], ..Bell::default() }.compiled();
    let door = mission.doors.get_mut(&name("hut")).expect("the hut");
    door.only = [name("raiders")].into();
    mission.cast.sides.insert(name("raiders"));
    watched.play = Play::begin(mission);
    assert_eq!(offers_of(&mut watched), [Turn::Locked]);
    stands(&mut watched, true, false);
    assert_eq!(offers_of(&mut watched), []);
}

#[test]
fn two_who_open_a_door_at_once_open_it_once() {
    let mut watched = with_a_door("");
    let mut player = before_it();
    player.presses = vec![Press { down: Duration::from_millis(100), up: None }];
    let players = [(0, player.clone()), (1, player)];
    let seen = watched.with_sight(200, &players, |watch, play, sight| watch.look(sight, &play.run, &play.world));
    assert_eq!(seen.turned, BTreeMap::from([(name("hut"), DoorWord::Open)]));
    let opened = seen.happened.iter().filter(|one| matches!(one.what, Happening::Opened { .. }));
    assert_eq!(opened.count(), 1);
}
