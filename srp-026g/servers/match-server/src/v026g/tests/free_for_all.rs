//! Free for all (`docs/notes/ffa.md`): the registry gives every place a side
//! of its own and takes as many players as any match (20); a room's match of it
//! starts with who is in; it ends when a trusted world shows a player with
//! the kills that win, or at its time limit, and its result has no team
//! that won.

use std::collections::HashSet;

use super::*;
use crate::v026g::registry::LivePhase;
use crate::v026g::{CreateError, JoinError, MatchEnd, PlayerResult};
use survarium::v026g::maps::{self, GameMode};
use survarium::v026g::match_msgs::MAX_PLAYERS;
use survarium::v026g::match_msgs::rules::state;
use survarium::v026g::match_msgs::snapshot::event;
use survarium::v026g::match_msgs::static_info::parse_options;
use survarium::v026g::twist::{self, Pick, Twist, Version};

/// The free-for-all on level_01 by day.
fn free_for_all() -> &'static maps::MapMode {
    maps::find(1, maps::weather::DAY, GameMode::FreeForAll).expect("level_01's free-for-all")
}

fn map_id() -> MapId {
    free_for_all().id
}

/// srp's entry after a free-for-all's options: tag 3, two bytes, the kills
/// that win.
fn srp_entry() -> Vec<u8> {
    let mut entry = b"SRPX\x03\x02".to_vec();
    entry.extend((free_for_all().kills_to_win as u16).to_le_bytes());
    entry
}

/// The lobby's seating of a match: its places on two sides, places 0 and 2
/// a squad, the places of `driven` the server's own bots, in a match against
/// them if there are any.
fn seated(players: usize, map_id: MapId, driven: &[usize]) -> MatchSetup {
    let made = if driven.is_empty() { setup } else { setup_vs_bots };
    let mut made = made(players, map_id);
    for place in [0, 2] {
        made.players[place].profile.squad = 1;
    }
    for &place in driven {
        let player = &mut made.players[place];
        (player.driven, player.session_id, player.account_id) = (true, 0, 0);
    }
    made
}

/// One who comes into a match being played, as the lobby seats it: on one
/// of two sides, in squad `squad`.
fn newcomer(place: usize, squad: u8) -> MatchPlayer {
    let mut profile = profile(&format!("late{place}"), (place % 2) as u8);
    profile.squad = squad;
    MatchPlayer {
        session_id: session_of(place),
        account_id: 100 + place as u32,
        profile,
        bot: false,
        driven: false,
    }
}

/// The teams and squads of a made match: its places', and those of the
/// options its clients are given.
fn sides(registry: &MatchRegistry, match_id: u32) -> (Vec<u8>, Vec<(u8, u8)>) {
    let formed = registry.formed(match_id).expect("the match");
    let options = parse_options(formed.info.options(), Dictionary::shared())
        .expect("options a client reads");
    assert_eq!(options.map, formed.played.match_map());
    let kept: Vec<(u8, u8)> = formed
        .profiles
        .iter()
        .map(|profile| (profile.team, profile.squad))
        .collect();
    let read: Vec<(u8, u8)> = options
        .players
        .iter()
        .map(|profile| (profile.team, profile.squad))
        .collect();
    assert_eq!(read, kept, "the options say what the server keeps");
    (
        formed.places.iter().map(|place| place.team).collect(),
        options
            .players
            .iter()
            .map(|profile| (profile.team, profile.squad))
            .collect(),
    )
}

