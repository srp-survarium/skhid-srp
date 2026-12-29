//! The API against a history kept in a temporary `srp.db`: each
//! endpoint's shape (`docs/notes/match_history.md`), what is never served,
//! and the refusals.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use serde_json::{Value, json};
use session::v026g::account::Account;
use session::v026g::clans::{Clan, Member, Rank, status};
use session::v026g::persist::history::{
    Counters, Earned, Eligibility, GearSlot, KitItem, MatchInfo, MatchKind, MatchRecord, PlayerLine,
    Outcome, PlayerRecord, Presence, Source, WeaponCounts, Winner,
};
use session::v026g::replays::{ReplayId, Replays};
use session::v026g::{GameAccounts, GameRepository, SqliteGameRepository};
use session::{Ban, SessionStore};
use survarium::v026g::maps::{GameMode, MapId};
use survarium::v026g::twist::LobbyMode;

use super::*;
use crate::{LiveMatch, LobbyLink, MatchCounter};

const NOW: u64 = 1_793_500_000;

struct Nothing;

impl LobbyLink for Nothing {
    fn account_changed(&self, _account_id: u32) {}
    fn set_admin_text(&self, _first: &str, _second: &str) {}
    fn clear_admin_text(&self) {}
    fn admin_text(&self) -> Option<(String, String)> {
        None
    }    fn game_night(&self, _: Option<session::v026g::game_night::GameNight>) {}
}

impl MatchCounter for Nothing {
    fn active_matches(&self) -> usize {
        0
    }
    fn live_matches(&self) -> Vec<LiveMatch> {
        Vec::new()
    }
    fn remove_player(&self, _account_id: u32) -> Option<u32> {
        None
    }
}

