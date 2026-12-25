//! A mission played from a player's own room: its people stand beside the players and against them.

use ::mission::cast::People;
use ::mission::{Humans, Mission};
use session::v026g::match_kind::{BotsFrom, MatchKind};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::lobby::rooms::{PoolPick, PrivateKind, RoomCreate};

use super::not_started::told;
use super::standing_bots::with_maps;
use super::*;
use crate::v026g::missions::{Rosters, tests::a_mission};
use crate::v026g::{HeldPlace, MatchPlayer, MatchSetup};

const PIN: u16 = 1234;
const WITH_BOTS: PrivateKind = PrivateKind::WithBots { size: 6, version: None };

/// A lobby with this mission on its map, and that map and one of the bots' maps.
pub(super) fn with_a_mission(mission: &Mission) -> (World, maps::MapId, maps::MapId) {
    let mut world = with_maps();
    let settings = &mut world.core.settings;
    let (map, other) = (maps::missions().next().expect("the test data has one").id, settings.pvb.bot_maps[0]);
    let rosters = Rosters::of(mission, settings.pvb.rusher_kits).expect("the game has its clothes");
    settings.rooms.missions = [(map, rosters)].into();
    (world, map, other)
}

/// A room of `kind` on `map` with these players in it: each of them, its owner first.
fn room(world: &mut World, players: &[&str], pin: Option<u16>, kind: PrivateKind, map: maps::MapId) -> Vec<usize> {
    let owner = world.connect(players[0]);
    let place = world.core.room_entries().iter().position(|entry| entry.map_id == map).expect("the map is listed");
    let create = RoomCreate { pin, kind, pool: PoolPick::default().with(place) };
    let answers = create_in_one(world, owner, &create.text());
    let key: u32 = header(&answers[0])[KEY].parse().expect("a room");
    let mut members = vec![owner];
    for name in &players[1..] {
        let member = world.connect(name);
        rows(world, member, ROOM_PIN_BASE + u32::from(PIN), 1);
        rows(world, member, ROOM_JOIN_BASE + key, 1);
        members.push(member);
    }
    members
}

