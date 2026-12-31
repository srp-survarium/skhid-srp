use super::*;
use session::matchmaking_policy::{BotFill, TeamFill};
use session::v026g::match_kind::{BotsFrom, MatchKind};

pub(super) fn with_maps() -> World {
    let mut world = World::with_settings(Settings::local("127.0.0.1:0"));
    world.core.settings.pvb.enabled = true;
    world.core.settings.pvb.bot_maps = world
        .core
        .room_entries()
        .iter()
        .filter(|entry| crate::v026g::pvb::MAPS.contains(&entry.map_id) && of_two_teams(entry.map_id))
        .map(|entry| entry.map_id)
        .take(4)
        .collect();
    assert_eq!(world.core.settings.pvb.bot_maps_ready(&[BotsFrom::Standing]).len(), 4);
    world
}

/// Run alone because game data is initialized once per process.
#[test]
#[ignore = "requires SRP_GAME_DATA with Free for All's sizes, all eight FFA variants and the v0.11 and v0.21 bot maps in all three weathers"]
fn release_data_has_four_complete_ballots() {
    use crate::v026g::pvb;

    survarium::v026g::game_data::init().unwrap();
    let mut world = World::with_settings(Settings::local("127.0.0.1:0"));
    let projects = session::v026g::pvb::bot_projects();
    // Free for All's fourteen among them, which its versions share, and Artifact Hunt's eight.
    assert_eq!(projects.len(), 74);
    let dir = std::env::temp_dir().join(format!("srp-bot-ballots-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for project in projects {
        std::fs::write(dir.join(mapdata::format::file_name(project)), b"").unwrap();
    }
    let all = pvb::bot_maps(pvb::offered_maps(), &dir);
    // 221 of two teams, 8 of them Artifact Hunt's; 30 free-for-alls, and as many maps of Catch the Battery and of Arms Race
    // but Close Combat's.
    assert_eq!(all.len(), 221 + 30 + 2 * 29);
    assert_eq!(all, pvb::MAPS.as_slice());
    // Vostok has independent weather files. Chemical Plant shares day across
    // the three weathers. Both variants use the Batteries file in each.
    for (level, weather, mode, lost) in [
        (33, maps::weather::RAIN, maps::GameMode::Batteries, 3),
        (12, maps::weather::DAY, maps::GameMode::Batteries, 9),
        (12, maps::weather::DAY, maps::GameMode::TeamDeathmatch, 3),
        // London 0.32 has a separate rain layout. Its day also serves Blackout and Faction Wars.
        (9, maps::weather::DAY, maps::GameMode::Batteries, 4),
        (9, maps::weather::RAIN, maps::GameMode::Batteries, 1),
        (9, maps::weather::DAY, maps::GameMode::Research, 1),
        (32, maps::weather::DAY, maps::GameMode::TimedBatteries, 3),
        // The v0.21 ports share the originals' Team Deathmatch files, and have their own for Batteries.
        (2, maps::weather::DAY, maps::GameMode::Batteries, 9),
        (25, maps::weather::DAY, maps::GameMode::Batteries, 9),
        (4, maps::weather::DAY, maps::GameMode::TeamDeathmatch, 6),
        // Artifact Hunt has its own on each level, for its day alone.
        (2, maps::weather::DAY, maps::GameMode::ArtefactHunt, 1),
    ] {
        let source = maps::find(level, weather, mode).unwrap().project;
        let file = dir.join(mapdata::format::file_name(source));
        std::fs::remove_file(&file).unwrap();
        let remaining = pvb::bot_maps(pvb::offered_maps(), &dir);
        assert_eq!(remaining.len(), all.len() - lost);
        for map in pvb::offered_maps() {
            assert_eq!(remaining.contains(&map.id), pvb::bot_project(map) != source);
        }
        std::fs::write(file, b"").unwrap();
    }
    std::fs::remove_dir_all(&dir).unwrap();
    world.core.settings.pvb.bot_maps = all;
    let entries = world.core.room_entries();
    for level in [12, 33, 25, 31, 9, 32] {
        let choices: Vec<_> = pvb::offered_maps().filter(|map| map.level == level).collect();
        assert_eq!(choices.len(), if level == 32 { 9 } else { 12 });
        for map in choices {
            let weather = match (level, map.weather) {
                (33, _) | (9, maps::weather::RAIN) => map.weather,
                _ => maps::weather::DAY,
            };
            let of_level = match (level, map.mode) {
                (25, maps::GameMode::TeamDeathmatch) => 2,
                (31, maps::GameMode::TeamDeathmatch) => 4,
                _ => level,
            };
            let source = maps::find(of_level, weather, map.mode).unwrap();
            assert_eq!(pvb::bot_project(map), source.project);
            assert!(entries.iter().any(|entry| entry.map_id == map.id && entry.bots));
        }
    }
    // A room's pool has no map of Catch the Battery's or Arms Race's own: a free-for-all's card draws them.
    let drawn = |map: &&maps::MapMode| matches!(map.mode, maps::GameMode::CatchTheBattery | maps::GameMode::ArmsRace);
    assert_eq!(entries.iter().filter(|entry| entry.bots).count(), pvb::offered_maps().filter(|map| !drawn(map)).count());
    world.advance(Duration::from_secs(2));
    let rooms = &world.core.rooms;
    assert_eq!(rooms.len(), 4);
    let ffa = rooms.standing().unwrap();
    assert_eq!(ffa.cards.len(), 8, "{:?}", ffa.cards);
    assert!(!ffa.is_public());
    assert_level_ballots(rooms);
}

fn assert_level_ballots(rooms: &session::v026g::rooms::Rooms) {
    for cap in [6, 10, 15] {
        let room = rooms.level_room(cap).unwrap();
        assert_eq!(room.cards.len(), 8);
        for (index, &card) in room.cards.iter().enumerate() {
            assert_eq!(card.bots(), index < 4);
        }
        // The bot row's four cards show four of the bots' modes, each once (the draw takes a mode no card shows).
        let mut modes: Vec<_> = room.cards.iter().filter(|card| card.bots()).map(|card| card.played.mode()).collect();
        let mut bots = room.cards.iter().filter(|card| card.bots());
        assert!(bots.all(|card| session::v026g::pvb::plays(&card.played, BotsFrom::Standing)), "level {cap}: {modes:?}");
        modes.sort_by_key(|mode| mode.lobby_number());
        modes.dedup();
        assert_eq!(modes.len(), 4, "level {cap} bot row: four modes");
    }
}

#[test]
fn three_permanent_levels_and_ffa_but_play_only_fills_level_rooms() {
    let mut world = with_maps();
    let alice = world.connect("Alice");
    let bob = world.connect("Bob");
    let carol = world.connect("Carol");
    world.advance(Duration::from_secs(2));
    let list = rows(&mut world, alice, ROOMS_LIST, 32);
    let names: Vec<_> = list[1..]
        .iter()
        .map(|row| row.split(';').nth(9).unwrap())
        .collect();
    assert_eq!(names, ["Level 3", "Level 2", "Level 1", "FFA-only"]);
    let ffa = world.core.rooms.standing().unwrap();
    // The test data can omit the two standalone FFA variants.
    assert!((6..=8).contains(&ffa.cards.len()));
    assert!(!ffa.is_public());
    let ffa = ffa.key;
    rows(&mut world, bob, ROOM_JOIN_BASE + ffa, 1);
    let low = world.core.rooms.level_room(6).unwrap().key;
    assert_eq!(play_into_room(&mut world, alice), low.to_string());
    rows(&mut world, alice, ROOM_LEAVE, 1);
    let high = world.core.rooms.level_room(15).unwrap().key;
    rows(&mut world, carol, ROOM_JOIN_BASE + high, 1);
    assert_eq!(play_into_room(&mut world, alice), high.to_string());
    for player in [alice, bob, carol] {
        rows(&mut world, player, ROOM_LEAVE, 1);
    }
    world.advance(QUICK_START * 2);
    assert_eq!(world.core.rooms.len(), 4);
    assert_eq!(world.core.rooms.level_room(15).unwrap().key, high);
    assert!(world.core.rooms.all().all(|room| room.members.is_empty()));
    assert!(world.host.made.locked().is_empty());
}

#[test]
fn four_ready_bot_maps_then_four_human_maps_and_the_eighth_can_win() {
    let mut world = with_maps();
    // Even a configuration that lists every map there is cannot add non-bot maps.
    world.core.settings.pvb.bot_maps = maps::all().iter().map(|map| map.id).collect();
    let ready = world.core.settings.pvb.bot_maps_ready(&[BotsFrom::Standing]);
    assert!(ready.len() > PUBLIC_CARDS);
    assert!(ready.len() < world.core.settings.pvb.bot_maps.len());
    // A built map that the lobby does not list would have a blank card.
    let hidden = ready[0];
    world.core.settings.maps.retain(|id| *id != hidden);
    world
        .core
        .settings
        .rooms
        .extra_maps
        .retain(|id| *id != hidden);
    let alice = world.connect("Alice");
    world.advance(Duration::from_secs(2));
    let key = world.core.rooms.level_room(15).unwrap().key;
    let vote = rows(&mut world, alice, ROOM_JOIN_BASE + key, 1);
    let offered = cards(&vote);
    assert_eq!(offered.len(), 8);
    assert!(offered[..4].iter().all(|id| ready.contains(id)));
    for row in offered.chunks(4) {
        assert!(row.iter().enumerate().all(|(i, id)| !row[..i].contains(id)));
    }
    let room = world.core.rooms.get(key).unwrap();
    assert!(!room.pool.contains(&hidden) && !room.bot_pool.contains(&hidden));
    assert!(room.cards[..4].iter().all(|card| session::v026g::pvb::plays(&card.played, BotsFrom::Standing)));
    let voted = rows(&mut world, alice, ROOM_VOTE_BASE + 7, 1);
    let winner = offered[7];
    assert!(
        voted
            .iter()
            .any(|row| row.starts_with(&format!("C;7;{winner};1;1;")))
    );
    world.advance(QUICK_START);
    assert!(matches!(
        world.core.rooms.get(key).unwrap().stage,
        Stage::Waiting
    ));
    assert!(world.host.made.locked().is_empty());
    let bob = world.connect("Bob");
    assert_eq!(play_into_room(&mut world, bob), key.to_string());
    room_match_starts(&mut world, &[alice, bob], QUICK_START);
    {
        let made = world.host.made.locked();
        let match_ = &made[0].1;
        assert_eq!(match_.played.map().id, winner);
        assert_eq!(match_.room_minimum, Some(2));
        assert_eq!(match_.kind, MatchKind::Normal);
        assert!(match_.players.iter().all(|p| !p.driven));
    }
    let next = cards(&state(&mut world, alice));
    assert_eq!(next.len(), 8);
    assert!(next[..4].iter().all(|id| ready.contains(id)));
}

/// The owner's of 2026-12-13: "Let the day maps be both: a day map can appear in either row. On
/// a PvP card it's played humans-only, as before #3835; on a BOTS card, with bots. The vote picks
/// which." A pool of the four bot maps alone deals them on both rows.
#[test]
fn a_day_map_is_on_both_rows_and_the_card_voted_decides_bots_and_pay() {
    for (vote, kind, driven) in [
        (4, MatchKind::Normal, 0),
        (0, MatchKind::WithBots(BotsFrom::Standing), 14),
    ] {
        let mut world = with_maps();
        world.core.settings.maps = world.core.settings.pvb.bot_maps.clone();
        world.core.settings.rooms.extra_maps.clear();
        let alice = world.connect("Alice");
        let bob = world.connect("Bob");
        world.advance(Duration::from_secs(2));
        let key = world.core.rooms.level_room(15).unwrap().key;
        let room = world.core.rooms.get(key).unwrap();
        assert_eq!(room.cards.len(), 8);
        let (bots, pvp) = room.cards.split_at(4);
        assert!(bots.iter().all(|card| card.bots()) && pvp.iter().all(|card| !card.bots()));
        assert!(
            room.cards
                .iter()
                .all(|card| crate::v026g::pvb::MAPS.contains(&card.played.map().id))
        );
        let map = room.cards[vote].played.map().id;
        for player in [alice, bob] {
            rows(&mut world, player, ROOM_JOIN_BASE + key, 1);
            rows(&mut world, player, ROOM_VOTE_BASE + vote as u32, 1);
        }
        room_match_starts(&mut world, &[alice, bob], QUICK_START);
        assert_eq!(world.core.rooms.get(key).unwrap().playing_bots(), driven > 0);
        let made = world.host.made.locked();
        let setup = &made[0].1;
        assert_eq!(setup.played.map().id, map);
        assert_eq!(setup.kind, kind);
        assert_eq!(setup.players.iter().filter(|p| p.driven).count(), driven);
    }
}

#[test]
fn a_blackout_bot_vote_starts_the_selected_weather_solo() {
    bot_vote_starts_solo(maps::GameMode::Blackout);
}

#[test]
fn a_faction_wars_bot_vote_starts_the_selected_weather_solo() {
    bot_vote_starts_solo(maps::GameMode::FactionWars);
}

fn bot_vote_starts_solo(mode: maps::GameMode) {
    let mut world = with_maps();
    // The battery and Team Deathmatch modes only (no timed batteries or Research): the bot row's four cards are then
    // one a mode, the variant's among them.
    world.core.settings.pvb.bot_maps = crate::v026g::pvb::offered_maps()
        .filter(|map| map.weather == maps::weather::EVENING)
        .filter(|map| !matches!(map.mode, maps::GameMode::TimedBatteries | maps::GameMode::Research))
        .filter(|map| of_two_teams(map.id))
        .map(|map| map.id)
        .collect();
    let alice = world.connect("Alice");
    world.advance(Duration::from_secs(2));
    assert_level_ballots(&world.core.rooms);
    let room = world.core.rooms.level_room(6).unwrap();
    let key = room.key;
    let vote = room
        .cards
        .iter()
        .position(|card| card.bots() && card.played.mode() == mode)
        .unwrap();
    let selected = room.cards[vote].played;
    assert_eq!(selected.map().weather, maps::weather::EVENING);
    let joined = rows(&mut world, alice, ROOM_JOIN_BASE + key, 1);
    let mut expected = format!("C;{vote};{};0;0;{}", selected.map().id, selected.lobby_number());
    if mode == maps::GameMode::FactionWars {
        let [left, right] = selected.matchup().unwrap().factions();
        expected.push_str(&format!(";{left};{right}"));
    }
    assert!(joined.contains(&expected));
    rows(&mut world, alice, ROOM_VOTE_BASE + vote as u32, 1);
    room_match_starts(&mut world, &[alice], LONE_START);
    let made = world.host.made.locked();
    let setup = &made[0].1;
    assert_eq!(setup.played, selected);
    assert_eq!(setup.kind, MatchKind::WithBots(BotsFrom::Standing));
    assert_eq!(setup.players.iter().filter(|p| p.driven).count(), 15);
}

#[test]
fn level_six_bot_vote_equips_every_kit_for_the_room() {
    use survarium::v026g::item_params::item_params;
    use survarium::v026g::loadouts::{BotRole, BotTier, bot_of};

    for gear in [3, 6] {
        let mut world = with_maps();
        let alice = world.connect("Alice");
        with_gear(&mut world, alice, gear);
        world.advance(Duration::from_secs(2));
        let key = world.core.rooms.level_room(6).unwrap().key;
        rows(&mut world, alice, ROOM_JOIN_BASE + key, 1);
        rows(&mut world, alice, ROOM_VOTE_BASE, 1);
        room_match_starts(&mut world, &[alice], LONE_START);
        let made = world.host.made.locked();
        let mut roles = Vec::new();
        for bot in made[0].1.players.iter().filter(|player| player.driven) {
            let profile = &bot.profile;
            let (tier, role) = bot_of(profile).expect("a bot the match server recognises");
            assert_eq!(tier, BotTier::Six);
            roles.push(role);
            // The seven clothing slots, in 0.21d dictionary order by slot.
            let hunter = [86, 102, 83, 87, 84, 40, 85];
            let army = [60, 43, 58, 49, 59, 41, 62];
            let (expected, outfit) = match role {
                BotRole::Flanker => ("kiparis", hunter),
                BotRole::Rusher => ("akmn", army),
                BotRole::Support => ("ak_74u", army),
                BotRole::Camper => ("sks", hunter),
            };
            assert_eq!(profile.kits.len(), 3);
            let (index, _) = profile.kits[0].slots[7].unwrap();
            let weapon = profile.items[usize::from(index)].dict_id;
            assert_eq!(Dictionary::shared().item(weapon).unwrap().name, expected);
            for kit in &profile.kits {
                let worn = std::array::from_fn(|slot| {
                    let (index, _) = kit.slots[slot].unwrap();
                    profile.items[usize::from(index)].dict_id
                });
                assert_eq!(worn, outfit, "{role}");
                let levels = kit.slots.iter().flatten().map(|&(i, _)| {
                    item_params(profile.items[usize::from(i)].dict_id).unwrap().match_making_level
                });
                assert_eq!(levels.max(), Some(6), "{role}");
            }
        }
        assert_eq!(roles.len(), 15);
        assert!(BotRole::ALL.iter().all(|role| roles.contains(role)));
    }
}

#[test]
fn play_counts_people_and_stops_a_human_vote_when_the_opponent_leaves() {
    let mut world = with_maps();
    world.advance(Duration::from_secs(2));
    let low = world.core.rooms.level_room(6).unwrap().key;
    let high = world.core.rooms.level_room(15).unwrap().key;
    let alice = world.connect("Alice");
    let bob = world.connect("Bob");
    let carol = world.connect("Carol");
    let dave = world.connect("Dave");
    rows(&mut world, alice, ROOM_JOIN_BASE + low, 1);
    rows(&mut world, alice, ROOM_VOTE_BASE, 1);
    rows(&mut world, bob, ROOM_JOIN_BASE + high, 1);
    rows(&mut world, carol, ROOM_JOIN_BASE + high, 1);
    rows(&mut world, bob, ROOM_VOTE_BASE + 5, 1);
    world.advance(Duration::from_secs(3));
    // Two humans beat one human and his bots, even with a higher cap.
    assert_eq!(play_into_room(&mut world, dave), high.to_string());
    assert!(matches!(
        world.core.rooms.get(high).unwrap().stage,
        Stage::Vote { .. }
    ));
    rows(&mut world, carol, ROOM_LEAVE, 1);
    rows(&mut world, dave, ROOM_LEAVE, 1);
    world.advance(Duration::from_secs(2));
    let room = world.core.rooms.get(high).unwrap();
    assert!(matches!(room.stage, Stage::Waiting));
    assert_eq!(room.tally()[5], 1);
}

#[test]
fn overflow_has_the_same_split_and_disappears_when_empty() {
    let mut world = with_maps();
    world.advance(Duration::from_secs(2));
    let high = world.core.rooms.level_room(15).unwrap().key;
    for n in 0..16 {
        let member = world.connect(&format!("Member{n}"));
        rows(&mut world, member, ROOM_JOIN_BASE + high, 1);
    }
    let waiting: Vec<_> = (0..3)
        .map(|n| {
            let player = world.connect(&format!("Waiting{n}"));
            with_gear(&mut world, player, 15);
            rows(&mut world, player, ROOM_PLAY, 1);
            player
        })
        .collect();
    world.advance(Duration::from_secs(2));
    let overflow = world.core.rooms.of(world.ids[waiting[0]].0).unwrap();
    assert_eq!(overflow.members.len(), 3);
    assert!(!overflow.stays());
    assert_eq!(overflow.cards.len(), 8);
    for (index, &card) in overflow.cards.iter().enumerate() {
        assert_eq!(card.bots(), index < 4);
    }
    for player in waiting {
        rows(&mut world, player, ROOM_LEAVE, 1);
    }
    assert_eq!(world.core.rooms.len(), 4);
}

#[test]
fn a_short_bot_pool_does_not_move_pvp_into_the_bot_row() {
    let mut world = with_maps();
    world.core.settings.pvb.bot_maps.truncate(2);
    let alice = world.connect("Alice");
    let vote = rows(&mut world, alice, ROOM_PLAY, 1);
    assert_eq!(&header(&vote)[17..], ["0", "2"]);
    let offered = cards(&vote);
    assert_eq!(offered.len(), 6);
    let bot_maps = &world.core.settings.pvb.bot_maps;
    assert!(offered[..2].iter().all(|id| bot_maps.contains(id)));
}

#[test]
fn no_bot_room_without_enabled_and_ready_maps() {
    let mut world = with_maps();
    world.core.settings.pvb.enabled = false;
    world.advance(Duration::from_secs(2));
    assert!(world.core.rooms.level_room(15).is_none());
    world.core.settings.pvb.enabled = true;
    world.core.settings.pvb.bot_maps.clear();
    world.advance(Duration::from_secs(2));
    assert!(world.core.rooms.level_room(15).is_none());
    assert!(world.core.rooms.standing().is_some());
}

#[test]
fn a_squad_can_start_together_against_bots() {
    let mut world = with_maps();
    let alice = world.connect("Alice");
    let bob = world.connect("Bob");
    form_squad(&mut world, alice, bob);
    world.advance(Duration::from_secs(2));
    let key = world.core.rooms.level_room(15).unwrap().key;
    rows(&mut world, alice, ROOM_JOIN_BASE + key, 1);
    rows(&mut world, alice, ROOM_VOTE_BASE + 4, 1);
    world.advance(QUICK_START);
    assert!(matches!(
        world.core.rooms.get(key).unwrap().stage,
        Stage::Waiting
    ));
    rows(&mut world, bob, ROOM_VOTE_BASE, 1);
    world.advance(Duration::from_secs(2));
    assert!(matches!(
        world.core.rooms.get(key).unwrap().stage,
        Stage::Waiting
    ));
    rows(&mut world, alice, ROOM_VOTE_BASE, 1);
    room_match_starts(&mut world, &[alice, bob], LONE_START);
    let made = world.host.made.locked();
    let players = &made[0].1.players;
    assert_eq!(players.len(), 16);
    assert_eq!(players.iter().filter(|p| p.driven).count(), 14);
    assert_eq!(players[0].profile.team, players[1].profile.team);
}

/// A public bot round starts at the size of a room with bots (`pvb/default_size`), whoever is in it, and stays it.
#[test]
fn every_round_starts_with_the_bots_needed_for_eight_a_side() {
    let size = usize::from(survarium::v026g::lobby::rooms::rules().pvb.default_size);
    assert_eq!(size, 8);
    for count in [1, 3, 9, 15, 16] {
        let mut world = with_maps();
        world.advance(Duration::from_secs(2));
        let key = world.core.rooms.level_room(15).unwrap().key;
        let players: Vec<_> = (0..count)
            .map(|i| {
                let member = world.connect(&format!("Player{i}"));
                rows(&mut world, member, ROOM_JOIN_BASE + key, 1);
                member
            })
            .collect();
        rows(&mut world, players[0], ROOM_VOTE_BASE, 1);
        room_match_starts(&mut world, &players, if count == 1 { LONE_START } else { QUICK_START });
        let made = world.host.made.locked();
        let setup = &made[0].1;
        assert_eq!(setup.bots.map(|bots| bots.fill), Some(BotFill::Teams(TeamFill { a_side: size })));
        assert_eq!(setup.players.iter().filter(|p| p.driven).count(), 2 * size - count);
        for side in [0, 1] {
            assert_eq!(setup.players.iter().filter(|p| p.profile.team == side).count(), size, "{count} members, side {side}");
        }
    }
}

/// Alone against 15 bots; four newcomers take a bot's place each, which gives the last of the match's 20 places, and the
/// next one queues for the next map.
#[test]
fn solo_start_four_replacements_then_queue_for_next_map() {
    let mut world = with_maps();
    let alice = world.connect("Alice");
    world.advance(Duration::from_secs(2));
    let key = world.core.rooms.level_room(15).unwrap().key;
    rows(&mut world, alice, ROOM_JOIN_BASE + key, 1);
    world.advance(QUICK_START);
    assert!(matches!(
        world.core.rooms.get(key).unwrap().stage,
        Stage::Waiting
    ));
    rows(&mut world, alice, ROOM_VOTE_BASE, 1);
    world.advance(Duration::from_secs(1));
    // Alone on a bot card: 5 s, as the movie is told (the owner's of 2026-12-14).
    let counting = header(&state(&mut world, alice));
    assert_eq!(counting[PHASE], "3", "the vote: {counting:?}");
    assert!(counting[SECS].parse::<u64>().unwrap() <= LONE_COUNTDOWN.as_secs(), "{counting:?}");
    rows(&mut world, alice, ROOM_VOTE_BASE + 4, 1);
    world.advance(QUICK_START);
    assert!(matches!(
        world.core.rooms.get(key).unwrap().stage,
        Stage::Waiting
    ));
    assert_eq!(world.core.rooms.get(key).unwrap().tally()[4], 1);
    rows(&mut world, alice, ROOM_VOTE_BASE, 1);
    let vote = state(&mut world, alice);
    assert_eq!(&header(&vote)[17..], ["15", "4"]);
    let room = world.core.rooms.get(key).unwrap();
    assert_eq!(room.cards.len(), 8);
    assert!(
        room.cards[..4]
            .iter()
            .all(|c| world.core.settings.pvb.bot_maps.contains(&c.played.map().id))
    );
    let ticket = room_match_starts(&mut world, &[alice], LONE_START);
    let room = world.core.rooms.get(key).unwrap();
    let Stage::InMatch {
        roster, match_id, ..
    } = room.stage
    else {
        panic!()
    };
    assert_eq!(roster, 16);
    // Listed as its one human and the 15 bots beside her, with the 4 places a join takes (the owner's
    // of 2026-12-14: players, bots apart, free places).
    let list = rows(&mut world, alice, ROOMS_LIST, 32);
    let row: Vec<&str> = list.iter().find(|row| row.contains(";Level 3;")).unwrap().split(';').collect();
    assert_eq!((row[4], row[10], row[11], row[13]), ("1", "15", "4", "4"), "{row:?}");
    {
        let made = world.host.made.locked();
        let setup = &made[0].1;
        assert_eq!(setup.kind, MatchKind::WithBots(BotsFrom::Standing));
        assert_eq!(setup.room_minimum, Some(1));
        assert_eq!(setup.players.iter().filter(|p| p.driven).count(), 15);
        assert_eq!(
            setup.players.iter().filter(|p| p.profile.team == 0).count(),
            8
        );
    }
    let mut present = (1_u32 << 16) - 1;
    let mut humans = [1_usize, 0];
    for (place, name) in (16..20).zip(["Bob", "Carol", "Dave", "Erin"]) {
        world.host.admitting.locked().insert(ticket);
        world.host.live.locked().insert(
            ticket,
            LiveView {
                present,
                points: None,
                kills: [0, 0],
                played: Some(Duration::from_secs(60)),
                time_left: Some(Duration::from_secs(600)),
            },
        );
        let member = world.connect(name);
        rows(&mut world, member, ROOM_JOIN_BASE + key, 1);
        world.take(member);
        world.advance(Duration::from_secs(17));
        let sent = sent_to_match(&world.take(member));
        assert_eq!(sent.map(|s| s.0), Some(ticket), "joining place {place}");
        // A match against bots is no map played, late as at its start.
        assert!(world.account(member).map_plays.is_empty(), "{name}");
        let running = &world.core.matches[&match_id];
        assert_eq!(running.seats.len(), place + 1);
        let (session, team) = running.seats[place];
        assert_eq!(
            world.core.store.matchmaking().seat(session),
            Some((match_id, place))
        );
        humans[usize::from(team)] += 1;
        assert!(humans[0].abs_diff(humans[1]) <= 1);
        let bot = running
            .server_bots
            .iter()
            .copied()
            .find(|&i| present >> i & 1 != 0 && running.seats[i].1 == team)
            .unwrap();
        present &= !(1 << bot);
        present |= 1 << place;
    }
    assert_eq!(world.core.rooms.get(key).unwrap().free_places(), 0);
    let waiting = world.connect("Luke");
    world.host.live.locked().get_mut(&ticket).unwrap().present = present;
    let list = rows(&mut world, waiting, ROOMS_LIST, 32);
    assert!(
        list.iter().any(|row| row.ends_with(";Level 3;11;0;;0")),
        "{list:?}"
    );
    rows(&mut world, waiting, ROOM_JOIN_BASE + key, 1);
    assert_eq!(
        world.core.rooms.queue_place(world.ids[waiting].0),
        Some((key, 1))
    );
    world.end_match(ticket, 0);
    world.advance(Duration::from_secs(2));
    let room = world.core.rooms.level_room(15).unwrap();
    assert_eq!(room.key, key);
    assert!(room.members.contains(&world.ids[waiting].0));
    assert!(matches!(room.stage, Stage::Vote { .. }));
}

/// Play that would take an empty room offers instead a room with players only as a switch of gear
/// its popup can take: never a full room of its own cap with no higher preset (a popup to change
/// gear that cannot queue); a room whose cap the gear is over, yes.
#[test]
fn play_offers_instead_of_an_empty_room_only_a_switch_its_popup_can_take() {
    use survarium::v026g::lobby::rooms::ROOM_OFFER_BASE;
    let mut world = with_maps();
    world.advance(Duration::from_secs(2));
    let ten = world.core.rooms.level_room(10).unwrap().key;
    let members: Vec<_> = (0..16)
        .map(|n| {
            let member = world.connect(&format!("Member{n}"));
            rows(&mut world, member, ROOM_JOIN_BASE + ten, 1);
            member
        })
        .collect();
    assert!(world.core.rooms.get(ten).unwrap().is_full());
    let erin = world.connect("Erin");
    with_gear(&mut world, erin, 10);
    let offer = rows(&mut world, erin, ROOM_OFFER_BASE, 1);
    assert!(!offer[0].starts_with(&format!("S1;O;{ten};")), "{offer:?}");
    for &member in &members[2..] {
        rows(&mut world, member, ROOM_LEAVE, 1);
    }
    let frank = world.connect("Frank");
    with_gear(&mut world, frank, 15);
    let offer = rows(&mut world, frank, ROOM_OFFER_BASE, 1);
    assert!(offer[0].starts_with(&format!("S1;O;{ten};")) && offer[0].ends_with(";2;2"), "{offer:?}");
}

/// The PvB cooldown does not prevent members from playing the next bot round.
#[test]
fn the_pvb_cooldown_does_not_skip_a_rooms_next_bot_round() {
    let mut world = with_maps();
    let alice = world.connect("Alice");
    let bob = world.connect("Bob");
    let alice_id = world.ids[alice].0;
    world.inbox.idle_removed(0x42, alice_id, "Alice", true);
    world.settle();
    world.advance(Duration::from_secs(2));
    let key = world.core.rooms.level_room(15).unwrap().key;
    for player in [alice, bob] {
        rows(&mut world, player, ROOM_JOIN_BASE + key, 1);
        rows(&mut world, player, ROOM_VOTE_BASE, 1);
    }
    room_match_starts(&mut world, &[alice, bob], QUICK_START);
    assert!(world.core.pvb_cooldown_remaining(alice_id, world.now).is_some());
    let made = world.host.made.locked();
    let setup = &made[0].1;
    assert_eq!(setup.kind, MatchKind::WithBots(BotsFrom::Standing));
    assert!(setup.players.iter().any(|p| p.account_id == alice_id));
}

/// Reproduce both paths in #4222. The match server frees the old place
/// when it removes Bob. Alice keeps the same room and match alive.
fn after_bot_round_kick() -> (World, usize, u32, u32) {
    let mut world = with_maps();
    let alice = world.connect("Alice");
    let bob = world.connect("Bob");
    world.advance(Duration::from_secs(2));
    let key = world.core.rooms.level_room(15).unwrap().key;
    for player in [alice, bob] {
        rows(&mut world, player, ROOM_JOIN_BASE + key, 1);
        rows(&mut world, player, ROOM_VOTE_BASE, 1);
    }
    let ticket = room_match_starts(&mut world, &[alice, bob], QUICK_START);
    let (account, session) = world.ids[bob];
    let (id, place) = world.store.matchmaking().seat(session).unwrap();
    assert_eq!(world.store.leave_match(account), Some(id));
    world.inbox.idle_removed(ticket, account, "Bob", true);
    world.ask(bob, request::leave(1, true));
    world.advance(Duration::from_secs(1));
    assert_eq!(world.core.rooms.key_of(account), None);
    assert!(world.core.pvb_cooldown_remaining(account, world.now).is_some());
    world.host.live.locked().insert(
        ticket,
        LiveView {
            present: ((1_u32 << 16) - 1) & !(1 << place),
            points: None,
            kills: [0, 0],
            played: Some(Duration::from_secs(60)),
            time_left: Some(Duration::from_secs(600)),
        },
    );
    world.host.admitting.locked().insert(ticket);
    (world, bob, key, ticket)
}

#[test]
fn joining_the_same_room_after_an_afk_kick_allows_join_match() {
    let (mut world, bob, key, ticket) = after_bot_round_kick();
    let joined = header(&rows(&mut world, bob, ROOM_JOIN_BASE + key, 1));
    assert_eq!(joined[1], "R", "{joined:?}");
    assert_eq!(joined[KEY], key.to_string());
    assert_eq!(joined[CODE], "0");
    world.take(bob);
    world.ask(bob, request::ranking(ROOM_JOIN_MATCH, 1));
    assert_eq!(sent_to_match(&world.take(bob)).map(|s| s.0), Some(ticket));
}

#[test]
fn play_after_an_afk_kick_enters_the_same_round_after_the_countdown() {
    let (mut world, bob, key, ticket) = after_bot_round_kick();
    assert_eq!(play_into_room(&mut world, bob), key.to_string());
    world.take(bob);
    world.advance(Duration::from_secs(17));
    assert_eq!(sent_to_match(&world.take(bob)).map(|s| s.0), Some(ticket));
}
