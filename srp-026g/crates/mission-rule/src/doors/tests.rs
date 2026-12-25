use match_place::Place;

use super::*;
use crate::tables::Character;
use crate::{Command, DoorWord, Layout};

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

fn word(state: &mut State, now: u32, door: u8, word: DoorWord) {
    says(state, now, Command::Door(row(door), word));
}

fn has(state: &State, door: u8, word: DoorWord) -> bool {
    state.has(Command::Door(row(door), word))
}

fn open(state: &State, door: u8) -> bool {
    state.door_open(&tables(), row(door)).unwrap()
}

#[test]
fn a_door_stands_as_it_starts_until_the_server_says() {
    let mut state = State::EMPTY;
    assert_eq!((open(&state, 0), open(&state, 1), state.door_moved(row(0))), (false, true, None));
    assert_eq!(state.door_open(&tables(), row(2)), None);
    word(&mut state, 500, 0, DoorWord::Open);
    assert_eq!((open(&state, 0), state.door_moved(row(0))), (true, Some(500)));
    assert!(has(&state, 0, DoorWord::Open) && !has(&state, 0, DoorWord::Shut));
    // told again, it has not moved again
    word(&mut state, 900, 0, DoorWord::Open);
    assert_eq!(state.door_moved(row(0)), Some(500));
}

#[test]
fn a_word_that_changes_nothing_is_had_all_the_same() {
    let mut state = State::EMPTY;
    assert!(!has(&state, 1, DoorWord::Open) && !has(&state, 0, DoorWord::Shut));
    word(&mut state, 100, 1, DoorWord::Open);
    word(&mut state, 200, 0, DoorWord::Shut);
    assert!(has(&state, 1, DoorWord::Open) && has(&state, 0, DoorWord::Shut));
    assert_eq!((open(&state, 0), open(&state, 1)), (false, true));
    assert_eq!((state.door_moved(row(0)), state.door_moved(row(1))), (None, None));
}

#[test]
fn a_door_shuts_only_once_no_man_stands_in_its_doorway() {
    let mut state = State::EMPTY;
    word(&mut state, 100, 1, DoorWord::Shut);
    assert!(open(&state, 1) && has(&state, 1, DoorWord::Shut));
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
    word(&mut state, 100, 0, DoorWord::Open);
    word(&mut state, 200, 0, DoorWord::Shut);
    state.shut_doors(&tables(), 300, &[], &[[0.5, 0.05, 0.3]]);
    assert!(open(&state, 0));
    word(&mut state, 400, 0, DoorWord::Open);
    state.shut_doors(&tables(), 500, &[], &[]);
    assert_eq!((open(&state, 0), state.door_moved(row(0))), (true, Some(100)));
}

#[test]
fn a_shutting_is_given_up_after_ten_seconds_and_the_lock_behind_it_does_nothing() {
    let mut state = State::EMPTY;
    let man = [[0.5, 0.0, 0.3]];
    word(&mut state, 100, 1, DoorWord::Shut);
    word(&mut state, 100, 1, DoorWord::Lock);
    state.shut_doors(&tables(), 100 + Door::WAITS_MS - 50, &man, &[]);
    assert!(open(&state, 1) && state.door_state(row(1)).locked);
    state.shut_doors(&tables(), 100 + Door::WAITS_MS, &man, &[]);
    // the doorway is free later, and nothing shuts the door of itself
    state.shut_doors(&tables(), 30_000, &[], &[]);
    word(&mut state, 30_100, 1, DoorWord::Lock);
    assert_eq!((open(&state, 1), state.door_state(row(1)).locked), (true, false));
    assert!(has(&state, 1, DoorWord::Shut) && has(&state, 1, DoorWord::Lock) && has(&state, 1, DoorWord::Open));
    // told to shut again, it does
    word(&mut state, 31_000, 1, DoorWord::Shut);
    state.shut_doors(&tables(), 31_000, &[], &[]);
    assert!(!open(&state, 1));
}

#[test]
fn a_shutting_at_once_does_not_wait_at_all() {
    let mut state = State::EMPTY;
    word(&mut state, 100, 1, DoorWord::ShutAtOnce);
    state.shut_doors(&tables(), 100, &[[0.5, 0.0, 0.3]], &[]);
    state.shut_doors(&tables(), 150, &[], &[]);
    assert!(open(&state, 1));
    word(&mut state, 200, 1, DoorWord::ShutAtOnce);
    state.shut_doors(&tables(), 200, &[], &[]);
    assert!(!open(&state, 1));
}

#[test]
fn a_locked_door_is_locked_while_it_is_shut_and_an_opening_unlocks_it() {
    let locked = |state: &State| state.door_locked(&tables(), row(0)).unwrap();
    let mut state = State::EMPTY;
    word(&mut state, 100, 0, DoorWord::Lock);
    assert!(locked(&state) && has(&state, 0, DoorWord::Lock));
    word(&mut state, 200, 0, DoorWord::Unlock);
    assert!(!locked(&state) && has(&state, 0, DoorWord::Unlock));
    word(&mut state, 300, 0, DoorWord::Lock);
    word(&mut state, 400, 0, DoorWord::Open);
    assert!(!locked(&state));
    // a lock said while the door is still to shut holds once it has
    word(&mut state, 500, 0, DoorWord::Shut);
    word(&mut state, 500, 0, DoorWord::Lock);
    assert!(!locked(&state));
    state.shut_doors(&tables(), 600, &[], &[]);
    assert!(locked(&state));
}

#[test]
fn a_word_leaves_nothing_of_the_earlier_one_that_it_stands_against() {
    let says = |word| Command::Door(row(0), word);
    assert!(says(DoorWord::Open).replaces(says(DoorWord::Shut)) && says(DoorWord::Open).replaces(says(DoorWord::Lock)));
    assert!(says(DoorWord::Shut).replaces(says(DoorWord::Open)) && !says(DoorWord::Shut).replaces(says(DoorWord::Lock)));
    assert!(!says(DoorWord::Lock).replaces(says(DoorWord::Shut)) && says(DoorWord::Unlock).replaces(says(DoorWord::Lock)));
    assert!(!says(DoorWord::Open).replaces(Command::Door(row(1), DoorWord::Shut)));
}

#[test]
fn its_doors_are_in_the_world_and_in_the_matchs_options() {
    let mut state = State::EMPTY;
    let read_back = |state: State| assert_eq!(State::decode(Layout::NOW, &state.encode()), Some(state));
    word(&mut state, 100, 1, DoorWord::Shut);
    word(&mut state, 200, 0, DoorWord::Open);
    word(&mut state, 300, 0, DoorWord::Shut);
    word(&mut state, 300, 0, DoorWord::Lock);
    read_back(state);
    state.shut_doors(&tables(), 400, &[], &[]);
    read_back(state);
    state.shut_doors(&tables(), 20_000, &[[0.5, 0.0, 0.3]], &[]);
    read_back(state);

    let mut block = Vec::new();
    tables().write(|bytes| block.extend_from_slice(bytes));
    assert_eq!(Tables::read(&block), Some((tables(), &[][..])));
}

#[test]
fn a_run_that_begins_anew_has_its_doors_as_they_started() {
    let mut state = State::EMPTY;
    word(&mut state, 100, 0, DoorWord::Open);
    says(&mut state, 200, Command::Restart { nth: 1, from: crate::PointRow::new(0).unwrap() });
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
