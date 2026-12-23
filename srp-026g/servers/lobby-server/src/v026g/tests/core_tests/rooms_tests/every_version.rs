//! Every version of the free-for-all with the server's bots, made through the lobby as players make it: chosen in Player vs
//! Bots, voted for in a public room, started in a room made with bots. On a release's game data and run by hand: the tests'
//! data has no map of Catch the Battery's or Arms Race's own. The match server's half:
//! `match_server::v026g::tests::free_for_all::on_a_releases_data_server_bots_play_every_version`.

use session::v026g::match_kind::{BotsFrom, MatchKind};
use session::v026g::pvb::bot_project;
use survarium::v026g::lobby::PvbChoice;
use survarium::v026g::lobby::rooms::{PoolPick, PrivateKind, RoomCreate, rules};
use survarium::v026g::twist::{LobbyMode, Twist, Version};

use super::super::pvb_tests::{free_for_alls_modes, play_choice, status, world_with};
use super::alone_with_bots::world_of_bots_alone;
use super::*;
use crate::v026g::MatchSetup;

/// What bots play with players of equipment up to `cap` (0: any): all of it, but Arms Race's ladder starts at level 10.
fn versions(cap: u8) -> Vec<Version> {
    let twists = [Twist::Racket, Twist::Cowboy, Twist::Roulette, Twist::Pistols].map(Version::Twist);
    let mut versions = vec![Version::Plain, Version::CatchTheBattery];
    versions.extend(twists);
    versions.extend(matches!(cap, 0 | 10 | 15).then_some(Version::ArmsRace));
    versions
}

/// The version of `setup`, a match of one player and bots from `from`, `size` in all. Its map has the bots' files of the
/// free-for-all it was drawn on: a release's data has each version's map on its project.
fn version_of(setup: &MatchSetup, from: BotsFrom, size: usize) -> Version {
    assert_eq!(setup.kind, MatchKind::WithBots(from));
    let bots = setup.players.iter().filter(|player| player.driven).count();
    assert_eq!((setup.players.len(), bots), (size, size - 1));
    let map = setup.played.map();
    let drawn_on = maps::find(map.level, map.weather, maps::GameMode::FreeForAll).expect("its free-for-all");
    assert_eq!(bot_project(map), bot_project(drawn_on), "map {} of free-for-all {}", map.id, drawn_on.id);
    setup.played.version().expect("a version of the free-for-all")
}

/// The setup of match `ticket`.
fn made(world: &World, ticket: u32) -> MatchSetup {
    let made = world.host.made.locked();
    made.iter().find(|(id, _)| *id == ticket).expect("the match").1.clone()
}

/// A player of equipment `gear`, whose bracket goes up to `cap`, plays every version of every free-for-all of the Player vs
/// Bots menu, each in a lobby of its own.
fn player_vs_bots_plays_all_it_lists(gear: u8, cap: u8) {
    let player_of = |gear| {
        let mut world = world_with(1);
        let player = world.connect("Player");
        with_gear(&mut world, player, gear);
        (world, player)
    };
    let (mut world, player) = player_of(gear);
    let (_, menu) = status(&mut world, player);
    let mut left = versions(cap);
    let listed: Vec<(MapId, u8)> = menu.iter().flat_map(|row| free_for_alls_modes(row)).collect();
    for (n, &(map_id, number)) in listed.iter().enumerate() {
        let size = [8, 10][n % 2];
        let mode = LobbyMode::of_number(number).expect("a mode's number");
        let (mut world, player) = player_of(gear);
        let (ticket, _) = play_choice(&mut world, player, PvbChoice { size, map_id, mode: Some(mode) });
        let setup = made(&world, ticket);
        assert_eq!(LobbyMode::of_number(setup.played.lobby_number()).and_then(LobbyMode::pick), mode.pick(), "{map_id}");
        let version = version_of(&setup, BotsFrom::Play, size.into());
        assert!(versions(cap).contains(&version), "{version:?} at equipment {gear}");
        left.retain(|&each| each != version);
    }
    assert_eq!(left, [], "not in the menu at equipment {gear}");
    println!("Player vs Bots, equipment {gear}: {} choices played", listed.len());
}