struct World {
    dir: std::path::PathBuf,
    store: SessionStore,
    game: Game,
    /// Alice's, Bob's and Carol's account ids.
    alice: u32,
    bob: u32,
    carol: u32,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A line of a match team 0 won.
fn line(team: u8, score: u64, kills: u64, deaths: u64) -> PlayerLine {
    PlayerLine {
        team,
        place: 1,
        seat: team,
        presence: Presence::Finished,
        outcome: if team == 0 {
            Outcome::Won
        } else {
            Outcome::Lost
        },
        score,
        kills,
        deaths,
        counters: Counters {
            assists: 4,
            headshots: 3,
            grenade_kills: 1,
            melee_kills: 0,
            batteries: 2,
            capture_hundredths: 0,
            artefacts: 1,
            shots: 400,
            hits: 100,
        },
        played_ms: 840_000,
        experience: Some(420),
    }
}

fn dict_id(name: &str) -> u16 {
    survarium::v026g::dictionary::Dictionary::shared()
        .item_named(name)
        .unwrap()
        .dict_id
}

/// A kit at `place` holding `held` (`(slot, item name)`), 14 kills of 400
/// shots, 100 of which hit.
fn kit(place: u8, held: &[(usize, &str)]) -> KitLine {
    KitLine {
        kit: place,
        counts: KitCounts {
            kills: 14,
            headshots: 3,
            shots: 400,
            hits: 100,
        },
        items: held
            .iter()
            .map(|&(slot, name)| KitItem {
                slot: GearSlot::of(slot).unwrap(),
                dict_id: dict_id(name),
            })
            .collect(),
    }
}

/// What Alice's games counted of the AK in a match, and under no weapon.
fn weapons() -> BTreeMap<u16, WeaponCounts> {
    BTreeMap::from([
        (
            0,
            WeaponCounts {
                deaths: 1,
                held_ms: 20_000,
                ..WeaponCounts::default()
            },
        ),
        (
            dict_id("ak_74u"),
            WeaponCounts {
                kills: 14,
                headshots: 3,
                wall_kills: 2,
                ricochet_kills: 1,
                deaths: 5,
                shots: 400,
                hits: 100,
                damage: 420_000,
                kill_distance_dm: 4_380,
                longest_kill_dm: 845,
                held_ms: 700_000,
            },
        ),
    ])
}

/// The fixtures' map: the test data's first of the protective device (a map it lacks is on
/// no board by map).
fn batteries_map() -> MapId {
    survarium::v026g::maps::playable_in(GameMode::Batteries).next().unwrap().id
}

fn record(kind: MatchKind, ended_at: u64, alice: u32, bob: u32) -> MatchRecord {
    MatchRecord {
        source: Source::Live,
        play: None,
        replay_id: ReplayId::new(
            0x1234,
            std::time::UNIX_EPOCH + std::time::Duration::from_secs(ended_at),
        ),
        kind,
        info: MatchInfo {
            ended_at,
            duration_ms: 844_500,
            map_id: batteries_map(),
            mode: LobbyMode::Plain(GameMode::Batteries),
            match_level: 12,
            winner: Winner::FirstTeam,
            team_points: [5, 3],
        },
        players: vec![
            PlayerRecord {
                account_id: alice,
                clan_id: Some(7),
                line: line(0, 310, 14, 6),
                kits: vec![kit(
                    0,
                    &[(0, "bm_helmet_1"), (2, "bm_torso_4"), (7, "ak_74u")],
                )],
                weapons: weapons(),
                whole: false,
                against_humans: None,
            },
            PlayerRecord {
                account_id: bob,
                clan_id: None,
                // 600 shots in three public matches: too few for the
                // accuracy list.
                line: PlayerLine {
                    presence: Presence::Left,
                    counters: Counters {
                        shots: 200,
                        hits: 50,
                        ..line(1, 100, 6, 14).counters
                    },
                    ..line(1, 100, 6, 14)
                },
                kits: vec![kit(1, &[(7, "uzi")])],
                weapons: BTreeMap::new(),
                whole: false,
                against_humans: None,
            },
        ],
    }
}

/// Alice (of clan SKH) and Bob, signed up with login names other than
/// their in-game names; three public matches, a private one and one
/// against bots. Carol, also of SKH, has never played and is still named
/// by her login.
fn world(name: &str) -> World {
    let dir = std::env::temp_dir().join(format!(
        "srp-web-history-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let store = SessionStore::new();
    let ip = "127.0.0.1".parse().unwrap();
    let digest = b"da39a3ee5e6b4b0d3255bfef95601890afd80709";
    let alice = store
        .sign_in_with_digest_from(&"alice_login".parse().unwrap(), digest, ip, Instant::now())
        .unwrap()
        .account_id();
    let bob = store
        .sign_in_with_digest_from(&"bob_login".parse().unwrap(), digest, ip, Instant::now())
        .unwrap()
        .account_id();
    let carol = store
        .sign_in_with_digest_from(&"carol_login".parse().unwrap(), digest, ip, Instant::now())
        .unwrap()
        .account_id();
    let mut repository = SqliteGameRepository::open_in(&dir).unwrap();
    repository.save(alice, &Account::new("Alice")).unwrap();
    repository.save(bob, &Account::new("Bob")).unwrap();
    repository
        .save(carol, &Account::new("carol_login"))
        .unwrap();
    repository
        .save_clan(&Clan {
            id: 7,
            name: "Skhid".to_owned(),
            tag: "SKH".to_owned(),
            registered: true,
            leader: alice,
            ranks: vec![Rank {
                name: "st_clan_rank_commander".to_owned(),
                permissions: u8::MAX,
                is_default: true,
            }],
            members: [alice, carol]
                .map(|account_id| Member {
                    account_id,
                    rank: 0,
                    status: status::ACCEPTED,
                })
                .to_vec(),
            daily_message: String::new(),
            experience: 0,
            money: 0,
        })
        .unwrap();
    for (kind, at) in [
        (MatchKind::Public(Eligibility::Counted), NOW - 3 * 86_400),
        (MatchKind::Public(Eligibility::Counted), NOW - 5_000),
        (MatchKind::Private, NOW - 2_000),
        (MatchKind::VsBots, NOW - 1_500),
        (MatchKind::Public(Eligibility::Counted), NOW - 1_000),
    ] {
        repository
            .record_match(&record(kind, at, alice, bob))
            .unwrap();
    }
    let accounts = Arc::new(GameAccounts::with_repository(Box::new(repository)).unwrap());
    let game = Game {
        accounts,
        lobby: Arc::new(Nothing),
        matches: Arc::new(Nothing),
        downloads: Arc::new(crate::Downloads::new(Vec::new(), None, None)),
        game_night_token: None,
        min_patch_revision: 0,
        replays: None,
        ranges: None,
        bots: None,
        results: Arc::new(session::v026g::rewards::Results::new()),
        pools: crate::Pools::every_playable(),
        bot_data: Default::default(),
    };
    World {
        dir,
        store,
        game,
        alice,
        bob,
        carol,
    }
}

impl World {
    fn get(&self, target: &str) -> (&'static str, Value) {
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let response = response(path, query, Lang::En, &self.store, &self.game, NOW);
        assert!(matches!(response.content_type, ContentType::Json));
        (
            response.status,
            serde_json::from_str(&response.body).unwrap(),
        )
    }

    fn ok(&self, target: &str) -> Value {
        let (status, body) = self.get(target);
        assert_eq!(status, "200 OK", "{target}: {body}");
        body
    }
}

fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

const TOTALS: [&str; 24] = [
    "accuracy",
    "artefacts",
    "assists",
    "batteries",
    "captures",
    "deaths",
    "experience",
    "experience_per_minute",
    "grenade_kills",
    "headshots",
    "hits",
    "kd",
    "kills",
    "kills_per_minute",
    "losses",
    "matches",
    "melee_kills",
    "mixed_matches",
    "played_s",
    "score",
    "score_avg",
    "shots",
    "win_rate",
    "wins",
];

const SUMMARY: [&str; 16] = [
    "duration_s",
    "eligibility",
    "ended_at",
    "id",
    "level",
    "map",
    "map_icon",
    "map_id",
    "map_key",
    "mode",
    "mode_url",
    "players",
    "replay_id",
    "rules",
    "team_points",
    "winner",
];

const LINE: [&str; 20] = [
    "accuracy",
    "artefacts",
    "assists",
    "batteries",
    "captures",
    "deaths",
    "experience",
    "grenade_kills",
    "headshots",
    "hits",
    "kd",
    "kills",
    "left",
    "melee_kills",
    "outcome",
    "place",
    "played_s",
    "score",
    "shots",
    "team",
];

fn sorted(lists: &[&[&'static str]]) -> Vec<&'static str> {
    let mut all: Vec<&str> = lists.iter().flat_map(|list| list.iter().copied()).collect();
    all.sort_unstable();
    all
}

#[test]
fn a_player_is_its_card_and_totals_of_public_matches() {
    let world = world("player");
    let body = world.ok("/api/history/player?name=alice");
    assert_eq!(
        keys(&body),
        ["experience", "level", "names", "player", "skills", "totals"]
    );
    assert_eq!(body["player"]["id"], world.alice);
    assert_eq!(body["player"]["name"], "Alice");
    assert_eq!(
        body["player"]["clan"],
        serde_json::json!({ "id": 7, "tag": "SKH" })
    );
    assert_eq!(keys(&body["totals"]), TOTALS);
    let totals = &body["totals"];
    assert_eq!(
        (totals["matches"].as_u64(), totals["wins"].as_u64()),
        (Some(3), Some(3))
    );
    assert_eq!(totals["kills"], 42);
    assert_eq!(totals["artefacts"], 3);
    assert_eq!(totals["kd"], 2.33);
    assert_eq!(totals["win_rate"], 1.0);
    assert_eq!(totals["score_avg"], 310.0);
    let by_id = world.ok(&format!("/api/history/player?id={}", world.bob));
    assert_eq!(by_id["player"]["name"], "Bob");
    assert_eq!(by_id["player"]["clan"], Value::Null);
    assert_eq!(by_id["totals"]["losses"], 3);
    // A login name is no player's name.
    assert_eq!(
        world.get("/api/history/player?name=alice_login").0,
        "404 Not Found"
    );
    assert_eq!(world.get("/api/history/player").0, "400 Bad Request");
    assert_eq!(world.get("/api/history/player?id=x").0, "400 Bad Request");
}

/// The "In matches" panel's rates: by the player's own time in its counted
/// public matches (14 minutes each of a match of 14:04.5), not the matches'
/// length; the private match and the one against bots are not in them.
#[test]
fn a_players_kills_and_experience_are_a_minute_of_its_time_in_matches() {
    let world = world("per-minute");
    let totals = &world.ok(&format!("/api/history/player?id={}", world.alice))["totals"];
    assert_eq!(totals["played_s"], 3 * 840);
    // 42 kills in 42 minutes.
    assert_eq!(totals["kills_per_minute"], 1.0);
    // 420 experience a match of 14 minutes.
    assert_eq!(totals["experience"], 3 * 420);
    assert_eq!(totals["experience_per_minute"], 30.0);
    let bob = &world.ok(&format!("/api/history/player?id={}", world.bob))["totals"];
    // 18 kills in 42 minutes: rounded to two places.
    assert_eq!(bob["kills_per_minute"], 0.43);
    // A match's line says what it paid.
    let matches = world.ok(&format!("/api/history/player/matches?id={}", world.alice));
    assert_eq!(matches["matches"][0]["experience"], 420);
}

/// No minute to divide by: no rate (the page's '—'); lines written before
/// the history kept experience count neither their experience nor their
/// time in it.
#[test]
fn a_rate_without_minutes_is_none_and_old_lines_are_left_out_of_experience() {
    let never = super::totals(&Totals::default());
    assert_eq!(never["kills_per_minute"], Value::Null);
    assert_eq!(never["experience_per_minute"], Value::Null);
    assert_eq!(never["experience"], 0);
    // An old match of 14 minutes and a new one of 10 that paid 500
    // (`persist::history` adds them up so, and tests it).
    let both = Totals {
        matches: 2,
        kills: 15,
        played_ms: 840_000 + 600_000,
        earned: Earned {
            experience: 500,
            played_ms: 600_000,
        },
        ..Totals::default()
    };
    let value = super::totals(&both);
    // 15 kills in 24 minutes; 500 experience in the 10 minutes that kept it.
    assert_eq!(value["kills_per_minute"], 0.63);
    assert_eq!(value["experience"], 500);
    assert_eq!(value["experience_per_minute"], 50.0);
    // An old line has no experience to show.
    let old = PlayerLine {
        experience: None,
        ..line(0, 300, 10, 2)
    };
    assert_eq!(line_fields(&old)["experience"], Value::Null);
}

#[test]
fn a_player_without_a_public_match_is_not_found() {
    let world = world("never-played");
    // Carol's name is her login: answered as if there were no Carol.
    let unknown = world.get("/api/history/player?name=nobody");
    assert_eq!(unknown.0, "404 Not Found");
    for target in [
        format!("/api/history/player?id={}", world.carol),
        "/api/history/player?name=carol_login".to_owned(),
        "/api/history/player?name=CAROL_LOGIN".to_owned(),
    ] {
        assert_eq!(world.get(&target), unknown, "{target}");
    }
    // Her lists are empty, as an unknown player's.
    for target in [
        format!("/api/history/player/matches?id={}", world.carol),
        format!("/api/history/player/days?id={}", world.carol),
        format!("/api/history/player/equipment?id={}", world.carol),
    ] {
        let body = world.ok(&target).to_string();
        assert!(!body.contains("carol"), "{target}: {body}");
    }
}

#[test]
fn a_players_matches_are_pages_of_its_public_ones() {
    let world = world("player-matches");
    let first = world.ok(&format!(
        "/api/history/player/matches?id={}&limit=2",
        world.alice
    ));
    assert_eq!(keys(&first), ["by", "matches", "next", "order"]);
    assert_eq!((&first["by"], &first["order"]), (&json!("ended"), &json!("desc")));
    let matches = first["matches"].as_array().unwrap();
    let ids: Vec<u64> = matches.iter().map(|m| m["id"].as_u64().unwrap()).collect();
    assert_eq!(
        ids,
        [5, 2],
        "the private and the bots' matches are not served"
    );
    assert_eq!(keys(&matches[0]), sorted(&[&SUMMARY, &LINE, &["kits"]]));
    assert_eq!(matches[0]["winner"], 0);
    assert_eq!(matches[0]["outcome"], "won");
    assert_eq!(matches[0]["duration_s"], 845);
    assert_eq!(matches[0]["team_points"], serde_json::json!([5, 3]));
    assert_eq!(matches[0]["eligibility"], "counted");
    assert_eq!(first["next"], 2);
    let last = world.ok(&format!(
        "/api/history/player/matches?id={}&limit=2&after=2",
        world.alice
    ));
    assert_eq!(last["matches"].as_array().unwrap().len(), 1);
    assert_eq!(last["next"], Value::Null);
    let bob = world.ok(&format!("/api/history/player/matches?id={}", world.bob));
    assert_eq!(bob["matches"][0]["left"], true);
    assert_eq!(bob["matches"][0]["outcome"], "lost");
    assert_eq!(
        world.get("/api/history/player/matches?id=1&limit=51").0,
        "400 Bad Request"
    );
    // By a column, either end first; an unknown one, or too far, is refused.
    for (order, sign) in [("desc", -1), ("asc", 1)] {
        let body = world.ok(&format!(
            "/api/history/player/matches?id={}&by=deaths&order={order}",
            world.alice
        ));
        let deaths: Vec<i64> = body["matches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["deaths"].as_i64().unwrap())
            .collect();
        assert_eq!(deaths.len(), 3);
        assert!(deaths.windows(2).all(|pair| sign * (pair[1] - pair[0]) >= 0), "{order}: {deaths:?}");
        assert_eq!(body["by"], "deaths");
    }
    for bad in ["by=name", "order=up", "after=10001"] {
        assert_eq!(
            world.get(&format!("/api/history/player/matches?id=1&{bad}")).0,
            "400 Bad Request",
            "{bad}"
        );
    }
}

#[test]
fn a_match_row_has_the_kits_used_and_their_items() {
    let world = world("kits");
    let body = world.ok(&format!(
        "/api/history/player/matches?id={}&limit=1",
        world.alice
    ));
    let row = &body["matches"][0];
    assert_eq!(
        (row["shots"].as_u64(), row["hits"].as_u64()),
        (Some(400), Some(100))
    );
    assert_eq!(row["accuracy"], 0.25);
    let kits = row["kits"].as_array().unwrap();
    assert_eq!(kits.len(), 1);
    assert_eq!(
        keys(&kits[0]),
        [
            "accuracy",
            "armour",
            "headshots",
            "hits",
            "kills",
            "kit",
            "shots",
            "weapons"
        ]
    );
    assert_eq!(kits[0]["kit"], 0);
    assert_eq!(kits[0]["kills"], 14);
    let weapons = kits[0]["weapons"].as_array().unwrap();
    assert_eq!(weapons.len(), 1);
    assert_eq!(keys(&weapons[0]), ["icon", "id", "key", "name", "slot"]);
    assert_eq!(weapons[0]["slot"], 7);
    assert_eq!(weapons[0]["id"], dict_id("ak_74u"));
    assert!(
        weapons[0]["name"]
            .as_str()
            .is_some_and(|name| !name.is_empty())
    );
    let armour: Vec<u64> = kits[0]["armour"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["slot"].as_u64().unwrap())
        .collect();
    assert_eq!(armour, [0, 2]);

    let shown = world.ok("/api/history/match?id=5");
    assert_eq!(shown["players"][1]["kits"][0]["kit"], 1);
    assert_eq!(
        shown["players"][1]["kits"][0]["weapons"][0]["id"],
        dict_id("uzi")
    );
}

#[test]
fn a_players_equipment_is_its_most_used_items() {
    let world = world("equipment");
    let body = world.ok(&format!("/api/history/player/equipment?id={}", world.alice));
    assert_eq!(keys(&body), ["armour", "weapons"]);
    let weapons = body["weapons"].as_array().unwrap();
    assert_eq!(weapons.len(), 1);
    // No kills or shots of an item: the game counts those by kit.
    assert_eq!(keys(&weapons[0]), ["icon", "id", "key", "matches", "name"]);
    assert_eq!(weapons[0]["key"], "ak_74u");
    assert_eq!(weapons[0]["id"], dict_id("ak_74u"));
    // Its three public matches: the private one and the bots' are not
    // counted.
    assert_eq!(weapons[0]["matches"], 3);
    assert_eq!(body["armour"].as_array().unwrap().len(), 2);
    let one = world.ok(&format!(
        "/api/history/player/equipment?id={}&limit=1",
        world.alice
    ));
    assert_eq!(one["armour"].as_array().unwrap().len(), 1);
    assert_eq!(
        world.get("/api/history/player/equipment?id=1&limit=51").0,
        "400 Bad Request"
    );
    assert_eq!(
        world.get("/api/history/player/equipment").0,
        "400 Bad Request"
    );
}

#[test]
fn a_players_weapons_are_what_its_games_counted() {
    let world = world("weapons");
    let body = world.ok(&format!("/api/history/player/weapons?id={}", world.alice));
    assert_eq!(keys(&body), ["by", "order", "weapons"]);
    let weapons = body["weapons"].as_array().unwrap();
    // The gun; not what was counted under no weapon.
    assert_eq!(weapons.len(), 1);
    assert_eq!(
        keys(&weapons[0]),
        [
            "accuracy",
            "damage",
            "deaths",
            "headshots",
            "held_s",
            "hits",
            "icon",
            "id",
            "kd",
            "key",
            "kill_distance_m",
            "kills",
            "kills_per_minute",
            "longest_kill_m",
            "matches",
            "name",
            "ricochet_kills",
            "shots",
            "wall_kills",
        ]
    );
    // Its three public matches added up: the private one and the bots'
    // are not.
    assert_eq!(
        weapons[0],
        json!({
            "id": dict_id("ak_74u"), "key": "ak_74u", "name": weapons[0]["name"],
            "icon": weapons[0]["icon"], "matches": 3, "kills": 42, "deaths": 15, "kd": 2.8,
            "kills_per_minute": 1.2, "headshots": 9,
            "wall_kills": 6, "ricochet_kills": 3, "shots": 1200, "hits": 300, "accuracy": 0.25,
            "damage": 126.0, "kill_distance_m": 31.3, "longest_kill_m": 84.5, "held_s": 2100,
        })
    );
    // Bob's games counted none.
    let bob = world.ok(&format!("/api/history/player/weapons?id={}", world.bob));
    assert_eq!(
        bob,
        json!({ "by": "kills", "order": "desc", "weapons": [] })
    );
    for by in [
        "kills",
        "kd",
        "kills_per_minute",
        "headshot_rate",
        "accuracy",
        "kill_distance",
        "wall_kills",
        "wall_kill_rate",
        "ricochet_kills",
        "held",
    ] {
        let sorted = world.ok(&format!(
            "/api/history/player/weapons?id={}&by={by}",
            world.alice
        ));
        assert_eq!(sorted["by"], by);
        let turned = world.ok(&format!(
            "/api/history/player/weapons?id={}&by={by}&order=asc",
            world.alice
        ));
        assert_eq!(turned["order"], "asc");
        assert_eq!(sorted["weapons"].as_array().unwrap().len(), weapons.len());
    }
    assert_eq!(
        world.get("/api/history/player/weapons?id=1&by=damage").0,
        "400 Bad Request"
    );
    assert_eq!(
        world.get("/api/history/player/weapons?id=1&limit=51").0,
        "400 Bad Request"
    );
    assert_eq!(world.get("/api/history/player/weapons").0, "400 Bad Request");
}

#[test]
fn a_players_days_add_up_by_day() {
    let world = world("days");
    let body = world.ok(&format!("/api/history/player/days?id={}", world.alice));
    let days = body["days"].as_array().unwrap();
    assert_eq!(days.len(), 2);
    assert_eq!(keys(&days[0]), sorted(&[&TOTALS, &["day"]]));
    assert_eq!(days[1]["matches"], 2);
    let today = world.ok(&format!(
        "/api/history/player/days?id={}&days=1",
        world.alice
    ));
    assert_eq!(today["days"].as_array().unwrap().len(), 1);
    assert_eq!(
        world.get("/api/history/player/days?id=1&days=91").0,
        "400 Bad Request"
    );
}

#[test]
fn matches_are_listed_and_shown_public_only() {
    let world = world("matches");
    let list = world.ok("/api/history/matches");
    let ids: Vec<u64> = list["matches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_u64().unwrap())
        .collect();
    assert_eq!(ids, [5, 2, 1]);
    assert_eq!(keys(&list["matches"][0]), SUMMARY);
    assert_eq!(list["next"], Value::Null);
    let clan = world.ok("/api/history/matches?clan=7&limit=1");
    assert_eq!(clan["matches"][0]["id"], 5);
    assert_eq!(clan["next"], 5);

    let shown = world.ok("/api/history/match?id=5");
    assert_eq!(keys(&shown), ["match", "players", "replay"]);
    assert_eq!(keys(&shown["match"]), SUMMARY);
    let players = shown["players"].as_array().unwrap();
    assert_eq!(players.len(), 2);
    assert_eq!(
        keys(&players[0]),
        sorted(&[&LINE, &["kits", "level", "player"]])
    );
    assert_eq!(players[0]["player"]["name"], "Alice");
    assert_eq!(players[1]["left"], true);
    for hidden in [3, 4, 99] {
        assert_eq!(
            world.get(&format!("/api/history/match?id={hidden}")).0,
            "404 Not Found"
        );
    }
}

#[test]
fn the_top_lists_leave_out_the_banned() {
    let world = world("top");
    let by_kills = world.ok("/api/history/top?by=kills");
    assert_eq!(by_kills["by"], "kills");
    let players = by_kills["players"].as_array().unwrap();
    assert_eq!(players.len(), 2);
    assert_eq!(keys(&players[0]), ["level", "player", "totals", "wall_kill_rate"]);
    assert_eq!(players[0]["wall_kill_rate"], json!(6.0 / 42.0));
    assert_eq!(players[1]["wall_kill_rate"], Value::Null);
    assert_eq!(players[0]["player"]["name"], "Alice");
    assert_eq!(world.ok("/api/history/top")["by"], "matches");
    assert_eq!(by_kills["order"], "desc");
    assert_eq!((&by_kills["after"], &by_kills["more"]), (&json!(0), &json!(false)));
    // A page at a time: the next one after the players already seen.
    let first = world.ok("/api/history/top?by=kills&limit=1");
    assert_eq!(first["more"], true);
    let second = world.ok("/api/history/top?by=kills&limit=1&after=1");
    assert_eq!((&second["after"], &second["more"]), (&json!(1), &json!(false)));
    assert_eq!(second["players"], json!([players[1]]));
    assert_eq!(
        world.get("/api/history/top?after=10001").0,
        "400 Bad Request"
    );
    // From the other end.
    let fewest = world.ok("/api/history/top?by=kills&order=asc");
    assert_eq!(fewest["order"], "asc");
    assert_eq!(fewest["players"][0]["player"]["name"], "Bob");
    assert_eq!(
        world.get("/api/history/top?by=kills&order=up").0,
        "400 Bad Request"
    );
    assert_eq!(world.ok("/api/history/clans?order=asc")["order"], "asc");
    // Too few matches yet for the average score's list.
    let by_average = world.ok("/api/history/top?by=score_avg");
    assert_eq!(by_average["by"], "score_avg");
    assert!(by_average["players"].as_array().unwrap().is_empty());
    for key in ["win_rate", "kd", "headshot_rate", "wall_kill_rate"] {
        let by_ratio = world.ok(&format!("/api/history/top?by={key}"));
        assert_eq!(by_ratio["by"], key);
        assert!(by_ratio["players"].as_array().unwrap().is_empty());
    }
    assert_eq!(world.get("/api/history/top?by=artefacts").0, "400 Bad Request");
    let accurate = world.ok("/api/history/top?by=accuracy");
    assert_eq!(accurate["by"], "accuracy");
    let players = accurate["players"].as_array().unwrap();
    assert_eq!(players.len(), 1, "Bob has too few shots");
    assert_eq!(players[0]["player"]["name"], "Alice");
    assert_eq!(players[0]["totals"]["shots"], 1200);
    assert_eq!(players[0]["totals"]["accuracy"], 0.25);

    world.store.ban_account(
        world.alice,
        Ban {
            until: None,
            reason: "secret reason".to_owned(),
            told: None,
        },
    );
    let by_kills = world.ok("/api/history/top?by=kills");
    let players = by_kills["players"].as_array().unwrap();
    assert_eq!(players.len(), 1);
    assert_eq!(players[0]["player"]["name"], "Bob");
    assert_eq!(
        world.get("/api/history/top?by=balance").0,
        "400 Bad Request"
    );
}

#[test]
fn the_days_leaders_and_the_all_time_totals() {
    let world = world("leaders");
    // Two of the three public matches ended today (UTC).
    let today = world.ok("/api/history/today");
    assert_eq!(keys(&today), ["leaders", "since"]);
    assert_eq!(today["since"], NOW - NOW % 86_400);
    assert_eq!(
        keys(&today["leaders"]),
        ["assists", "kills", "played_s", "score", "wins"]
    );
    let kills = today["leaders"]["kills"].as_array().unwrap();
    assert_eq!(kills.len(), 2);
    assert_eq!(keys(&kills[0]), ["player", "value"]);
    assert_eq!((&kills[0]["player"]["name"], &kills[0]["value"]), (&json!("Alice"), &json!(28)));
    assert_eq!(kills[1]["value"], 12);
    // As many of each list as asked, five without a word.
    let first = world.ok("/api/history/today?limit=1");
    assert_eq!(first["leaders"]["kills"], json!([kills[0]]));
    assert_eq!(world.ok("/api/history/today?limit=50")["leaders"], today["leaders"]);
    assert_eq!(world.get("/api/history/today?limit=51").0, "400 Bad Request");
    // Bob won nothing today: not on that list.
    assert_eq!(today["leaders"]["wins"].as_array().unwrap().len(), 1);
    world.store.ban_account(
        world.alice,
        Ban {
            until: None,
            reason: "secret reason".to_owned(),
            told: None,
        },
    );
    let kills = &world.ok("/api/history/today")["leaders"]["kills"];
    assert_eq!(kills.as_array().unwrap().len(), 1, "a banned account leads nothing");
    assert_eq!(kills[0]["player"]["name"], "Bob");

    let all = world.ok("/api/history/totals");
    assert_eq!(
        keys(&all),
        ["accuracy", "assists", "hits", "kills", "matches", "played_s", "players", "shots"]
    );
    assert_eq!((&all["players"], &all["matches"]), (&json!(2), &json!(3)));
    assert_eq!(all["kills"], 3 * (14 + 6));
}

/// The Maps and Modes boards add up the counted public matches of their
/// period: the private match and the one against bots are in neither.
#[test]
fn the_maps_and_modes_boards_are_the_periods_counted_matches() {
    let world = world("plays");
    let maps = world.ok("/api/history/maps");
    assert_eq!(keys(&maps), ["maps", "matches", "period"]);
    assert_eq!((maps["period"].as_str(), maps["matches"].as_u64()), (Some("all"), Some(3)));
    let map = &maps["maps"][0];
    assert_eq!(keys(map), ["duration_s", "map", "map_icon", "map_key", "matches", "modes", "sides"]);
    assert_eq!(map["sides"]["wins"], json!([3, 0]), "the map's team matches together");
    assert_eq!(map["duration_s"], 845, "the average, in whole seconds");
    let mode = &map["modes"][0];
    assert_eq!(
        keys(mode),
        ["duration_s", "map_key", "matches", "mode", "mode_url", "rules", "sides", "weathers"]
    );
    assert_eq!(mode["mode"], "Protective Device", "named by the code, not the game data");
    assert_eq!(mode["sides"]["wins"], json!([3, 0]));
    assert_eq!(mode["sides"]["win_rates"], json!([1.0, 0.0]));
    assert_eq!(
        keys(&mode["weathers"][0]),
        ["duration_s", "map_icon", "map_id", "map_key", "matches", "sides", "weather"]
    );
    assert_eq!(mode["weathers"][0]["map_id"], batteries_map().get());
    // The last 24 hours: the two of today.
    assert_eq!(world.ok("/api/history/maps?period=day")["matches"], 2);
    assert_eq!(world.ok("/api/history/maps?period=week")["matches"], 3);
    let modes = world.ok("/api/history/modes?period=week");
    assert_eq!(keys(&modes), ["matches", "modes", "pairs", "period", "step", "steps"]);
    assert_eq!(modes["modes"][0]["share"], 1.0);
    assert_eq!(modes["modes"][0]["trend"].as_array().unwrap().iter().filter_map(Value::as_u64).sum::<u64>(), 3);
    assert_eq!(modes["pairs"][0]["matches"], 3);
    assert_eq!(world.get("/api/history/modes?period=hour").0, "400 Bad Request");
    assert_eq!(world.get("/api/history/maps?period=year").0, "400 Bad Request");
}

#[test]
fn the_best_scores_are_of_the_period() {
    let world = world("best");
    let day = world.ok("/api/history/best");
    assert_eq!(day["period"], "day");
    let rows = day["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 4, "two public matches today, two players each");
    assert_eq!(
        keys(&rows[0]),
        [
            "deaths", "ended_at", "kills", "level", "map", "map_icon", "map_key", "match", "mode",
            "mode_url", "player", "rules", "score"
        ]
    );
    assert_eq!(rows[0]["score"], 310);
    let hour = world.ok("/api/history/best?period=hour");
    assert_eq!(hour["rows"].as_array().unwrap().len(), 2);
    assert_eq!(
        world.get("/api/history/best?period=week").0,
        "400 Bad Request"
    );
}

#[test]
fn the_best_scores_leave_out_the_banned() {
    let world = world("best-banned");
    world.store.ban_account(
        world.alice,
        Ban {
            until: None,
            reason: "secret reason".to_owned(),
            told: None,
        },
    );
    let day = world.ok("/api/history/best");
    let rows = day["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "Bob's two lines of today");
    for row in rows {
        assert_eq!(row["player"]["name"], "Bob");
    }
}

#[test]
fn clans_have_totals_and_members() {
    let world = world("clans");
    let list = world.ok("/api/history/clans");
    assert_eq!(list["by"], "matches");
    let clans = list["clans"].as_array().unwrap();
    assert_eq!(clans.len(), 1);
    assert_eq!(
        keys(&clans[0]),
        ["id", "level", "members", "name", "tag", "totals"]
    );
    assert_eq!(clans[0]["totals"]["matches"], 3);
    for key in ["level", "members", "wins", "kills"] {
        let by = world.ok(&format!("/api/history/clans?by={key}"));
        assert_eq!((&by["by"], &by["clans"]), (&json!(key), &list["clans"]));
    }
    // Three matches: too few for the ratios' lists, as a player's.
    for key in ["win_rate", "kd", "score_avg", "headshot_rate"] {
        let by = world.ok(&format!("/api/history/clans?by={key}"));
        assert_eq!(by["by"], key);
        assert!(by["clans"].as_array().unwrap().is_empty(), "{key}");
    }
    assert_eq!(world.get("/api/history/clans?by=accuracy").0, "400 Bad Request");

    let card = world.ok("/api/history/clan?tag=SKH");
    assert_eq!(keys(&card), ["clan", "members", "totals"]);
    assert_eq!(
        keys(&card["clan"]),
        ["id", "leader", "level", "members", "name", "tag"]
    );
    assert_eq!(card["clan"]["leader"]["name"], "Alice");
    let members = card["members"].as_array().unwrap();
    assert_eq!(
        keys(&members[0]),
        ["commander", "level", "player", "totals"]
    );
    assert_eq!(members[0]["commander"], true);
    // Carol, who never played, is counted but not listed.
    assert_eq!(card["clan"]["members"], 2);
    assert_eq!(members.len(), 1);
    assert_eq!(members[0]["player"]["name"], "Alice");
    assert_eq!(world.ok("/api/history/clan?id=7")["clan"]["tag"], "SKH");
    assert_eq!(world.get("/api/history/clan?id=8").0, "404 Not Found");
}

#[test]
fn nothing_private_is_ever_in_an_answer() {
    let world = world("private");
    world.store.ban_account(
        world.bob,
        Ban {
            until: None,
            reason: "secret reason".to_owned(),
            told: None,
        },
    );
    for target in [
        "/api/history/player?name=Bob".to_owned(),
        format!("/api/history/player/matches?id={}", world.bob),
        format!("/api/history/player/equipment?id={}", world.bob),
        "/api/history/match?id=5".to_owned(),
        "/api/history/matches".to_owned(),
        "/api/history/best".to_owned(),
        "/api/history/clan?id=7".to_owned(),
        "/api/history/top".to_owned(),
        "/api/history/bot-runs".to_owned(),
    ] {
        let body = world.ok(&target).to_string();
        for secret in [
            "_login",
            "127.0.0.1",
            "secret reason",
            "balance",
            "password",
        ] {
            assert!(!body.contains(secret), "{target}: {body}");
        }
    }
}

#[test]
fn an_unknown_endpoint_is_not_found_and_no_database_no_history() {
    let world = world("unknown");
    assert_eq!(world.get("/api/history/nothing").0, "404 Not Found");
    let game = Game {
        accounts: Arc::new(GameAccounts::new()),
        ..world.game.clone()
    };
    let response = response(
        "/api/history/matches",
        "",
        Lang::En,
        &world.store,
        &game,
        NOW,
    );
    assert_eq!(response.status, "503 Service Unavailable");
}

/// A made-up history for the local preview (`serve_wiki_preview`) and the
/// page's browser check (`scripts/wiki/check_history.mjs`), in a new `srp.db`
/// under `dir`: twelve players and Nova, who never played, six clans (RAD's
/// commander is Nova), and 23 public matches ending at `now`, written as srp
/// writes them: in the preview's team modes in turn (`PREVIEW_MODES`), on
/// their maps in turn, one a free-for-all, one a draw, one too short to count;
/// Yasen in the newest 15 only, with too few shots for the accuracy list
/// and no weapons counted;
/// Dub leaves every fifth; one weapon is gone from the game data; Sheep was
/// Baran, then Yahnia. The third has the longest name a player can choose
/// (the game's sixteen letters) and the longest tag (six), in the widest
/// capitals; the fifth's is as wide as the widest of the live server's
/// (181 px with its tag); five more are named as players there are. With a
/// `crowd`, as many more players, each with a few matches of today among
/// themselves (newer than the 23), twice as many matches of theirs over the
/// last twelve weeks in every mode (the Modes board's trend of all time),
/// and Sheep with a dozen more names left: for looking at long lists.
pub(crate) fn preview(dir: &std::path::Path, now: u64, crowd: u32) -> GameAccounts {
    const NAMES: [&str; 13] = [
        "Sheep",
        "bugz_bunny_95_",
        "ЩЮЖШЩЮЖШЩЮЖШЩЮЖШ",
        "Lys",
        "Длинноимённый_Сталкер",
        "fess",
        "Sova",
        "Ataman",
        "Lucia",
        "Ŗàmzęś",
        "Dub",
        "Yasen",
        "Nova",
    ];
    const FIRST: u32 = 1042;
    let mut repository = SqliteGameRepository::open_in(dir).unwrap();
    // Sheep had two names before.
    for name in ["Baran", "Yahnia"] {
        repository.save(FIRST, &Account::new(name)).unwrap();
    }
    for (index, name) in (0u16..).zip(NAMES) {
        let mut account = Account::new(name);
        if name != "Nova" {
            account.exp_total = 1_234_567 - 90_000 * u32::from(index);
        }
        // Kills and deaths by match level, for the formulas page's team card: made up, from
        // 0.5 to over 3 per death.
        account.level_stats = session::v026g::level_stats::LevelStats::from_rows((5..=15u8).map(|level| {
            let i = u32::from(index) + u32::from(level);
            (level, session::v026g::level_stats::KillsDeaths { kills: 20 + (i * 37) % 90, deaths: 20 + (i * 23) % 40 })
        }));
        // Sheep's build, for its Skills tab.
        if name == "Sheep" {
            *account.skills_mut() = vec![
                (101, 5), (102, 3), (103, 3), (104, 2), (105, 3), (109, 1), (201, 3), (204, 3), (209, 2),
            ];
            // And a kit, for its Equipment tab.
            dress(&mut account);
        }
        repository.save(FIRST + u32::from(index), &account).unwrap();
    }
    let clans = [
        (7, "Skhid", "SKH", vec![0, 4, 6]),
        (9, "Radianty", "RAD", vec![12, 3, 5]),
        (11, "Shyroki", "ЩЮЖШЩЮ", vec![2]),
        (13, "Dedki", "ДЕДКИ", vec![1]),
        (15, "Bots", "BOTS", vec![8]),
        (17, "Legion", "LEGION", vec![9]),
    ];
    for (id, name, tag, members) in &clans {
        repository
            .save_clan(&Clan {
                id: *id,
                name: (*name).to_owned(),
                tag: (*tag).to_owned(),
                registered: true,
                leader: FIRST + members[0],
                ranks: vec![Rank {
                    name: "st_clan_rank_commander".to_owned(),
                    permissions: u8::MAX,
                    is_default: true,
                }],
                members: members
                    .iter()
                    .map(|&index| Member {
                        account_id: FIRST + index,
                        rank: 0,
                        status: status::ACCEPTED,
                    })
                    .collect(),
                daily_message: String::new(),
                // Levels 5 to 7, for a list by level.
                experience: 15_000 * id,
                money: 0,
            })
            .unwrap();
    }
    let clan_of = |index: u32| {
        clans
            .iter()
            .find(|(_, _, _, members)| members.contains(&index))
            .map(|(id, ..)| *id)
    };
    let guns = ["ak_74u", "uzi"].map(dict_id);
    let armour = ["bm_helmet_1", "bm_torso_4"].map(dict_id);
    // No item of the game data.
    const GONE: u16 = 65_000;
    let maps: Vec<_> = survarium::v026g::maps::playable().collect();
    let map_of = |mode: GameMode, nth: usize| {
        let of_mode: Vec<_> = maps.iter().filter(|map| map.mode == mode).collect();
        of_mode[nth % of_mode.len()].id
    };
    // The modes the game data has maps of, of the preview's.
    let modes: Vec<GameMode> = PREVIEW_MODES
        .into_iter()
        .filter(|mode| maps.iter().any(|map| map.mode == *mode))
        .collect();
    let mut seed: u64 = 26;
    let mut random = |below: u64| {
        seed = (seed * 1_103_515_245 + 12_345) % 2_147_483_648;
        (seed / 65_536) % below
    };
    for i in 0..23u32 {
        let free_for_all = i == 2;
        let winner = match i {
            2 => Winner::Solo,
            4 => Winner::Draw,
            _ if random(2) == 0 => Winner::FirstTeam,
            _ => Winner::SecondTeam,
        };
        // The modes in turn, for the Maps and Modes boards: the batteries most.
        let mode = if free_for_all {
            GameMode::FreeForAll
        } else {
            modes[i as usize % modes.len()]
        };
        // The free-for-all was a Racket.
        let called = if free_for_all {
            LobbyMode::Racket
        } else {
            LobbyMode::Plain(mode)
        };
        let mut players: Vec<PlayerRecord> = (0..12u32)
            .filter(|&k| k != 11 || i >= 8)
            .map(|k| {
                let team = if free_for_all {
                    survarium::v026g::maps::free_for_all_team(k as usize)
                } else {
                    (k % 2) as u8
                };
                let (kills, deaths) = (random(18), 1 + random(12));
                let shots = if k == 11 {
                    3 * kills + 5
                } else {
                    22 * kills + 15 * random(9) + 20
                };
                let hits = shots * (18 + 3 * random(7)) / 100;
                let headshots = random(kills.max(1));
                let mut kits = vec![KitLine {
                    kit: 0,
                    counts: KitCounts {
                        kills,
                        headshots,
                        shots,
                        hits,
                    },
                    items: [
                        (0, armour[0]),
                        (2, armour[1]),
                        (7, if (i + k) % 9 == 0 { GONE } else { guns[(k % 2) as usize] }),
                    ]
                    .into_iter()
                    .chain((k % 3 == 0).then_some((10, guns[1])))
                    .map(|(slot, dict_id)| KitItem {
                        slot: GearSlot::of(slot).unwrap(),
                        dict_id,
                    })
                    .collect(),
                }];
                if (i + k) % 4 == 0 {
                    // A second kit took half of it.
                    let first = &mut kits[0].counts;
                    let half = KitCounts {
                        kills: first.kills / 2,
                        headshots: first.headshots / 2,
                        shots: first.shots / 4,
                        hits: first.hits / 4,
                    };
                    first.kills -= half.kills;
                    first.headshots -= half.headshots;
                    first.shots -= half.shots;
                    first.hits -= half.hits;
                    kits.push(KitLine {
                        kit: 2,
                        counts: half,
                        items: vec![KitItem {
                            slot: GearSlot::of(7).unwrap(),
                            dict_id: guns[((k + 1) % 2) as usize],
                        }],
                    });
                }
                // As the games would count it: a kit's gun has the kit's
                // kills and shots, and the rest follows from them.
                let mut weapons: BTreeMap<u16, WeaponCounts> = BTreeMap::new();
                // Yasen's games counted none.
                let counted = if k == 11 { &[][..] } else { &kits[..] };
                for (nth, line) in counted.iter().enumerate() {
                    let Some(gun) = line.items.iter().find(|item| item.slot.number() == 7) else {
                        continue;
                    };
                    let counts = &line.counts;
                    let longest = if counts.kills == 0 { 0 } else { 150 + random(900) };
                    let nearer = counts.kills.saturating_sub(1) * (longest / 3);
                    let of_gun = weapons.entry(gun.dict_id).or_default();
                    of_gun.kills += counts.kills;
                    of_gun.headshots += counts.headshots;
                    of_gun.wall_kills += counts.kills / 6;
                    of_gun.ricochet_kills += counts.kills / 9;
                    of_gun.deaths += if nth == 0 { deaths - deaths / 3 } else { deaths / 3 };
                    of_gun.shots += counts.shots;
                    of_gun.hits += counts.hits;
                    of_gun.damage += counts.hits * 2_300;
                    of_gun.kill_distance_dm += longest + nearer;
                    of_gun.longest_kill_dm = of_gun.longest_kill_dm.max(longest);
                    of_gun.held_ms += 300_000 + 1_000 * random(300);
                }
                PlayerRecord {
                    account_id: FIRST + k,
                    clan_id: clan_of(k),
                    line: PlayerLine {
                        team,
                        place: 0,
                        seat: k as u8,
                        presence: if k == 10 && i % 5 == 0 {
                            Presence::Left
                        } else {
                            Presence::Finished
                        },
                        outcome: Outcome::Neither,
                        score: 60 + 25 * kills + random(90),
                        kills,
                        deaths,
                        counters: Counters {
                            assists: random(6),
                            headshots,
                            grenade_kills: random(2),
                            melee_kills: u64::from(random(10) == 0),
                            batteries: if free_for_all { 0 } else { random(4) },
                            capture_hundredths: 0,
                            artefacts: u64::from((7 * i + 3 * k) % 4),
                            shots,
                            hits,
                        },
                        played_ms: if k == 10 && i % 5 == 0 { 300_000 } else { 780_000 },
                        experience: Some(900 + 40 * kills as u32 + random(300) as u32),
                    },
                    kits,
                    weapons,
                    whole: false,
                    against_humans: None,
                }
            })
            .collect();
        // Places and outcomes as `rewards` says them.
        let top_kills = players.iter().map(|player| player.line.kills).max();
        let lines: Vec<PlayerLine> = players.iter().map(|player| player.line).collect();
        for player in &mut players {
            let me = player.line;
            let rank = |line: &PlayerLine| {
                if free_for_all {
                    (line.kills, line.score)
                } else {
                    (line.score, 0)
                }
            };
            let ahead = lines.iter().filter(|them| {
                (free_for_all || them.team == me.team)
                    && (rank(them), me.seat) > (rank(&me), them.seat)
            });
            player.line.place = ahead.count() as u8 + 1;
            let won = me.presence == Presence::Finished
                && match winner {
                    Winner::FirstTeam => me.team == 0,
                    Winner::SecondTeam => me.team == 1,
                    Winner::Solo => Some(me.kills) == top_kills,
                    Winner::Draw | Winner::Unknown => false,
                };
            player.line.outcome = match winner {
                _ if won => Outcome::Won,
                Winner::Draw | Winner::Unknown => Outcome::Neither,
                _ => Outcome::Lost,
            };
        }
        let ended_at = now - u64::from(22 - i) * 5_400;
        let record = MatchRecord {
            source: Source::Live,
            play: None,
            replay_id: ReplayId::new(
                0x5E1A_0000 + i,
                std::time::UNIX_EPOCH + std::time::Duration::from_secs(ended_at - 900),
            ),
            kind: MatchKind::Public(if i == 6 {
                Eligibility::Short
            } else {
                Eligibility::Counted
            }),
            info: MatchInfo {
                ended_at,
                duration_ms: 600_000 + random(600) as u32 * 1_000,
                map_id: map_of(mode, i as usize),
                mode: called,
                match_level: 12,
                winner,
                team_points: match winner {
                    Winner::FirstTeam => [5, 2 + random(3) as u16],
                    Winner::SecondTeam => [1 + random(4) as u16, 5],
                    Winner::Draw => [3, 3],
                    Winner::Solo | Winner::Unknown => [0, 0],
                },
            },
            players,
        };
        repository.record_match(&record).unwrap();
    }
    // The crowd: its own matches of today, sixteen a match, each of them in
    // six or so, and a dozen more names Sheep left.
    if crowd > 0 {
        for nth in 0..12 {
            let name = format!("Baran{nth:02}");
            repository.save(FIRST, &Account::new(&name)).unwrap();
        }
        repository.save(FIRST, &Account::new("Sheep")).unwrap();
        let mut sheep = Account::new("Sheep");
        sheep.exp_total = 1_234_567;
        repository.save(FIRST, &sheep).unwrap();
    }
    const CROWD_FIRST: u32 = FIRST + 100;
    for index in 0..crowd {
        let mut account = Account::new(&format!("Stalker{:03}", index + 1));
        account.exp_total = 20_000 + 7_919 * index;
        repository.save(CROWD_FIRST + index, &account).unwrap();
    }
    for i in 0..(crowd * 6).div_ceil(16) {
        let winner = if random(2) == 0 {
            Winner::FirstTeam
        } else {
            Winner::SecondTeam
        };
        let players = (0..16u32.min(crowd))
            .map(|seat| {
                let (kills, deaths) = (random(22), 1 + random(12));
                let shots = 25 * kills + 15 * random(9) + 20;
                let team = (seat % 2) as u8;
                let won = (winner == Winner::FirstTeam) == (team == 0);
                PlayerRecord {
                    account_id: CROWD_FIRST + (i * 16 + seat * 7) % crowd,
                    clan_id: None,
                    line: PlayerLine {
                        team,
                        place: (seat / 2) as u8 + 1,
                        seat: seat as u8,
                        presence: Presence::Finished,
                        outcome: if won { Outcome::Won } else { Outcome::Lost },
                        score: 60 + 25 * kills + random(90),
                        kills,
                        deaths,
                        counters: Counters {
                            assists: random(8),
                            headshots: random(kills.max(1)),
                            grenade_kills: random(2),
                            melee_kills: 0,
                            batteries: random(4),
                            capture_hundredths: 0,
                            artefacts: random(3),
                            shots,
                            hits: shots * (18 + 3 * random(7)) / 100,
                        },
                        played_ms: 600_000 + 1_000 * random(300) as u32,
                        experience: Some(700 + 40 * kills as u32 + random(300) as u32),
                    },
                    kits: Vec::new(),
                    weapons: BTreeMap::new(),
                    whole: false,
                    against_humans: None,
                }
            })
            .collect();
        let ended_at = now - 60 * u64::from(i + 1);
        repository
            .record_match(&MatchRecord {
                source: Source::Live,
                play: None,
                replay_id: ReplayId::new(
                    0x5E1B_0000 + i,
                    std::time::UNIX_EPOCH + std::time::Duration::from_secs(ended_at - 900),
                ),
                kind: MatchKind::Public(Eligibility::Counted),
                info: MatchInfo {
                    ended_at,
                    duration_ms: 700_000,
                    map_id: map_of(GameMode::Batteries, i as usize),
                    mode: LobbyMode::Plain(GameMode::Batteries),
                    match_level: 12,
                    winner,
                    team_points: if winner == Winner::FirstTeam { [5, 3] } else { [2, 5] },
                },
                players,
            })
            .unwrap();
    }
    // The crowd's past: its matches of the last twelve weeks, more of them
    // lately, in every mode in turn, on each mode's maps (versions and
    // weathers) in turn; a draw in nine, a free-for-all's winner by kills.
    let past = crowd * 2;
    for i in 0..past {
        let mode = modes[(i as usize * 7 / 3) % modes.len()];
        let (mode, called) = if i % 11 == 5 {
            (GameMode::FreeForAll, LobbyMode::Plain(GameMode::FreeForAll))
        } else {
            (mode, LobbyMode::Plain(mode))
        };
        let winner = if mode == GameMode::FreeForAll {
            Winner::Solo
        } else if i % 9 == 4 {
            Winner::Draw
        } else if random(5) < 3 {
            Winner::FirstTeam
        } else {
            Winner::SecondTeam
        };
        let players = (0..12u32.min(crowd))
            .map(|seat| {
                let team = if mode == GameMode::FreeForAll {
                    survarium::v026g::maps::free_for_all_team(seat as usize)
                } else {
                    (seat % 2) as u8
                };
                let won = match winner {
                    Winner::FirstTeam => team == 0,
                    Winner::SecondTeam => team == 1,
                    Winner::Solo => seat == 0,
                    Winner::Draw | Winner::Unknown => false,
                };
                let (kills, deaths) = (random(20), 1 + random(12));
                PlayerRecord {
                    account_id: CROWD_FIRST + (i * 5 + seat * 3) % crowd,
                    clan_id: None,
                    line: PlayerLine {
                        team,
                        place: (seat / 2) as u8 + 1,
                        seat: seat as u8,
                        presence: Presence::Finished,
                        outcome: match winner {
                            _ if won => Outcome::Won,
                            Winner::Draw => Outcome::Neither,
                            _ => Outcome::Lost,
                        },
                        score: 60 + 25 * kills,
                        kills,
                        deaths,
                        counters: Counters::default(),
                        played_ms: 700_000,
                        experience: Some(800),
                    },
                    kits: Vec::new(),
                    weapons: BTreeMap::new(),
                    whole: false,
                    against_humans: None,
                }
            })
            .collect();
        // Older ones farther apart: the first twelve weeks ago, the last a day ago.
        let back = u64::from(past - i);
        let ended_at = now - DAY - back * back * 84 * DAY / u64::from(past * past);
        repository
            .record_match(&MatchRecord {
                source: Source::Live,
                play: None,
                replay_id: ReplayId::new(
                    0x5E1C_0000 + i,
                    std::time::UNIX_EPOCH + std::time::Duration::from_secs(ended_at - 900),
                ),
                kind: MatchKind::Public(Eligibility::Counted),
                info: MatchInfo {
                    ended_at,
                    duration_ms: 480_000 + 1_000 * random(900) as u32,
                    map_id: map_of(mode, (i * 5 / 3) as usize),
                    mode: called,
                    match_level: 12,
                    winner,
                    team_points: match winner {
                        Winner::FirstTeam => [5, random(5) as u16],
                        Winner::SecondTeam => [random(5) as u16, 5],
                        Winner::Draw => [3, 3],
                        Winner::Solo | Winner::Unknown => [0, 0],
                    },
                },
                players,
            })
            .unwrap();
    }
    preview_bot_runs(&mut repository, FIRST, now, &mut random);
    GameAccounts::with_repository(Box::new(repository)).unwrap()
}

/// The preview's matches against the server's bots (the Speedruns page),
/// after all the others: 40 on the first of the bots' maps the game data
/// has (the tests' has none of them: its batteries and Team Deathmatch
/// maps then), the first four most; solo runs of the first eight players,
/// every sixth a team run of two or three, every seventh on team 1 (a room
/// with bots), 6 or 8 a side, of revisions 86 to 88; every ninth lost, one
/// deserted and one with a late joiner (no runs).
fn preview_bot_runs(
    repository: &mut SqliteGameRepository,
    first: u32,
    now: u64,
    random: &mut dyn FnMut(u64) -> u64,
) {
    use session::v026g::persist::history::{Conditions, End, Play};
    let mut maps: Vec<(MapId, GameMode)> = session::v026g::pvb::MAPS
        .iter()
        .filter_map(|&id| survarium::v026g::maps::map_mode(id).map(|map| (id, map.mode)))
        .filter(|(_, mode)| mode.sides() == survarium::v026g::maps::Sides::Teams)
        .collect();
    if maps.is_empty() {
        maps = survarium::v026g::maps::playable()
            .filter(|map| matches!(map.mode, GameMode::Batteries | GameMode::TeamDeathmatch))
            .map(|map| (map.id, map.mode))
            .collect();
    }
    for i in 0..40u32 {
        let (map_id, mode) = maps[if i % 3 == 0 { i as usize } else { i as usize % 4 } % maps.len()];
        let party = match i % 6 {
            5 => 2 + (i % 2) as usize,
            _ => 1,
        };
        let side = u8::from(i % 7 == 6);
        let won = i % 9 != 4;
        let humans: Vec<PlayerRecord> = (0..party)
            .map(|nth| {
                let k = (i as usize + nth * 3) % 8;
                let kills = 8 + random(40);
                PlayerRecord {
                    account_id: first + k as u32,
                    clan_id: None,
                    line: PlayerLine {
                        team: side,
                        place: nth as u8 + 1,
                        seat: nth as u8,
                        presence: Presence::Finished,
                        outcome: if won { Outcome::Won } else { Outcome::Lost },
                        score: 25 * kills,
                        kills,
                        deaths: random(10),
                        counters: Counters::default(),
                        played_ms: 0,
                        experience: None,
                    },
                    kits: Vec::new(),
                    weapons: BTreeMap::new(),
                    // The 31st joined late.
                    whole: !(i == 30 && nth == 0),
                    against_humans: None,
                }
            })
            .collect();
        let played_ms = 190_000 + 1_000 * random(600) as u32 + 100 * random(10) as u32;
        let ended_at = now - DAY * u64::from(40 - i) / 3;
        repository
            .record_match(&MatchRecord {
                source: Source::Live,
                play: Some(Play {
                    played_ms,
                    // The 21st was deserted.
                    end: if i == 20 { End::Deserted } else if i % 11 == 3 { End::TimeLimit } else { End::ModeRule },
                    team_size: if i % 4 == 1 { 8 } else { 6 },
                    conditions: Conditions {
                        revision: std::num::NonZeroU8::new(86 + (i * 3 / 40) as u8),
                        gear_level: Some(5 + (i % 11) as u8),
                    },
                }),
                replay_id: ReplayId::new(
                    0x5E1D_0000 + i,
                    std::time::UNIX_EPOCH + std::time::Duration::from_secs(ended_at - 900),
                ),
                kind: MatchKind::VsBots,
                info: MatchInfo {
                    ended_at,
                    duration_ms: played_ms + 30_000,
                    map_id,
                    mode: LobbyMode::Plain(mode),
                    match_level: 12,
                    winner: if won == (side == 0) { Winner::FirstTeam } else { Winner::SecondTeam },
                    team_points: [0, 0],
                },
                players: humans,
            })
            .unwrap();
    }
}

/// The preview's team modes, in turn (those the game data has maps of: the
/// tests' has no Research, Freeze Tag or Artifact Hunt), the batteries most.
const PREVIEW_MODES: [GameMode; 8] = [
    GameMode::Batteries,
    GameMode::TeamDeathmatch,
    GameMode::Batteries,
    GameMode::Research,
    GameMode::FreezeTag,
    GameMode::ArtefactHunt,
    GameMode::Blackout,
    GameMode::TimedBatteries,
];

/// The preview's replays: under `dir`, the newest match's made (a file of a
/// few bytes, no game's), the one before it a kept recording nobody
/// converts (asked for, it stays `preparing`), the others none.
pub(crate) fn preview_replays(dir: &std::path::Path) -> Replays {
    use session::v026g::replays::{ReplaySettings, Sidecar, oldest_replayable_here};
    let settings = ReplaySettings {
        record_dir: dir.join("recordings"),
        replay_dir: dir.join("replays"),
        max_recording_bytes: 1 << 20,
        max_replay_bytes: 1 << 20,
    };
    std::fs::create_dir_all(&settings.record_dir).unwrap();
    std::fs::create_dir_all(&settings.replay_dir).unwrap();
    let replays = Replays::new(Some(settings), 6);
    let (made, kept) = (0x5E1A_0000 + 22, 0x5E1A_0000 + 21);
    let bytes = b"a made-up replay of the preview";
    std::fs::write(replays.sur_path(made).unwrap(), bytes).unwrap();
    let sidecar = Sidecar {
        match_id: made,
        size: bytes.len() as u64,
        sha256: "0".repeat(64),
        revisions: vec![Some(oldest_replayable_here(0))],
        account_ids: Vec::new(),
        made_at: 0,
    };
    std::fs::write(replays.json_path(made).unwrap(), sidecar.to_json()).unwrap();
    let recording = replays.settings().unwrap().record_dir.join(format!("rec026g_20261120-120000_{kept:08x}.srprec"));
    std::fs::write(recording, b"x").unwrap();
    replays.recording_kept(kept);
    replays
}

/// A match says whether it has a replay to ask for; the ask gives the
/// site's token of a made one, queues a kept recording, and knows no other.
#[test]
fn a_matchs_replay_is_asked_for_by_anyone() {
    let dir = std::env::temp_dir().join(format!("srp-web-history-replay-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let accounts = preview(&dir, NOW, 0);
    let replays = preview_replays(&dir);
    let ask = |target: &str, replays: Option<&Replays>| {
        let (path, query) = target.split_once('?').unwrap();
        let endpoint = Endpoint::parse(path, query).unwrap();
        answer(&endpoint, accounts.history().unwrap(), replays, &|_| false, &|_| None, &[], Lang::En, NOW)
    };
    let ok = |target: &str| ask(target, Some(&replays)).unwrap();
    assert_eq!(ok("/api/history/match?id=23")["replay"], true);
    assert_eq!(ok("/api/history/match?id=22")["replay"], true);
    assert_eq!(ok("/api/history/match?id=21")["replay"], false);
    let ready = ok("/api/history/replay?id=23");
    assert_eq!(keys(&ready), ["sha256", "size", "status", "url"]);
    assert_eq!(ready["status"], "ready");
    let url = ready["url"].as_str().unwrap();
    assert!(url.starts_with("/replays/") && url.len() == "/replays/".len() + 32);
    assert_eq!(ok("/api/history/replay?id=23")["url"], url, "the site's one token of the match");
    assert_eq!(ok("/api/history/replay?id=22"), json!({ "status": "preparing", "place": 1 }));
    assert_eq!(ok("/api/history/replay?id=21"), json!({ "status": "gone" }));
    assert!(matches!(ask("/api/history/replay?id=99", Some(&replays)), Err(Refusal::NotFound)));
    // A server without replays: none offered, and the ask says so.
    assert_eq!(ask("/api/history/match?id=23", None).unwrap()["replay"], false);
    assert_eq!(ask("/api/history/replay?id=23", None).unwrap(), json!({ "status": "off" }));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Speedruns page's runs over the preview's matches against bots, as srp
/// writes them: its runs only (not the deserted one, nor the one with a late
/// joiner), each best once, and its filters.
#[test]
fn the_bot_runs_are_the_whole_won_runs_by_time_and_all_by_kills() {
    let dir = std::env::temp_dir().join(format!(
        "srp-web-history-bot-runs-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let accounts = preview(&dir, NOW, 0);
    let history = accounts.history().unwrap();
    let ask = |target: &str| {
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let endpoint = Endpoint::parse(path, query).unwrap();
        answer(&endpoint, history, None, &|_| false, &|_| None, &[], Lang::En, NOW).unwrap()
    };
    let runs = |answer: &Value, list: &str| -> Vec<Value> {
        answer["maps"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|map| map[list].as_array().unwrap().clone())
            .collect()
    };
    let solo = ask("/api/history/bot-runs");
    assert_eq!(solo["runners"], "solo");
    assert_eq!(solo["revisions"], json!([88, 87, 86]));
    // Every size a match against bots can have, runs or not.
    let mut sizes = survarium::v026g::lobby::rooms::rules().pvb.sizes.clone();
    sizes.extend([6, 8]);
    sizes.sort_unstable();
    sizes.dedup();
    assert_eq!(solo["team_sizes"], json!(sizes));
    let map = &solo["maps"][0];
    for key in ["map", "map_key", "map_icon", "mode", "mode_url"] {
        assert!(!map[key].is_null(), "{key}: {map}");
    }
    let fastest = runs(&solo, "fastest");
    let kills = runs(&solo, "kills");
    assert!(!fastest.is_empty() && kills.len() >= fastest.len(), "losses count for kills too");
    assert!(fastest.iter().all(|run| run["won"] == true && run["party"] == 1));
    let run = &fastest[0];
    assert_eq!(
        keys(run),
        ["ended_at", "gear_level", "kills", "party", "players", "revision", "side", "team_size", "time_ms", "won"]
    );
    // None of the deserted 21st (ended 20 thirds of a day ago) nor the 31st's late joiner.
    let ended: Vec<u64> = kills.iter().map(|run| run["ended_at"].as_u64().unwrap()).collect();
    for nth in [20, 30] {
        assert!(!ended.contains(&(NOW - DAY * (40 - nth) / 3)), "{nth}");
    }
    // A board's list: each player once, the fastest first.
    for map in solo["maps"].as_array().unwrap() {
        let list = map["fastest"].as_array().unwrap();
        let ids: Vec<&Value> = list.iter().map(|run| &run["players"][0]["id"]).collect();
        let unique: std::collections::BTreeSet<String> = ids.iter().map(|id| id.to_string()).collect();
        assert_eq!(unique.len(), ids.len());
        assert!(list.windows(2).all(|pair| pair[0]["time_ms"].as_u64() <= pair[1]["time_ms"].as_u64()));
        // Its record held since the holder took it: at or before the record's run, none without one.
        for of in ["fastest", "kills"] {
            let since = map["held_since"][of].as_u64();
            let record = map[of][0]["ended_at"].as_u64();
            assert!(since.is_some() == record.is_some() && since <= record, "{of}: {map}");
        }
    }
    let team = ask("/api/history/bot-runs?runners=team");
    assert!(runs(&team, "kills").iter().all(|run| run["party"].as_u64().unwrap() >= 2));
    assert!(!runs(&team, "kills").is_empty());
    let narrowed = ask("/api/history/bot-runs?revision=88&team_size=8");
    assert!(runs(&narrowed, "kills").iter().all(|run| run["revision"] == 88 && run["team_size"] == 8));
    for bad in ["runners=duo", "revision=0", "team_size=x"] {
        assert!(Endpoint::parse("/api/history/bot-runs", bad).is_err(), "{bad}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The preview's history is one the API serves whole.
#[test]
fn the_previews_history_is_served() {
    let dir = std::env::temp_dir().join(format!(
        "srp-web-history-preview-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let accounts = preview(&dir, NOW, 0);
    let history = accounts.history().unwrap();
    let ask = |target: &str| {
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let endpoint = Endpoint::parse(path, query).unwrap();
        answer(&endpoint, history, None, &|_| false, &|_| None, &[], Lang::En, NOW).unwrap()
    };
    assert_eq!(ask("/api/history/top")["players"].as_array().unwrap().len(), 12);
    assert_eq!(ask("/api/history/matches?limit=50")["matches"].as_array().unwrap().len(), 23);
    let free = ask("/api/history/match?id=3");
    assert_eq!(free["match"]["winner"], "free_for_all");
    let places: Vec<u64> = free["players"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["place"].as_u64().unwrap())
        .collect();
    let mut sorted = places.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, (1..=11).collect::<Vec<u64>>(), "placed among everyone");
    assert_eq!(ask("/api/history/match?id=7")["match"]["eligibility"], "short");
    // The Maps and Modes boards have the modes in turn: the 22 counted.
    let modes = ask("/api/history/modes");
    assert_eq!(modes["matches"], 22);
    // The tests' game data: the batteries (both), Team Deathmatch, Blackout and the Racket.
    assert!(modes["modes"].as_array().unwrap().len() >= 5, "{modes}");
    let maps = ask("/api/history/maps");
    let of_modes: Vec<&Value> = maps["maps"].as_array().unwrap().iter().flat_map(|map| map["modes"].as_array().unwrap()).collect();
    assert!(of_modes.iter().any(|mode| mode["sides"].is_null()), "the free-for-all");
    assert!(of_modes.iter().any(|mode| mode["sides"]["draws"] == 1), "the draw");
    // The clans by each column, most and fewest first.
    let value = |key: &str, clan: &Value| {
        let totals = &clan["totals"];
        match key {
            "level" | "members" => clan[key].as_f64().unwrap(),
            "headshot_rate" => {
                totals["headshots"].as_f64().unwrap() / totals["kills"].as_f64().unwrap().max(1.0)
            }
            _ => totals[key].as_f64().unwrap(),
        }
    };
    for key in [
        "matches", "level", "members", "wins", "win_rate", "kills", "kd", "score_avg", "headshot_rate",
    ] {
        for order in ["desc", "asc"] {
            let list = ask(&format!("/api/history/clans?by={key}&order={order}"));
            assert_eq!(list["by"], key);
            let values: Vec<f64> = list["clans"]
                .as_array()
                .unwrap()
                .iter()
                .map(|clan| value(key, clan))
                .collect();
            assert!(values.len() > 1, "{key}: {values:?}");
            // The answer's ratios are rounded to two places.
            let sorted = values.windows(2).all(|pair| match order {
                "desc" => pair[0] >= pair[1] - 0.006,
                _ => pair[0] <= pair[1] + 0.006,
            });
            assert!(sorted, "{key} {order}: {values:?}");
        }
    }
    // The item the game data no longer has (GONE, in some kits) is nobody's favourite.
    for player in ask("/api/history/top")["players"].as_array().unwrap() {
        let id = &player["player"]["id"];
        let favourites = ask(&format!("/api/history/player/equipment?id={id}"));
        let weapons = favourites["weapons"].as_array().unwrap();
        assert!(
            weapons.iter().all(|item| item["name"].is_string()),
            "{favourites}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The match page paints its teams as the Maps page does: the same two
/// colours, held together here.
#[test]
fn the_teams_colours_are_the_maps_pages() {
    let colour = |text: &'static str, name: &str| -> &'static str {
        let from = text.find(&format!("{name}:")).unwrap_or_else(|| panic!("{name}"));
        let value = text[from + name.len() + 1..].trim_start();
        &value[..7]
    };
    let maps = include_str!("../../maps/maps.html");
    for team in ["--team0", "--team1"] {
        assert_eq!(colour(STYLE, team), colour(maps, team), "{team}");
        assert!(colour(STYLE, team).starts_with('#'));
    }
}

/// Every map a match can be played on has the rooms' picture of it, and the
/// history gives its address.
#[test]
fn a_match_has_its_maps_picture_as_the_rooms_draw_it() {
    for map in survarium::v026g::maps::playable() {
        let key = format!("{}_{}", map.level, map.weather);
        let url = icons::url(IconSet::Map, &key).unwrap_or_else(|| panic!("no picture {key}"));
        let path = url.split_once("?v=").unwrap().0;
        assert!(icons::file(path).is_some_and(|(_, bytes)| !bytes.is_empty()), "{path}");
    }
    let dir = std::env::temp_dir().join(format!("srp-web-history-map-picture-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let accounts = preview(&dir, NOW, 0);
    let endpoint = Endpoint::parse("/api/history/matches", "limit=50").unwrap();
    let answer = answer(&endpoint, accounts.history().unwrap(), None, &|_| false, &|_| None, &[], Lang::En, NOW).unwrap();
    for played in answer["matches"].as_array().unwrap() {
        assert!(played["map_icon"].as_str().unwrap().starts_with("/wiki/icons/maps/"));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Speedruns page is its own: its view and words; the stats page has
/// neither.
#[test]
fn the_speedruns_page_is_apart_from_the_stats() {
    let runs = speedruns_page(Lang::En, "").body;
    assert!(runs.contains("data-view=speedruns"));
    assert!(runs.contains("\"fastest\":\"Fastest win\""));
    let stats = page(Lang::En, "", "").body;
    assert!(!stats.contains("data-view"));
    assert!(!stats.contains("Fastest win"));
}

/// What [`dress`] put on an account.
pub(crate) struct Dressed {
    gun: u16,
    scope: u16,
    camo: u16,
    booster: u16,
    /// The gun's two rolled bonuses: one kind's strongest, another's weakest.
    best: u32,
    gain: u32,
    /// The jacket's rolled armour bonus (its card's armour line, property 6).
    armour: u32,
}

/// A kit as players make them, in the account's first place: a gun of the
/// game data with a scope it fits and a camouflage, two rolled bonuses, its
/// ammunition, a helmet and a jacket with an armour roll, a booster in a pocket.
pub(crate) fn dress(account: &mut Account) -> Dressed {
    use session::v026g::account::{KIT_SLOTS, KitSlot, Upgrade};
    use survarium::v026g::dictionary::Dictionary;
    use survarium::v026g::item_params::{PocketShare, item_params};
    use survarium::v026g::lobby::FULL_CONDITION;
    use survarium::v026g::modifications::{self, Modifications};
    use survarium::v026g::{scopes, weapon_modules::Modules};

    let dictionary = Dictionary::shared();
    let live = |dict_id: u16| dictionary.item(dict_id).is_some();
    let first = |wanted: &dyn Fn(u16) -> bool| {
        dictionary
            .items
            .iter()
            .map(|item| item.dict_id)
            .find(|&dict_id| live(dict_id) && item_params(dict_id).is_some() && wanted(dict_id))
            .unwrap()
    };
    // A scope the game data fits to a gun (the tests' archive has no modules
    // table: an AK-74M and a scope).
    let (gun, scope) = scopes::pairs(dictionary, Modules::shared())
        .into_iter()
        .find(|&(gun, scope)| live(gun) && live(scope))
        .unwrap_or_else(|| {
            (
                dict_id("ak_74m"),
                first(&|dict_id| dictionary.item(dict_id).unwrap().category == scopes::SCOPE_CATEGORY),
            )
        });
    let camo = first(&|dict_id| dictionary.item(dict_id).unwrap().category == 25);
    let ammo = first(&|dict_id| dictionary.is_stack(dict_id) && dictionary.fits(dict_id, 8));
    let booster = first(&|dict_id| {
        dictionary.fits(dict_id, 13)
            && item_params(dict_id).unwrap().pocket_share == PocketShare::Whole
            && !item_params(dict_id).unwrap().default_modifications.is_empty()
    });
    // Two kinds the gun rolls, each its rows weakest first.
    let mut kinds: BTreeMap<u8, Vec<&modifications::Modification>> = BTreeMap::new();
    for row in Modifications::shared().candidates(gun, &[]) {
        kinds.entry(row.kind).or_default().push(row);
    }
    let mut kinds: Vec<Vec<&modifications::Modification>> = kinds
        .into_values()
        .filter(|rows| rows.len() > 1)
        .collect();
    for rows in &mut kinds {
        rows.sort_by(|a, b| a.shown.value.abs().total_cmp(&b.shown.value.abs()));
    }
    let best = kinds[0].last().unwrap().id;
    let gain = kinds[1][0].id;

    let mut give = |dict_id: u16, units: u32| {
        if dictionary.is_stack(dict_id) {
            account.add_to_stack(dict_id, units)
        } else {
            account.add_item(dict_id, FULL_CONDITION)
        }
    };
    let gun_id = give(gun, 1);
    let scope_id = give(scope, 1);
    let camo_id = give(camo, 1);
    let ammo_id = give(ammo, 300);
    let booster_id = give(booster, 2);
    let helmet_id = give(dict_id("bm_helmet_1"), 1);
    let torso_id = give(dict_id("scav_torso_4"), 1);
    // The third kit wears the whole Zubr UM-4 of the tests' sets (`game_data::TEST_SETS`): its bonus.
    let mut zubr = [None; KIT_SLOTS];
    for (slot, name) in [(0, "ren_helmet_6"), (2, "ren_torso_6"), (4, "ren_legs_6"), (5, "ren_gloves_6"), (6, "ren_boots_6")] {
        zubr[slot] = Some(KitSlot { item_id: give(dict_id(name), 1), count: 1 });
    }
    // The jacket's strongest armour roll (a vest whose lobby card has a line a zone of the body in the
    // released data, armour-zones-1: the roll is in each).
    let armour = Modifications::shared()
        .candidates(dict_id("scav_torso_4"), &[])
        .into_iter()
        .filter(|row| row.shown.property == 6)
        .max_by(|a, b| a.shown.value.total_cmp(&b.shown.value))
        .unwrap()
        .id;
    account.item_mut(torso_id).unwrap().modifications = vec![(armour, false)];
    let item = account.item_mut(gun_id).unwrap();
    item.modifications = vec![(best, false), (gain, false)];
    item.upgrades = vec![
        Upgrade {
            id: scope_id,
            a: u32::from(scope),
            value: 0,
            param: scopes::SCOPE_SLOT,
        },
        Upgrade {
            id: camo_id,
            a: u32::from(camo),
            value: 0,
            param: modifications::WEAPON_CAMO_SLOT,
        },
    ];
    let kit = &mut account.kits[0];
    kit.name = "Night raid".to_owned();
    for (slot, item_id, count) in [
        (0, helmet_id, 1),
        (2, torso_id, 1),
        (7, gun_id, 1),
        (8, ammo_id, 120),
        (13, booster_id, 1),
    ] {
        kit.slots[slot] = Some(KitSlot { item_id, count });
    }
    account.kits[2].slots = zubr;
    Dressed {
        gun,
        scope,
        camo,
        booster,
        best,
        gain,
        armour,
    }
}

#[test]
fn a_players_kits_are_what_the_games_information_window_shows() {
    use session::v026g::{matchmaking, wire};
    let world = world("kits");
    let account = world.game.accounts.get(world.alice).unwrap();
    let dressed = dress(&mut account.locked());
    let body = world.ok(&format!("/api/history/player/kits?id={}", world.alice));
    let kits = body["kits"].as_array().unwrap();
    assert_eq!(kits.len(), 3);
    let kit = &kits[0];
    assert_eq!(kit["name"], "Night raid");
    let locked = account.locked().clone();
    assert_eq!(kit["level"], EquipmentLevel::from_grade(matchmaking::kit_level(&locked, &locked.kits[0])).number());
    // The gun: its modules unpacked from the game's records, its bonuses in
    // the lobby's colours, its rounds.
    let gun = &kit["weapons"][0];
    assert_eq!(gun["item"]["id"], dressed.gun);
    assert_eq!(gun["item"]["wiki"], "weapons");
    assert_eq!(gun["item"]["custom_name"], Value::Null);
    let modules: Vec<(&str, &str)> = gun["item"]["modules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|module| (module["label"].as_str().unwrap(), module["name"].as_str().unwrap()))
        .collect();
    let scope_name = modifiers::item_name(Lang::En, dressed.scope);
    let camo_name = modifiers::item_name(Lang::En, dressed.camo);
    assert_eq!(
        modules,
        [
            (modifiers::text(Lang::En, "st_srp_scope_slot").as_str(), scope_name.as_str()),
            (modifiers::text(Lang::En, "st_filter_camo").as_str(), camo_name.as_str()),
        ]
    );
    let table = survarium::v026g::modifications::Modifications::shared();
    let rolled = gun["item"]["bonuses"]["rolled"].as_array().unwrap();
    assert_eq!(rolled.len(), 2, "its two rolled bonuses, apart from its built-in ones");
    let value = |id: u32| {
        let shown = table.modification(id).unwrap().shown;
        let property = survarium::v026g::ui_properties::UiProperties::shared()
            .get(shown.property)
            .unwrap();
        modifiers::strength(Lang::En, property, shown.value)
    };
    assert_eq!(rolled[0]["value"], value(dressed.best));
    assert_eq!(rolled[0]["tone"], "best");
    assert_eq!(rolled[1]["value"], value(dressed.gain));
    assert_eq!(rolled[1]["tone"], "gain");
    assert_eq!(gun["ammo"][0]["count"], 120);
    // The armour by its slots' names; the booster's bonuses built in, gold (its own rule).
    let armour: Vec<&str> = kit["armour"]
        .as_array()
        .unwrap()
        .iter()
        .map(|piece| piece["label"].as_str().unwrap())
        .collect();
    assert_eq!(
        armour,
        [
            modifiers::text(Lang::En, "st_filter_helmet"),
            modifiers::text(Lang::En, "st_filter_body_armor")
        ]
    );
    // The jacket's card has its lobby card's lines, the weight last, its armour (each zone's) with its roll.
    let jacket = &kit["armour"][1]["item"];
    let cfg = &survarium::v026g::dictionary::Dictionary::shared().item(dict_id("scav_torso_4")).unwrap().cfg_name;
    let lines = crate::supplies::card_lines(cfg);
    let stats = jacket["stats"].as_array().unwrap();
    let names: Vec<&str> = stats.iter().map(|line| line["name"].as_str().unwrap()).collect();
    let expected: Vec<String> = lines.iter().map(|line| modifiers::property_name(Lang::En, line.property)).collect();
    assert_eq!(names, expected);
    assert_eq!(lines.last().unwrap().property.id, 15, "the weight last");
    let roll = table.modification(dressed.armour).unwrap().shown.value;
    for (line, shown) in lines.iter().zip(stats) {
        let armour = line.property.id == 6 || (194..=201).contains(&line.property.id);
        let (value, tone) = if armour { (line.value + roll, json!("gain")) } else { (line.value, Value::Null) };
        assert_eq!(shown["value"], crate::supplies::value(Lang::En, &crate::supplies::CardLine { property: line.property, value }), "{}", shown["name"]);
        assert_eq!(shown["tone"], tone, "{}", shown["name"]);
    }
    assert!(lines.iter().any(|line| line.property.id == 6 || line.property.id == 194), "an armour line");
    let booster = &kit["pockets"][0]["item"];
    assert_eq!(booster["id"], dressed.booster);
    let built_in = booster["bonuses"]["built_in"].as_array().unwrap();
    assert!(!built_in.is_empty(), "a booster's bonuses are its config's");
    assert!(built_in.iter().all(|bonus| bonus["tone"] == "best" || bonus["tone"] == "loss"));
    assert_eq!(booster["bonuses"]["rolled"], json!([]));
    // The two empty kits are there, as in the game.
    assert_eq!(kits[1]["name"], Value::Null);
    assert_eq!(kits[1]["weapons"], json!([]));
    // Every item the game's window gets (its `93`) is on the page, nothing else.
    let mut sent: Vec<u64> = wire::account_body(&locked)
        .items
        .iter()
        .map(|item| u64::from(item.dict_id))
        .collect();
    let mut shown: Vec<u64> = Vec::new();
    for kit in kits {
        let items = kit["weapons"].as_array().unwrap().iter().flat_map(|weapon| {
            std::iter::once(&weapon["item"])
                .chain(weapon["ammo"].as_array().unwrap().iter().map(|row| &row["item"]))
        });
        // A quick place holds an item, or is empty or a container; a covered slot shows the piece
        // that covers it.
        let rest = ["armour", "pockets", "ammo"].into_iter().flat_map(|list| {
            kit[list]
                .as_array()
                .unwrap()
                .iter()
                .filter(|row| row["covered"] != true)
                .filter_map(|row| row.get("item"))
        });
        shown.extend(items.chain(rest).map(|item| item["id"].as_u64().unwrap()));
    }
    sent.sort_unstable();
    shown.sort_unstable();
    assert_eq!(shown, sent);
    assert!(!body.to_string().contains("item_id"));
    // Only a player the site shows: Carol has no public match.
    assert_eq!(
        world.get(&format!("/api/history/player/kits?id={}", world.carol)).0,
        "404 Not Found"
    );
    assert_eq!(world.get("/api/history/player/kits?id=999999").0, "404 Not Found");
    assert_eq!(world.get("/api/history/player/kits").0, "400 Bad Request");
}
