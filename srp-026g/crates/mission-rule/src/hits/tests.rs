use crate::tables::{Character, Point, Tables};
use crate::*;

fn row(n: u8) -> SceneryRow {
    SceneryRow::new(n).unwrap()
}

fn place(n: u8) -> Option<Place> {
    Place::new(n)
}

fn tables_of(kinds: &[SceneryKind]) -> Option<Tables> {
    let points = [Point::at([1.0, 0.0, 0.0], 0.0).unwrap()];
    let rows: Vec<Scenery> = kinds
        .iter()
        .map(|&kind| Scenery { point: PointRow::new(0).unwrap(), kind, starts_second: false })
        .collect();
    // The second place is a man of the mission; the others are players'.
    let bodies = [Place::new(1).unwrap()].into_iter().collect();
    Tables::of(bodies, &points, &[Character::default()], &[]).unwrap().with_scenery(&rows)
}

/// A paper, then the two things that are hurt.
fn tables() -> Tables {
    tables_of(&[SceneryKind::Papers, SceneryKind::Relay, SceneryKind::Radio]).unwrap()
}

#[test]
fn each_thing_has_its_own_sums_by_player_and_one_for_everyone_else() {
    let tables = tables();
    let mut state = State::EMPTY;
    // The players stand at places 0, 2, 3, 4 and 5.
    for (by, points) in [(place(0), 1), (place(2), 2), (place(4), 4), (place(5), 8), (place(1), 16), (None, 32)] {
        state.add_hit(&tables, row(1), by, points);
    }
    state.add_hit(&tables, row(2), place(0), 100);
    assert_eq!(state.hits(&tables, row(1)), Some([1, 2, 0, 4, 8 + 16 + 32]));
    assert_eq!(state.hits(&tables, row(2)), Some([100, 0, 0, 0, 0]));
    assert_eq!(state.hits(&tables, row(0)), None, "a paper is not hurt");
}

#[test]
fn a_sum_goes_past_its_largest_number_round_to_zero() {
    let tables = tables();
    let mut state = State::EMPTY;
    state.add_hit(&tables, row(1), place(0), u16::MAX);
    state.add_hit(&tables, row(1), place(0), 3);
    assert_eq!(state.hits(&tables, row(1)).unwrap()[0], 2);
}

#[test]
fn the_sums_come_back_through_the_world_and_a_run_that_begins_anew_has_none() {
    let tables = tables();
    let mut state = State::EMPTY;
    state.add_hit(&tables, row(2), place(3), 700);
    let loaded = State::decode(Layout::NOW, &state.encode()).unwrap();
    assert_eq!(loaded.hits(&tables, row(2)), Some([0, 0, 700, 0, 0]));
    for value in (Command::Restart { nth: 1, from: PointRow::new(0).unwrap() }).values() {
        state.step(&tables, 0, Place::new(0).unwrap(), value);
    }
    assert_eq!(state.hits(&tables, row(2)), Some([0; SHOOTERS]));
}

#[test]
fn a_match_has_room_for_so_many_things_that_are_hurt_and_no_more() {
    let most = [SceneryKind::Radio; HIT_THINGS];
    assert!(tables_of(&most).is_some());
    assert!(tables_of(&[&most[..], &[SceneryKind::Relay]].concat()).is_none());
    assert!(tables_of(&[&most[..], &[SceneryKind::Papers]].concat()).is_some());
}
