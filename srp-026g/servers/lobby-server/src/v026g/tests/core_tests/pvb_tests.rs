//! "Player vs Bots" (`pvb`): the status and the choice the changed lobby
//! movie asks for (the `B1`/`B2` rows), the Play that makes the match at
//! once with one player against the server's bots, and what the rule
//! refuses, each with its code.

use session::v026g::account::{KitSlot, QuestInstance};
use session::v026g::{matchmaking, quests};
use survarium::v026g::item_params::item_params;
use survarium::v026g::loadouts::{BotRole, BotTier, RusherKit, RusherKits, bot_of};
use survarium::v026g::lobby::rooms::{ROOMS_FIRST, RoomSize};
use survarium::v026g::lobby::{PVB_CHOOSE_LAST, PVB_STATUS_START, PvbChoice};
use survarium::v026g::maps::MapId;
use survarium::v026g::match_msgs::late_join::FIRST_REVISION;
use survarium::v026g::quests::Quests;
use survarium::v026g::twist::{Armed, Played};

use super::*;
use crate::v026g::{HeldPlace, LiveView};
use crate::v026g::pvb::{self, Config, MAPS, PLAY_REFUSED};

/// A lobby with the mode on, at most `max_matches` matches against bots.
pub(super) fn world_with(max_matches: usize) -> World {
    let mut settings = Settings::local("127.0.0.1:0");
    settings.pvb = Config {
        enabled: true,
        max_matches,
        ..Config::default()
    };
    World::with_settings(settings)
}

/// An ammo of `level` (`match_making_level`): in the Mosin's second ammo
/// slot of the first kit it makes the account's equipment level that.
fn ammo_of_level(level: u8) -> u16 {
    Dictionary::shared()
        .items
        .iter()
        .find(|item| {
            item.name.starts_with("ammo_")
                && item_params(item.dict_id)
                    .is_some_and(|params| params.match_making_level == level)
        })
        .unwrap_or_else(|| panic!("no ammo of level {level}"))
        .dict_id
}

/// The player's equipment level becomes `level`.
pub(super) fn with_gear(world: &mut World, index: usize, level: u8) {
    world.change(index, |account| {
        let item_id = account.add_item(ammo_of_level(level), 30);
        account.kits[0].slots[9] = Some(KitSlot { item_id, count: 30 });
    });
    let gear = matchmaking::gear_level(&world.account(index), quests::now());
    assert_eq!(gear, level);
}

/// The one row of the one `91` a request at `start` is answered with.
fn one_row(world: &mut World, index: usize, start: u32) -> (String, u32) {
    let answers = answered(world, index, start, 1);
    let [rows] = &answers[..] else {
        panic!("not one answer: {answers:?}");
    };
    let [row] = &rows[..] else {
        panic!("not one row: {rows:?}");
    };
    row.clone()
}

/// The status: its header and its map rows, each checked at its place.
pub(super) fn status(world: &mut World, index: usize) -> (String, Vec<String>) {
    let answers = answered(world, index, PVB_STATUS_START, u8::MAX);
    let [rows] = &answers[..] else {
        panic!("not one answer: {answers:?}");
    };
    for (i, (_, place)) in rows.iter().enumerate() {
        assert_eq!(*place, PVB_STATUS_START + i as u32);
    }
    let mut names = rows.iter().map(|(name, _)| name.clone());
    let header = names.next().expect("a header");
    (header, names.collect())
}

/// Whether `row` of the status is a free-for-all's map, whose versions it lists.
fn has_versions(row: &str) -> bool {
    row.starts_with("F;")
}

/// The map of a status row, and how many matches more may be made on it.
fn map_and_free(row: &str) -> (MapId, &str) {
    let fields: Vec<&str> = row.split(';').collect();
    let (map, free) = if has_versions(row) { (1, 4) } else { (0, 3) };
    (fields[map].parse().unwrap(), fields[free])
}

/// A free-for-all row's map with the number of each version listed there; none of any other row.
pub(super) fn free_for_alls_modes(row: &str) -> Vec<(MapId, u8)> {
    if !has_versions(row) {
        return Vec::new();
    }
    let map_id = map_and_free(row).0;
    row.split(';').nth(3).unwrap().split('.').map(|mode| (map_id, mode.parse().unwrap())).collect()
}

/// The maps offered whose `mode` has `sides`, in the menu's order.
fn offered_of(sides: maps::Sides) -> Vec<MapId> {
    pvb::offered_maps().filter(|map| map.mode.sides() == sides).map(|map| map.id).collect()
}

/// The start of a choice of `size` on `map_id` as it is.
fn choice_start(size: u8, map_id: MapId) -> u32 {
    PvbChoice { size, map_id, mode: None }.start().expect("a bot map's choice")
}

/// The player chooses `size` on `map_id`: the row's name, at the start
/// asked.
fn choose(world: &mut World, index: usize, size: u8, map_id: MapId) -> String {
    let start = choice_start(size, map_id);
    let (name, place) = one_row(world, index, start);
    assert_eq!(place, start);
    name
}

/// The player chooses and presses Play: the match it was sent to.
pub(super) fn play_vs_bots(world: &mut World, index: usize, size: u8, map_id: MapId) -> (u32, u8) {
    play_choice(world, index, PvbChoice { size, map_id, mode: None })
}

/// [`play_vs_bots`] of `choice`.
pub(super) fn play_choice(world: &mut World, index: usize, choice: PvbChoice) -> (u32, u8) {
    let PvbChoice { size, map_id, .. } = choice;
    let start = choice.start().expect("a bot map's choice");
    assert_eq!(one_row(world, index, start), (format!("B2;ok;{size};{map_id}"), start), "{choice:?}");
    world.take(index);
    world.ask(index, request::play(1));
    world.advance(Duration::from_secs(1));
    let decoded = world.take(index);
    assert_eq!(denial(&decoded, 0x2F), None);
    sent_to_match(&decoded).expect("sent to its match")
}