/// Every place of a free-for-all is on a side of its own (4 + its place)
/// and in no squad, whatever the lobby seated it as, a server's bot's too;
/// its static info builds, and says the kills that win.
#[test]
fn a_free_for_all_gives_every_place_a_side_of_its_own_and_no_squad() {
    let registry = MatchRegistry::new("127.0.0.1", 1236);
    for driven in [&[][..], &[3, 4]] {
        let ticket = registry.create(seated(5, map_id(), driven)).unwrap();
        let (teams, options) = sides(&registry, ticket.match_id);
        assert_eq!(teams, [4, 5, 6, 7, 8]);
        assert_eq!(options, [(4, 0), (5, 0), (6, 0), (7, 0), (8, 0)]);
        for (place, &team) in teams.iter().enumerate() {
            assert_eq!(team, maps::free_for_all_team(place));
        }
        let formed = registry.formed(ticket.match_id).unwrap();
        assert_eq!(formed.played.mode(), GameMode::FreeForAll);
        for (place, made) in formed.places.iter().enumerate() {
            let bot = driven.contains(&place);
            assert_eq!(made.driven, bot);
            // Its players have their seats; a bot has none.
            let seat = registry.seat(session_of(place)).map(|seat| seat.place);
            assert_eq!(seat, (!bot).then_some(place as u8));
        }
        // srp's entry after the options: tag 3, the kill target.
        assert_eq!(free_for_all().kills_to_win, 30);
        assert!(formed.info.options().ends_with(&srp_entry()));
        registry.end(ticket.match_id);
    }
}

/// Every version of the free-for-all offered with the server's bots, wherever they are from, to players of equipment up to
/// `cap` (0: any) is made on every map it is offered on, on the bots' files of that map. Returns which versions were.
fn versions_made_with_bots(cap: u8) -> HashSet<Version> {
    use session::v026g::match_kind::MatchKind;
    use session::v026g::pvb::{self, EVERYWHERE, bot_project};

    let registry = MatchRegistry::new("127.0.0.1", 1236);
    let mut made = HashSet::new();
    for &from in EVERYWHERE {
        let offered = pvb::maps(from).iter().filter_map(|&id| maps::MatchMap::of(id));
        for map in offered.filter(|map| map.mode() == GameMode::FreeForAll) {
            let id = map.map().id;
            let versions: Vec<Pick> = pvb::versions(map, cap, from).collect();
            assert!(!versions.is_empty(), "{id} {from:?}");
            for pick in versions {
                let played = twist::play(map, cap, pick, &mut |_| 0).expect("an offered version");
                assert_eq!(bot_project(played.map()), bot_project(map.map()), "{pick:?} of {id}");
                let mut setup = seated(5, id, &[1, 2, 3, 4]);
                (setup.played, setup.kind) = (played, MatchKind::WithBots(from));
                let ticket = registry.create(setup).unwrap_or_else(|error| panic!("{played:?} {from:?}: {error}"));
                assert_eq!(sides(&registry, ticket.match_id).0, [4, 5, 6, 7, 8]);
                let formed = registry.formed(ticket.match_id).unwrap();
                assert_eq!(formed.played, played);
                let race = formed.equipment.ladder().is_some();
                assert_eq!(race, pick == Pick::ArmsRace, "{pick:?} of {id}");
                made.insert(pick.version());
                registry.end(ticket.match_id);
            }
        }
    }
    made
}

/// The versions played on the free-for-all's own maps.
fn versions_on_its_own_maps() -> HashSet<Version> {
    let twists = [Twist::Racket, Twist::Cowboy, Twist::Roulette, Twist::Pistols].map(Version::Twist);
    [Version::Plain].into_iter().chain(twists).collect()
}

/// Not Catch the Battery and Arms Race, which the tests' data has no map of:
/// [`on_a_releases_data_server_bots_play_every_version`].
#[test]
fn server_bots_play_every_version_on_the_free_for_alls_own_maps() {
    assert_eq!(versions_made_with_bots(15), versions_on_its_own_maps());
}

/// `SRP_GAME_DATA=<server-game-data.db> cargo test -p match-server --lib -- --ignored --exact
/// v026g::tests::free_for_all::on_a_releases_data_server_bots_play_every_version`. The lobby's half:
/// `lobby_server::v026g::tests::core_tests::rooms_tests::every_version`.
#[test]
#[ignore = "needs SRP_GAME_DATA: a release's server game data with Free for All's sizes; run alone"]
fn on_a_releases_data_server_bots_play_every_version() {
    survarium::v026g::game_data::init().expect("SRP_GAME_DATA");
    for cap in [6, 10, 15, 0] {
        let mut every = versions_on_its_own_maps();
        every.insert(Version::CatchTheBattery);
        // Its ladder starts at level 10.
        every.extend((cap != 6).then_some(Version::ArmsRace));
        assert_eq!(versions_made_with_bots(cap), every, "equipment up to {cap}");
    }
}

