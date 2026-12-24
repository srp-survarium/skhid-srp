use super::tables::{Character, Kit, Point};
use super::*;

fn place(n: u8) -> Place {
    Place::new(n).unwrap()
}

fn life(point: u16, character: u8) -> Life {
    Life {
        point: PointRow::new(point).unwrap(),
        character: CharacterRow::new(character).unwrap(),
    }
}

fn spawn(at: u8, point: u16, character: u8) -> Command {
    Command::Spawn {
        place: place(at),
        life: life(point, character),
    }
}

fn calm(at: u8, calm: bool) -> Command {
    Command::Calm {
        place: place(at),
        calm,
    }
}

/// `command` sent whole on `lane`: what its last value did.
fn send(state: &mut State, lane: u8, command: Command) -> Stepped {
    command
        .values()
        .map(|value| state.step(place(lane), value))
        .last()
        .unwrap()
}

/// The state as a game has it that loaded the world of `state`.
fn through_the_world(state: &State) -> State {
    State::decode(&state.encode()).unwrap()
}

fn places() -> impl Iterator<Item = Place> {
    (0..PLACES).map(place)
}

/// Two points and three characters of a match whose first four places are players'.
fn tables() -> Tables {
    let points = [1.0, 2.0].map(|x| Point::at([x, 0.0, 0.0], 0.0).unwrap());
    let characters = Kit::ALL.map(|kit| Character { kit });
    Tables::of((4..PLACES).map(place).collect(), &points, &characters).unwrap()
}

#[test]
fn every_spawn_comes_as_it_was_sent_and_takes_four_ticks() {
    for at in places() {
        for point in (0..1024).filter_map(PointRow::new) {
            for character in (0..64).filter_map(CharacterRow::new) {
                let life = Life { point, character };
                let command = Command::Spawn { place: at, life };
                assert_eq!(command.values().count() as u32, Command::SPAWN_TICKS);
                let mut state = State::EMPTY;
                assert_eq!(send(&mut state, 0, command), Stepped::Done(command));
                assert_eq!(state.life(at), Some(life));
            }
        }
    }
}

/// By it the server finds out what got lost on the way to the games.
#[test]
fn a_state_has_a_command_once_its_last_value_is_played() {
    for command in [spawn(7, 37, 5), calm(7, true), Command::End(Verdict::Won)] {
        let mut state = State::EMPTY;
        send(&mut state, 3, spawn(7, 1, 1));
        for value in command.values() {
            assert!(!state.has(command));
            state.step(place(3), value);
        }
        assert!(state.has(command));
        state.entered(place(7));
        state.died(place(7));
        assert!(through_the_world(&state).has(command));
    }
}

/// The next life has a mark of its own, which can get lost as the first one's could.
#[test]
fn a_calm_for_the_next_life_is_missing_until_it_comes() {
    let mut state = State::EMPTY;
    send(&mut state, 0, spawn(7, 1, 1));
    state.entered(place(7));
    state.died(place(7));
    send(&mut state, 0, spawn(7, 2, 2));
    assert!(!state.has(calm(7, true)));
    send(&mut state, 0, calm(7, true));
    assert!(state.has(calm(7, true)));
}

#[test]
fn a_command_replaces_an_earlier_one_of_its_kind_for_the_same_place() {
    let kinds = |at| [spawn(at, 37, 5), calm(at, true), Command::End(Verdict::Won)];
    let earlier = [spawn(7, 1, 1), calm(7, false), Command::End(Verdict::Lost)];
    for (number, command) in kinds(7).into_iter().enumerate() {
        let replaced = earlier.map(|earlier| command.replaces(earlier));
        assert_eq!(replaced, std::array::from_fn(|of| of == number), "{command:?}");
    }
    for command in [spawn(7, 37, 5), calm(7, true)] {
        assert!(kinds(8).into_iter().all(|earlier| !command.replaces(earlier)));
    }
}

#[test]
fn a_spawn_names_one_place_and_the_lane_it_travels_on_stays_a_player() {
    let mut state = State::EMPTY;
    send(&mut state, 0, spawn(7, 37, 5));
    for at in places() {
        assert_eq!(state.life(at), (at == place(7)).then_some(life(37, 5)));
    }
}

#[test]
fn a_command_sent_again_changes_nothing_but_the_count() {
    for command in [spawn(7, 37, 5), calm(7, true), Command::End(Verdict::Won)] {
        let mut state = State::EMPTY;
        send(&mut state, 2, spawn(7, 37, 5));
        send(&mut state, 0, command);
        let once = state;
        assert_eq!(send(&mut state, 1, command), Stepped::Done(command));
        assert_eq!(
            (state.life(place(7)), state.calm(place(7)), state.verdict()),
            (once.life(place(7)), once.calm(place(7)), once.verdict())
        );
        assert_eq!(
            (state.commands_done(place(0)), state.commands_done(place(1))),
            (1, 1)
        );
    }
}