/// The owner's example: a player of equipment level 5 chooses 8 v 8 on
/// Rudnya's batteries (61) and is in a match at once, alone: on team 0
/// with 7 of the server's bots against 8; fixed teams, the map chosen, a
/// match against bots for the match server.
#[test]
fn gear_5_gets_an_8_v_8_with_15_bots_on_the_map_chosen() {
    let mut world = world_with(5);
    let alice = world.connect("Alice");
    with_gear(&mut world, alice, 5);
    let (header, maps) = status(&mut world, alice);
    assert_eq!(header, "B1;0;5;15;6.8;8;61;0;5;8.10;10");
    // The maps offered that the test data has (it has no Research pack), each free for five matches: those of two teams,
    // then the free-for-alls'.
    let listed: Vec<MapId> = maps.iter().map(|row| map_and_free(row).0).collect();
    assert_eq!(listed, [offered_of(maps::Sides::Teams), offered_of(maps::Sides::Own)].concat());
    assert!(maps.iter().all(|row| map_and_free(row).1 == "5"), "{maps:?}");
    assert_eq!(maps[0], "61;1;2;5");
    assert!(maps.iter().any(|row| row == "117;1;4;5"));
    assert!(maps.iter().any(|row| row == "62;1;3;5"), "a timed batteries day map");
    let legacy = answered(&mut world, alice, PVB_STATUS_START, 32);
    assert_eq!(legacy[0].len(), 25);
    assert_eq!(legacy[0][9].0, "117;1;4;5");
    assert_eq!(legacy[0][17].0, "219;1;6;5");

    let (ticket, team) = play_vs_bots(&mut world, alice, 8, MapId::new(61));
    assert_eq!(team, 0);
    let made = world.host.made.locked();
    let (id, setup) = made.last().unwrap();
    assert_eq!(*id, ticket);
    use session::v026g::match_kind::{BotsFrom, MatchKind};
    assert_eq!(setup.kind, MatchKind::WithBots(BotsFrom::Play));
    assert_eq!(setup.played.map().id, MapId::new(61));
    assert_eq!(setup.players.len(), 16);
    assert_eq!(setup.players[0].account_id, world.ids[alice].0);
    assert!(!setup.players[0].driven);
    let bots = &setup.players[1..];
    assert_eq!(bots.len(), 15);
    assert!(bots.iter().all(|bot| bot.driven && bot.account_id == 0));
    let on = |team: u8| {
        setup
            .players
            .iter()
            .filter(|player| player.profile.team == team)
            .count()
    };
    assert_eq!((on(0), on(1)), (8, 8));
    assert_eq!(
        bots.iter().filter(|bot| bot.profile.team == 0).count(),
        7,
        "the player's side: the player and 7 bots"
    );
    drop(made);
    let running = world
        .core
        .matches
        .values()
        .find(|running| running.ticket.match_id == ticket)
        .unwrap();
    assert!(!running.server_bots.is_empty() && running.fixed_teams);
    assert_eq!(running.map.map().id, MapId::new(61));
    // The play counts towards no map rotation, and no room has the player.
    assert!(world.account(alice).map_plays.is_empty());
    assert!(world.core.rooms.of(world.ids[alice].0).is_none());
    // It is one of the five now.
    let (header, maps) = status(&mut world, alice);
    assert_eq!(header, "B1;4;5;15;6.8;8;61;1;5;8.10;10");
    assert!(maps.iter().all(|row| map_and_free(row).1 == "4"), "{maps:?}");
    world.assert_clean();
}

#[test]
fn pvb_offers_and_launches_blackout_as_its_own_mode() {
    let mut world = world_with(5);
    let alice = world.connect("Alice");
    let (_, maps) = status(&mut world, alice);
    assert!(maps.iter().any(|row| row == "219;1;6;5"));
    assert!(maps.iter().any(|row| row == "220;1;6;5;3"));
    let (ticket, _) = play_vs_bots(&mut world, alice, 6, MapId::new(220));
    let made = world.host.made.locked();
    let (_, setup) = made.iter().find(|(id, _)| *id == ticket).unwrap();
    assert_eq!(setup.played.map().id, MapId::new(220));
    assert_eq!(setup.played.map().project, "level_01/evening_2");
    assert_eq!(pvb::bot_project(setup.played.map()), "level_01/day_2");
    assert_eq!(setup.played.mode(), survarium::v026g::maps::GameMode::Blackout);
    assert_eq!(setup.players.iter().filter(|p| p.driven).count(), 11);
}

#[test]
fn pvb_offers_and_launches_faction_wars_in_the_selected_weather() {
    use survarium::v026g::maps::{self, GameMode, weather};

    let mut world = world_with(5);
    let alice = world.connect("Alice");
    let map = maps::find(1, weather::EVENING, GameMode::FactionWars).unwrap();
    let (_, rows) = status(&mut world, alice);
    assert!(rows.contains(&format!("{};1;21;5;3", map.id)));
    let (ticket, _) = play_vs_bots(&mut world, alice, 6, map.id);
    let made = world.host.made.locked();
    let (_, setup) = made.iter().find(|(id, _)| *id == ticket).unwrap();
    assert_eq!(setup.played.map().id, map.id);
    assert_eq!(setup.played.mode(), GameMode::FactionWars);
    assert_eq!(pvb::bot_project(setup.played.map()), "level_01/day_2");
    assert_eq!(setup.players.iter().filter(|p| p.driven).count(), 11);
}

/// The real dictionary contains the ports. Run alone as game data is global.
#[test]
#[ignore = "requires SRP_GAME_DATA with School and Chemical Plant v0.21"]
fn v021_bot_choices_keep_the_selected_project_and_share_only_bot_files() {
    use survarium::v026g::maps::{GameMode, weather};

    survarium::v026g::game_data::init().unwrap();
    let mut lobby = world_with(5);
    let alice = lobby.connect("Alice");
    let (_, rows) = status(&mut lobby, alice);
    let listed: Vec<MapId> = rows.iter().filter(|row| !has_versions(row)).map(|row| map_and_free(row).0).collect();
    assert_eq!(listed, offered_of(maps::Sides::Teams));
    for (level, original) in [(25, 2), (31, 4)] {
        for mode in [GameMode::Batteries, GameMode::TeamDeathmatch, GameMode::Blackout, GameMode::FactionWars] {
            // Its containers stand elsewhere than the original's: Batteries has files of its own.
            let of_level = if mode == GameMode::TeamDeathmatch { original } else { level };
            let source = maps::find(of_level, weather::DAY, mode).unwrap();
            for sky in [weather::DAY, weather::EVENING, weather::RAIN] {
                let map = maps::find(level, sky, mode).unwrap();
                assert!(listed.contains(&map.id));
                let mut world = world_with(5);
                let player = world.connect("Alice");
                let (ticket, _) = play_vs_bots(&mut world, player, 6, map.id);
                let made = world.host.made.locked();
                let (_, setup) = made.iter().find(|(id, _)| *id == ticket).unwrap();
                let played = setup.played.map();
                assert_eq!(played.id, map.id);
                assert_eq!(played.project, map.project);
                assert_eq!(pvb::bot_project(played), source.project);
            }
        }
    }
}

