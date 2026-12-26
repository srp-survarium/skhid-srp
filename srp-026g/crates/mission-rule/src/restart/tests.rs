use match_place::{PLACES, Place};

use crate::squad::{Help, Stance};
use crate::tables::{Character, Point, Tables};
use crate::{Blow, CalmPace, CharacterRow, Comes, Command, Entry, Fault, Health, Layout, Life, Moved, PointRow, SoundRow, State, Stepped, ThingTo, TrapRow};
use crate::{Verdict, View};

fn place(n: u8) -> Place {
    Place::new(n).unwrap()
}

fn row(n: u16) -> PointRow {
    PointRow::new(n).unwrap()
}

fn at(x: u16) -> Point {
    Point::at([f32::from(x), 0.0, 0.0], 0.0).unwrap()
}

/// The first three places are players'; the points stand a metre apart, at x as their rows.
fn tables() -> Tables {
    let points: [Point; 8] = core::array::from_fn(|n| at(n as u16));
    let bodies = (3..PLACES).map(place).collect();
    Tables::of(bodies, &points, &[Character::default()], &[]).unwrap()
}

fn send(state: &mut State, lane: u8, command: Command) -> Stepped {
    command.values().map(|value| state.step(&tables(), 100, place(lane), value)).last().unwrap()
}

fn restart(nth: u8, from: u16) -> Command {
    Command::Restart { nth, from: row(from) }
}

fn spawn(at: u8) -> Command {
    let life = Life { point: row(1), character: CharacterRow::new(0).unwrap() };
    Command::Spawn { place: place(at), life, comes: Comes::New }
}

fn hold() -> Command {
    Command::Hold(View { black: true, shot: None })
}

/// A mission under way: bodies alive and dead, a trap, a sound, a fallen player, the fight over, the thing laid.
fn under_way() -> State {
    let mut state = State::EMPTY;
    for command in [
        spawn(5),
        spawn(6),
        Command::Calm { place: place(6), calm: Some(CalmPace::Walk) },
        Command::LayTrap(TrapRow::new(2).unwrap()),
        Command::BeginSound(SoundRow::new(1).unwrap()),
        Command::Thing(Moved { to: ThingTo::Point(row(4)), turn: true }),
        Command::PlayersFrom(row(2)),
        Command::FightEnded,
        hold(),
    ] {
        send(&mut state, 0, command);
    }
    state.entered(place(5));
    state.left(place(6), Health::of([0.5; 8]));
    state.entered(place(7));
    state.died(place(5));
    state.squad.stances[1] = Stance::Down { since: 40, help: Some(Help { by: place(2), since: 50 }) };
    state.hit_dead(place(0), Blow::default());
    state.gives_up(place(2));
    state
}

#[test]
fn a_restart_is_the_matchs_first_state_but_for_the_players_row_the_lanes_and_who_is_held() {
    let mut state = under_way();
    // a command of another lane that is not whole yet is dropped with the rest
    state.step(&tables(), 100, place(3), spawn(9).values().next().unwrap());
    let done = [state.commands_done(place(0)), state.commands_done(place(1))];
    let (held, worn) = (state.held, state.worn);
    assert!(held.is_some());

    assert!(matches!(send(&mut state, 1, restart(1, 5)), Stepped::Done(_)));

    // A man of the mission stays in his body until its next entry.
    let mut first = State { restarts: 1, players_from: row(5), held, worn, ..State::EMPTY };
    first.lanes[0].done = done[0];
    first.lanes[1].done = done[1] + 1;
    assert_eq!(state, first);
}

#[test]
fn each_restart_is_done_once_and_in_its_turn() {
    let mut state = State::EMPTY;
    assert_eq!(send(&mut state, 0, restart(2, 3)), Stepped::Fault(Fault::NotNext));
    assert!(!state.has(restart(1, 3)));
    assert!(matches!(send(&mut state, 0, restart(1, 3)), Stepped::Done(_)));
    send(&mut state, 0, spawn(5));
    // the same one come again changes nothing
    let done = state.commands_done(place(0));
    let mut after = state;
    assert!(matches!(send(&mut after, 0, restart(1, 3)), Stepped::Done(_)));
    after.lanes[0].done = done;
    assert_eq!(after, state);
    assert!(state.has(restart(1, 3)) && !state.has(restart(2, 3)));
    assert!(matches!(send(&mut state, 0, restart(2, 6)), Stepped::Done(_)));
    assert_eq!((state.restarts(), state.players_from()), (2, row(6)));
    assert!(state.life(place(5)).is_none());
    assert!(state.has(restart(1, 3)), "a later restart stands against an earlier one for good");
}

