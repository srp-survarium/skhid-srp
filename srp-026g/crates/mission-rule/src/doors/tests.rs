use match_place::Place;

use super::*;
use crate::tables::Character;
use crate::{Command, Layout};

/// A door whose shut leaf lies along x from its hinge at the middle of the map, 1.12 m long and 2.3 m high.
fn leaf(starts_open: bool) -> Door {
    let point = |x, z| Point::at([x, 0.0, z], 0.0).unwrap();
    Door {
        hinge: point(0.0, 0.0),
        shut: point(0.56, 0.0),
        open: point(0.0, 0.56),
        high: 115,
        starts_open,
    }
}

fn tables() -> Tables {
    Tables::of(Default::default(), &[Default::default()], &[Character::default()], &[])
        .unwrap()
        .with_doors(&[leaf(false), leaf(true)])
        .unwrap()
}

fn row(n: u8) -> DoorRow {
    DoorRow::new(n).unwrap()
}

fn says(state: &mut State, now: u32, command: Command) {
    let tables = tables();
    for value in command.values() {
        state.step(&tables, now, Place::new(0).unwrap(), value);
    }
}

fn open(state: &State, door: u8) -> bool {
    state.door_open(&tables(), row(door)).unwrap()
}

#[test]
fn a_door_stands_as_it_starts_until_the_server_says() {
    let mut state = State::EMPTY;
    assert_eq!(
        (open(&state, 0), open(&state, 1), state.door_moved(row(0))),
        (false, true, None)
    );
    assert_eq!(state.door_open(&tables(), row(2)), None);
    says(&mut state, 500, Command::OpenDoor(row(0)));
    assert_eq!((open(&state, 0), state.door_moved(row(0))), (true, Some(500)));
    assert!(state.has(Command::OpenDoor(row(0))) && !state.has(Command::ShutDoor(row(0))));
    // told again, it has not moved again
    says(&mut state, 900, Command::OpenDoor(row(0)));
    assert_eq!(state.door_moved(row(0)), Some(500));
}

#[test]
fn a_door_shuts_only_once_no_man_stands_in_its_doorway() {
    let mut state = State::EMPTY;
    says(&mut state, 100, Command::ShutDoor(row(1)));
    assert!(open(&state, 1) && state.has(Command::ShutDoor(row(1))));
    for feet in [[0.5, 0.0, 0.4], [1.1, -1.0, 0.0], [-0.3, 2.0, 0.0]] {
        state.shut_doors(&tables(), 200, &[feet], &[]);
        assert!(open(&state, 1), "a man at {feet:?} is in the doorway");
    }
    // beside the leaf, past its edge, on the floor above and on the floor below
    let beside = [[0.5, 0.0, 0.5], [1.7, 0.0, 0.0], [0.5, 2.4, 0.0], [0.5, -2.4, 0.0]];
    state.shut_doors(&tables(), 300, &beside, &[]);
    assert_eq!((open(&state, 1), state.door_moved(row(1))), (false, Some(300)));
}

#[test]
fn a_carried_thing_in_the_doorway_holds_the_door_and_an_opening_gives_the_shutting_up() {
    let mut state = State::EMPTY;
    says(&mut state, 100, Command::OpenDoor(row(0)));
    says(&mut state, 200, Command::ShutDoor(row(0)));
    state.shut_doors(&tables(), 300, &[], &[[0.5, 0.05, 0.3]]);
    assert!(open(&state, 0));
    says(&mut state, 400, Command::OpenDoor(row(0)));
    state.shut_doors(&tables(), 500, &[], &[]);
    assert_eq!((open(&state, 0), state.door_moved(row(0))), (true, Some(100)));
}

#[test]
fn its_doors_are_in_the_world_and_in_the_matchs_options() {
    let mut state = State::EMPTY;
    says(&mut state, 100, Command::ShutDoor(row(1)));
    says(&mut state, 200, Command::OpenDoor(row(0)));
    says(&mut state, 300, Command::ShutDoor(row(0)));
    assert_eq!(State::decode(Layout::NOW, &state.encode()), Some(state));
    state.shut_doors(&tables(), 400, &[], &[]);
    assert_eq!(State::decode(Layout::NOW, &state.encode()), Some(state));

    let mut block = Vec::new();
    tables().write(|bytes| block.extend_from_slice(bytes));
    assert_eq!(Tables::read(&block), Some((tables(), &[][..])));
}

#[test]
fn a_run_that_begins_anew_has_its_doors_as_they_started() {
    let mut state = State::EMPTY;
    says(&mut state, 100, Command::OpenDoor(row(0)));
    says(
        &mut state,
        200,
        Command::Restart {
            nth: 1,
            from: crate::PointRow::new(0).unwrap(),
        },
    );
    assert_eq!((open(&state, 0), state.door_moved(row(0))), (false, None));
}

#[test]
fn the_box_round_a_leaf_is_as_wide_as_twice_from_its_hinge_to_its_middle() {
    let near = |one: [f32; 3], other: [f32; 3]| one.iter().zip(other).all(|(one, other)| (one - other).abs() < 0.02);
    let door = leaf(false);
    let (middle, size) = door.leaf_box(false);
    assert!(near(middle, [0.56, 1.15, 0.0]) && near(size, [1.12, 2.3, 0.07]), "{middle:?} {size:?}");
    let (middle, size) = door.leaf_box(true);
    assert!(near(middle, [0.0, 1.15, 0.56]) && near(size, [0.07, 2.3, 1.12]), "{middle:?} {size:?}");
    // turned half way between the two, each thickness counts for its part
    let slanted = Door { shut: Point::at([0.4, 0.0, 0.4], 0.0).unwrap(), ..door };
    let (_, size) = slanted.leaf_box(false);
    assert!(near(size, [0.85, 2.3, 0.85]), "{size:?}");
}
