use match_place::Place;

use super::*;
use crate::tables::Character;
use crate::{Command, DoorWord, Layout, LeafModel};

/// A door whose shut leaf lies along x from its hinge at the middle of the map, 1.12 m long and 2.3 m high, and opens
/// towards z.
fn leaf(starts_open: bool) -> Door {
    Door { leaf: swing(0.0, 0.56), second: None, starts_open }
}

/// A leaf whose hinge is at `hinge` along x and whose shut middle is at `middle`; it opens towards z.
fn swing(hinge: f32, middle: f32) -> Swing {
    let point = |x, z| Point::at([x, 0.0, z], 0.0).unwrap();
    Swing {
        hinge: point(hinge, 0.0),
        shut: point(middle, 0.0),
        open: point(hinge, (middle - hinge).abs()),
        high: 115,
        model: LeafModel::default(),
    }
}

/// Tables with one door of two such leaves, 2.24 m wide, which starts shut.
fn double() -> Tables {
    let right = Swing { model: LeafModel::OldRight, ..swing(2.24, 1.68) };
    Tables::of(Default::default(), &[Default::default()], &[Character::default()], &[])
        .unwrap()
        .with_doors(&[Door { second: Some(right), ..leaf(false) }])
        .unwrap()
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

fn pose(state: &State, door: u8) -> u8 {
    state.door_pose(&tables(), row(door), 0).unwrap()
}

/// Ticks of 50 ms from `from` for `ms`, with these men; the poses that `door` stood in, each once.
fn ticks(state: &mut State, door: u8, from: u32, ms: u32, men: &[[f32; 3]]) -> Vec<u8> {
    let mut stood = vec![pose(state, door)];
    for now in (from..from + ms).step_by(50) {
        state.shut_doors(&tables(), now, men, &[]);
        if stood.last() != Some(&pose(state, door)) {
            stood.push(pose(state, door));
        }
    }
    stood
}

/// A man a metre from the hinge, so many degrees round from the shut leaf towards the open one.
fn man(degrees: f32) -> [f32; 3] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [cos, 0.0, sin]
}

#[test]
fn a_door_stands_as_it_starts_until_the_server_says() {
    let mut state = State::EMPTY;
    assert_eq!((open(&state, 0), open(&state, 1), state.door_moved(row(0))), (false, true, None));
    assert_eq!((pose(&state, 0), pose(&state, 1)), (Door::SHUT, Door::OPEN));
    assert_eq!((state.door_open(&tables(), row(2)), state.door_pose(&tables(), row(2), 0)), (None, None));
    state.shut_doors(&tables(), 500, &[], &[]);
    assert_eq!(state, State::EMPTY);
}

#[test]
fn a_leaf_goes_one_pose_in_each_step_of_time_and_shuts_at_the_last() {
    let mut state = State::EMPTY;
    word(&mut state, 100, 0, DoorWord::Open);
    assert!(open(&state, 0) && has(&state, 0, DoorWord::Open) && !has(&state, 0, DoorWord::Shut));
    state.shut_doors(&tables(), 100, &[], &[]);
    state.shut_doors(&tables(), 100 + Door::STEP_MS - 50, &[], &[]);
    assert_eq!((pose(&state, 0), state.door_moved(row(0))), (1, Some(100)));
    assert_eq!(ticks(&mut state, 0, 350, 1_000, &[]), [1, 2, 3, 4]);
    assert_eq!(state.door_moved(row(0)), Some(850));
    word(&mut state, 2_000, 0, DoorWord::Shut);
    state.shut_doors(&tables(), 2_000, &[], &[]);
    // it counts as open until the leaf has shut
    assert!(open(&state, 0) && pose(&state, 0) == 3);
    assert_eq!(ticks(&mut state, 0, 2_050, 1_000, &[]), [3, 2, 1, 0]);
    assert!(!open(&state, 0));
}