/// Two lanes, each in the middle of a command, and a world written and loaded between any two
/// values: a game set right half way ends where the others do.
#[test]
fn a_command_goes_on_after_a_load_at_any_of_its_values() {
    let sent = [
        spawn(19, 1023, 63),
        spawn(3, 512, 1),
        Command::End(Verdict::Lost),
    ];
    let mut stayed = State::EMPTY;
    let mut loaded = State::EMPTY;
    for pair in sent.windows(2) {
        let mut lanes = [pair[0].values(), pair[1].values()];
        for _ in 0..4 {
            for (lane, values) in lanes.iter_mut().enumerate() {
                let Some(value) = values.next() else { continue };
                loaded = through_the_world(&loaded);
                assert_eq!(
                    loaded.step(place(lane as u8), value),
                    stayed.step(place(lane as u8), value)
                );
                assert_eq!(loaded, stayed);
            }
        }
    }
    assert_eq!(stayed.life(place(19)), Some(life(1023, 63)));
    assert_eq!(stayed.life(place(3)), Some(life(512, 1)));
    assert_eq!(stayed.verdict(), Some(Verdict::Lost));
}

#[test]
fn a_new_code_drops_the_command_before_it_and_says_so() {
    let mut state = State::EMPTY;
    let lane = place(2);
    for value in spawn(7, 37, 5).values().take(3) {
        state.step(lane, value);
    }
    let mut next = Command::End(Verdict::Won).values();
    assert_eq!(
        state.step(lane, next.next().unwrap()),
        Stepped::Fault(Fault::Dropped)
    );
    assert_eq!(
        state.step(lane, next.next().unwrap()),
        Stepped::Done(Command::End(Verdict::Won))
    );
    assert_eq!(state.life(place(7)), None);
    assert_eq!(state.commands_done(lane), 1);
}

#[test]
fn a_body_that_died_is_held_until_it_enters_again() {
    let mut state = State::EMPTY;
    let body = place(7);
    send(&mut state, 0, spawn(7, 37, 5));
    state.entered(body);
    assert!(!state.held(body));
    state.died(body);
    assert!(state.held(body));
    // its next life is commanded while the corpse still lies there
    send(&mut state, 0, spawn(7, 40, 6));
    assert!(state.held(body));
    assert!(through_the_world(&state).held(body));
    state.entered(body);
    assert!(!state.held(body));
    assert_eq!(state.life(body), Some(life(40, 6)));
}

#[test]
fn a_body_comes_only_for_a_whole_life_whose_rows_are_there() {
    let tables = tables();
    let values: Vec<Value> = spawn(7, 1, 2).values().collect();
    for come in 0..values.len() {
        let mut state = State::EMPTY;
        for &value in &values[..come] {
            state.step(place(0), value);
        }
        assert_eq!(state.entry(place(7), &tables), Entry::Nobody, "{come} of its values");
    }
    for (point, character) in [(0, 0), (1, 2), (2, 0), (0, 3)] {
        let mut state = State::EMPTY;
        send(&mut state, 0, spawn(7, point, character));
        let named = tables.rows(life(point, character));
        let comes = named.map_or(Entry::Nobody, |(point, character)| Entry::Body { point, character });
        assert_eq!(state.entry(place(7), &tables), comes, "point {point}, character {character}");
    }
    assert_eq!(tables.rows(life(1, 2)).unwrap().1.kit.get(), 2);
}

/// Else a game that lost a value of the next life would let the old one in, where he stood before.
#[test]
fn a_life_is_good_for_one_entry() {
    let tables = tables();
    let mut state = State::EMPTY;
    let body = place(7);
    let comes = |state: &State| state.entry(body, &tables) != Entry::Nobody;
    send(&mut state, 0, spawn(7, 0, 0));
    assert!(comes(&state));
    state.entered(body);
    assert!(!comes(&state));
    state.died(body);
    assert!(!comes(&through_the_world(&state)));
    // the same rows again are another life
    send(&mut state, 0, spawn(7, 0, 0));
    assert!(comes(&through_the_world(&state)));
}

#[test]
fn a_life_commanded_while_the_last_one_lives_waits_for_the_next_entry() {
    let tables = tables();
    let mut state = State::EMPTY;
    let body = place(7);
    send(&mut state, 0, spawn(7, 0, 0));
    state.entered(body);
    send(&mut state, 0, spawn(7, 1, 1));
    state.died(body);
    let (point, character) = tables.rows(life(1, 1)).unwrap();
    assert_eq!(state.entry(body, &tables), Entry::Body { point, character });
}

