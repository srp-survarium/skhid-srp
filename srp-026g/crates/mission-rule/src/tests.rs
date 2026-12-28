use core::num::NonZeroU16;
use std::sync::OnceLock;

use super::held::Held;
use super::motions::Told;
use super::squad::{Help, Stance};
use super::tables::{Character, Kit, Point};
use super::*;
use crate::doors::{DoorState, Leaves, Pace, Step, Turned};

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
        comes: Comes::New,
    }
}

/// The life of the man who left the place last.
fn again(at: u8, point: u16, character: u8) -> Command {
    Command::Spawn {
        place: place(at),
        life: life(point, character),
        comes: Comes::Again,
    }
}

fn calm(at: u8, calm: bool) -> Command {
    Command::Calm {
        place: place(at),
        calm: calm.then_some(CalmPace::Walk),
    }
}

fn traps() -> impl Iterator<Item = TrapRow> {
    (0..TRAPS).filter_map(TrapRow::new)
}

fn sound(n: u8) -> SoundRow {
    SoundRow::new(n).unwrap()
}

/// The motions of the runs' match: one that is played once, one that is held.
const ONCE: Option<MotionRow> = MotionRow::new(0);
const HELD: Option<MotionRow> = MotionRow::new(1);

fn motion(at: u8, motion: Option<MotionRow>) -> Command {
    Command::Motion { place: place(at), motion }
}

fn trap(n: u8) -> TrapRow {
    TrapRow::new(n).unwrap()
}

/// `command` sent whole on `lane`: what its last value did.
fn send(state: &mut State, lane: u8, command: Command) -> Stepped {
    command
        .values()
        .map(|value| state.step(everybody(), 0, place(lane), value))
        .last()
        .unwrap()
}

/// The state as a game has it that loaded the world of `state`.
fn through_the_world(state: &State) -> State {
    State::decode(Layout::NOW, &state.encode()).unwrap()
}

fn places() -> impl Iterator<Item = Place> {
    (0..PLACES).map(place)
}

/// Two points and three characters of a match whose first four places are players'.
fn tables() -> Tables {
    let points = [1.0, 2.0].map(|x| Point::at([x, 0.0, 0.0], 0.0).unwrap());
    let characters = Kit::ALL.map(|kit| Character { kit, ..Default::default() });
    Tables::of((4..PLACES).map(place).collect(), &points, &characters, &[]).unwrap().with_motions(&runs::motions()).unwrap()
}

/// A match in which every place is a body's.
fn everybody() -> &'static Tables {
    static EVERYBODY: OnceLock<Tables> = OnceLock::new();
    EVERYBODY.get_or_init(|| tables().of_bodies(places().collect()))
}

#[test]
fn every_spawn_comes_as_it_was_sent_and_takes_four_ticks() {
    for at in places() {
        for point in (0..1024).filter_map(PointRow::new) {
            for character in (0..64).filter_map(CharacterRow::new) {
                let life = Life { point, character };
                for comes in [Comes::New, Comes::Again] {
                    let command = Command::Spawn { place: at, life, comes };
                    assert_eq!(command.values().count() as u32, Command::SPAWN_TICKS);
                    let mut state = State::EMPTY;
                    assert_eq!(send(&mut state, 0, command), Stepped::Done(command));
                    assert_eq!(state.life(at), Some(life));
                }
            }
        }
    }
}