/// Each offered size: N - 1 bots with the player, N against it.
#[test]
fn every_size_has_its_bots_on_both_sides() {
    let mut world = world_with(5);
    for (n, size) in world.core.settings.pvb.sizes().into_iter().enumerate() {
        let player = world.connect(&format!("P{n}"));
        let (ticket, _) = play_vs_bots(&mut world, player, size, MapId::new(117));
        let made = world.host.made.locked();
        let (_, setup) = made.iter().find(|(id, _)| *id == ticket).unwrap();
        assert_eq!(setup.players.len(), 2 * usize::from(size));
        let side = |team: u8| {
            setup
                .players
                .iter()
                .filter(|player| player.profile.team == team)
                .count()
        };
        assert_eq!((side(0), side(1)), (usize::from(size), usize::from(size)));
        assert_eq!(setup.played.map().id, MapId::new(117));
    }
}

/// The bots' equipment level of a match against bots made for a player
/// of equipment level `gear`: the highest `match_making_level` of each
/// bot's first kit.
fn bots_gear(gear: u8) -> (Vec<u8>, Vec<BotTier>) {
    let mut world = world_with(5);
    let player = world.connect("Alice");
    with_gear(&mut world, player, gear);
    let (header, _) = status(&mut world, player);
    assert!(header.starts_with(&format!("B1;0;{gear};15;")), "{header}");
    let (ticket, _) = play_vs_bots(&mut world, player, 6, MapId::new(61));
    let made = world.host.made.locked();
    let (_, setup) = made.iter().find(|(id, _)| *id == ticket).unwrap();
    let bots: Vec<_> = setup
        .players
        .iter()
        .filter(|player| player.driven)
        .collect();
    assert_eq!(bots.len(), 11);
    let levels = bots
        .iter()
        .map(|bot| {
            let kit = &bot.profile.kits[0];
            kit.slots
                .iter()
                .flatten()
                .map(|&(index, _)| {
                    let item = &bot.profile.items[usize::from(index)];
                    item_params(item.dict_id).unwrap().match_making_level
                })
                .max()
                .unwrap()
        })
        .collect();
    let tiers = bots
        .iter()
        .map(|bot| bot_of(&bot.profile).expect("a bot of a tier").0)
        .collect();
    (levels, tiers)
}

/// The weapon in slot 7 of the first kit of each rusher bot of a match
/// against bots made for a player of equipment level `gear`, with the
/// lobby's rusher setting `kits` (`SRP_PVB_RUSHER_KIT`).
fn rusher_weapons(gear: u8, kits: RusherKits) -> Vec<String> {
    let mut world = world_with(5);
    world.core.settings.pvb.rusher_kits = kits;
    let player = world.connect("Alice");
    with_gear(&mut world, player, gear);
    let (ticket, _) = play_vs_bots(&mut world, player, 8, MapId::new(61));
    let made = world.host.made.locked();
    let (_, setup) = made.iter().find(|(id, _)| *id == ticket).unwrap();
    let dictionary = Dictionary::shared();
    setup
        .players
        .iter()
        .filter(|player| player.driven)
        .filter(|bot| bot_of(&bot.profile).is_some_and(|(_, role)| role == BotRole::Rusher))
        .map(|bot| {
            let (index, _) = bot.profile.kits[0].slots[7].expect("a weapon");
            let item = &bot.profile.items[usize::from(index)];
            dictionary.item(item.dict_id).unwrap().name.clone()
        })
        .collect()
}

/// The rusher bots wear the kit the lobby's setting says: the old SPAS-12
/// kit by default (the switch is off until a bench train turns it on) and
/// when it says `control`; `sr2m` / `fn_p90` (where the game data has it,
/// else the old kit) for `smg`, `ump45` for `alt`, a kit a tier in the
/// per-tier form; the lowest tier's rusher is the same whatever it says.
#[test]
fn the_rusher_bots_wear_the_kit_the_lobby_says() {
    let all = |weapon: &str, count: usize| vec![weapon.to_owned(); count];
    let rushers = rusher_weapons(8, RusherKits::default()).len();
    assert!(rushers >= 3, "{rushers} rushers");
    assert_eq!(
        rusher_weapons(8, RusherKits::default()),
        all("spas_12", rushers),
        "off by default"
    );
    assert_eq!(
        rusher_weapons(8, RusherKits::both(RusherKit::Control)),
        all("spas_12", rushers)
    );
    assert_eq!(
        rusher_weapons(8, RusherKits::both(RusherKit::Smg)),
        all("sr2m", rushers)
    );
    assert_eq!(
        rusher_weapons(8, RusherKits::both(RusherKit::Alt)),
        all("ump45", rushers)
    );
    // A kit per tier: the other tier's is not touched.
    let high_only = RusherKits {
        mid: RusherKit::Control,
        high: RusherKit::Smg,
        ..RusherKits::default()
    };
    assert_eq!(rusher_weapons(8, high_only), all("spas_12", rushers));
    let smg_at_13_15 = if Dictionary::shared().item_named("fn_p90").is_some() {
        "fn_p90"
    } else {
        "spas_12"
    };
    assert_eq!(
        rusher_weapons(12, RusherKits::both(RusherKit::Smg)),
        all(smg_at_13_15, rushers)
    );
    assert_eq!(
        rusher_weapons(12, RusherKits::default()),
        all("spas_12", rushers)
    );
    // The bench's pick, in the setting's per-tier form.
    let picked = RusherKits::parse("9-10=alt,13-15=smg").unwrap();
    assert_eq!(rusher_weapons(8, picked), all("ump45", rushers));
    assert_eq!(rusher_weapons(12, picked), all(smg_at_13_15, rushers));
    for kits in [RusherKits::default(), RusherKits::both(RusherKit::Control), picked] {
        assert_eq!(rusher_weapons(3, kits), all("mp_153", rushers));
    }
}

