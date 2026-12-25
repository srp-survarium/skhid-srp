use std::collections::BTreeSet;
use std::sync::Arc;

use ::mission::bodies::Wardrobe;
use ::mission::map::Leaf;
use ::mission::things::Door;
use ::mission::words::LeafModel;
use ::mission::{Degrees, Drawn, Metres, Name};

use super::*;
use crate::v026g::missions::tables_of;

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

/// The kept mission with one door, "hut", whose shut leaf has its middle half a metre east of the hinge at (5, 0, 0).
fn with_a_door(locked: bool) -> Drawn {
    with_a_door_and(locked, None)
}

/// [`with_a_door`], with the leaf `mate` in the map beside its own.
fn with_a_door_and(locked: bool, mate: Option<Leaf>) -> Drawn {
    let mut mission = ::mission::kept_mission();
    let leaf = Leaf {
        hinge: Position { x: 5.0, y: 0.0, z: 0.0 },
        shut: Degrees(90.0),
        open: Degrees(0.0),
        width: Metres(1.0),
        height: Metres(2.0),
        model: LeafModel::Pale,
    };
    mission.map.leaves = std::iter::once(leaf).chain(mate).collect();
    let at = mission.map.points.keys().next().expect("a point").clone();
    mission.map.points.get_mut(&at).expect("the point").position = Position { x: 5.5, y: 0.0, z: 1.0 };
    let door = Door { at, title: None, starts_open: false, only: Default::default(), locked, key: locked.then(|| name("key")) };
    mission.doors = [(name("hut"), door)].into();
    let level = mission.head.difficulties[0].clone();
    mission.for_match(&level, 1).expect("the level").draw(&mut |_, _| 0)
}

/// The doors of a match that plays this mission.
fn doors_of(mission: &Drawn) -> Doors {
    let wardrobe = Wardrobe::deal(&mission.cast, 19).expect("a body for everybody");
    Doors::of(mission, tables_of(mission, &wardrobe).ok().map(Arc::new))
}

/// Man 3 takes the handle of the door "hut".
fn begins(doors: &Doors) -> HandDoes {
    HandDoes::Begins { man: 3, at: doors.doors[&name("hut")].at }
}

fn now(doors: &Doors) -> DoorNow {
    doors.now()[&name("hut")]
}

#[test]
fn a_door_told_to_open_is_open_at_once_and_one_told_to_shut_waits_for_the_world() {
    let mut doors = doors_of(&with_a_door(false));
    doors.tell(&name("hut"), DoorWord::Open).expect("the door");
    assert!(now(&doors).open);
    doors.tell(&name("hut"), DoorWord::Shut).expect("the door");
    assert!(now(&doors).open, "a man may stand in its doorway");
}

#[test]
fn a_door_that_begins_locked_is_locked_by_a_command_once() {
    let mut doors = doors_of(&with_a_door(true));
    assert_eq!(now(&doors), DoorNow { open: false, locked: true });
    assert_eq!(doors.lay_out().len(), 1);
    assert_eq!(doors.lay_out(), []);
    doors.tell(&name("hut"), DoorWord::Open).expect("the door");
    assert_eq!(now(&doors), DoorNow { open: true, locked: false });
}

#[test]
fn a_man_takes_the_handle_when_he_is_at_his_door_and_the_leaf_moves_at_the_mark() {
    let mut doors = doors_of(&with_a_door(false));
    let far = Position { x: 5.5, y: 0.0, z: 8.0 };
    let near = Position { x: 5.5, y: 0.0, z: 1.0 };
    doors.asks(&name("hut"), DoorWord::Open, 3, 1000);
    assert_eq!(doors.hands(1100, 900, |_| Some(far)), []);
    assert_eq!(doors.hands(2000, 900, |_| Some(near)), [begins(&doors)]);
    assert_eq!(doors.hands(2500, 900, |_| Some(near)), []);
    let moves = HandDoes::Moves { man: 3, door: name("hut"), word: DoorWord::Open };
    assert_eq!(doors.hands(2900, 900, |_| Some(near)), [moves]);
    assert_eq!(doors.hands(3000, 900, |_| Some(near)), []);
}