/// By it the server finds out what got lost on the way to the games.
#[test]
fn a_state_has_a_command_once_its_last_value_is_played() {
    let commands = [
        spawn(7, 37, 5),
        calm(7, true),
        Command::End(Verdict::Won),
        Command::LayTrap(trap(5)),
        Command::TakeTrap(trap(6)),
        Command::BeginSound(sound(3)),
        Command::EndSound(sound(4)),
    ];
    for command in commands {
        let mut state = State::EMPTY;
        send(&mut state, 3, spawn(7, 1, 1));
        send(&mut state, 3, Command::LayTrap(trap(6)));
        send(&mut state, 3, Command::BeginSound(sound(4)));
        for value in command.values() {
            assert!(!state.has(command));
            state.step(everybody(), 0, place(3), value);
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
fn a_command_replaces_an_earlier_one_about_the_same_thing() {
    let kinds = |at| {
        let trap = Command::LayTrap(trap(at));
        let sound = Command::BeginSound(sound(at));
        [spawn(at, 37, 5), calm(at, true), Command::End(Verdict::Won), trap, motion(at, ONCE), sound]
    };
    let earlier = [
        spawn(6, 1, 1),
        calm(6, false),
        Command::End(Verdict::Lost),
        Command::TakeTrap(trap(6)),
        motion(6, None),
        Command::EndSound(sound(6)),
    ];
    for (number, command) in kinds(6).into_iter().enumerate() {
        let replaced = earlier.map(|earlier| command.replaces(earlier));
        assert_eq!(replaced, std::array::from_fn(|of| of == number), "{command:?}");
    }
    let take = Command::TakeTrap(trap(6));
    let others = [take, motion(6, ONCE), Command::EndSound(sound(6))];
    for command in [spawn(6, 37, 5), calm(6, true), Command::LayTrap(trap(6))].into_iter().chain(others) {
        assert!(kinds(7).into_iter().all(|earlier| !command.replaces(earlier)));
    }
    let not_calm = calm(6, false);
    assert!(not_calm.replaces(motion(6, HELD)) && !not_calm.replaces(motion(7, HELD)) && !calm(6, true).replaces(motion(6, HELD)));
    assert!(take.replaces(take) && take.replaces(Command::LayTrap(trap(6))));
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
fn a_trap_is_laid_until_it_is_taken_away() {
    for at in traps() {
        let mut state = State::EMPTY;
        for (command, laid) in [(Command::LayTrap(at), true), (Command::TakeTrap(at), false)] {
            assert_eq!(send(&mut state, 0, command), Stepped::Done(command));
            for one in traps() {
                assert_eq!(state.laid(one), laid && one == at);
            }
        }
    }
}

/// The man who is at a place, or lay there last, is told apart from the one who is to come.
#[test]
fn a_place_wears_its_man_from_his_entry_to_the_next_ones() {
    let at = place(7);
    let mut state = State::EMPTY;
    let wears = |state: &State| state.wears(at).map(|row| row.get());
    send(&mut state, 0, spawn(7, 0, 1));
    assert_eq!(wears(&state), None, "a life that waits changes nothing");
    state.entered(at);
    assert_eq!(wears(&state), Some(1));
    send(&mut state, 0, spawn(7, 0, 2));
    assert_eq!(wears(&state), Some(1), "the next life came early");
    state.died(at);
    state.left(at, None);
    assert_eq!(wears(&state), Some(1), "what he left behind is still booked to him");
    assert_eq!(wears(&through_the_world(&state)), Some(1));
    state.entered(at);
    assert_eq!(wears(&state), Some(2));
    state.restart(1, PointRow::new(0).unwrap()).unwrap();
    assert_eq!(wears(&state), Some(2), "whoever is in the match stays who he was");
}

/// What a death's event takes with it names its men however often the bodies are lent on before it is told.
#[test]
fn a_death_keeps_its_men_when_their_bodies_are_lent_on() {
    let (fallen, shooter, player) = (place(7), place(8), place(0));
    let mut state = State::EMPTY;
    send(&mut state, 0, spawn(7, 0, 1));
    send(&mut state, 0, spawn(8, 0, 3));
    state.entered(fallen);
    state.entered(shooter);
    let death = state.death_men(fallen, Some(shooter)).marks();
    let own = state.death_men(fallen, None).marks();
    let by_a_player = state.death_men(fallen, Some(player)).marks();

    for (body, at, character) in [(fallen, 7, 2), (shooter, 8, 4)] {
        state.died(body);
        state.left(body, None);
        send(&mut state, 0, spawn(at, 0, character));
        state.entered(body);
    }
    assert_eq!(state.wears(fallen).map(|row| row.get()), Some(2), "another man has it now");

    let told = |marks| {
        let men = DeathMen::of_marks(marks);
        (men.victim.map(|row| row.get()), men.killer.map(|row| row.get()))
    };
    assert_eq!(told(death), (Some(1), Some(3)));
    assert_eq!(told(own), (Some(1), Some(1)), "no killer: the line names him twice");
    assert_eq!(told(by_a_player), (Some(1), None), "a player wears nobody");
    assert_eq!(told([0, 0]), (None, None), "a new event");
    let last = CharacterRow::new(CharacterRow::COUNT as u8 - 1);
    let men = DeathMen { victim: last, killer: CharacterRow::new(0) };
    assert_eq!(DeathMen::of_marks(men.marks()), men);
}

/// A trap goes by the side of whoever lives at a place, and by nothing else about him.
#[test]
fn a_trap_lets_pass_whom_the_mission_says() {
    use crate::tables::{Character, Point, Trap};
    let sides = [Side::PLAYERS, Side::new(1).unwrap(), Side::new(7).unwrap()];
    let characters = sides.map(|side| Character {
        kit: Default::default(),
        side,
        name: Default::default(),
    });
    let traps = [vec![], vec![sides[0]], vec![sides[1]], sides.to_vec()].map(|spares| Trap {
        point: PointRow::new(0).unwrap(),
        spares: spares.into_iter().collect(),
    });
    let tables = Tables::of((4..PLACES).map(place).collect(), &[Point::default()], &characters, &traps).unwrap();
    let mut state = State::EMPTY;
    for (at, character) in [(4, 0), (5, 1), (6, 2), (7, 3)] {
        send(&mut state, 0, spawn(at, 0, character));
        state.entered(place(at));
    }
    let who_passes = |row| {
        let row = trap(row);
        [3, 4, 5, 6, 7, 8].map(|at| state.lets_pass(&tables, row, place(at)))
    };
    // A player, a friend, two men of other sides, one whose character is no row, one with no life yet.
    assert_eq!(who_passes(0), [false; 6]);
    assert_eq!(who_passes(1), [true, true, false, false, false, false]);
    assert_eq!(who_passes(2), [false, false, true, false, false, false]);
    assert_eq!(who_passes(3), [true, true, true, true, false, false]);
    assert_eq!(who_passes(4), [false; 6], "the mission has four traps");
}

#[test]
fn a_command_sent_again_changes_nothing_but_the_count() {
    for command in [
        spawn(7, 37, 5),
        calm(7, true),
        Command::End(Verdict::Won),
        Command::LayTrap(trap(5)),
        Command::TakeTrap(trap(5)),
        motion(7, ONCE),
        motion(7, HELD),
        motion(7, None),
        Command::BeginSound(sound(3)),
        Command::EndSound(sound(3)),
    ] {
        let mut state = State::EMPTY;
        send(&mut state, 2, spawn(7, 37, 5));
        send(&mut state, 2, calm(7, true));
        send(&mut state, 0, command);
        let once = state;
        assert_eq!(send(&mut state, 1, command), Stepped::Done(command));
        let but_the_lanes = State { lanes: once.lanes, ..state };
        assert_eq!(but_the_lanes, once);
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
        Command::LayTrap(trap(11)),
        Command::TakeTrap(trap(23)),
        Command::LayTrap(trap(23)),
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
                    loaded.step(everybody(), 0, place(lane as u8), value),
                    stayed.step(everybody(), 0, place(lane as u8), value)
                );
                assert_eq!(loaded, stayed);
            }
        }
    }
    assert_eq!(stayed.life(place(19)), Some(life(1023, 63)));
    assert_eq!(stayed.life(place(3)), Some(life(512, 1)));
    assert_eq!(stayed.verdict(), Some(Verdict::Lost));
    for one in traps() {
        assert_eq!(stayed.laid(one), [11, 23].contains(&one.get()));
    }
}

#[test]
fn no_command_gives_a_player_a_life() {
    let mut state = State::EMPTY;
    let mut play = |command: Command| command.values().map(|value| state.step(&tables(), 0, place(0), value)).last();
    assert_eq!(play(spawn(3, 1, 0)), Some(Stepped::Fault(Fault::NoBody)));
    assert_eq!(play(spawn(4, 1, 0)), Some(Stepped::Done(spawn(4, 1, 0))));
    assert_eq!((state.life(place(3)), state.life(place(4))), (None, Some(life(1, 0))));
}

#[test]
fn a_new_code_drops_the_command_before_it_and_says_so() {
    let mut state = State::EMPTY;
    let lane = place(2);
    for value in spawn(7, 37, 5).values().take(3) {
        state.step(everybody(), 0, lane, value);
    }
    let mut next = Command::End(Verdict::Won).values();
    assert_eq!(
        state.step(everybody(), 0, lane, next.next().unwrap()),
        Stepped::Fault(Fault::Dropped)
    );
    assert_eq!(
        state.step(everybody(), 0, lane, next.next().unwrap()),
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
            state.step(everybody(), 0, place(0), value);
        }
        assert_eq!(state.entry(place(7), &tables), Entry::Nobody, "{come} of its values");
    }
    for (point, character) in [(0, 0), (1, 2), (2, 0), (0, 3)] {
        let mut state = State::EMPTY;
        send(&mut state, 0, spawn(7, point, character));
        let named = tables.rows(life(point, character));
        let comes = named.map_or(Entry::Nobody, |(point, character)| Entry::Body { point, character, comes: Comes::New });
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
    assert_eq!(state.entry(body, &tables), Entry::Body { point, character, comes: Comes::New });
}

#[test]
fn who_comes_is_said_with_the_life_and_kept_until_the_entry() {
    let tables = tables();
    let body = place(7);
    let (point, character) = tables.rows(life(0, 0)).unwrap();
    for (command, other, comes) in [(spawn(7, 0, 0), again(7, 0, 0), Comes::New), (again(7, 0, 0), spawn(7, 0, 0), Comes::Again)] {
        let mut state = State::EMPTY;
        send(&mut state, 0, command);
        assert_eq!(through_the_world(&state).entry(body, &tables), Entry::Body { point, character, comes });
        assert!(state.has(command) && !state.has(other));
        state.entered(body);
        assert!(state.has(command));
        assert_eq!(state.entry(body, &tables), Entry::Nobody);
    }
}

/// The server sends a command again that a world does not have. Two men who come one after the other at the same point
/// and as the same character are two commands.
#[test]
fn a_leave_ends_the_life_that_has_begun_and_no_other() {
    let body = place(7);
    let mut state = State::EMPTY;
    send(&mut state, 0, spawn(7, 0, 0));
    state.left(body, None);
    assert!(state.has(spawn(7, 0, 0)), "it waits still");
    state.entered(body);
    state.died(body);
    state.left(body, None);
    // Who the body was shown as stays until its next entry.
    assert_eq!(state, State { lanes: state.lanes, worn: state.worn, ..State::EMPTY });
    assert!(!state.has(spawn(7, 0, 0)));
    // one that was commanded before the leave waits on
    send(&mut state, 0, spawn(7, 0, 0));
    state.entered(body);
    send(&mut state, 0, spawn(7, 1, 1));
    state.left(body, None);
    assert!(state.has(spawn(7, 1, 1)) && state.entry(body, &tables()) != Entry::Nobody);
}

#[test]
fn the_man_who_left_alive_comes_back_as_hurt_as_he_went() {
    let body = place(7);
    let hurt = Health::of([0.5, 1.0, 1.0, 0.0, 1.0, 1.0, 0.25, 1.0]);
    let entered = |command: Command| {
        let mut state = State::EMPTY;
        send(&mut state, 0, spawn(7, 0, 0));
        state.entered(body);
        state.left(body, hurt);
        send(&mut state, 0, command);
        let mut state = through_the_world(&state);
        state.entered(body);
        through_the_world(&state)
    };
    let mut back = entered(again(7, 1, 1));
    assert_eq!(back.begins_with(body), hurt);
    assert_eq!(entered(spawn(7, 1, 1)).begins_with(body), None, "another man");
    // the next one who is told to come back is not he, for he has died
    back.died(body);
    back.left(body, None);
    send(&mut back, 0, again(7, 1, 1));
    back.entered(body);
    assert_eq!(back.begins_with(body), None);
    // a player's health is no matter of the rule's
    back.left(place(0), hurt);
    assert_eq!(back.begins_with(place(0)), None);
}

/// The tables say who is a player, and not what the lanes have brought.
#[test]
fn a_player_comes_by_the_games_own_rule() {
    let mut state = State::EMPTY;
    for _ in 0..2 {
        for at in places() {
            assert_eq!(state.entry(at, &tables()) == Entry::Player(None), at.get() < 4);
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
            state.step(everybody(), 0, place(0), value.1);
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
        assert!(places().all(|other| state.calm(other).is_some() == (other == place(at))));
        assert_eq!(send(&mut state, 1, calm(at, false)), Stepped::Done(calm(at, false)));
        assert!(places().all(|other| state.calm(other).is_none()));
    }
}

#[test]
fn a_calm_man_jogs_and_walks_as_he_is_told_and_no_other_number_is_a_calm() {
    let mut state = State::EMPTY;
    let body = place(7);
    let goes = |calm| Command::Calm { place: body, calm };
    send(&mut state, 0, spawn(7, 37, 5));
    for calm in [Some(CalmPace::Jog), Some(CalmPace::Walk), Some(CalmPace::Exact), Some(CalmPace::Jog), None] {
        assert!(!state.has(goes(calm)));
        assert_eq!(send(&mut state, 1, goes(calm)), Stepped::Done(goes(calm)));
        assert!(state.has(goes(calm)));
        assert_eq!(through_the_world(&state).calm(body), calm);
    }
    // every calm command is two values, and nothing stands over the place of one who jogs
    let jogs = goes(Some(CalmPace::Jog));
    assert_eq!([None, Some(CalmPace::Walk)].map(|calm| goes(calm).values().count()), [2, 2]);
    assert_eq!(jogs.values().count(), 2);
    let before = state;
    let [code, ..] = jogs.values().collect::<Vec<_>>()[..] else { panic!("no code") };
    let sent = [code, Value::parse(0x40 | 7 | 1 << 5).unwrap()];
    let last = sent.map(|value| state.step(everybody(), 1, body, value))[1];
    assert_eq!(last, Stepped::Fault(Fault::NoCommand));
    assert_eq!(state, before);
}

/// Who is told another pace goes on with the motion that he holds: he plays it wherever he stands.
#[test]
fn another_pace_leaves_a_man_his_motion() {
    let mut man = Actor::new();
    let goes = |calm| Command::Calm { place: place(7), calm: Some(calm) };
    man.told(0, motion(7, HELD));
    man.told(100, goes(CalmPace::Jog));
    assert_eq!(man.0.told(place(7)), HELD);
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
    assert_eq!(state.calm(body), Some(CalmPace::Walk));
    state.died(body);
    assert_eq!(state.calm(body), None);
    state.entered(body);
    assert_eq!(state.calm(body), None);
}

#[test]
fn a_dead_body_made_calm_is_calm_from_its_next_lifes_first_moment() {
    let mut state = State::EMPTY;
    let body = place(7);
    send(&mut state, 0, spawn(7, 37, 5));
    state.died(body);
    send(&mut state, 0, calm(7, true));
    assert_eq!(state.calm(body), None);
    let mut state = through_the_world(&state);
    state.entered(body);
    assert_eq!(state.calm(body), Some(CalmPace::Walk));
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
    let played = state.step(everybody(), 0, place(0), data(0x40));
    assert_eq!(
        (played, state),
        (Stepped::Fault(Fault::DataWithoutCode), State::EMPTY)
    );
    // a spawn and a calm of place 20, the first the match has not, and an end without a verdict
    for bytes in [&[0x08, 0x40 + 20, 0x40, 0x40][..], &[0x13, 0x60 + 20], &[0x10, 0x40]] {
        let played = bytes
            .iter()
            .map(|&byte| state.step(everybody(), 0, place(0), data(byte)))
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
    send(&mut state, 0, again(5, 0x3FF, 0x3F));
    send(&mut state, 0, Command::End(Verdict::Lost));
    for n in [0, 9, 23] {
        send(&mut state, 0, Command::LayTrap(trap(n)));
    }
    for value in spawn(2, 0x3FF, 0x3F).values().take(3) {
        state.step(everybody(), 0, place(19), value);
    }
    let mut later = |command: Command| {
        let values = command.values();
        values.map(|value| state.step(everybody(), 0x0102_0304, place(0), value)).last().unwrap()
    };
    later(motion(4, HELD));
    later(Command::BeginSound(sound(3)));
    later(Command::Blast(BlastRow::new(6).unwrap()));
    let help = Some(Help { by: place(3), since: 0x0807_0605 });
    state.squad.stances[2] = Stance::Down { since: 0x0403_0201, help };
    state.hit(place(0));
    state.gives_up(place(9));
    state.left_with[2] = Health::of([1.0, 0.5, 0.0, 0.001, 1.0, 1.0, 1.0, 1.0]);
    state.hit_dead(place(1), Blow { by: Some(place(4)), headshot: true, ..Blow::default() });
    state.squad.got_up[1] = 7;
    let men = Men { followed: Some(place(4)), looked_at: None };
    let showing = Showing { shot: ShotRow::new(2).unwrap(), lasts: Lasts::of_ms(4_000).unwrap(), men };
    state.held = Some(Held { begun: 0x0403_0201, view: View { shot: Some(showing), ..View::OWN }, since: 0x0807_0605 });
    send(&mut state, 0, Command::Thing(Moved { to: ThingTo::Hands { place: place(4), strikes: false }, turn: true }));
    state.lets_go(place(4));
    (state.restarts, state.players_from) = (3, PointRow::new(0x234).unwrap());
    let step = Some(Step { from: 1, to: 0, at: 0x0403_0201 });
    state.doors[1] = DoorState { turned: Turned::Shut(Leaves::All), locked: true, pace: Pace::Pushed, step };
    let step = Some(Step { from: 4, to: 3, at: 0x0807_0605 });
    let turned = Turned::Shutting { until: 0x0C0B_0A09, leaves: Leaves::All };
    state.doors[15] = DoorState { turned, locked: false, pace: Pace::Pushed, step };
    state.guarded = Places::of(0x805).unwrap();
    state.night_vision = Some(night_vision::Issue { put_on: true });
    state.goggles_down = Places::of(0x80003).unwrap();
    state.bags_on = Places::of(0x40020).unwrap();
    state.goggles_up = Places::of(0x10004).unwrap();
    let mut bytes = [0; State::BYTES];
    bytes[0] = 2;
    bytes[9..12].copy_from_slice(&[3, 0x55, 0xA9]);
    bytes[33..41].copy_from_slice(&[13, 0x01, 0x02, 2, 4, 3, 2, 1]);
    bytes[41..44].copy_from_slice(&[17, 0xFF, 0xFF]);
    bytes[161..164].copy_from_slice(&[0x01, 0x02, 0x80]);
    bytes[164] = 0b1000;
    bytes[179..183].copy_from_slice(&[4, 3, 2, 1]);
    bytes[263] = 0b100_0000;
    bytes[288..292].copy_from_slice(&[4, 3, 2, 1]);
    bytes[306..316].copy_from_slice(&[0x82, 0x10, 1, 2, 3, 4, 0, 0, 0, 0]);
    bytes[446..456].copy_from_slice(&[3, 0x43, 5, 6, 7, 8, 9, 10, 11, 12]);
    bytes[456..458].copy_from_slice(&[12, 0]);
    bytes[589..596].copy_from_slice(&[0, 0x0F, 0x62, 0x7F, 0, 0, 0]);
    bytes[616..626].copy_from_slice(&[1, 1, 2, 3, 4, 4, 5, 6, 7, 8]);
    bytes[796..802].copy_from_slice(&[0x01, 0, 0, 0, 0x02, 0]);
    bytes[818..826].copy_from_slice(&[255, 128, 0, 1, 255, 255, 255, 255]);
    bytes[971..974].copy_from_slice(&[7, 0b101, 5]);
    bytes[1142..1145].copy_from_slice(&[0x05, 0x08, 0x00]);
    bytes[1152..1165].copy_from_slice(&[1, 1, 2, 3, 4, 0x06, 0x28, 0x05, 0x00, 5, 6, 7, 8]);
    bytes[1165..1168].copy_from_slice(&[3 + 4 + 8, 4, 0]);
    bytes[1168..1171].copy_from_slice(&[3, 0x34, 0x02]);
    bytes[1535 + 4] = 1;                                // the place that has entered wears character 0
    bytes[State::BYTES - 10] = 2;                        // night vision, put on as it comes
    bytes[State::BYTES - 9..State::BYTES - 6].copy_from_slice(&[3, 0, 8]);// goggles down at places 0, 1 and 19
    bytes[State::BYTES - 6..State::BYTES - 3].copy_from_slice(&[0x20, 0, 4]); // the bag on the backs of places 5 and 18
    bytes[State::BYTES - 3..].copy_from_slice(&[4, 0, 1]);        // goggles pushed up at places 2 and 16
    assert_eq!(state.encode(), bytes);
    assert_eq!(State::BYTES, 2143);
}

/// A man of a match with the runs' motions, told these things at these times.
struct Actor(State);

impl Actor {
    fn new() -> Actor {
        let mut actor = Actor(State::EMPTY);
        actor.told(0, spawn(7, 1, 1));
        actor.told(0, calm(7, true));
        actor
    }

    fn told(&mut self, now: u32, command: Command) -> Stepped {
        command.values().map(|value| self.0.step(everybody(), now, place(0), value)).last().unwrap()
    }

    /// The slot of the clip that he plays at each of these times, and when it began.
    fn plays<const N: usize>(&self, at: [u32; N]) -> [Option<(u8, u32)>; N] {
        at.map(|now| {
            let playing = through_the_world(&self.0).motion(everybody(), place(7), now, 0)?;
            assert_eq!(playing.during, During::Stands);
            Some((playing.clip.get(), playing.since))
        })
    }
}

#[test]
fn a_motion_is_played_once_and_ends_by_itself_or_with_the_next() {
    let mut man = Actor::new();
    man.told(1_000, motion(7, ONCE));
    man.told(1_200, motion(7, ONCE));
    assert_eq!(man.plays([999, 1_000, 2_499, 2_500]), [None, Some((0, 1_000)), Some((0, 1_000)), None], "told again he goes on");
    man.told(2_500, motion(7, ONCE));
    assert_eq!(man.plays([2_600]), [Some((0, 2_500))], "it was over");
    man.told(2_700, motion(7, HELD));
    assert_eq!(man.plays([2_700]), [Some((1, 2_700))]);
    man.told(2_800, motion(7, ONCE));
    man.told(2_900, motion(7, None));
    assert_eq!(man.plays([2_899, 2_900]), [None; 2]);
}

/// Played once for 2 s, and held with a way in of 1 s and a way out of 0.8 s; both of a standing man with a free hand,
/// told to him at 1000 and, the held one's end, at 5000.
fn free_hands(times: HandTimes) -> ([Motion; 2], [Told; 2]) {
    let part = |slot, ms| Part { clip: ClipSlot::new(slot).unwrap(), ms };
    let free = |played| Motion { left: LeftHand::Free, times, played, ..Motion::default() };
    let held = Played::Held { into: Some(part(1, 1_000)), held: ClipSlot::new(2).unwrap(), out: Some(part(3, 800)) };
    let row = MotionRow::new(0).unwrap();
    let told = [Told::Plays { motion: row, since: 1_000 }, Told::Ends { motion: row, since: 5_000 }];
    ([free(Played::Once(part(0, 2_000))), free(held)], told)
}

fn hand<const N: usize>(motion: Motion, told: Told, ahead: u32, at: [u32; N]) -> [LeftHand; N] {
    at.map(|now| motion.playing(told, now, ahead).unwrap().left)
}

const ON: LeftHand = LeftHand::OnTheWeapon;
const OFF: LeftHand = LeftHand::Free;

#[test]
fn a_free_hand_is_called_back_before_the_motions_last_clip_ends() {
    let ([once, held], [plays, ends]) = free_hands(HandTimes::default());
    assert_eq!(hand(once, plays, 0, [1_000, 2_699, 2_700]), [OFF, OFF, ON]);
    assert_eq!(hand(once, plays, 400, [2_299, 2_300]), [OFF, ON], "the next clip takes over earlier, and the hand with it");
    assert_eq!(hand(held, plays, 0, [1_999, 90_000]), [OFF; 2], "its way in flows into what is held");
    assert_eq!(hand(held, ends, 0, [5_499, 5_500]), [OFF, ON]);
    let crouched = Motion { during: During::Crouches, ..once };
    assert_eq!(hand(crouched, plays, 0, [2_700, 2_999]), [OFF; 2], "the game's own pick takes him then");
}

#[test]
fn a_free_hand_leaves_the_weapon_and_is_back_at_the_rows_own_times() {
    let ([once, held], [plays, ends]) = free_hands(HandTimes { leaves: 500, back: NonZeroU16::new(700) });
    for during in [During::Stands, During::Crouches] {
        let (once, held) = (Motion { during, ..once }, Motion { during, ..held });
        assert_eq!(hand(once, plays, 0, [1_000, 1_499]), [ON; 2]);
        let back = Motion { times: HandTimes { leaves: 500, back: NonZeroU16::new(1_500) }, ..once };
        assert_eq!(hand(back, plays, 0, [1_500, 2_199, 2_200]), [OFF, OFF, ON], "on the weapon by 2500");
        assert_eq!(hand(held, plays, 0, [1_499, 1_500, 90_000]), [ON, OFF, OFF]);
        assert_eq!(hand(held, ends, 0, [5_399, 5_400]), [OFF, ON], "on the weapon by 5700, whenever it left");
    }
}

#[test]
fn the_hand_goes_by_the_time_that_is_and_the_clip_by_the_one_ahead() {
    let ([_, held], [plays, _]) = free_hands(HandTimes { leaves: 800, back: None });
    let at = |now| held.playing(plays, now, 400).map(|playing| (playing.clip.get(), playing.left));
    assert_eq!([at(1_600), at(1_799), at(1_800)], [Some((2, ON)), Some((2, ON)), Some((2, OFF))]);
}

#[test]
fn a_hand_on_the_weapon_has_no_times() {
    let ([once, _], _) = free_hands(HandTimes { leaves: 500, back: None });
    let on_the_weapon = Motion { left: ON, times: HandTimes::default(), ..once };
    for row in [once, on_the_weapon] {
        assert_eq!(Motion::decode(row.encode()), Some(row));
    }
    assert_eq!(Motion::decode(Motion { left: ON, ..once }.encode()), None);
}

#[test]
fn a_thing_passes_from_one_hand_to_the_other_at_one_moment() {
    let holds = |from, until| Motion {
        left: LeftHand::Free,
        gun: RowGun::OffHands,
        thing: Some(InHand { thing: HandThing::Map, grip: Grip::UnderPalm, between: Some((from, until)) }),
        played: Played::Once(Part { clip: ClipSlot::new(0).unwrap(), ms: 4_500 }),
        ..Motion::default()
    };
    let plays = Told::Plays { motion: MotionRow::new(0).unwrap(), since: 1_000 };
    let at = |motion: Motion, now| motion.playing(plays, now, 0).unwrap();
    let (gives, takes) = (holds(8, 25), holds(25, 40));
    let map = Some((HandThing::Map, Grip::UnderPalm));
    assert_eq!([1_799, 1_800, 3_499, 3_500].map(|now| at(gives, now).thing), [None, map, map, None]);
    assert_eq!([3_499, 3_500, 4_999, 5_000].map(|now| at(takes, now).thing), [None, map, map, None]);
    // The hands stay with the clip to its end: the weapon is on his back, not before him.
    assert_eq!(at(gives, 5_400).left, LeftHand::Free);
    let on_palm = Motion { thing: Some(InHand { thing: HandThing::Map, grip: Grip::OnPalm, between: Some((8, 25)) }), ..gives };
    assert_eq!(at(on_palm, 1_800).thing, Some((HandThing::Map, Grip::OnPalm)));
    for row in [gives, takes, on_palm, Motion { thing: None, ..gives }, Motion { gun: RowGun::Away, ..gives }] {
        assert_eq!(Motion::decode(row.encode()), Some(row));
    }
    // A span that ends before it begins, and a span or a grip without a thing.
    let [what, main, into, a, b, out, _, _, e, f, g, h, map] = gives.encode();
    assert_eq!(Motion::decode([what, main, into, a, b, out, 25, 25, e, f, g, h, map]), None);
    let [.., none] = Motion { thing: None, ..gives }.encode();
    assert_eq!(Motion::decode([what, main, into, a, b, out, 8, 25, e, f, g, h, none]), None);
    // the palm it was said to be under is of no thing
    assert_eq!(Motion::decode([what, main, into, a, b, out, 0, 0, e, f, g, h, none]), None);
}

#[test]
fn a_row_says_every_thing_that_a_hand_can_have() {
    for thing in HandThing::ALL {
        let row = Motion {
            left: LeftHand::Free,
            gun: RowGun::OffHands,
            thing: Some(InHand { thing, grip: Grip::OnPalm, between: None }),
            played: Played::Once(Part { clip: ClipSlot::new(0).unwrap(), ms: 1_000 }),
            ..Motion::default()
        };
        assert_eq!(Motion::decode(row.encode()), Some(row), "{}", thing.word());
    }
}

#[test]
fn a_motion_is_held_until_it_is_ended() {
    let mut man = Actor::new();
    man.told(1_000, motion(7, HELD));
    let into_it = [Some((1, 1_000)), Some((2, 2_000)), Some((2, 2_000))];
    assert_eq!(man.plays([1_999, 2_000, 90_000]), into_it);
    man.told(90_000, motion(7, HELD));
    assert_eq!(man.plays([90_000]), [Some((2, 2_000))]);
    man.told(91_000, motion(7, None));
    man.told(91_100, motion(7, None));
    assert_eq!(man.plays([91_000, 91_799, 91_800]), [Some((3, 91_000)), Some((3, 91_000)), None]);
}

#[test]
fn only_a_calm_man_plays_a_motion_that_the_match_has() {
    let mut man = Actor::new();
    assert_eq!(man.told(100, motion(8, ONCE)), Stepped::Fault(Fault::NoLife));
    man.told(100, motion(7, HELD));
    assert_eq!(man.told(150, motion(7, MotionRow::new(2))), Stepped::Fault(Fault::NoMotion));
    assert_eq!(man.plays([200]), [Some((1, 100))]);
    let calm_no_more = |man: &mut Actor| man.told(300, calm(7, false));
    let dies = |man: &mut Actor| {
        man.0.died(place(7));
        Stepped::Done(calm(7, false))
    };
    for ends in [calm_no_more as fn(&mut Actor) -> Stepped, dies] {
        let mut man = Actor(man.0);
        ends(&mut man);
        assert_eq!(man.plays([400]), [None]);
        assert_eq!(man.told(500, motion(7, ONCE)), Stepped::Fault(Fault::NotCalm));
        man.told(500, calm(7, true));
        assert_eq!(man.plays([600]), [None], "it does not come back");
    }
}

#[test]
fn a_motion_that_got_lost_is_known_and_told_late() {
    let mut man = Actor::new();
    assert!(!man.0.has(motion(7, HELD)) && man.0.has(motion(7, None)));
    man.told(100, motion(7, HELD));
    assert!(man.0.has(motion(7, HELD)) && !man.0.has(motion(7, None)) && !man.0.has(motion(7, ONCE)));
    man.told(200, motion(7, None));
    assert!(man.0.has(motion(7, None)) && !man.0.has(motion(7, HELD)));
    man.0.entered(place(7));
    man.0.died(place(7));
    assert!(man.0.has(motion(7, HELD)) && man.0.has(motion(7, None)), "to a dead man it does not matter");
}

#[test]
fn a_bell_is_struck_from_its_beginning_until_it_is_over_or_ended() {
    let of = |kind| Sound { point: PointRow::new(1).unwrap(), kind };
    let tables = tables().with_sounds(&[of(SoundKind::Bell); 2]).unwrap();
    let mut state = State::EMPTY;
    let mut at = |now: u32, command: Command| {
        command.values().for_each(|value| {
            state.step(&tables, now, place(0), value);
        });
        state
    };
    assert_eq!(at(500, Command::EndSound(sound(1))).stroke(&tables, sound(1), 500), None);
    at(1_000, Command::BeginSound(sound(1)));
    let state = at(1_600, Command::BeginSound(sound(1)));
    let number = |now| through_the_world(&state).stroke(&tables, sound(1), now).map(|stroke| (stroke.begun, stroke.number));
    assert_eq!([999, 1_000, 1_749, 1_750].map(number), [None, Some((1_000, 0)), Some((1_000, 0)), Some((1_000, 1))]);
    assert_eq!([6_999, 7_000].map(number), [Some((1_000, 7)), None], "eight strokes in six seconds");
    let begins = |now| state.stroke_to_begin(&tables, sound(1), now).map(|stroke| stroke.number);
    assert_eq!([999, 1_000, 1_249, 1_250, 1_749, 1_750].map(begins), [None, Some(0), Some(0), None, None, Some(1)], "not in its middle");
    assert_eq!(state.stroke(&tables, sound(0), 1_000), None);
    assert_eq!(state.stroke(everybody(), sound(1), 1_000), None, "a match without it");
    let begun = |state: State, now| state.stroke(&tables, sound(1), now).map(|stroke| stroke.begun);
    assert_eq!(begun(at(7_000, Command::BeginSound(sound(1))), 7_000), Some(7_000), "it is over, so it rings anew");
    assert_eq!(begun(at(8_000, Command::EndSound(sound(1))), 8_000), None);
    assert_eq!(begun(at(8_100, Command::BeginSound(sound(1))), 8_100), Some(8_100));
}

/// No byte of a world can be another and still be taken, but as another state's own writing.
#[test]
fn a_state_has_one_writing() {
    let mut state = State::EMPTY;
    send(&mut state, 0, spawn(1, 300, 9));
    state.died(place(1));
    send(&mut state, 0, Command::LayTrap(trap(4)));
    for value in spawn(2, 700, 40).values().take(2) {
        state.step(everybody(), 0, place(3), value);
    }
    for command in [calm(1, true), motion(1, ONCE), Command::BeginSound(sound(2))] {
        command.values().for_each(|value| {
            state.step(everybody(), 5_000, place(0), value);
        });
    }
    send(&mut state, 0, Command::Thing(Moved { to: ThingTo::Point(PointRow::new(9).unwrap()), turn: false }));
    let help = Some(Help { by: place(6), since: 70_000 });
    state.squad.stances[5] = Stance::Down { since: 66_000, help };
    state.squad.stances[7] = Stance::Rising { since: 80_000, by: Some(place(9)) };
    state.hit_dead(place(5), Blow { by: Some(place(2)), kit: 1, decimetres: Some(300), ..Blow::default() });
    let written = state.encode();
    let mut taken = 0;
    for at in 0..State::BYTES {
        for byte in 0..=u8::MAX {
            let mut bytes = written;
            bytes[at] = byte;
            if let Some(other) = State::decode(Layout::NOW, &bytes) {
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
    // the last lane's command
    let lane = 589;
    for (whole, part) in [
        ([0x08, 0x40, 0x40, 0x40, 0, 0], [0x08, 0x40, 0x40, 0, 0, 0]),
        ([0x10, 0x41, 0, 0, 0, 0], [0x10, 0, 0, 0, 0, 0]),
        ([0x3F, 0x41, 0x40, 0x40, 0x40, 0x40], [0x3F, 0x41, 0x40, 0x40, 0x40, 0]),
        ([0x2D, 0x41, 0x40, 0x40, 0x40, 0x40], [0x2D, 0x41, 0x40, 0x40, 0x40, 0]),
    ] {
        let mut bytes = State::EMPTY.encode();
        bytes[lane + 1..lane + 7].copy_from_slice(&part);
        assert!(State::decode(Layout::NOW, &bytes).is_some());
        bytes[lane + 1..lane + 7].copy_from_slice(&whole);
        assert_eq!(State::decode(Layout::NOW, &bytes), None);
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
            match draw(29) {
                24 => 0x22,
                25 => 0x3F,
                n @ 26.. => 0x23 + n - 26,
                code => 0x08 + code,
            }
        } else {
            0x40 + draw(64)
        } as u8;
        match state.step(everybody(), 0, lane, Value::parse(byte).unwrap()) {
            Stepped::Done(Command::Spawn { place, .. }) => state.died(place),
            Stepped::Done(Command::End(_)) => state.entered(place(draw(20) as u8)),
            Stepped::Done(_) => {}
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

/// The numbers that the options' check, the lobby and the bots agree on.
#[test]
fn a_side_is_a_team_of_its_own_and_none_that_the_game_keeps() {
    let teams: Vec<u8> = (0..Side::COUNT)
        .filter_map(Side::new)
        .map(Side::team)
        .collect();
    assert_eq!(teams, [0, 1, 4, 5, 6, 7, 8, 9]);
    for team in 0..=u8::MAX {
        let side = teams.iter().position(|&of_a_side| of_a_side == team);
        let read = Side::of_team(team).map(|side| usize::from(side.get()));
        assert_eq!(read, side, "team {team}");
    }
}

#[test]
fn the_work_of_hands_is_played_by_any_man_calm_or_not_until_he_ends_it_or_cannot() {
    let work = |at, motion| Command::Job { place: place(at), motion };
    let mut state = State::EMPTY;
    // no body has a life: these are a player's hands as well as a man's
    for at in [0, 2] {
        send(&mut state, 2, work(at, HELD));
        assert!(state.has(work(at, HELD)) && !state.has(work(at, None)));
        assert!(state.job(everybody(), place(at), 100).is_some());
        assert_eq!(state.motion(everybody(), place(at), 100, 0), None, "not a calm man's motion");
    }
    assert_eq!(state.began(place(0)), Some(0));
    assert_eq!(through_the_world(&state), state);
    send(&mut state, 2, work(0, None));
    assert!(state.has(work(0, None)));
    assert_eq!(state.began(place(0)), None);
    state.died(place(2));
    assert_eq!(state.job(everybody(), place(2), 100), None);
}

#[test]
fn two_calm_men_begin_a_motion_of_two_on_one_tick_or_neither_does() {
    let pair = Command::Pair { places: [place(7), place(8)], motions: [ONCE, HELD].map(Option::unwrap) };
    let mut man = Actor::new();
    man.told(0, spawn(8, 1, 1));
    assert_eq!(man.told(100, pair), Stepped::Fault(Fault::NotCalm), "one of the two is not calm");
    assert_eq!(man.plays([100]), [None]);
    man.told(200, calm(8, true));
    man.told(300, pair);
    let began = |at| through_the_world(&man.0).motion(everybody(), place(at), 300, 0).map(|playing| playing.since);
    assert_eq!([began(7), began(8)], [Some(300); 2]);
    assert!(man.0.has(pair));
    // a shot: the server ends both parts
    man.told(400, motion(8, None));
    assert!(!man.0.has(pair));
    assert!(motion(7, None).replaces(pair) && motion(8, None).replaces(pair) && calm(8, false).replaces(pair));
    assert!(pair.replaces(motion(8, ONCE)) && !pair.replaces(motion(9, ONCE)));
}

#[test]
fn a_restart_leaves_no_half_of_a_motion_of_two() {
    let pair = Command::Pair { places: [place(7), place(8)], motions: [ONCE.unwrap(); 2] };
    let mut man = Actor::new();
    man.told(0, spawn(8, 1, 1));
    man.told(0, calm(8, true));
    man.told(100, pair);
    man.told(200, Command::Restart { nth: 1, from: PointRow::new(0).unwrap() });
    assert!([7, 8].into_iter().all(|at| man.0.motion(everybody(), place(at), 200, 0).is_none()));
}

#[test]
fn a_gun_that_is_put_away_stays_so_until_the_man_has_it_again() {
    let stow = |stowed| Command::Stow { place: place(19), stowed };
    let mut state = State::EMPTY;
    for stowed in [true, false] {
        send(&mut state, 2, stow(stowed));
        assert_eq!((state.stowed(place(19)), state.has(stow(stowed))), (stowed, true));
        assert_eq!(through_the_world(&state), state);
    }
}

#[test]
fn a_teleport_is_read_as_it_was_sent_and_only_the_one_to_black_changes_the_rule() {
    let black = Command::Teleport { place: place(19), to: None };
    let to = Landing { point: PointRow::new(1023).unwrap(), aside: Aside::new(ASIDES).unwrap() };
    let moved = Command::Teleport { place: place(19), to: Some(to) };
    let mut state = State::EMPTY;
    send(&mut state, 2, black);
    assert_eq!(state.blacked_out(place(19), 0), Some(0));
    assert_eq!(through_the_world(&state), state);
    let before = state;
    send(&mut state, 2, moved);
    assert_eq!(state.blacked_out(place(19), 0), before.blacked_out(place(19), 0));
}

#[test]
fn a_body_is_eased_by_a_command_that_is_read_as_it_was_sent() {
    let to = Spot::at([511.9, -0.001], -3.0);
    let ease = Command::Ease { place: place(2), to };
    let mut state = State::EMPTY;
    send(&mut state, 3, ease);
    assert_eq!(state.eases[2], None, "nobody has a life there yet");
    send(&mut state, 3, spawn(2, 7, 0));
    send(&mut state, 3, ease);
    assert_eq!(state.eases[2].map(|ease| ease.to), Some(to));
    assert_eq!(through_the_world(&state), state);
    assert!(state.has(ease), "one that got lost is not done late");

    state.died(place(2));
    assert_eq!(state.eases[2], None);
}

#[test]
fn a_teleport_ends_the_way_that_eased_a_man_and_the_pull_that_he_was_in() {
    let mut state = State::EMPTY;
    send(&mut state, 3, spawn(2, 7, 0));
    send(&mut state, 3, Command::Ease { place: place(2), to: Spot::at([1.0, 1.0], 0.0) });
    state.squad.stances[0] = Stance::Rising { since: 0, by: Some(place(1)) };
    for moved in [2, 0] {
        let to = Some(Landing::on(PointRow::new(0).unwrap()));
        send(&mut state, 3, Command::Teleport { place: place(moved), to });
    }
    assert_eq!(state.eases[2], None);
    assert!(state.squad.hit.contains(place(1)), "who pulled him lets go");
}

#[test]
fn whoever_is_set_down_keeps_all_that_he_is_and_has() {
    let mut state = State::EMPTY;
    send(&mut state, 3, spawn(2, 7, 0));
    send(&mut state, 0, Command::Thing(Moved { to: ThingTo::Hands { place: place(4), strikes: false }, turn: true }));
    state.squad.stances[4] = Stance::Down { since: 100, help: None };
    for moved in [2, 4] {
        let before = state;
        let to = Some(Landing::on(PointRow::new(0).unwrap()));
        send(&mut state, 3, Command::Teleport { place: place(moved), to });
        let mut expected = before;
        expected.squad.parts(place(moved));
        expected.lanes = state.lanes;
        assert_eq!(state, expected, "place {moved}");
    }
}

#[test]
fn an_actor_of_a_scene_is_calm_until_the_scene_lets_him_go() {
    let direct = |at, direction| Command::Direct { place: place(at), direction };
    let walk = Some(Direction { aim: Aim::Walk(PointRow::new(1023).unwrap()), crouched: false });
    let stands = Some(Direction::default());
    let mut state = State::EMPTY;
    for told in [walk, stands, None] {
        send(&mut state, 2, direct(0, told));
        assert_eq!((state.direction(place(0)), state.has(direct(0, told))), (told, true));
        assert_eq!(state.calm(place(0)), told.map(|_| CalmPace::Walk));
        assert_eq!(through_the_world(&state), state);
    }
    assert!(direct(0, walk).replaces(direct(0, stands)) && !direct(0, walk).replaces(direct(1, stands)));
    // the players are let go, or the run begins anew: nobody is an actor
    for over in [Command::GoOn, Command::Restart { nth: 1, from: PointRow::new(0).unwrap() }] {
        send(&mut state, 2, direct(0, walk));
        send(&mut state, 2, over);
        assert_eq!(state.direction(place(0)), None, "{over:?}");
    }
}

#[test]
fn what_a_scene_had_an_actor_do_ends_when_he_is_released() {
    let direct = Command::Direct { place: place(0), direction: Some(Direction::default()) };
    let stow = Command::Stow { place: place(0), stowed: true };
    type Way = (&'static str, fn(&mut State));
    let ways: [Way; 3] = [
        ("the scene ends", |state| {
            send(state, 3, Command::GoOn);
        }),
        ("he dies", |state| state.died(place(0))),
        ("he leaves the match", |state| state.left(place(0), None)),
    ];
    for (way, over) in ways {
        let mut state = State::EMPTY;
        send(&mut state, 2, direct);
        send(&mut state, 2, stow);
        over(&mut state);
        assert_eq!((state.direction(place(0)), state.stowed(place(0))), (None, false), "{way}");
        assert_eq!(through_the_world(&state), state, "{way}");
    }
    // one who was no actor keeps what he was told: a body's gun stays away
    let mut state = State::EMPTY;
    send(&mut state, 2, stow);
    send(&mut state, 3, Command::GoOn);
    assert!(state.stowed(place(0)));
}