/// On the live game data (`SRP_GAME_DATA`, the server's file: the repo's test
/// data lacks `fn_p90` and `kriss_vector`) the rusher bots of 13-15 wear the
/// P90 or the Kriss, and the bots keep the equipment of the player's tier.
/// Run alone:
/// `SRP_GAME_DATA=<server-game-data.db> cargo test -p lobby-server --lib
/// -- --ignored on_the_live_data_the_rusher_bots`
#[test]
#[ignore = "needs SRP_GAME_DATA, the server's game data"]
fn on_the_live_data_the_rusher_bots_wear_the_smg_kits() {
    survarium::v026g::game_data::init().expect("SRP_GAME_DATA reads and passes srp's checks");
    the_rusher_bots_wear_the_kit_the_lobby_says();
    the_bots_wear_the_equipment_of_the_players_tier();
    let rushers = rusher_weapons(12, RusherKits::both(RusherKit::Smg));
    assert!(rushers.len() >= 3);
    assert!(
        rushers.iter().all(|weapon| weapon == "fn_p90"),
        "{rushers:?}"
    );
    let alt = rusher_weapons(15, RusherKits::both(RusherKit::Alt));
    assert!(alt.iter().all(|weapon| weapon == "kriss_vector"), "{alt:?}");
}

/// The owner's of 2026-10-23: every level plays against bots, and the
/// bots wear the equipment of the player's tier: level 3 → 4-5, level 8 →
/// 9-10, level 12 → 13-15; level 15, over the old most (5), is let in.
#[test]
fn the_bots_wear_the_equipment_of_the_players_tier() {
    for (gear, tier) in [
        (3, BotTier::Low),
        (5, BotTier::Low),
        (6, BotTier::Six),
        (8, BotTier::Mid),
        (12, BotTier::High),
        (15, BotTier::High),
    ] {
        let (levels, tiers) = bots_gear(gear);
        assert!(tiers.iter().all(|&each| each == tier), "{gear}: {tiers:?}");
        assert!(
            levels.iter().all(|level| tier.levels().contains(level)),
            "{gear}: {levels:?}"
        );
    }
}

/// An operator's most (`SRP_PVB_MAX_GEAR` 5): equipment level 6 is over
/// it, refused with code 1 and both levels, in the status and the choice;
/// the Play then goes into a room.
#[test]
fn gear_6_is_refused_with_code_1_and_its_level_over_an_operators_most() {
    let mut world = world_with(5);
    world.core.settings.pvb.max_gear = 5;
    let bob = world.connect("Bob");
    with_gear(&mut world, bob, 6);
    let (header, maps) = status(&mut world, bob);
    assert_eq!(header, "B1;1;6;5;6.8;8;61;0;5;8.10;10");
    // Every offered map the test data has (it has no Research pack: `pvb::offered_maps`).
    assert_eq!(maps.len(), pvb::offered_maps().count());
    assert_eq!(choose(&mut world, bob, 8, MapId::new(61)), "B2;no;1;6;5;0;5");
    assert!(world.core.pvb_holds.is_empty());
    world.ask(bob, request::play(1));
    assert!(world.core.rooms.of(world.ids[bob].0).is_some());
    assert!(world.host.made.locked().is_empty());
}

/// In a squad: code 2. The mode off: code 6. A size or map not offered
/// (London, a free-for-all, a size of none): code 10. An old game: code
/// 5.
#[test]
fn every_refusal_says_its_code() {
    let mut world = world_with(5);
    let alice = world.connect("Alice");
    let bob = world.connect("Bob");
    form_squad(&mut world, alice, bob);
    assert!(status(&mut world, alice).0.starts_with("B1;2;0;15;"));
    assert_eq!(choose(&mut world, alice, 8, MapId::new(61)), "B2;no;2;0;15;0;5");

    let carol = world.connect("Carol");
    // A map outside the offered ones, which are every map the tests' data can play.
    let unoffered = maps::all().iter().find(|map| !MAPS.contains(&map.id)).expect("an unoffered map").id.get();
    for (size, map_id) in [(8, 999), (8, unoffered), (7, 61), (12, 61)] {
        assert_eq!(
            choose(&mut world, carol, size, MapId::new(map_id)),
            "B2;no;10;0;15;0;5",
            "{size} on {map_id}"
        );
    }
    let old = world.connect_revision("Old", FIRST_REVISION - 1);
    assert!(status(&mut world, old).0.starts_with("B1;5;"));

    world.core.settings.pvb.enabled = false;
    let dave = world.connect("Dave");
    let (header, maps) = status(&mut world, dave);
    assert_eq!(header, "B1;6;0;15;6.8;8;61;0;5;8.10;10");
    assert!(maps.iter().all(|row| map_and_free(row).1 == "0"));
    assert_eq!(choose(&mut world, dave, 8, MapId::new(61)), "B2;no;6;0;15;0;5");
    // The start past the choices is the rooms'.
    assert_eq!(PVB_CHOOSE_LAST + 1, ROOMS_FIRST);
}

/// Five matches against bots run: the sixth is refused with code 7, the
/// numbers say 5 of 5, and no map is free; once one is over, there is room.
#[test]
fn the_sixth_bot_match_is_refused_with_code_7() {
    let mut world = world_with(5);
    let mut tickets = Vec::new();
    for (n, map_id) in offered_of(maps::Sides::Teams).into_iter().enumerate().take(5) {
        let player = world.connect(&format!("P{n}"));
        tickets.push(play_vs_bots(&mut world, player, 6, map_id).0);
    }
    let sixth = world.connect("Sixth");
    let (header, maps) = status(&mut world, sixth);
    assert_eq!(header, "B1;7;0;15;6.8;8;61;5;5;8.10;10");
    assert!(maps.iter().all(|row| map_and_free(row).1 == "0"), "{maps:?}");
    assert_eq!(choose(&mut world, sixth, 6, MapId::new(61)), "B2;no;7;0;15;5;5");
    assert_eq!(world.host.made.locked().len(), 5);

    // A choice held counts too: with four running, one held leaves none.
    world.host.open.locked().remove(&tickets[0]);
    world.advance(Duration::from_secs(2));
    let seventh = world.connect("Seventh");
    assert_eq!(choose(&mut world, seventh, 6, MapId::new(61)), "B2;ok;6;61");
    assert!(
        status(&mut world, sixth)
            .0
            .starts_with("B1;7;0;15;6.8;8;61;5;5")
    );
    // Its choice given up (a choice not granted replaces it), the sixth
    // gets in.
    assert!(choose(&mut world, seventh, 7, MapId::new(61)).starts_with("B2;no;10;"));
    play_vs_bots(&mut world, sixth, 6, MapId::new(61));
}

