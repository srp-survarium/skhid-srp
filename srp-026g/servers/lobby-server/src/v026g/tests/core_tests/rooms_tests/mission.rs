//! A mission's room: its owner makes it from the missions that are offered, chooses the difficulty and starts it, and
//! the mission's people stand beside the players and against them.

use ::mission::cast::People;
use ::mission::{Humans, Language, Mission, Name, Seconds, Text};
use session::v026g::match_kind::{MatchKind, MissionLevel};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::lobby::rooms::{ROOM_LEVEL_BASE, ROOM_MOVE_BASE, move_start};

use super::not_started::told;
use super::standing_bots::with_maps;
use super::*;
use crate::v026g::missions::{Offered, tests::a_mission};
use crate::v026g::{MatchPlayer, MatchSetup};

const PIN: u16 = 1234;
const A_MATCH_IS_MADE: Duration = Duration::from_secs(30);

/// A lobby with this mission on its map, and that map and one of the bots' maps.
pub(super) fn with_a_mission(mission: &Mission) -> (World, maps::MapId, maps::MapId) {
    let mut world = with_maps();
    let settings = &mut world.core.settings;
    let (map, other) = (maps::missions().next().expect("the test data has one").id, settings.pvb.bot_maps[0]);
    let offered = Offered::of(mission, settings.pvb.rusher_kits).expect("the game has its clothes");
    settings.rooms.missions = [(map, offered)].into();
    (world, map, other)
}

/// The text that makes a mission's room.
fn make(pin: Option<u16>, map: maps::MapId) -> String {
    let pin = pin.map_or(String::new(), |pin| format!("{pin:04}"));
    format!("S1M;N{pin};{}", map.get())
}

/// A mission's room behind `pin` with these players in it: each of them, its owner first.
fn room(world: &mut World, players: &[&str], pin: Option<u16>, map: maps::MapId) -> Vec<usize> {
    let owner = world.connect(players[0]);
    let answers = create_in_one(world, owner, &make(pin, map));
    let key: u32 = header(&answers[0])[KEY].parse().expect("a room");
    let mut members = vec![owner];
    for name in &players[1..] {
        let member = world.connect(name);
        if let Some(pin) = pin {
            rows(world, member, ROOM_PIN_BASE + u32::from(pin), 1);
        }
        rows(world, member, ROOM_JOIN_BASE + key, 1);
        members.push(member);
    }
    members
}

/// The match that the owner's Start makes, if one is made.
fn start(world: &mut World, owner: usize) -> Option<(u32, MatchSetup)> {
    let before = world.host.made.locked().len();
    press_start(world, owner);
    let made = world.host.made.locked();
    made.get(before).cloned()
}

/// The match that these players start from a mission's room of their own.
fn started(world: &mut World, players: &[&str], map: maps::MapId) -> MatchSetup {
    let owner = room(world, players, None, map)[0];
    start(world, owner).expect("a match").1
}

/// Who a place of the match is, and what of his one kit tells him from others.
#[derive(Debug, PartialEq)]
struct Seen {
    name: String,
    team: u8,
    gun: &'static str,
    vest: Option<&'static str>,
    has_mask: bool,
}

fn seen(player: &MatchPlayer) -> Seen {
    let profile = &player.profile;
    let [kit] = profile.kits.as_slice() else { panic!("{}: one man, one kit", profile.name) };
    let worn = |slot: usize| {
        let (item, _) = kit.slots[slot]?;
        Dictionary::shared().item(profile.items[usize::from(item)].dict_id)
    };
    Seen {
        name: profile.name.clone(),
        team: profile.team,
        gun: worn(7).map_or("none", |item| &item.name),
        vest: worn(2).map(|item| item.name.as_str()),
        has_mask: worn(1).is_some(),
    }
}

fn bodies(setup: &MatchSetup) -> usize {
    setup.players.iter().filter(|player| player.driven).count()
}

