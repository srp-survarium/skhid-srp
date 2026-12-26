use super::{Along, STEP_M, Stood};
use crate::state::State;
use crate::tables::{Character, Point};
use crate::{Command, Place, Places, PointRow, Stepped, Tables};

fn place(at: u8) -> Place {
    Place::new(at).expect("a place")
}

fn send(state: &mut State, command: Command) {
    let tables = Tables::of(Places::NONE, &[Point::default()], &[Character::default()], &[]).expect("rows");
    let done = command.values().map(|value| state.step(&tables, 1_000, place(0), value)).last();
    assert_eq!(done, Some(Stepped::Done(command)));
}

fn keeps(state: &mut State, at: u8, feet: [f32; 3], yaw: f32) {
    for stood in Stood::at(place(at), feet, yaw) {
        send(state, Command::Keep(stood));
    }
}

#[test]
fn where_a_man_stood_comes_back_to_within_a_step_and_is_kept_over_a_loaded_world() {
    let mut state = State::EMPTY;
    keeps(&mut state, 1, [412.37, -3.21, -1_087.9], -1.0);
    let loaded = State::decode(crate::Layout::NOW, &state.encode()).expect("its own bytes");
    assert_eq!(loaded, state);
    let (feet, yaw) = loaded.stood(place(1)).expect("kept");
    for (kept, stood) in feet.into_iter().zip([412.37, -3.21, -1_087.9]) {
        assert!((kept - stood).abs() <= STEP_M / 2.0 + 1.0e-4, "{kept} for {stood}");
    }
    assert!((yaw - (core::f32::consts::TAU - 1.0)).abs() < 1.0e-3);
    assert_eq!(loaded.stood(place(0)), None);
}

#[test]
fn a_man_of_whom_not_all_has_come_is_not_put_anywhere() {
    let mut state = State::EMPTY;
    let [x, ..] = Stood::at(place(2), [1.0, 2.0, 3.0], 0.0);
    assert_eq!(x.along, Along::X);
    send(&mut state, Command::Keep(x));
    assert_eq!(state.stood(place(2)), None);
    assert!(state.has(Command::Keep(x)));
}

#[test]
fn putting_back_forgets_and_only_those_it_names() {
    let mut state = State::EMPTY;
    keeps(&mut state, 0, [10.0, 0.0, 10.0], 0.5);
    keeps(&mut state, 2, [20.0, 0.0, 20.0], 0.5);
    let back = Command::PutBack([place(0)].into_iter().collect());
    assert!(!state.has(back));
    send(&mut state, back);
    assert!(state.has(back));
    assert_eq!(state.stood(place(0)), None);
    assert!(state.stood(place(2)).is_some());
}

#[test]
fn whoever_died_is_not_put_back() {
    let mut state = State::EMPTY;
    keeps(&mut state, 0, [10.0, 0.0, 10.0], 0.5);
    state.died(place(0));
    assert_eq!(state.stood(place(0)), None);
}

#[test]
fn putting_back_takes_the_place_of_what_was_to_be_kept() {
    let [x, y, ..] = Stood::at(place(1), [1.0, 2.0, 3.0], 0.0);
    let back = Command::PutBack([place(1)].into_iter().collect());
    assert!(back.replaces(Command::Keep(x)));
    assert!(Command::Keep(x).replaces(Command::Keep(x)) && !Command::Keep(x).replaces(Command::Keep(y)));
}

#[test]
fn a_run_that_begins_anew_keeps_nobodys_place() {
    let mut state = State::EMPTY;
    keeps(&mut state, 0, [10.0, 0.0, 10.0], 0.5);
    send(&mut state, Command::Restart { nth: 1, from: PointRow::FIRST });
    assert_eq!(state.stood(place(0)), None);
}