/// A match of two teams is made as the lobby seated it: its teams and
/// squads stand, and it takes up to twenty.
#[test]
fn a_match_of_two_teams_keeps_the_lobbys_teams_and_squads() {
    let registry = MatchRegistry::new("127.0.0.1", 1236);
    for map_id in [MAP_BATTERIES, MAP_TDM] {
        let ticket = registry.create(seated(5, map_id, &[3, 4])).unwrap();
        let (teams, options) = sides(&registry, ticket.match_id);
        assert_eq!(teams, [0, 1, 0, 1, 0], "map {map_id}");
        assert_eq!(options, [(0, 1), (1, 0), (0, 1), (1, 0), (0, 0)], "map {map_id}");
        let formed = registry.formed(ticket.match_id).unwrap();
        assert!(!formed.info.options().ends_with(&srp_entry()));
        registry.end(ticket.match_id);
    }
}

/// Timed batteries: the server's bots play its offered maps (the eight levels in their three weathers,
/// `session::v026g::pvb::MAPS`), so a match of each with places of theirs is made, its mode kept.
#[test]
fn a_timed_batteries_match_takes_server_bots_on_its_offered_maps() {
    use session::v026g::pvb::MAPS;
    let registry = MatchRegistry::new("127.0.0.1", 1236);
    let offered: Vec<MapId> = maps::playable_in(GameMode::TimedBatteries).map(|map| map.id).filter(|id| MAPS.contains(id)).collect();
    assert!(offered.len() > 8, "the evening and rain maps too");
    for id in offered {
        let ticket = registry.create(seated(5, id, &[3, 4])).expect("an offered timed batteries map takes bots");
        assert_eq!(registry.formed(ticket.match_id).unwrap().played.mode(), GameMode::TimedBatteries);
        registry.end(ticket.match_id);
    }
}

/// The server's bots play only the offered Player vs Bots maps (`session::v026g::pvb::MAPS`) in both PvB and
/// private bot rooms: an unoffered map (here one whose project they do not have) is refused with server bots and allowed
/// for players alone. A match that is not against them has none on any map.
#[test]
fn server_bots_only_play_the_supported_pvb_maps() {
    use session::v026g::match_kind::{BotsFrom, Entry, MatchKind};
    use session::matchmaking_policy::TeamFill;
    use session::v026g::pvb::MAPS;
    use survarium::v026g::twist::Played;

    let registry = MatchRegistry::new("127.0.0.1", 1236);
    // Every map of the tests' data is offered.
    let offered = maps::map_mode(MAPS[0]).unwrap();
    let unoffered = maps::MapMode { project: "level_01/day_99", ..*offered };
    let on_unoffered = |driven: &[usize]| {
        let mut setup = seated(5, offered.id, driven);
        setup.played = Played::plain(maps::fixtures::match_map(unoffered));
        setup
    };

    for kind in [
        MatchKind::WithBots(BotsFrom::Play),
        MatchKind::WithBots(BotsFrom::Room(Entry::Pin)),
        MatchKind::WithBots(BotsFrom::Standing),
    ] {
        for &map_id in MAPS.iter() {
            let mut ok = seated(5, map_id, &[3, 4]);
            ok.kind = kind;
            let ticket = registry.create(ok).expect("supported bot map");
            assert_eq!(registry.formed(ticket.match_id).unwrap().played.map().id, map_id);
            registry.end(ticket.match_id);
        }
        let mut bad = on_unoffered(&[3, 4]);
        bad.kind = kind;
        assert!(
            matches!(registry.create(bad), Err(CreateError::Map(id)) if id == offered.id),
            "the unoffered map must be refused for {kind:?}"
        );
    }

    // A match whose fill has seated no bot yet is made without the server's bots on such a map: none comes later either.
    for (map, keeps) in [(unoffered, false), (*offered, true)] {
        let mut room = seated(5, offered.id, &[]);
        room.played = Played::plain(maps::fixtures::match_map(map));
        room.kind = MatchKind::WithBots(BotsFrom::Standing);
        room.bots = Some(match_bots(BotFill::Teams(TeamFill { a_side: 4 })));
        let ticket = registry.create(room).expect("players alone");
        assert_eq!(registry.formed(ticket.match_id).unwrap().bots.is_some(), keeps, "{}", map.project);
        registry.end(ticket.match_id);
    }

    for kind in [MatchKind::Normal, MatchKind::PrivateRoom] {
        for &map_id in MAPS.iter() {
            let with_bots = MatchSetup { kind, ..seated(5, map_id, &[3, 4]) };
            assert!(matches!(registry.create(with_bots), Err(CreateError::Map(id)) if id == map_id), "{kind:?}");
        }
        let ticket = registry.create(MatchSetup { kind, ..seated(5, offered.id, &[]) }).expect("players alone");
        registry.end(ticket.match_id);
    }

    let ticket = registry.create(on_unoffered(&[])).unwrap();
    assert_eq!(registry.formed(ticket.match_id).unwrap().played.map().project, unoffered.project);
}