/// The first difficulty's match, and behind its players the friend in his own faction's clothes, then the guards by
/// their groups, each as his look says, the lookout with the gun of his role. Each side is a team of its own: those
/// after the players' by their names, past the two numbers that the game keeps for itself.
#[test]
fn a_missions_people_stand_on_their_sides_in_their_own_clothes_behind_one_to_three_players() {
    for players in [&["Alice"][..], &["Alice", "Bob"], &["Alice", "Bob", "Carol"]] {
        let (mut world, map, _) = with_a_mission(&a_mission());
        let setup = started(&mut world, players, map);
        let level = MissionLevel(0);
        assert_eq!((setup.kind, setup.bot_fill), (MatchKind::Mission { level }, None));
        let (humans, bodies) = setup.players.split_at(players.len());
        assert!(humans.iter().all(|human| !human.driven && human.profile.team == 0), "{players:?}");
        assert!(bodies.iter().all(|body| body.driven));
        let person = |name: &str, team, gun, vest, has_mask| Seen { name: name.to_owned(), team, gun, vest: Some(vest), has_mask };
        assert_eq!(
            bodies.iter().map(seen).collect::<Vec<_>>(),
            [
                person("Wren", 0, "vityaz", "scav_torso_1", false),
                person("Guard", 4, "ak_74u", "bm_torso_2", false),
                person("Guard", 4, "ak_74u", "bm_torso_2", false),
                person("Lookout", 4, "rem_700", "bm_torso_2", true),
                person("Guard", 1, "ak_74u", "bm_torso_2", false),
                person("Guard", 5, "ak_74u", "bm_torso_2", false),
            ],
            "{players:?}"
        );
    }
}

/// The camp has one guard more for each player after the first.
#[test]
fn a_mission_has_the_people_of_a_match_of_its_size() {
    let mut mission = a_mission();
    let mut people = mission.cast.groups.values_mut().flat_map(|group| &mut group.people);
    let guards = people.find_map(|people| match people {
        People::Unnamed { per_player, .. } => Some(per_player),
        People::Character(_) | People::Wave { .. } => None,
    });
    *guards.expect("the camp's guards") = Some(1.0);
    let counts = [&["Alice"][..], &["Alice", "Bob"], &["Alice", "Bob", "Carol"]].map(|players| {
        let (mut world, map, _) = with_a_mission(&mission);
        bodies(&started(&mut world, players, map))
    });
    assert_eq!(counts, [6, 7, 8]);
}

/// Its owner chooses among the difficulties that the mission offers: the room says which, and its match is made at it,
/// with its numbers of foes.
#[test]
fn the_owner_chooses_the_difficulty_and_the_match_is_made_at_it() {
    let mut mission = a_mission();
    let hard = Name::new("hard").expect("a name");
    let mut difficulty = mission.shared.difficulties[&mission.head.difficulties[0]].clone();
    difficulty.count = 2.0;
    mission.shared.difficulties.insert(hard.clone(), difficulty);
    mission.head.difficulties.push(hard);
    let (mut world, map, _) = with_a_mission(&mission);
    let members = room(&mut world, &["Alice", "Bob"], None, map);
    let [alice, bob] = [members[0], members[1]];
    let chosen = |world: &mut World| {
        let state = state(world, alice);
        state.iter().find_map(|row| row.strip_prefix("M;").map(str::to_owned)).expect("a mission's room")
    };
    assert_eq!(chosen(&mut world), "0");
    // Not Bob's to choose, and there is no third one.
    rows(&mut world, bob, ROOM_LEVEL_BASE + 1, 1);
    rows(&mut world, alice, ROOM_LEVEL_BASE + 2, 1);
    assert_eq!(chosen(&mut world), "0");
    rows(&mut world, alice, ROOM_LEVEL_BASE + 1, 1);
    assert_eq!(chosen(&mut world), "1");
    let (_, setup) = start(&mut world, alice).expect("a match");
    assert_eq!((setup.kind, bodies(&setup)), (MatchKind::Mission { level: MissionLevel(1) }, 10));
}

