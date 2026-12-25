use std::collections::BTreeSet;
use std::sync::Arc;

use ::mission::bodies::Wardrobe;
use ::mission::map::Leaf;
use ::mission::motions::{HandPlace, Opening};
use ::mission::things::Door;
use ::mission::words::{Gun, LeafModel, Way};
use ::mission::{Degrees, Drawn, Metres, Motions, Name, Seconds};

use super::*;
use crate::v026g::bots::kin::yaw_of;
use crate::v026g::missions::tables_of;

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

/// The kept mission with one door, "hut", whose shut leaf has its middle half a metre east of the hinge at (5, 0, 0).
fn with_a_door(locked: bool) -> Drawn {
    with_a_door_and(locked, None)
}

/// [`with_a_door`], with the leaf `mate` in the map beside its own.
fn with_a_door_and(locked: bool, mate: Option<Leaf>) -> Drawn {
    with_a_door_as(locked, false, mate)
}

/// [`with_a_door`], standing open as the match begins.
fn with_an_open_door() -> Drawn {
    with_a_door_as(false, true, None)
}

fn with_a_door_as(locked: bool, starts_open: bool, mate: Option<Leaf>) -> Drawn {
    let mut mission = ::mission::kept_mission();
    let leaf = Leaf {
        hinge: Position { x: 5.0, y: 0.0, z: 0.0 },
        shut: Degrees(90.0),
        open: Degrees(0.0),
        width: Metres(1.0),
        height: Metres(2.0),
        model: LeafModel::Pale,
    };
    mission.map.leaves = std::iter::once(leaf).chain(mate).collect();
    let at = mission.map.points.keys().next().expect("a point").clone();
    mission.map.points.get_mut(&at).expect("the point").position = Position { x: 5.5, y: 0.0, z: 1.0 };
    let door = Door { at, title: None, starts_open, only: Default::default(), locked, key: locked.then(|| name("key")) };
    mission.doors = [(name("hut"), door)].into();
    let level = mission.head.difficulties[0].clone();
    mission.for_match(&level, 1).expect("the level").draw(&mut |_, _| 0)
}

/// The doors of a match that plays this mission.
fn doors_of(mission: &Drawn) -> Doors {
    let wardrobe = Wardrobe::deal(&mission.cast, 19).expect("a body for everybody");
    Doors::of(mission, tables_of(mission, &wardrobe).ok().map(Arc::new))
}

fn now(doors: &Doors) -> DoorNow {
    doors.now()[&name("hut")]
}

#[test]
fn a_door_told_to_open_is_open_at_once_and_one_told_to_shut_waits_for_the_world() {
    let mut doors = doors_of(&with_a_door(false));
    doors.tell(&name("hut"), DoorWord::Open).expect("the door");
    assert!(now(&doors).open);
    doors.tell(&name("hut"), DoorWord::Shut).expect("the door");
    assert!(now(&doors).open, "a man may stand in its doorway");
}

#[test]
fn a_door_that_begins_locked_is_locked_by_a_command_once() {
    let mut doors = doors_of(&with_a_door(true));
    assert_eq!(now(&doors), DoorNow { open: false, locked: true });
    assert_eq!(doors.lay_out().len(), 1);
    assert_eq!(doors.lay_out(), []);
    doors.tell(&name("hut"), DoorWord::Open).expect("the door");
    assert_eq!(now(&doors), DoorNow { open: true, locked: false });
}

#[test]
fn a_locked_door_is_for_the_bots_of_the_squads_side_once_the_squad_has_found_its_key() {
    let mission = with_a_door(true);
    let (own, other) = (mission.cast.players.clone(), name("strangers"));
    let (doors, men) = (doors_of(&mission), [(0, &own), (1, &other)]);
    assert_eq!(doors.of_bots(&mission, &BTreeSet::new(), &men)[0].users, 0);
    assert_eq!(doors.of_bots(&mission, &[name("key")].into(), &men)[0].users, 0b01);
}

/// The openings of the test's motions, none with a clip: a push with the hand 0.12 m to the left, a pull from past the
/// free edge with the hand 0.6 m to the right, and a quicker push for a man who keeps his gun in his hands.
fn motions() -> Motions {
    let opening = |way, aside, mark, gun| Opening {
        clip: None,
        length: Seconds(3.0),
        mark: Seconds(mark),
        way,
        stand: Some(HandPlace { face: Metres(0.36), aside: Metres(aside), handle: Metres(0.12) }),
        gun,
        usual: false,
    };
    let mut motions = ::mission::kept_mission().shared.motions;
    motions.openings = [
        (name("push"), opening(Way::Push, 0.12, 0.9, None)),
        (name("push_armed"), opening(Way::Push, 0.12, 0.5, Some(Gun::Down))),
        (name("pull_left"), opening(Way::PullLeft, 0.6, 0.9, None)),
        (name("pull_right"), opening(Way::PullRight, -0.6, 0.9, None)),
    ]
    .into();
    motions
}