/// A Play whose choice ran out within 30 s is refused and goes into no
/// room; one later is an ordinary Play.
#[test]
fn a_play_after_its_choice_ran_out_goes_into_no_room() {
    let mut world = world_with(5);
    let alice = world.connect("Alice");
    let account = world.ids[alice].0;
    assert_eq!(choose(&mut world, alice, 8, MapId::new(61)), "B2;ok;8;61");
    world.advance(pvb::HOLD + Duration::from_secs(1));
    world.take(alice);
    world.ask(alice, request::play(1));
    let decoded = world.take(alice);
    assert_eq!(denial(&decoded, 0x2F).as_deref(), Some(PLAY_REFUSED));
    assert_eq!(sent_to_match(&decoded), None);
    assert!(world.core.rooms.of(account).is_none());
    assert!(world.host.made.locked().is_empty());
    // The choice is used up: the next Play is a room's.
    world.ask(alice, request::play(1));
    assert!(world.core.rooms.of(account).is_some());
    assert!(world.host.made.locked().is_empty());
}

/// A player whose game timed out in its match against bots and was started
/// anew: with bots chosen, the movie's Play asks for a choice first. While
/// the match holds its place (the match server's `SRP_PVB_REJOIN_S`), the
/// choice is granted and the Play takes it back to that place, no new
/// match made; with no place held it is refused as one in a match, as
/// before.
#[test]
fn a_player_whose_place_against_bots_is_held_goes_back_to_it_by_the_bots_play() {
    let mut world = world_with(5);
    let alice = world.connect("Alice");
    let (ticket, _) = play_vs_bots(&mut world, alice, 8, MapId::new(61));
    let account = world.ids[alice].0;
    let session = world.new_session(account);
    let again = world.connect_session((account, session));
    world.take(again);

    // No place held: in a match (code 4), as before.
    assert!(choose(&mut world, again, 8, MapId::new(61)).starts_with("B2;no;4;"));

    // Held since it timed out: granted, and Play goes back to it.
    let held = HeldPlace { since: world.now, until: world.now + Duration::from_secs(30) };
    world.host.held_places.locked().insert((ticket, 0), held);
    assert_eq!(choose(&mut world, again, 8, MapId::new(61)), "B2;ok;8;61");
    world.take(again);
    world.ask(again, request::play(1));
    world.advance(Duration::from_secs(1));
    let decoded = world.take(again);
    assert_eq!(denial(&decoded, 0x2F), None);
    assert_eq!(sent_to_match(&decoded).map(|sent| sent.0), Some(ticket));
    assert_eq!(world.host.made.locked().len(), 1, "no new match");
    assert_eq!(
        world.host.reseated.locked()[..],
        [(ticket, account, session)]
    );
}

/// A game that gave its match up without a word stands in its lobby, while its player is still in the match for the server, and his Play
/// is off. Once the match has gone on without him for a while he is told that it goes back, and it does: to the place held for him, or,
/// where no place is held, to the seat that the match keeps.
#[test]
fn a_player_whose_line_to_his_match_went_dead_gets_his_play_back() {
    for held in [Some(24), None] {
        let mut world = world_with(5);
        let alice = world.connect("Alice");
        let (ticket, _) = play_vs_bots(&mut world, alice, 8, MapId::new(61));
        let everybody = 0xFFFF;
        let live = |present| LiveView { present, ..LiveView::default() };
        world.host.live.locked().insert(ticket, live(everybody));
        world.advance(Duration::from_secs(20));
        assert_eq!(denial(&world.take(alice), 0x2F), None, "he plays");

        world.host.live.locked().insert(ticket, live(everybody & !1));
        if let Some(seconds) = held {
            let held = HeldPlace { since: world.now, until: world.now + Duration::from_secs(seconds + 6) };
            world.host.held_places.locked().insert((ticket, 0), held);
        }
        world.advance(Duration::from_secs(4));
        assert_eq!(denial(&world.take(alice), 0x2F), None, "his game may still play");
        world.advance(Duration::from_secs(4));
        let told = denial(&world.take(alice), 0x2F).expect("he is told");
        assert!(told.contains("press Play") || told.contains("Press Play"), "{told}");
        assert_eq!(told.contains("Your place waits for 2"), held.is_some(), "{told}");

        world.ask(alice, request::play(1));
        world.advance(Duration::from_secs(1));
        assert_eq!(sent_to_match(&world.take(alice)).map(|sent| sent.0), Some(ticket));
        assert_eq!(world.host.made.locked().len(), 1, "no new match");
    }
}

/// A match against bots never takes a late joiner: another player's Play
/// goes into a room of its own, never into it.
#[test]
fn a_running_bot_match_takes_no_late_joiner() {
    let mut world = world_with(5);
    let alice = world.connect("Alice");
    let (ticket, _) = play_vs_bots(&mut world, alice, 6, MapId::new(61));
    // The match server would admit.
    world.host.admitting.locked().insert(ticket);
    let bob = world.connect("Bob");
    world.ask(bob, request::play(1));
    world.advance(Duration::from_secs(3));
    assert_eq!(sent_to_match(&world.take(bob)), None);
    assert!(world.core.rooms.of(world.ids[bob].0).is_some());
    let made = world.host.made.locked();
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].1.players.len(), 12);
}

/// The match's end is settled for the player as any match's (`rewards`): the quest it meets and the day's first victory
/// count. Its bots get nothing.
#[test]
fn a_bot_match_is_settled_as_one() {
    let mut world = world_with(5);
    let alice = world.connect("Alice");
    let account = world.ids[alice].0;
    // The Scavengers' first quest: win with the base not robbed.
    let quest = Quests::shared().quest(10101).unwrap();
    {
        let held = world.accounts.get(account).unwrap();
        let mut held = held.locked();
        quests::choose_faction(&mut held, quest.faction).unwrap();
        held.quests = vec![QuestInstance {
            instance_id: 50,
            quest_id: quest.id,
            games: 0,
            expires_at: quests::now() + 10_000,
        }];
        held.next_quest_instance = 51;
    }
    let (ticket, _) = play_vs_bots(&mut world, alice, 6, MapId::new(61));
    world.end_match(ticket, 0);
    let report = world.results.find(ticket).expect("settled");
    assert_eq!(report.players.len(), 12);
    let player = report.player(account).unwrap();
    assert!(player.reward.won && player.reward.daily_bonus);
    assert!(player.reward.quest_money >= quest.money);
    let held = world.accounts.get(account).unwrap();
    assert!(held.locked().quests.iter().all(|held| held.instance_id != 50));
    // The server's bots are in the report by place alone.
    assert!(report.players.iter().filter(|player| player.account_id != account).all(|bot| bot.account_id == 0 && bot.reward.money == 0));
}