/// Its room is one team of the most players the mission takes, with no card to vote between but its map, and says
/// so to the list: no third player comes, nobody is moved across, and too few are told so.
#[test]
fn a_missions_room_is_one_team_of_as_many_as_its_mission_takes() {
    let mut mission = a_mission();
    mission.head.humans = Humans { least: 2, most: 2 };
    let (mut world, map, _) = with_a_mission(&mission);
    let members = room(&mut world, &["Alice", "Bob", "Carol"], None, map);
    let [alice, _, carol] = [members[0], members[1], members[2]];
    assert_eq!(state(&mut world, carol)[0].split(';').nth(1), Some("N"), "no place for a third");

    let seen = state(&mut world, alice);
    let head = header(&seen);
    assert_eq!(head[MEMBERS], "2", "{seen:?}");
    let of_kind = |mark: &str| seen.iter().filter(|row| row.starts_with(mark)).count();
    assert_eq!([of_kind("C;"), of_kind("M;"), of_kind("A;"), of_kind("B")], [1, 1, 0, 0], "{seen:?}");
    rows(&mut world, alice, move_start(1, head[SERIAL].parse().expect("a serial")), 1);
    assert!(start(&mut world, alice).is_some(), "a move did nothing");

    let listed = rows(&mut world, carol, ROOMS_LIST, 32);
    let row: Vec<&str> = listed.iter().map(|row| row.split(';').collect::<Vec<_>>())
        .find(|row| row.get(9) == Some(&"Alice"))
        .expect("Alice's room");
    // Its size, players and the list's kind (a mission's, without a PIN), and no bots while it is played: its people
    // are none.
    assert_eq!([row[3], row[4], row[8], row[10]], ["2", "2", "4", "0"], "{listed:?}");
    assert!(ROOM_MOVE_BASE < move_start(1, 0));

    let (mut world, map, _) = with_a_mission(&mission);
    let alone = room(&mut world, &["Dave"], None, map)[0];
    let answer = rows(&mut world, alone, ROOM_START, 1);
    assert_eq!(told(&answer), ("22".to_owned(), Some("1;2")));
    assert!(world.host.made.locked().is_empty());
}

/// After a mission its players are in the lobby with their results, the room is there with all of them, and its
/// owner starts the mission again: a match of its own, with the same people.
#[test]
fn after_a_mission_its_room_is_there_and_starts_it_again() {
    let (mut world, map, _) = with_a_mission(&a_mission());
    let members = room(&mut world, &["Alice", "Bob"], Some(PIN), map);
    let (first, setup) = start(&mut world, members[0]).expect("a match");
    for &member in &members {
        world.take(member);
    }
    let key = header(&state(&mut world, members[0]))[KEY].to_owned();

    world.end_match(first, 0);
    world.advance(Duration::from_secs(1));
    for &member in &members {
        let decoded = world.take(member);
        assert!(matches!(queue_state(&decoded), Some(ClientState::Lobby)), "{decoded:?}");
        assert_eq!(screens(&decoded).len(), 1, "its results: {decoded:?}");
        let after = state(&mut world, member);
        assert_eq!((header(&after)[KEY].as_str(), header(&after)[MEMBERS].as_str()), (key.as_str(), "2"), "{after:?}");
    }
    assert!(world.core.matches.is_empty());

    let (second, again) = start(&mut world, members[0]).expect("a match");
    assert_ne!(second, first);
    assert_eq!((again.kind, again.players.len()), (setup.kind, setup.players.len()));
}

