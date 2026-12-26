use crate::tables::{Character, Point, Tables};
use crate::*;

fn row(n: u8) -> SceneryRow {
    SceneryRow::new(n).unwrap()
}

/// A paper that lies from the start and a key that is brought out later, each at a point of its own.
fn tables() -> Tables {
    let points = [1.0, 2.0].map(|x| Point::at([x, 0.0, 0.0], 0.0).unwrap());
    let rows = [(0, SceneryKind::Papers, false), (1, SceneryKind::Key, true)].map(|(point, kind, starts_second)| Scenery {
        point: PointRow::new(point).unwrap(),
        kind,
        starts_second,
    });
    let tables = Tables::of(Places::default(), &points, &[Character::default()], &[]).unwrap();
    tables.with_scenery(&rows).unwrap()
}

fn send(state: &mut State, tables: &Tables, command: Command) {
    for value in command.values() {
        state.step(tables, 0, Place::new(0).unwrap(), value);
    }
}

#[test]
fn a_row_is_in_its_first_state_until_the_server_turns_it_and_comes_back_through_the_world() {
    let tables = tables();
    let mut state = State::EMPTY;
    assert_eq!([0, 1, 2].map(|n| state.is_second(&tables, row(n))), [Some(false), Some(true), None]);
    let taken = Command::Turn { row: row(0), turned: true };
    assert!(!state.has(taken));
    send(&mut state, &tables, taken);
    let brought = Command::Turn { row: row(1), turned: true };
    send(&mut state, &tables, brought);
    let loaded = State::decode(Layout::NOW, &state.encode()).unwrap();
    assert_eq!([0, 1].map(|n| loaded.is_second(&tables, row(n))), [Some(true), Some(false)]);
    assert!(loaded.has(taken) && loaded.has(brought));
    send(&mut state, &tables, Command::Turn { row: row(0), turned: false });
    assert_eq!(state.is_second(&tables, row(0)), Some(false));
}

#[test]
fn a_restart_turns_every_row_back() {
    let tables = tables();
    let mut state = State::EMPTY;
    send(&mut state, &tables, Command::Turn { row: row(0), turned: true });
    send(&mut state, &tables, Command::Restart { nth: 1, from: PointRow::new(0).unwrap() });
    assert_eq!(state.is_second(&tables, row(0)), Some(false));
}

/// Every row's command is sent and read back, and a later one about the same row leaves nothing of the earlier one.
#[test]
fn every_row_has_its_own_command() {
    let tables = tables();
    let mut state = State::EMPTY;
    for n in scenery_rows() {
        send(&mut state, &tables, Command::Turn { row: n, turned: true });
        assert!(state.turned(n));
        let back = Command::Turn { row: n, turned: false };
        assert!(back.replaces(Command::Turn { row: n, turned: true }));
        assert!(!back.replaces(Command::Turn { row: row((n.get() + 1) % SCENERY), turned: true }));
    }
    assert_eq!(state.turned, u32::MAX);
}

#[test]
fn the_tables_come_back_from_their_bytes_and_a_row_at_no_point_is_refused() {
    let tables = tables();
    let mut run = Vec::new();
    tables.write(|bytes| run.extend_from_slice(bytes));
    assert_eq!(Tables::read(&run), Some((tables.clone(), &[][..])));
    assert_eq!(Tables::skip(&run), Some(&[][..]));
    let nowhere = Scenery { point: PointRow::new(2).unwrap(), ..Scenery::default() };
    assert_eq!(tables.with_scenery(&[nowhere]), None);
    // the entry of the scenery is the run's last: what it looks like is its last byte
    *run.last_mut().unwrap() = 0x7F;
    assert_eq!(Tables::read(&run), None, "a look that is none");
}

#[test]
fn no_two_kinds_share_a_number_and_the_stashs_twelve_is_free() {
    let numbers = SceneryKind::ALL.map(SceneryKind::number);
    for (at, number) in numbers.iter().enumerate() {
        assert!(!numbers[..at].contains(number), "{number}");
    }
    let bags = [SceneryKind::GogglesBag, SceneryKind::GogglesFirst, SceneryKind::GogglesBagOpen];
    assert_eq!(bags.map(SceneryKind::number), [14, 15, 16]);
    assert_eq!(SceneryKind::of(12), None);
}

#[test]
fn only_specks_are_seen_from_near_and_from_farther_over_a_thing_whose_place_is_told() {
    let reaches = SceneryKind::ALL.map(SceneryKind::seen_within);
    assert_eq!(reaches, [None, None, None, None, None, Some(15.0), Some(5.0), Some(15.0), None, None, None, None, None, None, None]);
    for kind in SceneryKind::ALL {
        assert_eq!(SceneryKind::of(kind.number()), Some(kind), "the match's options carry every kind");
    }
}