/// Room `key` of `cap` plays one match after another, `start`ed by its only member's vote, each a card of its bots' of a
/// version it has not played yet, until it has played all.
fn a_room_plays_all(world: &mut World, player: usize, (key, cap): (u32, u8), start: impl Fn(&mut World, usize) -> u32) {
    let size = usize::from(rules().pvb.ffa.as_ref().expect("Free for All's sizes").default());
    let mut left = versions(cap);
    let mut matches = 0;
    while !left.is_empty() {
        // Each ballot has four of the seven versions, the rarest at a share of 5 %.
        assert!(matches < 200, "room of {cap}: never dealt {left:?}");
        let room = world.core.rooms.get(key).unwrap();
        let cards: Vec<_> = room
            .cards
            .iter()
            .enumerate()
            .filter_map(|(vote, card)| Some((vote, card.played, card.row.bots_from(room.spec.door)?)))
            .collect();
        let new = |version| left.contains(&version);
        let of_a_new_one = cards.iter().find(|(_, played, _)| played.version().is_some_and(new));
        let &(vote, played, from) = of_a_new_one.unwrap_or(&cards[0]);
        rows(world, player, ROOM_VOTE_BASE + vote as u32, 1);
        let ticket = start(world, player);
        let setup = made(world, ticket);
        assert_eq!(setup.played, played);
        let version = version_of(&setup, from, size);
        assert!(versions(cap).contains(&version), "{version:?} in a room of {cap}");
        left.retain(|&each| each != version);
        matches += 1;
        world.end_match(ticket, 0);
        world.advance(Duration::from_secs(2));
    }
    println!("Room of {cap}: every version in {matches} matches");
}

/// `SRP_GAME_DATA=<server-game-data.db> cargo test -p lobby-server --lib -- --ignored --exact
/// v026g::tests::core_tests::rooms_tests::every_version::on_a_releases_data_every_version_is_played_with_bots`.
#[test]
#[ignore = "needs SRP_GAME_DATA: a release's server game data with Free for All's sizes; run alone"]
fn on_a_releases_data_every_version_is_played_with_bots() {
    survarium::v026g::game_data::init().expect("SRP_GAME_DATA");
    for (gear, cap) in [(3, 6), (8, 10), (12, 15)] {
        player_vs_bots_plays_all_it_lists(gear, cap);
    }
    // The same ballots every run.
    let lobby = || {
        let mut world = world_of_bots_alone();
        world.core.rng = Rng::new(1);
        let alice = world.connect("Alice");
        world.advance(Duration::from_secs(2));
        (world, alice)
    };
    for cap in [6, 10, 15] {
        let (mut world, alice) = lobby();
        let key = world.core.rooms.level_room(cap).unwrap().key;
        rows(&mut world, alice, ROOM_JOIN_BASE + key, 1);
        a_room_plays_all(&mut world, alice, (key, cap), |world, player| room_match_starts(world, &[player], LONE_START));
    }
    for pin in [Some(1234), None] {
        let (mut world, alice) = lobby();
        let pool = (0..world.core.room_entries().len()).fold(PoolPick::default(), PoolPick::with);
        let create = RoomCreate { pin, kind: PrivateKind::WithBots { size: 8, version: None }, pool };
        let key: u32 = header(&create_in_one(&mut world, alice, &create.text())[0])[KEY].parse().unwrap();
        a_room_plays_all(&mut world, alice, (key, 0), |world, player| {
            sent_to_match(&press_start(world, player)).expect("a match").0
        });
        let made = world.host.made.locked();
        let entry = if pin.is_some() { Entry::Pin } else { Entry::Open };
        assert!(made.iter().all(|(_, setup)| setup.kind == MatchKind::WithBots(BotsFrom::Room(entry))));
    }
}