/// A free-for-all takes as many players as any match: the game's 20 places,
/// sides 4 to 23; more is no roster.
#[test]
fn a_free_for_all_takes_as_many_players_as_any_match() {
    let registry = MatchRegistry::new("127.0.0.1", 1236);
    assert_eq!(MAX_PLAYERS, 20);
    assert_eq!(
        registry.create(seated(MAX_PLAYERS + 1, map_id(), &[])),
        Err(CreateError::Roster(MAX_PLAYERS + 1))
    );
    // Nothing of a refused match stays.
    assert_eq!(registry.match_count(), 0);
    assert_eq!(registry.seat(session_of(0)), None);
    let ticket = registry.create(seated(MAX_PLAYERS, map_id(), &[])).unwrap();
    let (teams, _) = sides(&registry, ticket.match_id);
    assert_eq!(teams, (4..24).collect::<Vec<u8>>());
}

/// One taken into a free-for-all being played gets the side of its place,
/// and no squad; a place past the match's 20 is none ([`JoinError::Full`]),
/// one at a time or as a group.
#[test]
fn a_late_joiner_of_a_free_for_all_gets_its_own_side_until_every_place_is_given() {
    let registry = MatchRegistry::new("127.0.0.1", 1236);
    let admit = |match_id: u32, roster: usize| {
        registry.set_admitting(
            match_id,
            roster,
            open_until(Instant::now() + Duration::from_secs(60)),
            LivePhase::Playing,
        );
    };
    let ticket = registry.create_growing(setup(MAX_PLAYERS - 2, map_id())).unwrap();
    let id = ticket.match_id;
    admit(id, MAX_PLAYERS - 2);
    // A group of three has no place: two are left.
    assert_eq!(
        registry.join_running_group(
            id,
            (0..3).map(|n| newcomer(MAX_PLAYERS - 2 + n, 0)).collect()
        ),
        Err(JoinError::Full)
    );
    assert_eq!(registry.formed(id).unwrap().places.len(), MAX_PLAYERS - 2);
    // The lobby put it on side 0, in a squad: its own side, and none.
    assert!(registry.join_running(id, newcomer(MAX_PLAYERS - 2, 2)).is_ok());
    admit(id, MAX_PLAYERS - 1);
    assert!(registry.join_running(id, newcomer(MAX_PLAYERS - 1, 2)).is_ok());
    let (teams, options) = sides(&registry, id);
    assert_eq!(teams, (4..24).collect::<Vec<u8>>());
    assert_eq!(options[MAX_PLAYERS - 2..], [(22, 0), (23, 0)]);
    assert_eq!(
        registry.seat(session_of(MAX_PLAYERS - 1)).map(|seat| seat.place),
        Some(MAX_PLAYERS as u8 - 1)
    );
    // Every place is given: the next is refused, admitting or not.
    assert_eq!(
        registry.join_running(id, newcomer(MAX_PLAYERS, 0)),
        Err(JoinError::Full)
    );
    admit(id, MAX_PLAYERS);
    assert_eq!(
        registry.join_running(id, newcomer(MAX_PLAYERS, 0)),
        Err(JoinError::Full)
    );
    assert_eq!(registry.formed(id).unwrap().places.len(), MAX_PLAYERS);
    assert_eq!(registry.seat(session_of(MAX_PLAYERS)), None);
}

