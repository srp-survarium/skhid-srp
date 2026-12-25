use mission_rule::tables::{Character, Point};
use mission_rule::{PLACES, Place, Tables};

use super::*;

const START: Position = Position { x: 4.0, y: 0.0, z: 2.0 };
const WHERE_IT_FELL: Position = Position { x: 9.0, y: 0.0, z: 2.0 };
const MAN: usize = 3;

fn case() -> CarriedThing {
    CarriedThing {
        name: Name::new("case").expect("a name"),
        starts: (PointRow::new(0).expect("a row"), START),
        moved: None,
        is: ThingAt::Nowhere,
    }
}

/// The rule of games that have had these commands.
fn rule_after(commands: &[Command]) -> State {
    let mut rule = State::EMPTY;
    let bodies = (2..PLACES).filter_map(Place::new).collect();
    let tables = Tables::of(bodies, &[Point::default()], &[Character::default()], &[]).expect("rows");
    for value in commands.iter().flat_map(|command| command.values()) {
        rule.step(&tables, 0, Place::of_index(0).expect("a place"), value);
    }
    rule
}

#[test]
fn it_is_laid_at_its_point_once_and_is_there_before_any_world() {
    let mut case = case();
    let row = case.starts.0;
    let command = case.lay_out().expect("the first command");
    assert_eq!(command, Command::Thing(Moved { to: ThingTo::Point(row), turn: false }));
    assert_eq!(case.lay_out(), None);
    assert_eq!(case.told().1, ThingAt::Ground(START));
}

#[test]
fn it_is_in_hands_once_the_world_shows_them_taken_and_then_lies_where_it_fell() {
    let mut case = case();
    let laid = case.lay_out().expect("the first command");
    let given = case.command(ThingTo::Hands(Place::of_index(MAN).expect("a place")));
    assert_ne!(laid, given);
    let mut rule = rule_after(&[laid, given]);
    case.seen(&rule, Some(START));
    assert_eq!(case.told().1, ThingAt::Ground(START), "he has not taken it yet");
    rule.takes(Place::of_index(MAN).expect("a place"));
    case.seen(&rule, None);
    assert_eq!(case.told().1, ThingAt::Hands(MAN));
    rule.lets_go(Place::of_index(MAN).expect("a place"));
    case.seen(&rule, Some(WHERE_IT_FELL));
    assert_eq!(case.told().1, ThingAt::Ground(WHERE_IT_FELL));
}