#[test]
fn a_mission_that_has_ended_does_not_begin_again() {
    let mut state = under_way();
    send(&mut state, 0, Command::End(Verdict::Lost));
    let before = state;
    assert_eq!(send(&mut state, 0, restart(1, 5)), Stepped::Fault(Fault::Decided(Verdict::Lost)));
    assert_eq!(State { lanes: before.lanes, ..state }, before);
}

#[test]
fn a_checkpoint_stands_whoever_of_the_players_lies() {
    let mut state = State::EMPTY;
    state.squad.stances[0] = Stance::Down { since: 40, help: None };
    state.squad.stances[1] = Stance::Dying;
    state.squad.stances[2] = Stance::Rising { since: 50, by: None };
    state.squad.got_up[0] = 2;
    assert!(state.lies(place(0)) && state.lies(place(1)) && !state.lies(place(2)));
    send(&mut state, 0, Command::PlayersFrom(row(4)));
    assert_eq!(state.players_from(), row(4));
    assert_eq!(state.squad.stances[..3], [Stance::Stands, Stance::Stands, Stance::Rising { since: 50, by: None }]);
    assert_eq!(state.squad.got_up[0], 0);
}

#[test]
fn the_players_begin_at_the_rows_from_the_one_that_the_rule_names() {
    let laid = tables().with_player_rows(2).unwrap();
    let mut state = State::EMPTY;
    let point = |state: &State, at: u8| state.players_point(&laid, place(at));
    assert_eq!([0, 1, 2].map(|n| point(&state, n)), [Some(at(0)), Some(at(1)), Some(at(0))]);
    send(&mut state, 0, Command::PlayersFrom(row(6)));
    assert_eq!(state.entry(place(1), &laid), Entry::Player(Some(at(7))));
    // tables that lay no rows for them leave the point to the game
    assert_eq!(state.entry(place(1), &tables()), Entry::Player(None));
}

#[test]
fn the_players_rank_counts_their_places_only() {
    // place 0 is a body's: the player at place 2 is the second player
    let bodies = [0].into_iter().chain(3..PLACES).map(place).collect();
    let laid = Tables::of(bodies, &[at(0), at(1), at(2)], &[Character::default()], &[]).unwrap().with_player_rows(3).unwrap();
    assert_eq!(State::EMPTY.players_point(&laid, place(2)), Some(at(1)));
}

#[test]
fn the_tables_carry_the_players_rows_to_every_game() {
    let laid = tables().with_player_rows(4).unwrap();
    let mut block = [0; 512];
    let mut length = 0;
    laid.write(|bytes| {
        block[length..length + bytes.len()].copy_from_slice(bytes);
        length += bytes.len();
    });
    let (read, rest) = Tables::read(&block[..length]).unwrap();
    assert_eq!((read, rest.len()), (laid.clone(), 0));
    assert_eq!(Tables::skip(&block[..length]), Some(&[][..]));
    // more rows than the table has points, or none, are no tables
    assert!(tables().with_player_rows(9).is_none() && tables().with_player_rows(0).is_none());
    block[length - 1] = 9;
    assert!(Tables::read(&block[..length]).is_none());
}

#[test]
fn the_world_keeps_the_restarts_and_the_players_row_and_the_commands_come_as_sent() {
    let mut state = State::EMPTY;
    send(&mut state, 0, restart(1, 1023));
    assert_eq!(State::decode(Layout::NOW, &state.encode()), Some(state));
    for command in [restart(255, 1023), Command::PlayersFrom(row(1023))] {
        let mut before = State { restarts: 254, ..State::EMPTY };
        assert_eq!(send(&mut before, 0, command), Stepped::Done(command));
    }
}

#[test]
fn a_rebirth_by_the_clock_is_next_while_another_player_stands() {
    let tables = tables();
    let mut state = State::EMPTY;
    let (own, mate) = (place(0), place(1));
    let both = |at: Place| at == own || at == mate;
    assert!(state.rebirth_next(&tables, own, both));
    // nobody else: alone, or the mate dead: the run begins anew at once
    assert!(!state.rebirth_next(&tables, own, |at| at == own));
    // a body of the mission is no mate
    assert!(!state.rebirth_next(&tables, own, |at| at == place(5)));
    state.squad.stances[1] = Stance::Down { since: 40, help: None };
    assert!(!state.rebirth_next(&tables, own, both));
    state.squad.stances[1] = Stance::Rising { since: 90, by: None };
    assert!(state.rebirth_next(&tables, own, both));
    send(&mut state, 0, Command::End(Verdict::Won));
    assert!(!state.rebirth_next(&tables, own, both));
}