/// The tables say who is a player, and not what the lanes have brought.
#[test]
fn a_player_comes_by_the_games_own_rule() {
    let mut state = State::EMPTY;
    for _ in 0..2 {
        for at in places() {
            assert_eq!(state.entry(at, &tables()) == Entry::Player, at.get() < 4);
        }
        send(&mut state, 0, spawn(3, 0, 0));
    }
}

/// So a value that comes late lets somebody in where nobody came, and never the other way round.
#[test]
fn a_lost_value_costs_its_own_command_and_no_other() {
    let sent = [spawn(7, 0, 0), spawn(8, 1, 1), calm(9, true), spawn(9, 1, 2), spawn(10, 0, 1)];
    let values: Vec<(usize, Value)> =
        (0..).zip(sent).flat_map(|(number, command)| command.values().map(move |value| (number, value))).collect();
    let tables = tables();
    for (lost, &(of, _)) in values.iter().enumerate() {
        let mut state = State::EMPTY;
        for (_, value) in values.iter().enumerate().filter(|&(at, _)| at != lost) {
            state.step(place(0), value.1);
        }
        for (number, command) in (0..).zip(sent) {
            if let Command::Spawn { place, .. } = command {
                assert_eq!(state.entry(place, &tables) == Entry::Nobody, number == of, "value {lost} lost, {command:?}");
            }
        }
    }
}

#[test]
fn a_player_who_died_is_never_held() {
    let mut state = State::EMPTY;
    state.died(place(0));
    assert_eq!(state, State::EMPTY);
    state.entered(place(0));
    assert_eq!(state, State::EMPTY);
}

#[test]
fn a_calm_comes_as_it_was_sent_to_one_body_and_takes_two_ticks() {
    let mut everyone = State::EMPTY;
    for at in places() {
        send(&mut everyone, 0, spawn(at.get(), 37, 5));
    }
    for at in 0..PLACES {
        let mut state = everyone;
        assert_eq!(calm(at, true).values().count(), 2);
        assert_eq!(send(&mut state, 1, calm(at, true)), Stepped::Done(calm(at, true)));
        assert!(places().all(|other| state.calm(other) == (other == place(at))));
        assert_eq!(send(&mut state, 1, calm(at, false)), Stepped::Done(calm(at, false)));
        assert!(places().all(|other| !state.calm(other)));
    }
}

/// A next life that is commanded early does not wake him who walks calmly now.
#[test]
fn calm_ends_with_the_life_and_not_with_the_next_ones_command() {
    let mut state = State::EMPTY;
    let body = place(7);
    send(&mut state, 0, spawn(7, 37, 5));
    state.entered(body);
    send(&mut state, 0, calm(7, true));
    send(&mut state, 0, spawn(7, 40, 6));
    assert!(state.calm(body));
    state.died(body);
    assert!(!state.calm(body));
    state.entered(body);
    assert!(!state.calm(body));
}

#[test]
fn a_dead_body_made_calm_is_calm_from_its_next_lifes_first_moment() {
    let mut state = State::EMPTY;
    let body = place(7);
    send(&mut state, 0, spawn(7, 37, 5));
    state.died(body);
    send(&mut state, 0, calm(7, true));
    assert!(!state.calm(body));
    let mut state = through_the_world(&state);
    state.entered(body);
    assert!(state.calm(body));
}

#[test]
fn a_player_is_never_calm() {
    let mut state = State::EMPTY;
    assert_eq!(send(&mut state, 0, calm(3, true)), Stepped::Fault(Fault::NoLife));
    assert_eq!(state, State::EMPTY);
}

#[test]
fn the_first_verdict_stands() {
    let mut state = State::EMPTY;
    send(&mut state, 0, Command::End(Verdict::Won));
    let decided = state;
    assert_eq!(
        send(&mut state, 0, Command::End(Verdict::Lost)),
        Stepped::Fault(Fault::Decided(Verdict::Won))
    );
    assert_eq!(state, decided);
}

/// What the server never sends: it is told apart from a command, and the state is as it was.
#[test]
fn a_fault_leaves_the_state_as_it_was() {
    let data = |byte| Value::parse(byte).unwrap();
    let mut state = State::EMPTY;
    let played = state.step(place(0), data(0x40));
    assert_eq!(
        (played, state),
        (Stepped::Fault(Fault::DataWithoutCode), State::EMPTY)
    );
    // a spawn and a calm of place 20, the first the match has not, and an end without a verdict
    for bytes in [&[0x08, 0x40 + 20, 0x40, 0x40][..], &[0x13, 0x60 + 20], &[0x10, 0x40]] {
        let played = bytes
            .iter()
            .map(|&byte| state.step(place(0), data(byte)))
            .last();
        assert_eq!(
            (played, state),
            (Some(Stepped::Fault(Fault::NoCommand)), State::EMPTY)
        );
    }
}

