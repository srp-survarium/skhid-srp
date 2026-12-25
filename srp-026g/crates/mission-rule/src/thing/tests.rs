use match_place::Place;

use super::*;
use crate::tables::{Character, Tables};
use crate::{CharacterRow, Comes, Command, Layout, Life, State};

const CARRIER: u8 = 3;

fn place(n: u8) -> Place {
    Place::new(n).unwrap()
}

fn point(n: u16) -> ThingTo {
    ThingTo::Point(PointRow::new(n).unwrap())
}

fn hands() -> ThingTo {
    ThingTo::Hands {
        place: place(CARRIER),
        strikes: false,
    }
}

fn moved(to: ThingTo, turn: bool) -> Command {
    Command::Thing(Moved { to, turn })
}

/// Every place but the first two is a body.
fn plays(state: &mut State, command: Command) {
    let bodies = (2..match_place::PLACES).filter_map(Place::new).collect();
    let tables = Tables::of(bodies, &[Default::default()], &[Character::default()], &[]).unwrap();
    for value in command.values() {
        state.step(&tables, 0, place(0), value);
    }
}

fn after(commands: &[Command]) -> State {
    let mut state = State::EMPTY;
    let point = PointRow::new(0).unwrap();
    let life = Life {
        point,
        character: CharacterRow::new(0).unwrap(),
    };
    plays(
        &mut state,
        Command::Spawn {
            place: place(CARRIER),
            life,
            comes: Comes::New,
        },
    );
    state.entered(place(CARRIER));
    commands
        .iter()
        .for_each(|&command| plays(&mut state, command));
    state
}

#[test]
fn the_thing_is_where_the_last_command_has_it() {
    let nothing = State::EMPTY;
    assert_eq!(
        (
            nothing.carrier(),
            nothing.thing_lies(),
            nothing.thing_fell()
        ),
        (None, None, false)
    );
    let row = PointRow::new(0x3FF);
    let laid = moved(ThingTo::Point(row.unwrap()), false);
    let given = moved(hands(), true);
    let state = after(&[laid]);
    assert_eq!((state.carrier(), state.thing_lies()), (None, row));
    let state = after(&[laid, given]);
    assert_eq!(
        (state.carrier(), state.thing_lies()),
        (Some(place(CARRIER)), None)
    );
    assert!(state.has(given) && !state.has(laid));
    let state = after(&[laid, given, moved(ThingTo::Nowhere, false)]);
    assert_eq!(
        (state.carrier(), state.thing_lies(), state.thing_fell()),
        (None, None, false)
    );
}

#[test]
fn it_leaves_the_hands_of_whoever_dies_leaves_or_lets_it_go() {
    let given = moved(hands(), false);
    let falls: [fn(&mut State, Place); 3] = [
        |state, he| state.died(he),
        |state, he| state.left(he, None),
        |state, he| state.lets_go(he),
    ];
    for fall in falls {
        let mut state = after(&[given]);
        fall(&mut state, place(CARRIER + 1));
        assert_eq!(
            state.carrier(),
            Some(place(CARRIER)),
            "another's fate is nothing to it"
        );
        fall(&mut state, place(CARRIER));
        assert_eq!((state.carrier(), state.thing_fell()), (None, true));
        assert!(state.has(given), "the server need not send it again");
    }
}

#[test]
fn a_man_has_taken_it_once_it_was_in_his_hands() {
    let mut state = after(&[moved(hands(), false)]);
    state.takes(place(CARRIER + 1));
    assert!(!state.thing_taken(), "it was not given to him");
    state.takes(place(CARRIER));
    assert_eq!(
        (state.carrier(), state.thing_taken()),
        (Some(place(CARRIER)), true)
    );
    plays(&mut state, moved(hands(), true));
    assert!(!state.thing_taken(), "a new gift has to be taken anew");
}

/// A command can come again long after it was sent.
#[test]
fn a_thing_that_fell_is_given_to_the_same_man_by_a_new_command_alone() {
    let mut state = after(&[moved(hands(), false)]);
    state.lets_go(place(CARRIER));
    plays(&mut state, moved(hands(), false));
    assert_eq!(state.carrier(), None);
    assert!(!state.has(moved(hands(), true)));
    plays(&mut state, moved(hands(), true));
    assert_eq!(
        (state.carrier(), state.thing_fell()),
        (Some(place(CARRIER)), false)
    );
}

#[test]
fn a_dead_man_gets_nothing_into_his_hands() {
    let mut state = after(&[]);
    state.died(place(CARRIER));
    plays(&mut state, moved(hands(), false));
    assert_eq!((state.carrier(), state.thing_fell()), (None, true));
}

#[test]
fn a_command_about_the_thing_leaves_nothing_of_the_one_before() {
    let commands = [
        moved(ThingTo::Nowhere, false),
        moved(point(7), true),
        moved(hands(), false),
    ];
    for one in commands {
        assert!(commands.iter().all(|&other| one.replaces(other)));
        assert!(!one.replaces(Command::FightEnded) && !Command::FightEnded.replaces(one));
        assert_eq!(one.place(), None);
    }
}

#[test]
fn the_world_holds_all_of_it_and_nothing_else() {
    let mut fell = after(&[moved(hands(), true)]);
    fell.lets_go(place(CARRIER));
    let mut taken = after(&[moved(hands(), true)]);
    taken.takes(place(CARRIER));
    let states = [
        taken,
        after(&[]),
        after(&[moved(ThingTo::Nowhere, true)]),
        after(&[moved(point(0x3FF), true)]),
        after(&[moved(hands(), false)]),
        fell,
    ];
    for state in states {
        assert_eq!(State::decode(Layout::NOW, &state.encode()), Some(state));
    }
    // A thing at a point or nowhere that has left somebody's hands, one before any command, a point and a place that are none.
    for bytes in [
        [2 + 8, 1, 0],
        [1 + 8, 0, 0],
        [1, 1, 0],
        [4, 0, 0],
        [0, 1, 0],
        [2, 0, 4],
        [3, 20, 0],
        [3, 0, 1],
        [1 + 16, 0, 0],
        [3 + 8 + 16, 3, 0],
    ] {
        assert_eq!(Thing::decode(bytes), None, "{bytes:?}");
    }
}

#[test]
fn it_strikes_only_in_the_hands_that_were_given_it_to_strike_with() {
    let armed = ThingTo::Hands {
        place: place(CARRIER),
        strikes: true,
    };
    assert!(!after(&[moved(hands(), false)]).thing_strikes());
    let mut state = after(&[moved(armed, false)]);
    assert!(state.thing_strikes());
    assert_eq!(Thing::decode(state.thing.encode()), Some(state.thing));
    state.lets_go(place(CARRIER));
    assert!(!state.thing_strikes(), "it has left his hands");
}