#[test]
fn a_swing_is_told_once_as_its_leaf_sets_off() {
    let mut state = State::EMPTY;
    let mut told = Vec::new();
    for (from, door_word) in [(1_000, DoorWord::Open), (5_000, DoorWord::Shut)] {
        word(&mut state, from, 0, door_word);
        for now in (from..from + 2_000).step_by(50) {
            state.shut_doors(&tables(), now, &[], &[]);
            if let Some(swing) = state.door_set_off(row(0))
                && told.last() != Some(&swing)
            {
                told.push(swing);
            }
        }
    }
    assert_eq!(told.iter().map(|&(_, opens)| opens).collect::<Vec<_>>(), [true, false], "{told:?}");
}

#[test]
fn a_man_in_a_slice_holds_the_leaf_at_the_pose_before_it_both_ways() {
    let mut state = State::EMPTY;
    word(&mut state, 100, 0, DoorWord::Open);
    assert_eq!(ticks(&mut state, 0, 100, 2_000, &[man(55.0)]), [0, 1]);
    assert_eq!(ticks(&mut state, 0, 2_100, 2_000, &[]), [1, 2, 3, 4]);
    word(&mut state, 4_100, 0, DoorWord::Shut);
    assert_eq!(ticks(&mut state, 0, 4_100, 2_000, &[man(30.0)]), [4, 3]);
    assert!(open(&state, 0));
    assert_eq!(ticks(&mut state, 0, 6_100, 2_000, &[]), [3, 2, 1, 0]);
    // beside the leaf's way, past its edge, on the floor above and on the floor below
    let beside = [[-0.5, 0.0, 0.5], [1.7, 0.0, 0.0], [0.5, 2.4, 0.5], [0.5, -2.4, 0.5]];
    word(&mut state, 8_100, 0, DoorWord::Open);
    assert_eq!(ticks(&mut state, 0, 8_100, 2_000, &beside), [0, 1, 2, 3, 4]);
}

#[test]
fn who_leans_on_the_leaf_from_behind_does_not_hold_it() {
    let mut state = State::EMPTY;
    word(&mut state, 100, 0, DoorWord::Open);
    // near the hinge: within a man's reach of the next pose too, but nearer to the one the leaf stands in
    assert_eq!(ticks(&mut state, 0, 100, 2_000, &[[0.2, 0.0, -0.38]]), [0, 1, 2, 3, 4]);
    word(&mut state, 2_100, 0, DoorWord::Shut);
    assert_eq!(ticks(&mut state, 0, 2_100, 2_000, &[[-0.38, 0.0, 0.2]]), [4, 3, 2, 1, 0]);
}

#[test]
fn a_carried_thing_holds_the_leaf_and_an_opening_takes_it_back() {
    let mut state = State::EMPTY;
    word(&mut state, 100, 1, DoorWord::Shut);
    let thing = [man(30.0).map(|at| 0.8 * at)];
    for now in (100..2_000).step_by(50) {
        state.shut_doors(&tables(), now, &[], &thing);
    }
    assert!(open(&state, 1) && pose(&state, 1) == 3);
    word(&mut state, 2_000, 1, DoorWord::Open);
    assert_eq!(ticks(&mut state, 1, 2_000, 1_000, &[]), [3, 4]);
    assert!(has(&state, 1, DoorWord::Open));
}

#[test]
fn a_shutting_is_given_up_after_ten_seconds_and_the_leaf_goes_back() {
    let mut state = State::EMPTY;
    let held = [man(30.0)];
    word(&mut state, 100, 1, DoorWord::Shut);
    word(&mut state, 100, 1, DoorWord::Lock);
    assert_eq!(ticks(&mut state, 1, 100, Door::WAITS_MS - 50, &held), [4, 3]);
    assert!(open(&state, 1) && state.door_state(row(1)).locked);
    assert_eq!(ticks(&mut state, 1, 100 + Door::WAITS_MS, 1_000, &held), [3, 4]);
    // the way is free later, and nothing shuts the door of itself
    assert_eq!(ticks(&mut state, 1, 30_000, 2_000, &[]), [4]);
    word(&mut state, 32_100, 1, DoorWord::Lock);
    assert_eq!((open(&state, 1), state.door_state(row(1)).locked), (true, false));
    assert!(has(&state, 1, DoorWord::Shut) && has(&state, 1, DoorWord::Lock) && has(&state, 1, DoorWord::Open));
    word(&mut state, 33_000, 1, DoorWord::Shut);
    assert_eq!(ticks(&mut state, 1, 33_000, 2_000, &[]), [4, 3, 2, 1, 0]);
}

