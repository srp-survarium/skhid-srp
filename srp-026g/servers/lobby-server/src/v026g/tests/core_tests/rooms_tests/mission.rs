//! A mission played from a player's own room, on a map that the match server has one for.

use std::sync::Arc;

use ::mission::Mission;
use session::MAX_PLAYERS_PER_MATCH;
use session::v026g::match_kind::{BotsFrom, MatchKind};
use survarium::v026g::lobby::rooms::{PoolPick, PrivateKind, RoomCreate};

use super::standing_bots::with_maps;
use super::*;
use crate::v026g::MatchSetup;

const PIN: Option<u16> = Some(1234);
const WITH_BOTS: PrivateKind = PrivateKind::WithBots { size: 6, version: None };

/// A lobby with a mission's map and one of the bots' maps. The test data has no mission's map: another of the bots' maps
/// stands for it, taken from the match pool and from the bots.
fn with_a_mission() -> (World, maps::MapId, maps::MapId) {
    let mut world = with_maps();
    let settings = &mut world.core.settings;
    let compiled = include_str!("../../../../../../../crates/mission-content/src/compile/first.json");
    let compiled = Mission::load(compiled).expect("the kept mission loads");
    let (mission, other) = (settings.pvb.bot_maps[0], settings.pvb.bot_maps[1]);
    settings.maps.retain(|&id| id != mission);
    settings.pvb.bot_maps.retain(|&id| id != mission);
    settings.rooms.missions = [(mission, Arc::new(compiled))].into();
    (world, mission, other)
}

/// The match a new player starts alone from a room of `kind` on `map`, if one is made.
fn started(world: &mut World, name: &str, pin: Option<u16>, kind: PrivateKind, map: maps::MapId) -> Option<MatchSetup> {
    let player = world.connect(name);
    let place = world.core.room_entries().iter().position(|entry| entry.map_id == map).expect("the map is listed");
    let create = RoomCreate { pin, kind, pool: PoolPick::default().with(place) };
    create_in_one(world, player, &create.text());
    let before = world.host.made.locked().len();
    press_start(world, player);
    let made = world.host.made.locked();
    made.get(before).map(|(_, setup)| setup.clone())
}

/// The player is on team 0 and every other place up to twenty is a body of the server's, whatever the room's size.
#[test]
fn a_room_with_a_pin_and_bots_plays_the_mission_of_its_map() {
    let (mut world, mission, other) = with_a_mission();
    let setup = started(&mut world, "Alice", PIN, WITH_BOTS, mission).expect("a match");
    assert_eq!((setup.kind, setup.bot_fill), (MatchKind::Mission, None));
    let places: Vec<(bool, u8)> = setup.players.iter().map(|player| (player.driven, player.profile.team)).collect();
    assert_eq!(places.len(), MAX_PLAYERS_PER_MATCH);
    assert_eq!(places[0], (false, 0));
    assert!(places[1..].iter().all(|&body| body == (true, 1)), "{places:?}");

    let against_bots = started(&mut world, "Bob", PIN, WITH_BOTS, other).expect("a match");
    assert_eq!(against_bots.kind, MatchKind::WithBots(BotsFrom::Room(Entry::Pin)));
}

/// Neither a room anyone may join nor one of players alone plays a mission.
#[test]
fn no_other_room_plays_a_mission() {
    let (mut world, mission, other) = with_a_mission();
    for (n, (pin, kind)) in [(None, WITH_BOTS), (PIN, PrivateKind::Players)].into_iter().enumerate() {
        assert!(started(&mut world, &format!("On{n}"), pin, kind, other).is_some(), "{kind:?}");
        assert!(started(&mut world, &format!("Mission{n}"), pin, kind, mission).is_none(), "{kind:?}");
    }
}

/// A server without missions, as one is unless it is given a folder of them, lists no map of theirs.
#[test]
fn no_room_can_be_made_on_a_missions_map_without_its_mission() {
    let (mut world, mission, _) = with_a_mission();
    assert!(crate::v026g::rooms::Config::default().missions.is_empty());
    world.core.settings.rooms.missions.clear();
    assert!(world.core.room_entries().iter().all(|entry| entry.map_id != mission));
}