fn at(x: f64, z: f64) -> Position {
    Position { x, y: 0.0, z }
}

/// A calm man who stands at `feet`, turned `yaw`.
fn stands(feet: Position, yaw: f32) -> Option<ManNow> {
    Some(ManNow { feet, yaw, stands_still: true, fights: false })
}

/// A man before the leaf, on the side that it turns away from; and behind it, on the side that it turns to.
const SOUTH: Position = Position { x: 5.5, y: 0.0, z: -1.0 };
const NORTH: Position = Position { x: 5.5, y: 0.0, z: 1.0 };

/// What the hands do at `time` with every man as `man` says, and nothing in anybody's way.
fn looks(doors: &mut Doors, time: u32, man: Option<ManNow>) -> Vec<HandDoes> {
    doors.hands(time, &motions(), |_| man, |_, _| true)
}

/// The place that man 3 is told to walk to, when the hands say so and nothing else.
fn steps_to(does: &[HandDoes]) -> Stand {
    match does {
        [HandDoes::Steps { man: 3, to }] => *to,
        _ => panic!("no walk to a place: {does:?}"),
    }
}

fn is_near(stand: Stand, x: f64, z: f64, north: bool) {
    let ahead = if north { 1.0 } else { -1.0 };
    let is_there = (stand.at.x - x).abs() < 1e-3 && (stand.at.z - z).abs() < 1e-3;
    assert!(is_there && (stand.ahead[1] - ahead).abs() < 1e-6, "{stand:?}");
}

/// Where man 3 stands and looks when he is at his place.
fn there(stand: Stand) -> Option<ManNow> {
    stands(stand.at, yaw_of([stand.ahead[0] as f32, stand.ahead[1] as f32]))
}

fn moves(word: mission_rule::DoorWord) -> HandDoes {
    HandDoes::Moves { man: 3, door: name("hut"), word }
}

#[test]
fn a_man_walks_to_his_place_turns_square_and_then_the_leaf_moves_at_the_mark() {
    let mut doors = doors_of(&with_a_door(false));
    doors.asks(&name("hut"), DoorWord::Open, 3, 1000);
    assert_eq!(looks(&mut doors, 1000, stands(at(5.5, -8.0), 0.0)), [], "he is not at the door yet");
    // 0.36 m and half the leaf's thickness before it, his hand 0.12 m to his left of him and as far from the free edge.
    let stand = steps_to(&looks(&mut doors, 1100, stands(SOUTH, 0.0)));
    is_near(stand, 6.0, -0.395, true);
    assert_eq!(looks(&mut doors, 1200, stands(at(5.93, -0.4), 0.0)), [], "7 cm off");
    let not_square = Some(ManNow { yaw: 0.2, ..there(stand).unwrap() });
    assert_eq!(looks(&mut doors, 1300, not_square), []);
    let still_walks = Some(ManNow { stands_still: false, ..there(stand).unwrap() });
    assert_eq!(looks(&mut doors, 1400, still_walks), []);
    let mark = Duration::from_millis(900);
    let begins = HandDoes::Begins { man: 3, at: stand, motion: None, lasts: mark };
    assert_eq!(looks(&mut doors, 2000, there(stand)), [begins]);
    assert_eq!(looks(&mut doors, 2899, there(stand)), []);
    assert_eq!(looks(&mut doors, 2900, there(stand)), [moves(mission_rule::DoorWord::Open)]);
    assert_eq!(looks(&mut doors, 3000, there(stand)), []);
}

#[test]
fn a_man_on_the_side_that_the_leaf_turns_to_pulls_it_from_past_its_free_edge() {
    let mut doors = doors_of(&with_a_door(false));
    doors.asks(&name("hut"), DoorWord::Open, 3, 0);
    let stand = steps_to(&looks(&mut doors, 0, stands(NORTH, 0.0)));
    is_near(stand, 6.48, 0.395, false);
}