/// The match that these players start from such a room, if one is made.
fn started(
    world: &mut World,
    players: &[&str],
    pin: Option<u16>,
    kind: PrivateKind,
    map: maps::MapId,
) -> Option<MatchSetup> {
    let owner = room(world, players, pin, kind, map)[0];
    let before = world.host.made.locked().len();
    press_start(world, owner);
    let made = world.host.made.locked();
    made.get(before).map(|(_, setup)| setup.clone())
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

/// The friend comes first and stands with the players in his own faction's clothes; behind him the guards by their groups,
/// each as his look says, the lookout with the gun of his role. Each side is a team of its own: those after the players' by
/// their names, past the two numbers that the game keeps for itself.
#[test]
fn a_missions_people_stand_on_their_sides_in_their_own_clothes_behind_one_to_three_players() {
    for players in [&["Alice"][..], &["Alice", "Bob"], &["Alice", "Bob", "Carol"]] {
        let (mut world, map, _) = with_a_mission(&a_mission());
        let setup = started(&mut world, players, Some(PIN), WITH_BOTS, map).expect("a match");
        assert_eq!((setup.kind, setup.bot_fill), (MatchKind::Mission, None));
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
    let bodies = [&["Alice"][..], &["Alice", "Bob"], &["Alice", "Bob", "Carol"]].map(|players| {
        let (mut world, map, _) = with_a_mission(&mission);
        let setup = started(&mut world, players, Some(PIN), WITH_BOTS, map).expect("a match");
        setup.players.iter().filter(|player| player.driven).count()
    });
    assert_eq!(bodies, [6, 7, 8]);
}

#[test]
fn a_room_of_the_wrong_size_is_told_how_many_its_mission_takes() {
    let mut mission = a_mission();
    mission.head.humans = Humans { least: 2, most: 3 };
    for (players, code, numbers) in [(&["Alice"][..], "22", "1;2"), (&["Alice", "Bob", "Carol", "Dave"], "23", "4;3")] {
        let (mut world, map, _) = with_a_mission(&mission);
        let owner = room(&mut world, players, Some(PIN), WITH_BOTS, map)[0];
        let answer = rows(&mut world, owner, ROOM_START, 1);
        assert_eq!(told(&answer), (code.to_owned(), Some(numbers)), "{players:?}");
        assert!(world.host.made.locked().is_empty(), "{players:?}");
    }
    let (mut world, map, _) = with_a_mission(&mission);
    assert!(started(&mut world, &["Alice", "Bob"], Some(PIN), WITH_BOTS, map).is_some());
}

/// After a mission its players are in the lobby with their results, the room is there with all of them, and its
/// owner starts the mission again: a match of its own, with the same people.
#[test]
fn after_a_mission_its_room_is_there_and_starts_it_again() {
    let (mut world, map, _) = with_a_mission(&a_mission());
    let members = room(&mut world, &["Alice", "Bob"], Some(PIN), WITH_BOTS, map);
    let started_again = |world: &mut World| {
        let before = world.host.made.locked().len();
        press_start(world, members[0]);
        let made = world.host.made.locked();
        made.get(before).cloned().expect("a match")
    };
    let (first, setup) = started_again(&mut world);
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

    let (second, again) = started_again(&mut world);
    assert_ne!(second, first);
    assert_eq!((again.kind, again.players.len()), (MatchKind::Mission, setup.players.len()));
}

/// A player whose line went dead is told that he comes back, and is sent to the place that the mission holds for him, once and without a
/// press. If he does not get there his own Play takes him.
#[test]
fn a_player_whose_line_went_dead_goes_back_into_his_mission_by_himself_once() {
    let (mut world, map, _) = with_a_mission(&a_mission());
    let alice = room(&mut world, &["Alice", "Bob"], Some(PIN), WITH_BOTS, map)[0];
    press_start(&mut world, alice);
    let ticket = world.host.made.locked().last().expect("a match").0;
    let is_there = |world: &World, present| world.host.live.locked().insert(ticket, LiveView { present, ..LiveView::default() });
    is_there(&world, u32::MAX);
    world.advance(Duration::from_secs(2));
    world.take(alice);
    is_there(&world, u32::MAX & !1);
    let held = HeldPlace { since: world.now, until: world.now + Duration::from_secs(180) };
    world.host.held_places.locked().insert((ticket, 0), held);

    world.advance(Duration::from_secs(4));
    let decoded = world.take(alice);
    assert!(denial(&decoded, 0x2F).is_some_and(|told| told.contains("You will be back")), "{decoded:?}");
    assert_eq!(sent_to_match(&decoded), None, "his game may still play");
    world.advance(Duration::from_secs(4));
    assert_eq!(sent_to_match(&world.take(alice)).map(|sent| sent.0), Some(ticket));

    world.advance(Duration::from_secs(35));
    let decoded = world.take(alice);
    assert!(denial(&decoded, 0x2F).is_some_and(|told| told.contains("press Play")), "{decoded:?}");
    world.advance(Duration::from_secs(20));
    assert_eq!(sent_to_match(&world.take(alice)), None, "once alone");
    world.ask(alice, request::play(1));
    world.advance(Duration::from_secs(1));
    assert_eq!(sent_to_match(&world.take(alice)).map(|sent| sent.0), Some(ticket));
}

/// Neither a room anyone may join nor one of players alone plays a mission.
#[test]
fn no_other_room_plays_a_mission() {
    let (mut world, map, other) = with_a_mission(&a_mission());
    for (n, (pin, kind)) in [(None, WITH_BOTS), (Some(PIN), PrivateKind::Players)].into_iter().enumerate() {
        assert!(started(&mut world, &[&format!("On{n}")], pin, kind, other).is_some(), "{kind:?}");
        assert!(started(&mut world, &[&format!("Mission{n}")], pin, kind, map).is_none(), "{kind:?}");
    }
    let against_bots = started(&mut world, &["Bob"], Some(PIN), WITH_BOTS, other).expect("a match");
    assert_eq!(against_bots.kind, MatchKind::WithBots(BotsFrom::Room(Entry::Pin)));
}

/// A server without missions, as it is unless it is given some, lists no mission's map.
#[test]
fn no_room_can_be_made_on_a_missions_map_without_its_mission() {
    let (mut world, map, _) = with_a_mission(&a_mission());
    world.core.settings.rooms.missions = crate::v026g::rooms::Config::default().missions;
    assert!(world.core.room_entries().iter().all(|entry| entry.map_id != map));
}