/// A free-for-all played by games: both are given options they read, each
/// place on its own side, and one who comes while it is played enters as
/// the third side, nobody put out of step.
#[test]
fn a_late_joiner_enters_a_free_for_all_being_played() {
    let mut bench = Bench::growing(2, map_id(), Settings::default());
    bench.join_all();
    for client in &bench.clients {
        let options = client.model.options.as_ref().expect("its options");
        assert_eq!(options.map.mode(), GameMode::FreeForAll);
        let teams: Vec<u8> = options.players.iter().map(|player| player.team).collect();
        assert_eq!(teams, [4, 5]);
    }
    bench.run_long(25_000);
    assert_eq!(bench.game().rule_state(), state::IN_PROCESS);
    assert!(bench.game().admitting());
    let place = late_join::reserve(&mut bench);
    bench.join(place);
    assert!(bench.until(8_000, |b| {
        b.clients
            .iter()
            .all(|c| c.entered().contains(&(place as u8)))
    }));
    let formed = bench.registry.formed(bench.match_id).unwrap();
    assert_eq!(
        formed.places.iter().map(|p| p.team).collect::<Vec<_>>(),
        [4, 5, 6]
    );
    let options = bench.clients[place].model.options.as_ref().unwrap();
    assert_eq!(options.players[place].team, 6);
    bench.run_long(5_000);
    for index in 0..=place {
        assert_eq!(bench.game().resyncs(index), 0, "player {index}");
    }
    bench.assert_no_faults();
}

/// A room's free-for-all has no two sides to fill: with two of its four
/// players in (the lobby seated them two a side; each is its own side in
/// the match) it is not called off, and once the start's wait is over the
/// two play.
#[test]
fn a_rooms_free_for_all_starts_with_the_players_who_are_in() {
    let mut bench = Bench::room(&[0, 1, 0, 1], map_id(), Settings::default(), 2);
    bench.join(0);
    bench.join(1);
    // 2 of the 3 needed; places 2 and 3 may still come.
    bench.run_long(25_000);
    assert!(bench.results.try_recv().is_err(), "not called off");
    assert_eq!(bench.game().rule_state(), state::WAITING_FOR_PLAYERS);
    assert!(bench.until(8_000, |b| b.game().rule_state() == state::COUNTDOWN));
    bench.run_long(25_000);
    assert_eq!(bench.game().rule_state(), state::IN_PROCESS);
    assert!(bench.results.try_recv().is_err());
    for place in [0, 1] {
        assert_eq!(bench.game().resyncs(place), 0);
    }
    bench.assert_no_faults();
}

/// A free-for-all in play, for the time `kills_to_win` kills take at the
/// fastest a server believes (one every 2 s).
fn in_play() -> Bench {
    let mut bench = Bench::new(2, map_id(), Settings::default());
    bench.join_all();
    bench.run(4_000);
    bench.run_long(90_000);
    assert_eq!(bench.game().rule_state(), state::IN_PROCESS);
    assert!(bench.results.try_recv().is_err());
    bench
}

/// From the next tick on, player 0 has `kills` kills, all of player 1.
fn kills_from_now(bench: &mut Bench, kills: u16) -> u32 {
    let at = bench.clock() / 50 * 50 + 100;
    for client in &mut bench.clients {
        client.sim.kills_from = Some((at, kills));
    }
    at
}