#[test]
fn a_double_door_is_pushed_by_both_leaves_and_pulled_by_one() {
    // The mate of the leaf that leads east from (5, 0, 0): it leads west from 2 m away, and opens to the north too.
    let leaf = with_a_door(false).map.leaves[0];
    let mate = Leaf { hinge: at(7.0, 0.0), shut: Degrees(270.0), ..leaf };
    let mission = with_a_door_and(false, Some(mate));
    // To draw a leaf he stands past its free edge, before the other one: the nearer such place is taken.
    let (first, second) = (mission_rule::DoorWord::OpenFirst, mission_rule::DoorWord::OpenSecond);
    for (from, word) in [(SOUTH, mission_rule::DoorWord::Open), (NORTH, second), (at(6.5, 1.0), first)] {
        let mut doors = doors_of(&mission);
        doors.asks(&name("hut"), DoorWord::Open, 3, 0);
        let stand = steps_to(&looks(&mut doors, 0, stands(from, 0.0)));
        looks(&mut doors, 100, there(stand));
        assert_eq!(looks(&mut doors, 1000, there(stand)), [moves(word)]);
    }
    // Past the second leaf's free edge is before the first: its hinge is at his left.
    let mut doors = doors_of(&mission);
    doors.asks(&name("hut"), DoorWord::Open, 3, 0);
    is_near(steps_to(&looks(&mut doors, 0, stands(NORTH, 0.0))), 5.52, 0.395, false);
}

#[test]
fn an_open_leaf_is_pushed_shut_from_behind_it() {
    let mut doors = doors_of(&with_an_open_door());
    // The open leaf leads north from its hinge; he stands west of it, and it turns to the east as it shuts.
    doors.asks(&name("hut"), DoorWord::Shut, 3, 0);
    let stand = steps_to(&looks(&mut doors, 0, stands(at(4.6, 0.5), 0.0)));
    assert!(stand.off(at(4.605, 0.76)) < 1e-3 && stand.ahead[0] > 0.999, "{stand:?}");
    looks(&mut doors, 100, there(stand));
    assert_eq!(looks(&mut doors, 1000, there(stand)), [moves(mission_rule::DoorWord::Shut)]);
}

#[test]
fn the_leaf_moves_at_the_motions_mark_whatever_the_length_of_a_tick() {
    for tick_ms in [20, 25, 50] {
        let mut doors = doors_of(&with_a_door(false));
        doors.asks(&name("hut"), DoorWord::Open, 3, 0);
        let stand = steps_to(&looks(&mut doors, 0, stands(SOUTH, 0.0)));
        looks(&mut doors, 100, there(stand));
        let moved = (1..).map(|ticks| 100 + ticks * tick_ms).find(|&time| !looks(&mut doors, time, there(stand)).is_empty());
        let mark = 900;
        assert!(moved.is_some_and(|at| (100 + mark..100 + mark + tick_ms).contains(&at)), "{tick_ms}: {moved:?}");
    }
}

#[test]
fn a_man_who_cannot_be_at_his_place_in_time_gives_the_door_up() {
    let mut doors = doors_of(&with_a_door(false));
    doors.asks(&name("hut"), DoorWord::Open, 3, 0);
    steps_to(&looks(&mut doors, 0, stands(SOUTH, 0.0)));
    let lasts = mission_rule::Door::WAITS_MS;
    assert_eq!(looks(&mut doors, lasts, stands(SOUTH, 0.0)), [HandDoes::LetsGo { man: 3, plays: false }]);
    // He asks on, and is not sent to the door at once again.
    doors.asks(&name("hut"), DoorWord::Open, 3, lasts + 100);
    assert_eq!(looks(&mut doors, lasts + 100, stands(SOUTH, 0.0)), []);
    assert_eq!(looks(&mut doors, 2 * lasts, stands(SOUTH, 0.0)), []);
    doors.asks(&name("hut"), DoorWord::Open, 3, 2 * lasts);
    steps_to(&looks(&mut doors, 2 * lasts, stands(SOUTH, 0.0)));
    assert!(now(&doors) == DoorNow { open: false, locked: false }, "no leaf has moved");
}

#[test]
fn a_man_with_no_place_at_the_door_does_not_walk_to_it() {
    let mut doors = doors_of(&with_a_door(false));
    doors.sends(&name("hut"), DoorWord::Open, 3, 0);
    let walled_off = doors.hands(0, &motions(), |_| stands(SOUTH, 0.0), |_, _| false);
    assert_eq!(walled_off, [HandDoes::IsFree { man: 3 }]);
    let mut without = motions();
    without.openings.retain(|_, opening| opening.way == Way::Push);
    doors.sends(&name("hut"), DoorWord::Open, 3, 0);
    assert_eq!(doors.hands(0, &without, |_| stands(NORTH, 0.0), |_, _| true), [HandDoes::IsFree { man: 3 }]);
}