#[test]
fn a_shutting_at_once_takes_one_tick_or_does_not_happen() {
    let mut state = State::EMPTY;
    word(&mut state, 100, 1, DoorWord::ShutAtOnce);
    assert!(has(&state, 1, DoorWord::Shut));
    assert_eq!(ticks(&mut state, 1, 100, 100, &[man(30.0)]), [4]);
    assert_eq!(ticks(&mut state, 1, 200, 1_000, &[]), [4]);
    assert!(open(&state, 1));
    let mut state = State::EMPTY;
    word(&mut state, 200, 1, DoorWord::ShutAtOnce);
    state.shut_doors(&tables(), 200, &[], &[]);
    assert_eq!((open(&state, 1), pose(&state, 1)), (false, Door::SHUT));
}

#[test]
fn a_word_that_changes_nothing_is_had_all_the_same() {
    let mut state = State::EMPTY;
    assert!(!has(&state, 1, DoorWord::Open) && !has(&state, 0, DoorWord::Shut));
    word(&mut state, 100, 1, DoorWord::Open);
    word(&mut state, 200, 0, DoorWord::Shut);
    assert!(has(&state, 1, DoorWord::Open) && has(&state, 0, DoorWord::Shut));
    state.shut_doors(&tables(), 300, &[], &[]);
    assert_eq!((state.door_moved(row(0)), state.door_moved(row(1))), (None, None));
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
    ticks(&mut state, 0, 400, 1_100, &[]);
    word(&mut state, 1_500, 0, DoorWord::Shut);
    word(&mut state, 1_500, 0, DoorWord::Lock);
    assert!(!locked(&state));
    ticks(&mut state, 0, 1_500, 1_100, &[]);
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
    state.shut_doors(&tables(), 20_000, &[man(30.0)], &[]);
    read_back(state);
    word(&mut state, 21_000, 1, DoorWord::ShutAtOnce);
    read_back(state);

    let mut block = Vec::new();
    tables().write(|bytes| block.extend_from_slice(bytes));
    assert_eq!(Tables::read(&block), Some((tables(), &[][..])));
}

#[test]
fn a_run_that_begins_anew_has_its_doors_as_they_started() {
    let mut state = State::EMPTY;
    word(&mut state, 100, 0, DoorWord::Open);
    state.shut_doors(&tables(), 100, &[], &[]);
    says(&mut state, 200, Command::Restart { nth: 1, from: crate::PointRow::new(0).unwrap() });
    assert_eq!((open(&state, 0), pose(&state, 0), state.door_moved(row(0))), (false, Door::SHUT, None));
}

#[test]
fn a_leaf_is_seen_to_turn_from_the_pose_it_left_to_the_one_it_stands_in() {
    let mut state = State::EMPTY;
    let seen = |state: &State, now| {
        let [x, z] = state.door_swing(&tables(), now, row(0), 0).unwrap();
        assert!((x * x + z * z - 0.56 * 0.56).abs() < 0.001, "as long as ever: {x} {z}");
        z.atan2(x).to_degrees()
    };
    assert_eq!(seen(&state, 0), 0.0);
    word(&mut state, 1_000, 0, DoorWord::Open);
    state.shut_doors(&tables(), 1_000, &[], &[]);
    for (now, degrees) in [(1_000, 0.0), (1_125, 11.25), (1_250, 22.5), (9_000, 22.5)] {
        assert!((seen(&state, now) - degrees).abs() < 0.1, "at {now} ms: {}", seen(&state, now));
    }
}