/// A player with one kill less than the kills that win ends nothing; with
/// the kill that wins, the match is over the end's delay after the world
/// that shows it. Its result has no team that won and no team points: the
/// winner is read from its players' kills (`session::v026g::rewards`).
#[test]
fn a_free_for_all_ends_when_a_player_has_the_kills_that_win_and_not_one_before() {
    let mut bench = in_play();
    let kills = free_for_all().kills_to_win as u16;
    assert_eq!(kills, 30);
    // A free-for-all's world has no standing of two teams.
    let (_, standing) = bench.game().observed().expect("a trusted snapshot");
    assert_eq!(standing, None);

    kills_from_now(&mut bench, kills - 1);
    bench.run_long(20_000);
    assert!(bench.results.try_recv().is_err(), "one kill short");
    assert!(bench.clients.iter().all(|client| !client.closed));
    assert_eq!(bench.game().rule_state(), state::IN_PROCESS);

    let at = kills_from_now(&mut bench, kills);
    assert!(bench.until(12_000, |bench| {
        bench.clients.iter().all(|client| client.closed)
    }));
    let result = bench.results.try_recv().expect("a result");
    assert_eq!(result.end, MatchEnd::ModeRule);
    assert_eq!((result.map_id, result.mode), (map_id(), GameMode::FreeForAll));
    assert_eq!(result.winner, None, "no team wins a free-for-all");
    assert_eq!(result.team_points, [0, 0]);
    assert_eq!(result.trusted_by, 2);
    let ended_after = result.duration_ms - at;
    assert!((3_000..9_500).contains(&ended_after), "{ended_after}");
    assert_eq!((result.players[0].kills, result.players[0].deaths), (kills, 0));
    assert_eq!((result.players[1].kills, result.players[1].deaths), (0, kills));
    assert_eq!(
        result.players.iter().map(|player| player.team).collect::<Vec<_>>(),
        [4, 5]
    );
    assert!(result.players.iter().all(|player| player.present_at_end));
    bench.assert_no_faults();
}

/// Thirty kills of one opponent who kills nobody win the match and pay ten: repeated kills are
/// held to the same limit where each plays alone.
#[test]
fn a_free_for_all_won_on_one_passive_opponent_pays_ten_kills() {
    let mut bench = in_play();
    let at = bench.clock() / 50 * 50 + 100;
    let kills = free_for_all().kills_to_win as u16;
    for client in &mut bench.clients {
        client.sim.feed_from(at, kills);
    }
    assert!(bench.until(12_000, |bench| bench.clients.iter().all(|client| client.closed)));
    let result = bench.results.try_recv().expect("a result");
    let player = &result.players[0];
    assert_eq!((result.end, player.kills), (MatchEnd::ModeRule, kills));
    let paid = |player: &PlayerResult| player.pay_statistics.as_ref().map(|paid| paid.total(event::KILL));
    assert_eq!(paid(player), Some(10));
    assert_eq!(player.statistics.as_ref().map(|played| played.total(event::KILL)), Some(u32::from(kills)));
    bench.assert_no_faults();
}

/// What one client claims alone ends no free-for-all.
#[test]
fn the_kills_that_win_claimed_by_one_client_alone_end_nothing() {
    let mut bench = in_play();
    let at = bench.clock() / 50 * 50 + 100;
    bench.clients[0].sim.kills_from = Some((at, free_for_all().kills_to_win as u16));
    bench.run_long(12_000);
    assert!(bench.results.try_recv().is_err());
    assert!(!bench.clients[0].closed && !bench.clients[1].closed);
    bench.assert_no_faults();
}

/// Nobody reaches the kills that win: the match ends at its time limit,
/// with no team that won.
#[test]
fn a_free_for_all_nobody_wins_ends_at_its_time_limit() {
    let mut bench = in_play();
    let limit = u64::from(free_for_all().match_time) * 1_000;
    kills_from_now(&mut bench, 12);
    // The countdown's 20 s and the match's time, less what has passed.
    bench.run_long(limit + 20_000 - 5_000 - bench.ms);
    assert!(bench.results.try_recv().is_err());
    assert!(bench.clients.iter().all(|client| !client.closed));
    assert!(bench.until(30_000, |bench| {
        bench.clients.iter().all(|client| client.closed)
    }));
    let result = bench.results.try_recv().expect("a result");
    assert_eq!(result.end, MatchEnd::TimeLimit);
    assert_eq!(result.mode, GameMode::FreeForAll);
    assert_eq!(result.winner, None);
    let played = u64::from(result.played_ms.expect("play began"));
    assert!((limit..limit + 3_500).contains(&played), "{played}");
    assert_eq!((result.players[0].kills, result.players[1].deaths), (12, 12));
    bench.assert_no_faults();
}