/// Who comes into the room of a mission under way waits for its next match.
#[test]
fn nobody_comes_into_a_mission_under_way() {
    let (mut world, map, _) = with_a_mission(&a_mission());
    let members = room(&mut world, &["Alice"], None, map);
    let (ticket, _) = sent_to_match(&press_start(&mut world, members[0])).expect("a match");
    // The match server takes joiners, as it does of a room with bots under way.
    world.host.admitting.locked().insert(ticket);
    let key: u32 = header(&state(&mut world, members[0]))[KEY].parse().expect("a room");
    let bob = world.connect("Bob");
    let joined = rows(&mut world, bob, ROOM_JOIN_BASE + key, 1);
    assert_eq!(header(&joined)[MEMBERS], "2", "{joined:?}");
    assert!(!joined.iter().any(|row| row.starts_with("J;")), "{joined:?}");
    world.take(bob);
    world.ask(bob, request::ranking(ROOM_JOIN_MATCH, 1));
    world.advance(A_MATCH_IS_MADE);
    assert_eq!(world.host.made.locked().len(), 1);
    assert!(sent_to_match(&world.take(bob)).is_none());
}

/// The list the movie asks for: each offered mission with its card in the asker's language, English where the mission
/// has no line in it, and the pool shows its map, which no create can name.
#[test]
fn the_offered_missions_are_listed_with_their_cards_in_the_askers_language() {
    let mut mission = a_mission();
    mission.head.time_limit = Seconds(1020.0);
    let title = mission.head.title.written().to_owned();
    let lines = [(title, Text::read("Перша справа").expect("a line"))].into();
    mission.translations = [(Language::Ukrainian, lines)].into();
    let (mut world, map, _) = with_a_mission(&mission);
    let alice = world.connect("Alice");
    let mut listed = |language: &str| create_in_one(&mut world, alice, &format!("S1M;L;{language}")).remove(0);
    let [ukrainian, german] = ["uk", "de"].map(&mut listed);
    let card = format!("M;{};1;3;{};{}", map.get(), 17, mission.head.difficulties[0]);
    assert_eq!(ukrainian[..3], ["S1;Q;0".to_owned(), card.clone(), "T;Перша справа".to_owned()]);
    assert_eq!(german[..3], ["S1;Q;0".to_owned(), card, format!("T;{}", mission.head.title.written())]);
    assert!(german[3].starts_with("A;"), "{german:?}");

    assert!(world.core.room_entries().iter().all(|entry| entry.map_id != map), "no create window offers it");
    let pool = rows(&mut world, alice, ROOM_POOL_BASE, 1);
    assert!(pool.iter().any(|row| row.split(';').any(|field| field == map.get().to_string())), "{pool:?}");
}

/// A server without missions, as it is unless it is given some, lists none and makes no room of one.
#[test]
fn a_server_without_the_mission_makes_no_room_of_it() {
    let (mut world, map, _) = with_a_mission(&a_mission());
    world.core.settings.rooms.missions = crate::v026g::rooms::Config::default().missions;
    let alice = world.connect("Alice");
    assert_eq!(create_in_one(&mut world, alice, "S1M;L;en"), [["S1;Q;0"]]);
    let answer = create_in_one(&mut world, alice, &make(None, map));
    assert_eq!(told(&answer[0]).0, "8", "{answer:?}");
}

/// For a server's first days with missions its setting asks a PIN of every mission's room.
#[test]
fn a_server_can_ask_a_pin_of_a_missions_room() {
    let (mut world, map, _) = with_a_mission(&a_mission());
    world.core.settings.rooms.mission_needs_pin = true;
    let alice = world.connect("Alice");
    assert_eq!(create_in_one(&mut world, alice, "S1M;L;en")[0][0], "S1;Q;1");
    let refused = create_in_one(&mut world, alice, &make(None, map));
    assert_eq!(told(&refused[0]).0, "16", "{refused:?}");
    let made = create_in_one(&mut world, alice, &make(Some(PIN), map));
    assert_eq!(made[0][0].split(';').nth(1), Some("R"), "{made:?}");
}