#[test]
fn the_box_round_a_leaf_is_as_wide_as_twice_from_its_hinge_to_its_middle() {
    let near = |one: [f32; 3], other: [f32; 3]| one.iter().zip(other).all(|(one, other)| (one - other).abs() < 0.02);
    let door = leaf(false).leaf;
    let (middle, size) = door.leaf_box(Door::SHUT);
    assert!(near(middle, [0.56, 1.15, 0.0]) && near(size, [1.12, 2.3, 0.07]), "{middle:?} {size:?}");
    let (middle, size) = door.leaf_box(Door::OPEN);
    assert!(near(middle, [0.0, 1.15, 0.56]) && near(size, [0.07, 2.3, 1.12]), "{middle:?} {size:?}");
    // half way, each thickness counts for its part
    let (middle, size) = door.leaf_box(2);
    assert!(near(middle, [0.40, 1.15, 0.40]) && near(size, [0.85, 2.3, 0.85]), "{middle:?} {size:?}");
    let (middle, _) = door.leaf_box(1);
    assert!(near(middle, [0.517, 1.15, 0.214]), "{middle:?}");
    let (middle, _) = door.leaf_box(3);
    assert!(near(middle, [0.214, 1.15, 0.517]), "{middle:?}");
}

/// Ticks of 50 ms for two seconds with these men; the pose that the double door stands in then.
fn pose_after(state: &mut State, from: u32, men: &[[f32; 3]]) -> u8 {
    for now in (from..from + 2_000).step_by(50) {
        state.shut_doors(&double(), now, men, &[]);
    }
    state.door_pose(&double(), row(0), 0).unwrap()
}

#[test]
fn a_man_in_the_way_of_either_leaf_holds_both() {
    let mut state = State::EMPTY;
    for value in Command::Door(row(0), DoorWord::Open).values() {
        state.step(&double(), 100, Place::new(0).unwrap(), value);
    }
    // a metre from the second leaf's hinge, 55 degrees round from that leaf shut
    let (sin, cos) = 55.0_f32.to_radians().sin_cos();
    assert_eq!(pose_after(&mut state, 100, &[[2.24 - cos, 0.0, sin]]), 1);
    assert_eq!(pose_after(&mut state, 2_100, &[man(55.0)]), 1);
    assert_eq!(pose_after(&mut state, 4_100, &[]), Door::OPEN);
}

#[test]
fn both_leaves_of_a_double_door_stand_where_the_door_is() {
    let edges = |state: &State| state.door_leaves(&double(), row(0)).unwrap().map(|leaf| leaf.edge).collect::<Vec<_>>();
    let near = |edges: Vec<[f32; 3]>, wanted: [[f32; 3]; 2]| {
        assert_eq!(edges.len(), 2);
        let pairs = edges.iter().flatten().zip(wanted.iter().flatten());
        assert!(pairs.into_iter().all(|(one, other)| (one - other).abs() < 0.02), "{edges:?}");
    };
    let mut state = State::EMPTY;
    near(edges(&state), [[1.12, 0.0, 0.0], [1.12, 0.0, 0.0]]);
    for value in Command::Door(row(0), DoorWord::Open).values() {
        state.step(&double(), 100, Place::new(0).unwrap(), value);
    }
    // Leaves count as shut while swinging, then open once the swing finishes.
    near(edges(&state), [[1.12, 0.0, 0.0], [1.12, 0.0, 0.0]]);
    assert_eq!(pose_after(&mut state, 100, &[]), Door::OPEN);
    near(edges(&state), [[0.0, 0.0, 1.12], [2.24, 0.0, 1.12]]);
}

fn says_to_the_double(state: &mut State, now: u32, word: DoorWord) {
    for value in Command::Door(row(0), word).values() {
        state.step(&double(), now, Place::new(0).unwrap(), value);
    }
}