/// A later trusted upload during the closing delay cannot change the
/// winner, counters, statistics, or trusted result tick.
#[test]
fn the_first_terminal_world_owns_the_result_during_the_closing_delay() {
    use survarium::v026g::match_msgs::snapshot::KillsDeaths;
    let mut settings = Settings::default();
    settings.timing.end_delay_ms = 30_000;
    let mut bench = Bench::new(2, map_id(), settings);
    bench.join_all();
    bench.run_long(100_000);
    let at = bench.clock() / 50 * 50 + 100;
    for client in &mut bench.clients {
        client.sim.kd_from = Some((at, vec![
            KillsDeaths { kills: 30, deaths: 29, online: true },
            KillsDeaths { kills: 29, deaths: 30, online: true },
        ]));
    }
    assert!(bench.until(10_000, |b| b.game().observed().is_some_and(|(time, _)| time >= at)));
    let terminal = bench.game().observed().unwrap().0;
    let later = bench.clock() / 50 * 50 + 100;
    for client in &mut bench.clients {
        client.sim.kd_from = Some((later, vec![
            KillsDeaths { kills: 30, deaths: 31, online: true },
            KillsDeaths { kills: 31, deaths: 30, online: true },
        ]));
    }
    bench.run_long(12_000);
    assert_eq!(bench.game().observed().unwrap().0, terminal);
    assert!(bench.results.try_recv().is_err());
    assert!(bench.until(25_000, |b| b.clients.iter().all(|c| c.closed)));
    let result = bench.results.try_recv().unwrap();
    assert_eq!(result.end, MatchEnd::ModeRule);
    assert_eq!(result.trusted_snapshot_ms, Some(terminal));
    assert_eq!((result.players[0].kills, result.players[1].kills), (30, 29));
    assert_eq!((result.players[0].deaths, result.players[1].deaths), (29, 30));
    assert!(result.players[0].score > result.players[1].score);
    bench.assert_no_faults();
}

/// A free-for-all with a twist (Racket, `docs/notes/ffa.md` "Twists") arms
/// every profile it gives the clients, its first players' and a late
/// joiner's; the lobby's profiles are as they were, and a plain one's stay
/// as the lobby gave them.
#[test]
fn a_racket_match_arms_every_profile_it_gives_late_joiners_too() {
    use survarium::v026g::twist::{Armed, Played};
    let gun = |name: &str| {
        Dictionary::shared()
            .item_named(name)
            .expect("a gun of the 0.26g dictionary")
            .dict_id
    };
    let sniper = |mut player: MatchPlayer| {
        player.profile.items[0].dict_id = gun("svd");
        player
    };
    let guns = |registry: &MatchRegistry, match_id: u32| -> Vec<u16> {
        let formed = registry.formed(match_id).expect("the match");
        let options = parse_options(formed.info.options(), Dictionary::shared())
            .expect("options a client reads");
        assert_eq!(options.players, formed.profiles, "the clients get what the server keeps");
        formed.profiles.iter().map(|profile| profile.items[0].dict_id).collect()
    };
    let registry = MatchRegistry::new("127.0.0.1", 1237);
    let mut made = setup(2, map_id());
    for player in &mut made.players {
        *player = sniper(player.clone());
    }
    let map = maps::MatchMap::of(map_id()).unwrap();
    let racket = Armed::Racket(survarium::v026g::racket::Gun::Ak12);
    made.played = Played::twisted(map, racket).expect("a free-for-all's");
    let racket = registry.create_growing(made).unwrap().match_id;
    assert_eq!(registry.formed(racket).unwrap().played.twist(), Some(Twist::Racket));
    assert_eq!(guns(&registry, racket), [gun("ak_12"); 2]);
    registry.set_admitting(
        racket,
        2,
        open_until(Instant::now() + Duration::from_secs(60)),
        LivePhase::Playing,
    );
    assert!(registry.join_running(racket, sniper(newcomer(2, 0))).is_ok());
    assert_eq!(guns(&registry, racket), [gun("ak_12"); 3]);
    // The same players in a plain free-for-all keep their rifles.
    let mut made = setup(2, map_id());
    for player in &mut made.players {
        *player = sniper(player.clone());
        player.session_id += 0x100;
    }
    let plain = registry.create(made).unwrap().match_id;
    assert_eq!(guns(&registry, plain), [gun("svd"); 2]);
}