#[test]
fn a_dead_man_lets_go_and_an_alarmed_one_takes_the_door_anew_with_his_gun() {
    let mut doors = doors_of(&with_a_door(false));
    doors.asks(&name("hut"), DoorWord::Open, 3, 0);
    let stand = steps_to(&looks(&mut doors, 0, stands(SOUTH, 0.0)));
    assert_eq!(looks(&mut doors, 10, None), []);
    assert!(doors.hands.is_empty());

    doors.asks(&name("hut"), DoorWord::Open, 3, 0);
    steps_to(&looks(&mut doors, 0, stands(SOUTH, 0.0)));
    looks(&mut doors, 100, there(stand));
    let fights = there(stand).map(|man| ManNow { fights: true, ..man });
    assert_eq!(looks(&mut doors, 500, fights), [HandDoes::LetsGo { man: 3, plays: true }]);
    assert_eq!(steps_to(&looks(&mut doors, 600, fights)), stand);
    let quick = Duration::from_millis(500);
    assert_eq!(looks(&mut doors, 700, fights), [HandDoes::Begins { man: 3, at: stand, motion: None, lasts: quick }]);
    assert_eq!(looks(&mut doors, 1200, fights), [moves(mission_rule::DoorWord::Open)]);
}

#[test]
fn two_men_at_one_door_have_it_one_after_the_other() {
    let mut doors = doors_of(&with_a_door(false));
    for man in [3, 4] {
        doors.asks(&name("hut"), DoorWord::Open, man, 0);
    }
    let stand = steps_to(&looks(&mut doors, 0, stands(SOUTH, 0.0)));
    // The story sends another man: he waits until the first has done.
    doors.sends(&name("hut"), DoorWord::Shut, 4, 0);
    assert_eq!(looks(&mut doors, 10, stands(SOUTH, 0.0)), []);
    looks(&mut doors, 100, there(stand));
    let done = looks(&mut doors, 1000, there(stand));
    assert_eq!(done[0], moves(mission_rule::DoorWord::Open));
}

#[test]
fn a_man_whom_the_story_sends_goes_to_the_door_and_is_free_when_the_leaf_has_moved() {
    let mut doors = doors_of(&with_a_door(false));
    doors.sends(&name("hut"), DoorWord::Open, 3, 1000);
    assert_eq!(doors.goes_to(3), Some(at(5.5, 1.0)), "the mission's point of the door");
    assert_eq!(looks(&mut doors, 30_000, stands(at(5.5, -30.0), 0.0)), [], "he has longer than one who asks");
    let stand = steps_to(&looks(&mut doors, 40_000, stands(SOUTH, 0.0)));
    looks(&mut doors, 40_100, there(stand));
    let done = looks(&mut doors, 41_000, there(stand));
    assert_eq!(done, [moves(mission_rule::DoorWord::Open), HandDoes::IsFree { man: 3 }]);
    assert_eq!(doors.goes_to(3), None);
}

#[test]
fn a_restart_takes_every_hand_off_its_door() {
    let mut doors = doors_of(&with_a_door(false));
    doors.asks(&name("hut"), DoorWord::Open, 3, 0);
    steps_to(&looks(&mut doors, 0, stands(SOUTH, 0.0)));
    let kept = doors.now().clone();
    doors.put_back(&kept);
    assert_eq!(looks(&mut doors, 100, stands(SOUTH, 0.0)), [HandDoes::LetsGo { man: 3, plays: false }]);
    assert!(doors.hands.is_empty());
}

#[test]
fn after_a_restart_every_door_stands_as_the_checkpoint_had_it() {
    let row = DoorRow::new(0).unwrap();
    let mut doors = doors_of(&with_a_door(false));
    doors.tell(&name("hut"), DoorWord::Open).expect("the door");
    let kept_open = doors.now().clone();
    assert_eq!(doors.put_back(&kept_open), [Command::Door(row, mission_rule::DoorWord::Open)]);
    assert!(now(&doors).open);

    let mut doors = doors_of(&with_a_door(true));
    let kept_locked = doors.now().clone();
    doors.tell(&name("hut"), DoorWord::Open).expect("the door");
    assert_eq!(doors.put_back(&kept_locked), [Command::Door(row, mission_rule::DoorWord::Lock)]);
    assert_eq!(now(&doors), DoorNow { open: false, locked: true });
    assert_eq!(doors.lay_out(), [], "the lock is told");
}

#[test]
fn a_double_door_is_two_leaves_to_the_bots_and_one_door_to_everybody_else() {
    // The mate of the leaf that leads east from (5, 0, 0): it leads west from 2 m away.
    let leaf = with_a_door(false).map.leaves[0];
    let mate = Leaf { hinge: Position { x: 7.0, y: 0.0, z: 0.0 }, shut: Degrees(270.0), ..leaf };
    let mission = with_a_door_and(false, Some(mate));
    let own = mission.cast.players.clone();
    let doors = doors_of(&mission);
    assert_eq!(doors.now().len(), 1);
    let of_bots = doors.of_bots(&mission, &BTreeSet::new(), &[(0, &own)]);
    assert_eq!(of_bots.len(), 2);
    assert_eq!((of_bots[0].row, of_bots[0].users), (of_bots[1].row, of_bots[1].users));
    assert_eq!([of_bots[0].leaf.hinge[0], of_bots[1].leaf.hinge[0]], [5.0, 7.0]);
}