#[test]
fn a_man_who_dies_or_never_comes_to_the_door_leaves_it_as_it_is() {
    let mut doors = doors_of(&with_a_door(false));
    let far = Position { x: 5.5, y: 0.0, z: 8.0 };
    doors.asks(&name("hut"), DoorWord::Shut, 3, 0);
    assert_eq!(doors.hands(mission_rule::Door::WAITS_MS, 900, |_| Some(far)), []);
    assert!(doors.hands.is_empty());
    doors.asks(&name("hut"), DoorWord::Open, 3, 0);
    assert_eq!(doors.hands(10, 900, |_| None), []);
    assert!(doors.hands.is_empty());
}

#[test]
fn a_locked_door_is_for_the_bots_of_the_squads_side_once_the_squad_has_found_its_key() {
    let mission = with_a_door(true);
    let (own, other) = (mission.cast.players.clone(), name("strangers"));
    let (doors, men) = (doors_of(&mission), [(0, &own), (1, &other)]);
    assert_eq!(doors.of_bots(&mission, &BTreeSet::new(), &men)[0].users, 0);
    assert_eq!(doors.of_bots(&mission, &[name("key")].into(), &men)[0].users, 0b01);
}

#[test]
fn a_party_that_asks_for_one_door_has_it_opened_by_one_of_them() {
    let mut doors = doors_of(&with_a_door(false));
    let near = Position { x: 5.5, y: 0.0, z: 1.0 };
    for man in [3, 4, 5] {
        doors.asks(&name("hut"), DoorWord::Open, man, 1000);
    }
    assert_eq!(doors.hands(2000, 900, |_| Some(near)), [begins(&doors)]);
    assert_eq!(doors.hands(2900, 900, |_| Some(near)).len(), 1);
}

#[test]
fn a_man_whom_the_story_sends_goes_to_the_door_and_is_free_when_the_leaf_has_moved() {
    let mut doors = doors_of(&with_a_door(false));
    let near = Position { x: 5.5, y: 0.0, z: 1.0 };
    let far = Position { x: 5.5, y: 0.0, z: 30.0 };
    doors.sends(&name("hut"), DoorWord::Open, 3, 1000);
    assert_eq!(doors.goes_to(3), Some(near));
    assert_eq!(doors.hands(30_000, 900, |_| Some(far)), [], "he has longer than one who stands at it and asks");
    assert_eq!(doors.hands(40_000, 900, |_| Some(near)), [begins(&doors)]);
    let done = doors.hands(40_900, 900, |_| Some(near));
    assert!(matches!(done[..], [HandDoes::Moves { man: 3, .. }, HandDoes::IsFree { man: 3 }]));
    assert_eq!(doors.goes_to(3), None);
}

#[test]
fn after_a_restart_every_door_stands_as_the_checkpoint_had_it() {
    let row = DoorRow::new(0).unwrap();
    let mut doors = doors_of(&with_a_door(false));
    doors.tell(&name("hut"), DoorWord::Open).expect("the door");
    let kept_open = doors.now().clone();
    assert_eq!(doors.put_back(&kept_open), [row_command(row, DoorWord::Open)]);
    assert!(now(&doors).open);

    let mut doors = doors_of(&with_a_door(true));
    let kept_locked = doors.now().clone();
    doors.tell(&name("hut"), DoorWord::Open).expect("the door");
    assert_eq!(doors.put_back(&kept_locked), [row_command(row, DoorWord::Lock)]);
    assert_eq!(now(&doors), DoorNow { open: false, locked: true });
    assert_eq!(doors.lay_out(), [], "the lock is told");
}

#[test]
fn a_double_door_is_two_leaves_to_the_bots_and_one_door_to_everybody_else() {
    // The mate of the leaf that leads east from (5, 0, 0): it leads west from 2 m away.
    let leaf = with_a_door(false).map.leaves[0];
    let mate = Leaf { hinge: Position { x: 7.0, y: 0.0, z: 0.0 }, shut: Degrees(270.0), ..leaf };
    let mission = with_a_door_and(false, Some(mate));
    let own = mission.cast.players.clone();
    let doors = doors_of(&mission);
    assert_eq!(doors.now().len(), 1);
    let of_bots = doors.of_bots(&mission, &BTreeSet::new(), &[(0, &own)]);
    assert_eq!(of_bots.len(), 2);
    assert_eq!((of_bots[0].row, of_bots[0].users), (of_bots[1].row, of_bots[1].users));
    assert_eq!([of_bots[0].leaf.hinge[0], of_bots[1].leaf.hinge[0]], [5.0, 7.0]);
}