/// A Cowboy free-for-all of the Colt alone (`docs/notes/ffa-cowboy.md`)
/// gives every place's kits the Colt Python alone, in the first slot.
#[test]
fn a_cowboy_match_gives_everyone_a_colt_python() {
    use survarium::v026g::cowboy::Variation;
    use survarium::v026g::twist::{Armed, Played};
    let registry = MatchRegistry::new("127.0.0.1", 1238);
    let mut made = setup(3, map_id());
    let map = maps::MatchMap::of(map_id()).unwrap();
    made.played =
        Played::twisted(map, Armed::Cowboy(Variation::Colt)).expect("a free-for-all's");
    let id = registry.create(made).unwrap().match_id;
    let formed = registry.formed(id).unwrap();
    let python = Dictionary::shared().item_named("magnum").unwrap().dict_id;
    for profile in &formed.profiles {
        for kit in &profile.kits {
            let (index, _) = kit.slots[7].expect("a gun in slot 7");
            assert_eq!(profile.items[usize::from(index)].dict_id, python);
            assert_eq!(kit.slots[10], None);
        }
    }
}

/// A Pistols free-for-all (`docs/notes/ffa-pistols.md`) gives every place,
/// a late joiner's too, the same two kits, a pistol each in the first slot
/// and nothing in the second, and leaves the third kit not loaded: the
/// profiles the clients read are the ones the server keeps.
#[test]
fn a_pistols_match_gives_everyone_the_same_two_pistol_kits() {
    use survarium::v026g::loadouts::category;
    use survarium::v026g::match_msgs::static_info::{KIT_NOT_LOADED, KIT_USABLE};
    use survarium::v026g::pistols::{Band, Pair};
    use survarium::v026g::twist::{Armed, Played};
    use survarium::v026g::match_msgs::static_info::MatchKit;
    // Every place with three kits, as an account has.
    let three = |mut player: MatchPlayer| {
        while player.profile.kits.len() < 3 {
            let id = player.profile.kits.len() as u32 + 1;
            player.profile.kits.push(MatchKit::empty(id, ""));
        }
        player
    };
    let registry = MatchRegistry::new("127.0.0.1", 1239);
    let mut made = setup(2, map_id());
    for player in &mut made.players {
        *player = three(player.clone());
    }
    let map = maps::MatchMap::of(map_id()).unwrap();
    let mut roll = 0;
    let pair = Pair::deal(Band::Low, &mut |n| {
        roll += 1;
        roll % n
    });
    made.played = Played::twisted(map, Armed::Pistols(pair)).expect("a free-for-all's");
    let id = registry.create_growing(made).unwrap().match_id;
    assert_eq!(registry.formed(id).unwrap().played.twist(), Some(Twist::Pistols));
    registry.set_admitting(id, 2, open_until(Instant::now() + Duration::from_secs(60)), LivePhase::Playing);
    assert!(registry.join_running(id, three(newcomer(2, 0))).is_ok());
    let formed = registry.formed(id).unwrap();
    let options = parse_options(formed.info.options(), Dictionary::shared()).expect("options a client reads");
    assert_eq!(options.players, formed.profiles, "the clients get what the server keeps");
    assert_eq!(formed.profiles.len(), 3);
    let dictionary = Dictionary::shared();
    let kits = |profile: &survarium::v026g::match_msgs::static_info::MatchProfile| -> Vec<(u8, Option<u16>)> {
        profile
            .kits
            .iter()
            .map(|kit| (kit.state, kit.slots[7].map(|(index, _)| profile.items[usize::from(index)].dict_id)))
            .collect()
    };
    let first = kits(&formed.profiles[0]);
    for profile in &formed.profiles {
        assert_eq!(kits(profile), first, "everyone's the same");
        for (kit, &(state, gun)) in profile.kits.iter().zip(&first) {
            match gun {
                Some(gun) => {
                    assert_eq!(state, KIT_USABLE);
                    assert_eq!(dictionary.item(gun).unwrap().category, category::PISTOLS);
                    assert_eq!(kit.slots[10], None);
                }
                None => assert_eq!(state, KIT_NOT_LOADED),
            }
        }
    }
    let states: Vec<u8> = first.iter().map(|&(state, _)| state).collect();
    assert_eq!(states, [KIT_USABLE, KIT_USABLE, KIT_NOT_LOADED]);
    assert_ne!(first[0].1, first[1].1, "two different pistols");
}