/// The bytes the exe patch, srp-validate and the server agree on.
#[test]
fn the_worlds_bytes_are_these() {
    let mut state = State::EMPTY;
    send(&mut state, 0, spawn(1, 0x155, 0x2A));
    state.died(place(1));
    send(&mut state, 0, spawn(4, 0x201, 0));
    state.entered(place(4));
    send(&mut state, 0, calm(4, true));
    send(&mut state, 0, Command::End(Verdict::Lost));
    for value in spawn(2, 0x3FF, 0x3F).values().take(3) {
        state.step(place(19), value);
    }
    let mut bytes = [0; State::BYTES];
    bytes[..2].copy_from_slice(&[2, 2]);
    bytes[5..8].copy_from_slice(&[3, 0x55, 0xA9]);
    bytes[14..17].copy_from_slice(&[13, 0x01, 0x02]);
    bytes[62..64].copy_from_slice(&[4, 0]);
    bytes[157..].copy_from_slice(&[0, 0x0F, 0x62, 0x7F, 0]);
    assert_eq!(state.encode(), bytes);
    assert_eq!(State::BYTES, 162);
}

/// No byte of a world can be another and still be taken, but as another state's own writing.
#[test]
fn a_state_has_one_writing() {
    let mut state = State::EMPTY;
    send(&mut state, 0, spawn(1, 300, 9));
    state.died(place(1));
    for value in spawn(2, 700, 40).values().take(2) {
        state.step(place(3), value);
    }
    let written = state.encode();
    let mut taken = 0;
    for at in 0..State::BYTES {
        for byte in 0..=u8::MAX {
            let mut bytes = written;
            bytes[at] = byte;
            if let Some(other) = State::decode(&bytes) {
                assert_eq!(other.encode(), bytes, "byte {at} as {byte:#x}");
                taken += 1;
            }
        }
    }
    assert!(taken > State::BYTES, "the state itself and its neighbours");
}

/// With its last value a command is done: a world that still has it coming is no game's.
#[test]
fn a_world_with_a_whole_command_still_coming_is_refused() {
    let lane = State::BYTES - 5;
    for (whole, part) in [
        ([0x08, 0x40, 0x40, 0x40], [0x08, 0x40, 0x40, 0]),
        ([0x10, 0x41, 0, 0], [0x10, 0, 0, 0]),
    ] {
        let mut bytes = State::EMPTY.encode();
        bytes[lane + 1..].copy_from_slice(&part);
        assert!(State::decode(&bytes).is_some());
        bytes[lane + 1..].copy_from_slice(&whole);
        assert_eq!(State::decode(&bytes), None);
    }
}

const CODES: [u8; 10] = [0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x13];

/// Whatever comes on whichever lane, a game goes on, and its world holds all of it.
#[test]
fn any_stream_of_values_is_played_and_survives_the_world() {
    let mut seed = 1_u32;
    let mut draw = |below: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) % below
    };
    let mut state = State::EMPTY;
    let mut done = 0;
    for _ in 0..200_000 {
        let lane = place(draw(3) as u8);
        // a code one time in four, so that some commands come whole
        let byte = if draw(4) == 0 {
            u32::from(CODES[draw(CODES.len() as u32) as usize])
        } else {
            0x40 + draw(64)
        } as u8;
        match state.step(lane, Value::parse(byte).unwrap()) {
            Stepped::Done(Command::Spawn { place, .. }) => state.died(place),
            Stepped::Done(Command::End(_)) => state.entered(place(draw(20) as u8)),
            Stepped::Done(Command::Calm { .. }) => {}
            _ => continue,
        }
        done += 1;
        assert_eq!(through_the_world(&state), state);
    }
    assert!(done > 1_000);
}

/// A profile input means one thing: the kits' values, Dead Man's Switch's and the shooting range's
/// desk's are none of the mission's.
#[test]
fn no_value_is_anothers_too() {
    for byte in 0..=u8::MAX {
        let mission = Value::parse(byte);
        assert!(mission.is_none_or(|value| value.byte() == byte));
        let kit_or_switch = technical_skills::dead_mans_switch::ProfileInput::parse(byte)
            != technical_skills::dead_mans_switch::ProfileInput::Other;
        let desk = range_desk::Value::parse(byte).is_some();
        assert!(
            u8::from(mission.is_some()) + u8::from(kit_or_switch) + u8::from(desk) <= 1,
            "{byte:#x}"
        );
    }
}