/// The poses of the double door's two leaves after two seconds with these men.
fn poses_after(state: &mut State, from: u32, men: &[[f32; 3]]) -> [u8; 2] {
    pose_after(state, from, men);
    [0, 1].map(|leaf| state.door_pose(&double(), row(0), leaf).unwrap())
}

#[test]
fn one_leaf_of_a_double_door_opens_alone_past_a_man_before_the_other() {
    let mut state = State::EMPTY;
    says_to_the_double(&mut state, 100, DoorWord::OpenFirst);
    // Before the shut second leaf, past the first one's free edge: he would hold the second, not the first.
    let before_the_other = [1.7, 0.0, 0.36];
    assert!(!double().door(row(0)).unwrap().second.unwrap().leaves_room_for(before_the_other, true));
    assert_eq!(poses_after(&mut state, 100, &[before_the_other]), [Door::OPEN, Door::SHUT]);
    let edges: Vec<_> = state.door_leaves(&double(), row(0)).unwrap().map(|leaf| leaf.edge).collect();
    assert!((edges[0][2] - 1.12).abs() < 0.02 && (edges[1][0] - 1.12).abs() < 0.02, "{edges:?}");

    // An open door is opened no further: nothing of the other leaf is suddenly elsewhere.
    says_to_the_double(&mut state, 3_000, DoorWord::Open);
    assert_eq!(poses_after(&mut state, 3_000, &[]), [Door::OPEN, Door::SHUT]);
    says_to_the_double(&mut state, 6_000, DoorWord::Shut);
    assert_eq!(poses_after(&mut state, 6_000, &[]), [Door::SHUT, Door::SHUT]);
    says_to_the_double(&mut state, 9_000, DoorWord::Open);
    assert_eq!(poses_after(&mut state, 9_000, &[]), [Door::OPEN, Door::OPEN]);
}

#[test]
fn one_leaf_swings_as_long_whatever_the_length_of_a_tick() {
    for tick_ms in [20, 25, 50] {
        let mut state = State::EMPTY;
        says_to_the_double(&mut state, 100, DoorWord::OpenFirst);
        let mut now = 100;
        while state.door_pose(&double(), row(0), 0).unwrap() != Door::OPEN {
            state.shut_doors(&double(), now, &[], &[]);
            now += tick_ms;
        }
        // The first step is taken at once, each next one when the last has had its time.
        let swings = u32::from(Door::OPEN - 1) * Door::STEP_MS;
        assert!((100 + swings..=100 + swings + u32::from(Door::OPEN) * tick_ms).contains(&now), "{tick_ms}: {now}");
        assert_eq!(state.door_pose(&double(), row(0), 1).unwrap(), Door::SHUT);
    }
}

#[test]
fn a_door_that_is_open_by_one_leaf_is_read_back_from_its_bytes() {
    let mut state = State::EMPTY;
    says_to_the_double(&mut state, 100, DoorWord::OpenSecond);
    poses_after(&mut state, 100, &[]);
    let read = State::decode(Layout::NOW, &state.encode()).expect("its own bytes");
    assert_eq!(read, state);
    assert_eq!([0, 1].map(|leaf| read.door_pose(&double(), row(0), leaf).unwrap()), [Door::SHUT, Door::OPEN]);
}

#[test]
fn a_leaf_leaves_room_for_a_man_past_its_free_edge_and_none_for_one_in_its_way() {
    let leaf = leaf(false).leaf;
    assert!(leaf.leaves_room_for([1.65, 0.0, 0.36], true));
    assert!(!leaf.leaves_room_for([0.8, 0.0, 0.36], true));
    // Behind it, it turns away from him as it opens, and comes at him as it shuts.
    assert!(leaf.leaves_room_for([0.8, 0.0, -0.4], true));
    assert!(!leaf.leaves_room_for([0.8, 0.0, -0.4], false));
}

