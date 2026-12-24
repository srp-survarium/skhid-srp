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

fn trap(n: u8) -> Trap {
    Trap::new(n).unwrap()
}

fn laid(point: u16, spares: Option<Side>) -> Laid {
    let point = PointRow::new(point).unwrap();
    Laid { point, spares }
}

fn lay(n: u8, point: u16, spares: Option<Side>) -> Command {
    Command::LayTrap {
        trap: trap(n),
        laid: laid(point, spares),
    }
}

fn traps() -> impl Iterator<Item = Trap> {
    (0..TRAPS).map(trap)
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

#[test]
fn every_spawn_comes_as_it_was_sent_and_takes_four_ticks() {
    for at in places() {
        for point in (0..1024).filter_map(PointRow::new) {
            for character in (0..64).filter_map(CharacterRow::new) {
                let life = Life { point, character };
                let command = Command::Spawn { place: at, life };
                assert_eq!(command.values().count(), 4);
                let mut state = State::EMPTY;
                assert_eq!(send(&mut state, 0, command), Stepped::Done(command));
                assert_eq!(state.life(at), Some(life));
            }
        }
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
fn a_trap_lies_where_and_for_whom_it_was_laid_until_it_is_taken_away() {
    for at in traps() {
        for point in (0..1024).filter_map(PointRow::new) {
            for spares in [None, Some(Side::Zero), Some(Side::One)] {
                let laid = Laid { point, spares };
                let mut state = State::EMPTY;
                for command in [Command::LayTrap { trap: at, laid }, Command::TakeTrap(at)] {
                    assert_eq!(send(&mut state, 0, command), Stepped::Done(command));
                    let lies = (command != Command::TakeTrap(at)).then_some(laid);
                    for one in traps() {
                        assert_eq!(state.trap(one), lies.filter(|_| one == at));
                    }
                }
            }
        }
    }
}

/// A trap that is laid anew, elsewhere or against others, lies as it was laid last.
#[test]
fn the_last_laying_stands() {
    let mut state = State::EMPTY;
    for (point, spares) in [(3, None), (4, None), (4, Some(Side::One))] {
        send(&mut state, 0, lay(23, point, spares));
        assert_eq!(state.trap(trap(23)), Some(laid(point, spares)));
    }
}

#[test]
fn a_command_sent_again_changes_nothing_but_the_count() {
    for command in [
        spawn(7, 37, 5),
        Command::End(Verdict::Won),
        lay(5, 41, Some(Side::One)),
        Command::TakeTrap(trap(5)),
    ] {
        let mut state = State::EMPTY;
        send(&mut state, 0, command);
        let once = state;
        assert_eq!(send(&mut state, 1, command), Stepped::Done(command));
        assert_eq!(
            (state.life(place(7)), state.verdict(), state.trap(trap(5))),
            (once.life(place(7)), once.verdict(), once.trap(trap(5)))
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
        lay(11, 700, Some(Side::Zero)),
        Command::TakeTrap(trap(23)),
        lay(23, 1023, None),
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
    assert_eq!(stayed.trap(trap(11)), Some(laid(700, Some(Side::Zero))));
    assert_eq!(stayed.trap(trap(23)), Some(laid(1023, None)));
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
fn a_player_who_died_is_never_held() {
    let mut state = State::EMPTY;
    state.died(place(0));
    assert_eq!(state, State::EMPTY);
    state.entered(place(0));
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
    // a spawn of place 20 and trap 24, the first that the match has not; an end without a verdict;
    // a trap laid with no word on whom it spares, and one with a bit too many
    for bytes in [
        &[0x08, 0x40 + 20, 0x40, 0x40][..],
        &[0x10, 0x40],
        &[0x11, 0x40 + 24, 0x40, 0x48],
        &[0x12, 0x40 + 24],
        &[0x11, 0x40, 0x40, 0x40],
        &[0x11, 0x40, 0x40, 0x68],
    ] {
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
    send(&mut state, 0, Command::End(Verdict::Lost));
    for (n, spares) in [(0, None), (1, Some(Side::Zero)), (23, Some(Side::One))] {
        send(&mut state, 0, lay(n, 0x155, spares));
    }
    for value in spawn(2, 0x3FF, 0x3F).values().take(3) {
        state.step(place(19), value);
    }
    let mut bytes = [0; State::BYTES];
    bytes[..2].copy_from_slice(&[2, 2]);
    bytes[5..8].copy_from_slice(&[2, 0x55, 0xA9]);
    bytes[62..66].copy_from_slice(&[0x55, 0x05, 0x55, 0x09]);
    bytes[108..112].copy_from_slice(&[0x55, 0x0D, 5, 0]);
    bytes[205..].copy_from_slice(&[0, 0x0F, 0x62, 0x7F, 0]);
    assert_eq!(state.encode(), bytes);
    assert_eq!(State::BYTES, 210);
}

/// No byte of a world can be another and still be taken, but as another state's own writing.
#[test]
fn a_state_has_one_writing() {
    let mut state = State::EMPTY;
    send(&mut state, 0, spawn(1, 300, 9));
    state.died(place(1));
    send(&mut state, 0, lay(4, 300, Some(Side::Zero)));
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
            0x08 + draw(11)
        } else {
            0x40 + draw(64)
        } as u8;
        match state.step(lane, Value::parse(byte).unwrap()) {
            Stepped::Done(Command::Spawn { place, .. }) => state.died(place),
            Stepped::Done(Command::End(_)) => state.entered(place(draw(20) as u8)),
            Stepped::Done(Command::LayTrap { .. } | Command::TakeTrap(_)) => {}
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