/// [A197] Only maps whose bots' built files are there are offered against bots: a map without them is not listed, a choice
/// of it is refused, and a Play whose map lost its files since the choice is played on another offered map that has them;
/// with none left, the Play is refused.
#[test]
fn a_map_without_its_bots_built_files_is_not_offered_and_a_play_on_it_is_redirected_or_refused() {
    let dir = std::env::temp_dir().join(format!("srp-pvb-built-{}-{:?}", std::process::id(), std::thread::current().id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let project = |id: MapId| pvb::bot_project(maps::map_mode(id).unwrap());
    let names = |id: MapId| [0, 1, 2].map(|k| format!("{k}-{}.bin", project(id).replace('/', "_")));
    // 61 (Rudnya) and 67 have their files; no other map is named.
    for id in [61, 67].map(MapId::new) {
        for name in names(id) {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
    }
    let built = pvb::BuiltMaps {
        dir: Some(dir.clone()),
        files: [61, 67].map(MapId::new).map(|id| (project(id).to_owned(), Ok(names(id)))).into_iter().collect(),
    };
    let mut settings = Settings::local("127.0.0.1:0");
    settings.pvb = Config { enabled: true, max_matches: 5, ..Config::default() }.with_built(built);
    let mut world = World::with_settings(settings);
    let alice = world.connect("Alice");
    with_gear(&mut world, alice, 5);
    let (_, maps) = status(&mut world, alice);
    let listed: Vec<MapId> = maps.iter().map(|row| map_and_free(row).0).collect();
    let ready = |id: &MapId| [project(MapId::new(61)), project(MapId::new(67))].contains(&project(*id));
    let offered: Vec<MapId> = pvb::offered_maps().map(|map| map.id).collect();
    assert_eq!(listed, offered.iter().copied().filter(ready).collect::<Vec<_>>(), "only maps with their files");
    let without = *offered.iter().find(|id| !ready(id)).unwrap();
    assert!(choose(&mut world, alice, 8, without).starts_with("B2;no;"), "a map without its files is refused");

    // 67's files go after the choice: the Play is made on 61.
    assert_eq!(choose(&mut world, alice, 8, MapId::new(67)), "B2;ok;8;67");
    std::fs::remove_file(dir.join(&names(MapId::new(67))[1])).unwrap();
    world.take(alice);
    world.ask(alice, request::play(1));
    world.advance(Duration::from_secs(1));
    let decoded = world.take(alice);
    assert_eq!(denial(&decoded, 0x2F), None);
    sent_to_match(&decoded).expect("sent to a match");
    assert_eq!(world.host.made.locked().last().unwrap().1.played.map().id, MapId::new(61), "played on a map with its files");

    // No map has its files: a Play is refused.
    let bob = world.connect("Bob");
    with_gear(&mut world, bob, 5);
    assert_eq!(choose(&mut world, bob, 8, MapId::new(61)), "B2;ok;8;61");
    std::fs::remove_file(dir.join(&names(MapId::new(61))[0])).unwrap();
    world.take(bob);
    world.ask(bob, request::play(1));
    world.advance(Duration::from_secs(1));
    let decoded = world.take(bob);
    assert_eq!(denial(&decoded, 0x2F).as_deref(), Some(PLAY_REFUSED));
    let _ = std::fs::remove_dir_all(dir);
}

/// A free-for-all's versions against bots, as the menu asks for them: the map's row lists those the player's level is
/// dealt, and each is chosen in a size in all and played at once, the player alone against the rest. A team size is none,
/// nor is a version the row does not have.
#[test]
fn every_version_listed_on_a_free_for_alls_row_is_played_against_bots() {
    use session::v026g::match_kind::{BotsFrom, MatchKind};
    use survarium::v026g::twist::{LobbyMode, OpenPlay};

    let mut world = world_with(100);
    let scout = world.connect("Scout");
    let (_, maps) = status(&mut world, scout);
    let any = |row: &&String| {
        has_versions(row) && maps::map_mode(map_and_free(row).0).is_some_and(|map| map.open_play == OpenPlay::Any)
    };
    let row = maps.iter().find(any).expect("a free-for-all's row");
    let map_id = map_and_free(row).0;
    // An equipment level under 5: Roulette's lowest band, no Pistols past it. Not Catch the Battery and Arms Race, which
    // the tests' data has no map of: `rooms_tests::every_version` plays them too, on a release's.
    let modes: Vec<u8> = free_for_alls_modes(row).into_iter().map(|(_, mode)| mode).collect();
    assert_eq!(modes, [8, 9, 14, 18, 10, 11]);
    let choice = |size, mode: u8| PvbChoice { size, map_id, mode: LobbyMode::of_number(mode) };
    for (n, &mode) in modes.iter().enumerate() {
        let size = [8, 10][n % 2];
        let player = world.connect(&format!("Player{mode}"));
        let (ticket, _) = play_choice(&mut world, player, choice(size, mode));
        let setup = world.host.made.locked().iter().find(|(id, _)| *id == ticket).unwrap().1.clone();
        assert_eq!(setup.played.map().id, map_id);
        let made = LobbyMode::of_number(setup.played.lobby_number()).unwrap();
        assert_eq!(made.pick(), LobbyMode::of_number(mode).unwrap().pick(), "{mode}");
        assert_eq!(setup.kind, MatchKind::WithBots(BotsFrom::Play));
        assert_eq!(setup.players.len(), usize::from(size));
        // The bots' roles are dealt as one list, not one a side of the lobby's seating.
        let bots = setup.players.iter().filter(|player| player.driven);
        let roles: Vec<BotRole> = bots.map(|bot| bot_of(&bot.profile).expect("a bot's kit").1).collect();
        assert_eq!(roles, (0..usize::from(size) - 1).map(BotRole::nth).collect::<Vec<_>>());
        let running = world.core.matches.values().find(|running| running.ticket.match_id == ticket).unwrap();
        assert!(running.fixed_teams, "one player's");
    }
    for refused in [choice(6, 8), choice(8, 19), choice(8, 20)] {
        let start = refused.start().expect("a choice's start");
        assert!(one_row(&mut world, scout, start).0.starts_with("B2;no;10;"), "{refused:?}");
    }
    world.assert_clean();
}

/// The Play of a choice held makes the match of what the choice was armed with: its map, its version and its guns.
#[test]
fn a_held_choices_version_reaches_the_match() {
    let mut world = world_with(5);
    let alice = world.connect("Alice");
    let map = maps::playable_in(maps::GameMode::FreeForAll).next().and_then(|map| maps::MatchMap::of(map.id)).unwrap();
    let played = Played::twisted(map, Armed::Racket(survarium::v026g::racket::Gun::Ak74n)).unwrap();
    // Held as `pvb_choose` holds it, with a gun a new player's own choice would not have.
    let choice = pvb::Choice { size: RoomSize::InAll(10), played };
    let until = Instant::now() + pvb::HOLD;
    world.core.pvb_holds.insert(world.ids[alice].0, pvb::Hold { choice, until });
    world.ask(alice, request::play(1));
    let made = world.host.made.locked();
    let (_, setup) = made.last().expect("a match");
    assert_eq!(setup.played, played);
    assert_eq!(setup.players.len(), 10);
}

/// [A197] A free-for-all's choice whose map lost its bots' files, with files left for maps of two teams alone: the Play is
/// refused, no match is made, and the player is in no room.
#[test]
fn a_free_for_alls_choice_without_its_files_is_refused_not_played_with_teams() {
    let dir = std::env::temp_dir().join(format!("srp-pvb-lone-{}-{:?}", std::process::id(), std::thread::current().id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let rudnya = pvb::bot_project(maps::map_mode(pvb::DEFAULT_MAP).unwrap()).to_owned();
    let names = [0, 1, 2].map(|k| format!("{k}.bin"));
    for name in &names {
        std::fs::write(dir.join(name), b"x").unwrap();
    }
    let built = pvb::BuiltMaps { dir: Some(dir.clone()), files: vec![(rudnya, Ok(names))] };
    let mut settings = Settings::local("127.0.0.1:0");
    settings.pvb = Config { enabled: true, max_matches: 5, ..Config::default() }.with_built(built);
    let mut world = World::with_settings(settings);
    let alice = world.connect("Alice");
    let map = maps::playable_in(maps::GameMode::FreeForAll).next().and_then(|map| maps::MatchMap::of(map.id)).unwrap();
    let choice = pvb::Choice { size: RoomSize::InAll(10), played: Played::plain(map) };
    let until = Instant::now() + pvb::HOLD;
    world.core.pvb_holds.insert(world.ids[alice].0, pvb::Hold { choice, until });
    world.take(alice);
    world.ask(alice, request::play(1));
    world.advance(Duration::from_secs(1));
    let decoded = world.take(alice);
    assert_eq!(denial(&decoded, 0x2F).as_deref(), Some(PLAY_REFUSED));
    assert_eq!(sent_to_match(&decoded), None);
    assert!(world.host.made.locked().is_empty());
    assert!(world.core.rooms.of(world.ids[alice].0).is_none());
    let _ = std::fs::remove_dir_all(dir);
}

/// The faces of a match against bots (`face-choice.md`): the player's is
/// the account's, each bot's the draw of the second the match is made and
/// the bot's number in it (`Faces::bot_face`).
#[test]
fn the_bots_of_a_match_are_made_with_their_drawn_faces() {
    use survarium::v026g::faces::Faces;
    let faces = Faces::shared();
    let mut world = world_with(5);
    let alice = world.connect("Alice");
    with_gear(&mut world, alice, 5);
    world.change(alice, |account| {
        account.choose_face(faces.face(1).unwrap());
    });
    let before = quests::now();
    play_vs_bots(&mut world, alice, 8, MapId::new(61));
    let after = quests::now();
    let made = world.host.made.locked();
    let (_, setup) = made.last().unwrap();
    assert_eq!(setup.players[0].profile.face, faces.face(1).unwrap());
    let drawn: Vec<_> = setup.players[1..]
        .iter()
        .map(|bot| bot.profile.face)
        .collect();
    assert_eq!(drawn.len(), 15);
    assert!(
        (before..=after).any(|unix| drawn
            .iter()
            .enumerate()
            .all(|(n, &face)| face == faces.bot_face(unix, n + 1))),
        "{drawn:?}"
    );
    // Fifteen bots over the test data's three faces: not one face for all.
    assert!(drawn.iter().any(|&face| face != drawn[0]), "{drawn:?}");
}

#[test]
fn max_team_size_cuts_the_offered_sizes_and_adds_none() {
    use crate::v026g::pvb::{DEFAULT_MAX_TEAM_SIZE, parse_max_team_size};

    // Env parser: default 8, valid positive numbers kept, invalid/zero falls back to 8.
    assert_eq!(parse_max_team_size(None), DEFAULT_MAX_TEAM_SIZE);
    assert_eq!(parse_max_team_size(Some("")), DEFAULT_MAX_TEAM_SIZE);
    assert_eq!(parse_max_team_size(Some("6")), 6);
    assert_eq!(parse_max_team_size(Some("8")), 8);
    assert_eq!(parse_max_team_size(Some("10")), 10);
    assert_eq!(parse_max_team_size(Some("0")), DEFAULT_MAX_TEAM_SIZE);
    assert_eq!(parse_max_team_size(Some("abc")), DEFAULT_MAX_TEAM_SIZE);

    // Default cap (8): offers 6 and 8, refuses 10, which is no size any more, with UnknownChoice (code 10).
    let mut world = world_with(5);
    let alice = world.connect("Alice");
    let (header, _) = status(&mut world, alice);
    assert_eq!(header, "B1;0;0;15;6.8;8;61;0;5;8.10;10");
    assert_eq!(choose(&mut world, alice, 10, MapId::new(61)), "B2;no;10;0;15;0;5");
    assert_eq!(choose(&mut world, alice, 8, MapId::new(61)), "B2;ok;8;61");

    // A cap of 10, as a server may still have it, cuts nothing and brings 10 back to nobody.
    world.core.settings.pvb.max_team_size = 10;
    let (header, _) = status(&mut world, alice);
    assert_eq!(header, "B1;0;0;15;6.8;8;61;0;5;8.10;10");
    assert_eq!(choose(&mut world, alice, 10, MapId::new(61)), "B2;no;10;0;15;0;5");
    play_vs_bots(&mut world, alice, 8, MapId::new(117));

    // Tight cap (6): offers only 6, clamps default_size from 8 to 6, refuses 8.
    world.core.settings.pvb.max_team_size = 6;
    let bob = world.connect("Bob");
    let (header, _) = status(&mut world, bob);
    assert_eq!(header, "B1;0;0;15;6;6;61;1;5;8.10;10");
    assert_eq!(choose(&mut world, bob, 8, MapId::new(61)), "B2;no;10;0;15;1;5");
    assert_eq!(choose(&mut world, bob, 6, MapId::new(61)), "B2;ok;6;61");
}

#[test]
fn pvb_afk_cooldown_blocks_solo_play_and_bot_room_creation_until_expiry() {
    use crate::v026g::pvb::{DEFAULT_AFK_COOLDOWN_S, parse_afk_cooldown};
    use survarium::v026g::lobby::rooms::{ROOM_CREATE_BOTS, ROOM_PIN_BASE};

    // Env parser: default 300s, 0/off disables, valid seconds kept, invalid falls back to default.
    assert_eq!(
        parse_afk_cooldown(None),
        Duration::from_secs(DEFAULT_AFK_COOLDOWN_S)
    );
    assert_eq!(parse_afk_cooldown(Some("0")), Duration::ZERO);
    assert_eq!(parse_afk_cooldown(Some("OFF")), Duration::ZERO);
    assert_eq!(parse_afk_cooldown(Some("120")), Duration::from_secs(120));
    assert_eq!(
        parse_afk_cooldown(Some("bad")),
        Duration::from_secs(DEFAULT_AFK_COOLDOWN_S)
    );

    let mut world = world_with(5);
    world.core.settings.pvb.bot_maps = vec![MapId::new(61)];
    let alice = world.connect("Alice");
    let bob = world.connect("Bob");
    let alice_id = world.ids[alice].0;

    // Kick Alice from a bot match -> 300s cooldown recorded for Alice only.
    world.inbox.idle_removed(0x42, alice_id, "Alice", true);
    world.settle();
    let alice_msgs = world.take(alice);
    assert!(
        alice_msgs.iter().any(|m| matches!(
            m,
            Decoded::ChatText { body, .. } if body.contains("300s") && body.contains("rejoin rooms")
        )),
        "kicked player should receive PvB cooldown notice: {alice_msgs:?}"
    );
    // Bob (unrelated player) does NOT get general-chat spam for Alice's solo PvB kick.
    let bob_msgs = world.take(bob);
    assert!(
        !bob_msgs
            .iter()
            .any(|m| matches!(m, Decoded::ChatText { .. })),
        "unrelated player should not receive PvB kick broadcast: {bob_msgs:?}"
    );

    // Solo PvB status & choose refused with AtLimit (code 7) for Alice (plus
    // personal System chat notice); Bob is unaffected.
    let (header, _) = status(&mut world, alice);
    assert_eq!(header, "B1;7;0;15;6.8;8;61;0;5;8.10;10");
    let start = choice_start(8, MapId::new(61));
    world.take(alice);
    world.ask(alice, request::ranking(start, 1));
    world.settle();
    let alice_choose_msgs = world.take(alice);
    assert!(
        alice_choose_msgs.iter().any(|m| matches!(
            m,
            Decoded::EloList(rows)
                if rows.len() == 1 && rows[0].0 == "B2;no;7;0;15;0;5"
        )),
        "expected B2;no;7 refusal row: {alice_choose_msgs:?}"
    );
    assert!(
        alice_choose_msgs.iter().any(|m| matches!(
            m,
            Decoded::ChatText { body, .. } if body.contains("cooldown")
        )),
        "expected cooldown notice on refused choose: {alice_choose_msgs:?}"
    );
    assert_eq!(choose(&mut world, bob, 8, MapId::new(61)), "B2;ok;8;61");

    // Private room with bots creation is also refused for Alice while on cooldown.
    let _ = answered(&mut world, alice, ROOM_PIN_BASE + 1234, 1);
    world.take(alice);
    world.ask(alice, request::ranking(ROOM_CREATE_BOTS, 1));
    world.settle();
    let alice_room_msgs = world.take(alice);
    assert!(
        alice_room_msgs.iter().any(|m| matches!(
            m,
            Decoded::ChatText { body, .. } if body.contains("cooldown")
        )),
        "bot-room create while on cooldown should emit notice: {alice_room_msgs:?}"
    );
    assert!(world.core.rooms.of(alice_id).is_none());

    // After 301 s, cooldown expires and Alice can queue PvB again.
    world.advance(Duration::from_secs(301));
    assert_eq!(choose(&mut world, alice, 8, MapId::new(61)), "B2;ok;8;61");
}

/// Offline (`Profile::Offline`, `srp_offline`): Play, the rooms' and the game's own, enters and makes no public room, the
/// lobby keeps no permanent room, and the chat says why; Player vs Bots plays as online.
#[test]
fn offline_play_enters_no_public_room_and_player_vs_bots_plays() {
    use survarium::v026g::lobby::rooms::ROOM_PLAY;
    let mut world = world_with(5);
    world.core.settings.profile = crate::v026g::Profile::Offline;
    let alice = world.connect("Alice");
    let alice_id = world.ids[alice].0;
    let told = |answer: &[Decoded]| {
        answer.iter().any(|m| {
            matches!(m, Decoded::ChatText { body, .. } if body == "Offline: only bot and private rooms are playable.")
        })
    };
    for play in [request::ranking(ROOM_PLAY, 1), request::play(1)] {
        world.take(alice);
        world.ask(alice, play);
        world.advance(Duration::from_secs(1));
        let answer = world.take(alice);
        assert!(told(&answer), "{answer:?}");
        assert_eq!(denial(&answer, 0x2F), None);
        assert!(world.core.rooms.of(alice_id).is_none());
        assert_eq!(world.core.rooms.len(), 0, "no public or permanent room");
    }
    let (ticket, _) = play_vs_bots(&mut world, alice, 8, MapId::new(61));
    assert!(world.host.made.locked().iter().any(|(id, _)| *id == ticket));
}