#[test]
fn a_double_door_keeps_its_second_leaf_in_the_matchs_options() {
    let mut block = Vec::new();
    double().write(|bytes| block.extend_from_slice(bytes));
    assert_eq!(Tables::read(&block), Some((double(), &[][..])));
}

/// Degrees that the first leaf of the door of the first row is seen turned at `now`.
fn angle(state: &State, now: u32) -> f32 {
    let [x, z] = state.door_swing(&tables(), now, row(0), 0).unwrap();
    z.atan2(x).to_degrees()
}

/// Runs a door that was told `word` at 0 in ticks of `tick` ms up to `now`, which is a tick.
fn swung(word_of_it: DoorWord, tick: u32, now: u32) -> State {
    let mut state = State::EMPTY;
    word(&mut state, 0, 0, word_of_it);
    for time in (0..=now).step_by(tick as usize) {
        state.shut_doors(&tables(), time, &[], &[]);
    }
    state
}

#[test]
fn a_pushed_leaf_is_seen_where_it_always_was() {
    let seen = [(0, 0.0), (50, 4.44), (125, 11.25), (250, 22.5), (375, 33.75), (500, 45.0), (625, 56.25), (750, 67.5), (875, 78.75), (1_000, 90.0), (2_000, 90.0)];
    for (now, degrees) in seen {
        let got = angle(&swung(DoorWord::Open, 25, now), now);
        assert!((got - degrees).abs() < 0.02, "{now}: {got}");
    }
}

#[test]
fn a_drawn_leaf_sets_off_softly_and_comes_to_rest_softly() {
    for tick in [20, 25] {
        let at = |now: u32| angle(&swung(DoorWord::Draw, tick, now - now % tick), now);
        // a quarter of its first step's time over, a sixteenth of the way of it is done
        assert!((at(120) - 1.3).abs() < 0.2 && (at(500) - 22.5).abs() < 0.02, "{tick}: {} {}", at(120), at(500));
        assert!((26.0..28.0).contains(&at(550)), "{tick}: {}", at(550));
        assert!(at(1_320) > 78.0 && at(1_320) < 90.0 && (at(1_900) - 90.0).abs() < 0.02, "{tick}: {}", at(1_320));
        // every step lasts as the table says, to the tick
        let stood = |now: u32| pose(&swung(DoorWord::Draw, tick, now), 0);
        let first = |to: u8| (0..).map(|ticks| ticks * tick).find(|&now| stood(now) == to).unwrap();
        for (to, told) in [(1, 0), (2, 500), (3, 750), (4, 1_020)] {
            assert!((told..told + 2 * tick).contains(&first(to)), "{tick}, pose {to}: {}", first(to));
        }
    }
}

#[test]
fn a_drawn_leaf_shuts_and_an_open_one_keeps_its_pace() {
    let mut state = swung(DoorWord::Draw, 50, 3_000);
    assert!(has(&state, 0, DoorWord::Draw) && has(&state, 0, DoorWord::Open));
    // a push's word of an open door changes nothing of it
    word(&mut state, 3_000, 0, DoorWord::Open);
    assert_eq!(state.doors, swung(DoorWord::Draw, 50, 3_000).doors);
    word(&mut state, 3_000, 0, DoorWord::Shut);
    assert_eq!(ticks(&mut state, 0, 3_000, 1_000, &[]), [4, 3, 2, 1, 0]);
    assert_eq!(state.door_moved(row(0)), Some(3_750));
}

#[test]
fn a_world_carries_the_pace_of_a_door_and_a_command_its_word() {
    let state = swung(DoorWord::Draw, 25, 100);
    assert_eq!(State::decode(Layout::NOW, &state.encode()), Some(state));
    assert_ne!(state, swung(DoorWord::Open, 25, 100));
    for door_word in [DoorWord::Draw, DoorWord::DrawFirst, DoorWord::DrawSecond] {
        let mut told = State::EMPTY;
        word(&mut told, 0, 0, door_word);
        assert!(has(&told, 0, door_word) && open(&told, 0));
    }
}
