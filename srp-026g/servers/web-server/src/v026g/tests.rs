//! The 0.26g page against a store and 0.26g accounts in memory, with a
//! lobby link that records what it is told.

use sha1::Digest as _;
use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use session::v026g::GameAccounts;
use session::{LockExt, Net, SessionStore, SignInError};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::lobby::FULL_CONDITION;

use super::{Game, GameNight, LobbyLink, level_start};
use crate::{Lang, Request, Web};

/// SHA-1 as the 0.26g client sends a password: 40 lower-case hex
/// characters (what the login server keeps the argon2id hash of).
fn sha1_hex(bytes: &[u8]) -> Vec<u8> {
    let digest: String = sha1::Sha1::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert!(session::password::is_sha1_digest(digest.as_bytes()));
    digest.into_bytes()
}

#[derive(Default)]
struct Told {
    changed: Mutex<Vec<u32>>,
    text: Mutex<Option<(String, String)>>,
    cleared: AtomicU32,
    nights: Mutex<Vec<Option<GameNight>>>,
    matches: AtomicU32,
    live: Mutex<Vec<super::LiveMatch>>,
}

impl super::MatchCounter for Told {
    fn active_matches(&self) -> usize {
        self.matches.load(std::sync::atomic::Ordering::Relaxed) as usize
    }
    fn live_matches(&self) -> Vec<super::LiveMatch> {
        self.live.locked().clone()
    }
    fn remove_player(&self, _account_id: u32) -> Option<u32> {
        None
    }
}

impl LobbyLink for Told {
    fn account_changed(&self, account_id: u32) {
        self.changed.locked().push(account_id);
    }
    fn set_admin_text(&self, first: &str, second: &str) {
        *self.text.locked() = Some((first.to_owned(), second.to_owned()));
    }
    fn clear_admin_text(&self) {
        *self.text.locked() = None;
        self.cleared
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    fn admin_text(&self) -> Option<(String, String)> {
        self.text.locked().clone()
    }
    fn game_night(&self, night: Option<GameNight>) {
        self.nights.locked().push(night);
    }
}

struct World {
    web: Web,
    accounts: Arc<GameAccounts>,
    told: Arc<Told>,
}

fn world() -> World {
    world_with(GameAccounts::new())
}

#[test]
fn admin_rename_targets_an_id_is_free_and_keeps_an_audit() {
    let repository = session::v026g::persist::MemoryGameRepository::default();
    let world = world_with(GameAccounts::with_repository(Box::new(repository.clone())).unwrap());
    let id = world.player("Mamoru", "pw");
    let other = world.player("Other", "pw");
    let before = world.accounts.get(id).unwrap().locked().clone();
    let response = world.admin(&[
        ("tab", "rename"),
        ("rename_id", &id.to_string()),
        ("rename_name", "Mamoru_777"),
        ("rename_reason", "duplicate name"),
    ]);
    assert!(response.contains(&format!("Account #{id} renamed: Mamoru → Mamoru_777.")));
    let mut expected = before;
    expected.name = "Mamoru_777".into();
    assert_eq!(*world.accounts.get(id).unwrap().locked(), expected);
    assert_eq!(
        world.web.store.account(id).unwrap().locked().name(),
        "Mamoru_777"
    );
    assert_eq!(
        world.web.store.account(other).unwrap().locked().name(),
        "Other"
    );
    assert_eq!(
        world
            .web
            .store
            .sign_in_with_digest_from(
                &"Mamoru".parse().unwrap(),
                &sha1_hex(b"pw"),
                "127.0.0.1".parse().unwrap(),
                Instant::now()
            )
            .unwrap()
            .account_id(),
        id
    );
    assert_eq!(*world.told.changed.locked(), vec![id]);
    let actions = repository.all_admin_actions();
    assert_eq!(actions.len(), 1);
    assert_eq!(
        (
            actions[0].account_id,
            actions[0].kind.as_str(),
            actions[0].before.as_str(),
            actions[0].after.as_str()
        ),
        (id, "nickname", "Mamoru", "Mamoru_777")
    );
}

#[test]
fn admin_rename_refuses_bad_auth_names_ids_and_lookalikes() {
    let world = world();
    let id = world.player("Alice", "pw");
    world.player("sovspiranha", "pw");
    for (target, name, reason, token) in [
        (id.to_string(), "Alisa", "repair", "wrong"),
        (id.to_string(), "sоvspiranha", "repair", "tok"),
        (id.to_string(), "ab", "repair", "tok"),
        (id.to_string(), "Alisa", "", "tok"),
        ("ghost".into(), "Alisa", "repair", "tok"),
        ("4294967295".into(), "Alisa", "repair", "tok"),
    ] {
        let response = world.web.route(
            &post(
                "/hidden",
                &[
                    ("tab", "rename"),
                    ("rename_id", &target),
                    ("rename_name", name),
                    ("rename_reason", reason),
                    ("token", token),
                ],
            ),
            "t",
        );
        assert!(!response.body.contains(" renamed: "));
        assert_eq!(
            world.web.store.account(id).unwrap().locked().name(),
            "Alice"
        );
    }
    assert!(world.told.changed.locked().is_empty());
    let mut request = post(
        "/hidden",
        &[
            ("tab", "rename"),
            ("rename_id", &id.to_string()),
            ("rename_name", "Alisa"),
            ("rename_reason", "repair"),
            ("token", "tok"),
        ],
    );
    request.client = Some("192.0.2.10".parse().unwrap());
    assert_eq!(world.web.route(&request, "t").status, "404 Not Found");
    assert_eq!(
        world.web.store.account(id).unwrap().locked().name(),
        "Alice"
    );
}

#[test]
fn the_admin_makes_an_account_while_sign_ups_are_closed_and_audits_it() {
    let repository = session::v026g::persist::MemoryGameRepository::default();
    let world = world_with(GameAccounts::with_repository(Box::new(repository.clone())).unwrap());
    world.player("Existing", "pw");
    world.web.store.set_registrations_open(false);
    let make = |login: &str, name: &str, reason: &str| {
        world.admin(&[
            ("tab", "new"),
            ("new_login", login),
            ("new_name", name),
            ("new_reason", reason),
        ])
    };
    let made = make("Newcomer@Mail.example", "", "asked on the forum");
    let id = world
        .web
        .store
        .account_id_by_name("newcomer@mail.example")
        .unwrap();
    assert!(
        made.contains(&format!(
            "Account #{id} made: user name newcomer@mail.example, shown as Newcomer."
        )),
        "{made}"
    );
    // Listed as waiting for its first sign-in.
    assert!(made.contains("Not signed in yet"), "{made}");
    assert!(made.contains(&format!("<tr><td>{id}</td><td>newcomer@mail.example</td><td>Newcomer</td><td>until ")));
    let actions = repository.all_admin_actions();
    assert_eq!(actions.len(), 1);
    assert_eq!(
        (
            actions[0].account_id,
            actions[0].kind.as_str(),
            actions[0].reason.as_str(),
            actions[0].account.as_str()
        ),
        (id, "account", "asked on the forum", "Newcomer")
    );
    assert!(actions[0].after.starts_with("newcomer@mail.example, unclaimed until "));

    // Refused: a taken user name, a bad one, a taken shown name, no reason,
    // a wrong token. Nothing made, nothing audited.
    for (login, name, reason, answer) in [
        ("EXISTING", "", "x", "An account signs in with that user name already."),
        ("", "", "x", "A user name: 1 to 99 bytes"),
        (&"y".repeat(100), "", "x", "A user name: 1 to 99 bytes"),
        ("fresh", "existing", "x", "lookalike is already taken"),
        ("fresh", "a b", "x", "Invalid nickname"),
        ("fresh", "", " ", "A reason is required."),
    ] {
        let refused = make(login, name, reason);
        assert!(refused.contains(answer), "{login:?}: {refused}");
    }
    let wrong = world.web.route(
        &post(
            "/hidden",
            &[("tab", "new"), ("new_login", "fresh"), ("new_reason", "x"), ("token", "bad")],
        ),
        "t",
    );
    assert!(!wrong.body.contains(" made: "));
    assert_eq!(world.web.store.account_id_by_name("fresh"), None);
    assert_eq!(repository.all_admin_actions().len(), 1);

    // Its first sign-in sets the password; it is listed no more.
    let first = world
        .web
        .store
        .sign_in_with_digest_from(
            &"newcomer@mail.example".parse().unwrap(),
            &sha1_hex(b"chosen"),
            "127.0.0.1".parse().unwrap(),
            Instant::now(),
        )
        .unwrap();
    assert_eq!(first.account_id(), id);
    assert_eq!(
        world.web.store.sign_in_with_digest_from(
            &"newcomer@mail.example".parse().unwrap(),
            &sha1_hex(b"other"),
            "127.0.0.1".parse().unwrap(),
            Instant::now(),
        ),
        Err(SignInError::WrongPassword)
    );
    assert!(!world.admin(&[("tab", "new")]).contains("Not signed in yet"));
}

/// The world with these 0.26g accounts (one kept in a repository: what is
/// written, and the audit trail).
fn world_with(accounts: GameAccounts) -> World {
    let accounts = Arc::new(accounts);
    let told = Arc::new(Told::default());
    let web = Web {
        store: Arc::new(SessionStore::new()),
        token: Some("tok".into()),
        admin_path: Some("/hidden".into()),
        admin_ips: vec![Net::parse("127.0.0.1").unwrap()],
        trust_proxy: false,
        token_failures: Mutex::new((0, None)),
        admin: crate::admin_auth::Gate::default(),
        connections: AtomicU32::new(0),
        downloads: AtomicU32::new(0),
        replay_downloads: AtomicU32::new(0),
        replay_failures: Mutex::new(std::collections::HashMap::new()),
        replay_asks: Mutex::new(std::collections::HashMap::new()),
        plans: Default::default(),
        game: Game {
            accounts: accounts.clone(),
            lobby: told.clone(),
            matches: told.clone(),
            downloads: Arc::new(crate::Downloads::new(Vec::new(), None, None)),
            game_night_token: None,
            min_patch_revision: 0,
            replays: None,
            ranges: None,
            bots: None,
            results: Arc::new(session::v026g::rewards::Results::new()),
            pools: crate::Pools::every_playable(),
            bot_data: Default::default(),
        },
    };
    World {
        web,
        accounts,
        told,
    }
}

impl World {
    /// An account as the 0.26g login server registers it (the digest of
    /// `password`), with its 0.26g state as the lobby makes it. Returns its
    /// id.
    fn player(&self, name: &str, password: &str) -> u32 {
        let id = self
            .web
            .store
            .sign_in_with_digest_from(
                &name.parse().unwrap(),
                &sha1_hex(password.as_bytes()),
                "127.0.0.1".parse().unwrap(),
                Instant::now(),
            )
            .unwrap()
            .account_id();
        self.accounts.get_or_create(id, name);
        id
    }

    fn balance(&self, id: u32) -> u32 {
        self.accounts.get(id).unwrap().locked().generic_money
    }

    fn admin(&self, fields: &[(&str, &str)]) -> String {
        let mut all = vec![("token", "tok")];
        all.extend_from_slice(fields);
        self.web.route(&post("/hidden", &all), "t").body
    }
}

fn post(path: &str, form: &[(&str, &str)]) -> Request {
    Request {
        method: "POST".into(),
        path: path.into(),
        target: path.into(),
        lang: Lang::En,
        forwarded: String::new(),
        range: String::new(),
        cookie: String::new(),
        encoding: crate::encoding::Encoding::Identity,
        client: Some("127.0.0.1".parse().unwrap()),
        form: form
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect(),
    }
}

fn get(path: &str) -> Request {
    Request {
        method: "GET".into(),
        ..post(path, &[])
    }
}

#[test]
fn the_admin_changes_money_and_the_account() {
    let world = world();
    let id = world.player("tester", "secret");
    // The stock account has no money (#1108): silver to take.
    world.accounts.get(id).unwrap().locked().generic_money = 2_000;
    let silver = world.balance(id);
    let refused = world.web.route(
        &post(
            "/hidden",
            &[("token", "bad"), ("user", "tester"), ("silver", "+9")],
        ),
        "t",
    );
    assert!(refused.body.contains("Wrong token"));
    assert_eq!(world.balance(id), silver);

    // Money is moderation's: a preview, then the confirm (`moderation`).
    let asked = [
        ("user", "tester"),
        ("silver", "-999999999"),
        ("money_reason", "test"),
    ];
    let preview = world.admin(&asked);
    assert_eq!(world.balance(id), silver);
    let plan = hidden(&preview, "money_plan");
    let mut confirm = asked.to_vec();
    confirm.extend([("money_plan", plan.as_str()), ("confirm", "1")]);
    let done = world.admin(&confirm);
    assert!(done.contains("tester: silver 2 000 → 0 (-2 000)"), "{done}");
    assert_eq!(world.balance(id), 0);
    assert_eq!(world.told.changed.locked()[..], [id]);

    // A level with experience on top, reputation.
    let done = world.admin(&[
        ("tab", "account"),
        ("acc_user", "tester"),
        ("level", "3"),
        ("experience", "+10"),
        ("faction", "2"),
        ("reputation", "+150"),
    ]);
    assert!(done.contains("level 3"), "{done}");
    assert!(!done.contains("premium"), "{done}");
    assert!(done.contains("Reputation with faction 2: 150"), "{done}");
    assert!(done.contains("value=account id=tab-account checked"));
    {
        let account = world.accounts.get(id).unwrap();
        let account = account.locked();
        assert_eq!(account.level(), 3);
        assert_eq!(account.exp_total, level_start(3) + 10);
        assert_eq!(account.reputation(2), 150);
    }
    // Taken back.
    let done = world.admin(&[
        ("tab", "account"),
        ("acc_user", "tester"),
        ("faction", "2"),
        ("reputation", "-1000"),
    ]);
    assert!(done.contains("Reputation with faction 2: 0"), "{done}");
    {
        let account = world.accounts.get(id).unwrap();
        let account = account.locked();
        assert_eq!(account.reputation(2), 0);
        assert_eq!(account.level(), 3);
    }
    // Wrong fields change nothing.
    for fields in [
        // One past the highest level, 105.
        [("level", "106"), ("faction", "")],
        [("level", ""), ("faction", "9")],
        [("experience", "x"), ("faction", "")],
        [("reputation", "+5"), ("faction", "")],
    ] {
        let mut all = vec![("tab", "account"), ("acc_user", "tester")];
        all.extend_from_slice(&fields);
        assert!(world.admin(&all).contains("whole numbers"), "{fields:?}");
    }
    assert!(
        world
            .admin(&[("tab", "account"), ("acc_user", "ghost"), ("level", "1")])
            .contains("No account has that id")
    );
    assert_eq!(world.told.changed.locked().len(), 3);
}

#[test]
fn a_level_under_the_spent_skill_points_is_refused() {
    let world = world();
    let id = world.player("skilled", "secret");
    {
        let account = world.accounts.get(id).unwrap();
        let mut account = account.locked();
        account.exp_total = level_start(5);
        // Spent in a build no loadout of its own carries yet: it counts all the same.
        let other = survarium::v026g::skills::BuildId::ALL[3];
        account.change_build(other, vec![(1, 4)], Vec::new(), survarium::v026g::skills::SkillsTree::shared());
        assert!(account.skills().is_empty());
    }
    let refused = world.admin(&[("tab", "account"), ("acc_user", "skilled"), ("level", "3")]);
    assert!(refused.contains("skill points"), "{refused}");
    assert_eq!(world.accounts.get(id).unwrap().locked().level(), 5);
    assert!(world.told.changed.locked().is_empty());
    let done = world.admin(&[("tab", "account"), ("acc_user", "skilled"), ("level", "4")]);
    assert!(done.contains("level 4"), "{done}");
}

#[test]
fn the_admin_gives_items_of_the_dictionary_only() {
    let world = world();
    let id = world.player("tester", "secret");
    let dictionary = Dictionary::shared();
    let owned = |dict_id: u16| -> Vec<u32> {
        let account = world.accounts.get(id).unwrap();
        let account = account.locked();
        account
            .inventory
            .iter()
            .filter(|item| item.dict_id == dict_id)
            .map(|item| item.condition_or_stack)
            .collect()
    };
    // The starter kit's pistol, an item that is no stack, and medkits, a stack.
    let weapon = dictionary.item_named("tt_33").unwrap().dict_id;
    let medkit = dictionary.item_named("medkit").unwrap().dict_id;
    let had = owned(weapon).len();
    let medkits = owned(medkit).first().copied().unwrap_or(0);

    let by_id = world.admin(&[
        ("tab", "item"),
        ("item_user", "tester"),
        ("item", &weapon.to_string()),
        ("count", "2"),
    ]);
    assert!(by_id.contains("given 2 of"), "{by_id}");
    let weapons = owned(weapon);
    assert_eq!(weapons.len(), had + 2);
    assert_eq!(weapons[weapons.len() - 1], FULL_CONDITION);

    // By name; a stack grows, it is not a second instance.
    for count in ["30", "5"] {
        let by_name = world.admin(&[
            ("tab", "item"),
            ("item_user", "tester"),
            ("item", "medkit"),
            ("count", count),
        ]);
        assert!(by_name.contains(&format!("given {count} of")), "{by_name}");
    }
    assert_eq!(owned(medkit), [medkits + 35]);
    assert_eq!(world.told.changed.locked().len(), 3);

    // Ammunition is every account's: never given.
    let ammo = dictionary.item_named("ammo_7.62x25").unwrap().dict_id;
    let refused = world.admin(&[
        ("tab", "item"),
        ("item_user", "tester"),
        ("item", &ammo.to_string()),
        ("count", "30"),
    ]);
    assert!(refused.contains("ammunition is not given"), "{refused}");
    assert!(owned(ammo).is_empty());

    // An id the dictionary has not (the client would crash on it), and
    // counts out of range.
    let unknown = (1..u16::MAX)
        .find(|id| dictionary.item(*id).is_none())
        .unwrap();
    for (item, count, answer) in [
        (unknown.to_string(), "1", "No such item"),
        ("no_such_item".to_owned(), "1", "No such item"),
        (weapon.to_string(), "9", "count for this item is 1 to 8"),
        (weapon.to_string(), "0", "count for this item"),
        (
            medkit.to_string(),
            "100001",
            "count for this item is 1 to 100000",
        ),
    ] {
        let body = world.admin(&[
            ("tab", "item"),
            ("item_user", "tester"),
            ("item", &item),
            ("count", count),
        ]);
        assert!(body.contains(answer), "{item} x{count}: {body}");
    }
    assert_eq!(world.told.changed.locked().len(), 3);
    // Every id is still one the dictionary has, and the account is whole.
    let account = world.accounts.get(id).unwrap();
    let mut account = account.locked();
    assert!(
        account
            .inventory
            .iter()
            .all(|item| dictionary.item(item.dict_id).is_some())
    );
    assert!(!account.repair());
}

#[test]
fn the_admin_sets_and_clears_the_text_for_everyone() {
    let world = world();
    let shown = world.admin(&[
        ("tab", "text"),
        ("line1", "Restart at 20:00"),
        ("line2", "<b>"),
    ]);
    assert!(shown.contains("shown to everyone"), "{shown}");
    assert_eq!(
        world.told.admin_text(),
        Some(("Restart at 20:00".to_owned(), "<b>".to_owned()))
    );
    // The page shows what stands, escaped.
    assert!(shown.contains("Shown now:") && shown.contains("&lt;b&gt;"));
    // Too long for the client's buffers (a Cyrillic letter is 2 bytes).
    let long = "я".repeat(32);
    let refused = world.admin(&[("tab", "text"), ("line1", &long)]);
    assert!(refused.contains("at most 63 bytes"), "{refused}");
    assert_eq!(world.told.admin_text().unwrap().0, "Restart at 20:00");
    let cleared = world.admin(&[("tab", "text"), ("clear_text", "1")]);
    assert!(cleared.contains("The text is cleared"), "{cleared}");
    assert_eq!(world.told.admin_text(), None);
    // Without the token nothing is set.
    let refused = world.web.route(
        &post(
            "/hidden",
            &[("token", "bad"), ("tab", "text"), ("line1", "x")],
        ),
        "t",
    );
    assert!(refused.body.contains("Wrong token"));
    assert_eq!(world.told.admin_text(), None);
}

#[test]
fn bans_maintenance_and_registration_are_the_stores() {
    let world = world();
    let id = world.player("cheater", "secret");
    let session = world.web.store.create_session(id);
    let banned = world.admin(&[
        ("tab", "ban"),
        ("ban_user", "cheater"),
        ("hours", "2"),
        ("reason", "test"),
    ]);
    assert!(
        banned.contains("cheater banned for 2 h; 1 session(s) ended"),
        "{banned}"
    );
    // The session the 0.26g lobby holds has ended (its link is signed out
    // on the lobby's next pass), and the 0.26g sign-in is refused.
    assert!(world.web.store.has_ended(session));
    let again = world.web.store.sign_in_with_digest_from(
        &"cheater".parse().unwrap(),
        &sha1_hex(b"secret"),
        "127.0.0.1".parse().unwrap(),
        Instant::now(),
    );
    assert_eq!(again, Err(SignInError::Banned));
    world.admin(&[("tab", "unban"), ("unban_user", "cheater")]);
    assert!(world.web.store.account_ban(id).is_none());

    world.admin(&[("tab", "maint"), ("minutes", "45")]);
    assert_eq!(world.web.store.minutes_to_maintenance(), Some(45));
    world.admin(&[("tab", "signups"), ("signups", "closed")]);
    let refused = world.web.store.sign_in_with_digest_from(
        &"late".parse().unwrap(),
        &sha1_hex(b"secret"),
        "127.0.0.1".parse().unwrap(),
        Instant::now(),
    );
    assert_eq!(refused, Err(SignInError::RegistrationsClosed));
}

#[test]
fn the_pages_are_the_026g_ones() {
    let world = world();
    let home = world.web.route(&get("/"), "t").body;
    // The exe has the server and memory built in and its language in Settings.
    assert!(!home.contains("-localization") && !home.contains("-mt_allocator"));
    assert!(!home.contains("-client") && !home.contains("0.21d") && !home.contains("0.21D"));
    assert!(home.contains("brings Survarium 0.26 back"));
    assert!(!home.contains("/exchange"));
    let admin = world.web.route(&get("/hidden"), "t");
    assert_eq!(admin.status, "200 OK");
    for tab in [
        "money", "ban", "unban", "bans", "maint", "signups", "account", "item", "items", "text",
    ] {
        assert!(admin.body.contains(&format!("id=tab-{tab}")), "{tab}");
    }
    let missing = world.web.route(&get("/nothing"), "t");
    assert_eq!(missing.status, "404 Not Found");
    assert!(missing.body.contains("Survarium 0.26g community server</title>"));
    let mut elsewhere = get("/hidden");
    elsewhere.client = "203.0.113.5".parse().ok();
    assert_eq!(world.web.route(&elsewhere, "t").status, "404 Not Found");
}

#[test]
fn public_stats_count_players_rooms_and_hosted_matches() {
    let mut world = world();
    // The endpoint is public even with the admin disabled.
    world.web.token = None;
    world.web.admin_path = None;
    let stats = || world.web.route(&get("/api/stats"), "t");
    assert_eq!(
        stats().body,
        r#"{"online":0,"registered":0,"matches":0,"rooms":0,"in_rooms":0,"queued":0,"last_match_ends_in":0,"normal_matches":0,"last_normal_match_ends_in":0}"#
    );
    let account = world.player("player-a", "test-password");
    let session = world.web.store.create_session(account);
    let hold = world.web.store.hold(session).unwrap();
    let second_session = world.web.store.create_session(account);
    let second_hold = world.web.store.hold(second_session).unwrap();
    // Multiple connections for one account count once.
    assert_eq!(
        stats().body,
        r#"{"online":1,"registered":1,"matches":0,"rooms":0,"in_rooms":0,"queued":0,"last_match_ends_in":0,"normal_matches":0,"last_normal_match_ends_in":0}"#
    );
    // The rooms as the lobby last counted them.
    world.web.store.set_room_counts(session::RoomCounts {
        rooms: 2,
        in_rooms: 3,
        queued: 1,
    });
    world
        .told
        .matches
        .store(2, std::sync::atomic::Ordering::Relaxed);
    let response = stats();
    assert_eq!(response.status, "200 OK");
    assert_eq!(response.content_type.as_str(), "application/json");
    assert_eq!(
        response.body,
        r#"{"online":1,"registered":1,"matches":2,"rooms":2,"in_rooms":3,"queued":1,"last_match_ends_in":0,"normal_matches":0,"last_normal_match_ends_in":0}"#
    );
    assert_eq!(world.web.store.match_count(), 0); // Use the host, not formed rosters.
    drop(hold);
    drop(second_hold);
    assert_eq!(
        stats().body,
        r#"{"online":0,"registered":1,"matches":2,"rooms":2,"in_rooms":3,"queued":1,"last_match_ends_in":0,"normal_matches":0,"last_normal_match_ends_in":0}"#
    );
    assert_eq!(
        world.web.route(&post("/api/stats", &[]), "t").status,
        "404 Not Found"
    );
}

/// `docs/notes/game-night.md`: the bot's form reaches the lobby with the
/// token alone, and the address does not exist without one set.
#[test]
fn the_game_night_is_told_with_its_token_only() {
    let mut world = world();
    let tell = |world: &World, form: &[(&str, &str)]| {
        world.web.route(&post(super::GAME_NIGHT, form), "t").status
    };
    assert_eq!(tell(&world, &[("token", ""), ("state", "none")]), "404 Not Found");
    world.web.game.game_night_token = Some("tok".to_owned());
    assert_eq!(world.web.route(&get(super::GAME_NIGHT), "t").status, "404 Not Found");
    for token in ["", "to", "tokk"] {
        assert_eq!(tell(&world, &[("token", token), ("state", "none")]), "403 Forbidden");
    }
    assert_eq!(tell(&world, &[("token", "tok"), ("state", "soon")]), "400 Bad Request");
    assert!(world.told.nights.locked().is_empty());
    let scheduled = [("token", "tok"), ("state", "scheduled"), ("start", "1798912800"), ("signed_up", "12")];
    assert_eq!(tell(&world, &scheduled), "200 OK");
    assert_eq!(tell(&world, &[("token", "tok"), ("state", "running"), ("signed_up", "13")]), "200 OK");
    assert_eq!(tell(&world, &[("token", "tok"), ("state", "none")]), "200 OK");
    assert_eq!(
        *world.told.nights.locked(),
        [
            Some(GameNight::Scheduled { start: 1798912800, signed_up: 12 }),
            Some(GameNight::Running { signed_up: 13 }),
            None,
        ]
    );
}

#[test]
fn public_stats_say_when_the_last_match_ends_at_the_latest() {
    use std::time::Duration;
    let world = world();
    let stats = || world.web.route(&get("/api/stats"), "t").body;
    let live = |phase, time_left: Option<Duration>| crate::LiveMatch {
        map_id: survarium::v026g::maps::MapId::new(117),
        kind: crate::LiveKind::Normal,
        phase,
        players: [4, 3],
        played: None,
        time_left,
        standing: None,
    };
    world
        .told
        .matches
        .store(3, std::sync::atomic::Ordering::Relaxed);
    // The longest time left of those in play, in whole seconds rounded up:
    // the launcher's "Time left".
    *world.told.live.locked() = vec![
        live(crate::LivePhase::Playing, Some(Duration::from_secs(120))),
        live(
            crate::LivePhase::Playing,
            Some(Duration::from_millis(299_200)),
        ),
        live(crate::LivePhase::Countdown, Some(Duration::from_secs(200))),
    ];
    assert_eq!(
        stats(),
        r#"{"online":0,"registered":0,"matches":3,"rooms":0,"in_rooms":0,"queued":0,"last_match_ends_in":300,"normal_matches":3,"last_normal_match_ends_in":300}"#
    );
    // One that has its result is about to go; one still loading has its
    // whole wait, countdown and match time ahead (5 + 20 + 900 s).
    *world.told.live.locked() = vec![
        live(crate::LivePhase::Over, Some(Duration::ZERO)),
        live(crate::LivePhase::Playing, Some(Duration::from_secs(60))),
    ];
    assert!(stats().contains(r#""last_match_ends_in":60,"#));
    world
        .told
        .live
        .locked()
        .push(live(crate::LivePhase::Gathering, None));
    assert!(stats().contains(r#""last_match_ends_in":925,"#));
    // A map the client does not have: the time every playable mode has.
    *world.told.live.locked() = vec![crate::LiveMatch {
        map_id: survarium::v026g::maps::MapId::new(0),
        ..live(crate::LivePhase::Gathering, None)
    }];
    assert!(stats().contains(r#""last_match_ends_in":925,"#));
    // Only an ended one: nothing to wait for.
    *world.told.live.locked() = vec![live(crate::LivePhase::Over, None)];
    assert_eq!(
        stats(),
        r#"{"online":0,"registered":0,"matches":3,"rooms":0,"in_rooms":0,"queued":0,"last_match_ends_in":0,"normal_matches":1,"last_normal_match_ends_in":0}"#
    );
}

/// A release that ends the matches against bots and of private rooms
/// waits for the normal ones alone: they are counted and timed apart.
#[test]
fn public_stats_say_the_normal_matches_apart() {
    use crate::{LiveKind, LivePhase};
    use session::v026g::match_kind::BotsFrom;
    use std::time::Duration;
    let world = world();
    let stats = || world.web.route(&get("/api/stats"), "t").body;
    let live = |kind, phase, left| crate::LiveMatch {
        map_id: survarium::v026g::maps::MapId::new(117),
        kind,
        phase,
        players: [4, 3],
        played: None,
        time_left: Some(Duration::from_secs(left)),
        standing: None,
    };
    world
        .told
        .matches
        .store(5, std::sync::atomic::Ordering::Relaxed);
    *world.told.live.locked() = vec![
        live(LiveKind::WithBots(BotsFrom::Play), LivePhase::Playing, 840),
        live(LiveKind::Normal, LivePhase::Playing, 300),
        live(LiveKind::PrivateRoom, LivePhase::Countdown, 900),
        live(LiveKind::Normal, LivePhase::Over, 0),
        live(LiveKind::Normal, LivePhase::Playing, 120),
    ];
    assert!(stats().ends_with(
        r#""last_match_ends_in":900,"normal_matches":3,"last_normal_match_ends_in":300}"#
    ));
    // Only matches against bots and of private rooms: none to wait for.
    *world.told.live.locked() = vec![
        live(LiveKind::WithBots(BotsFrom::Play), LivePhase::Playing, 840),
        live(LiveKind::PrivateRoom, LivePhase::Playing, 600),
    ];
    assert!(stats().ends_with(
        r#""last_match_ends_in":840,"normal_matches":0,"last_normal_match_ends_in":0}"#
    ));
}

#[test]
fn public_stats_http_has_json_headers_and_ignores_language() {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::Duration;
    let world = world();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        world.web.serve(stream);
    });
    let mut client = TcpStream::connect(address).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    client
        .write_all(b"GET /api/stats?lang=uk HTTP/1.0\r\n\r\n")
        .unwrap();
    let mut response = String::new();
    client.read_to_string(&mut response).unwrap();
    server.join().unwrap();
    let (headers, body) = response.split_once("\r\n\r\n").unwrap();
    assert!(headers.starts_with("HTTP/1.0 200 OK\r\n"));
    assert!(headers.contains("\r\nContent-Type: application/json\r\n"));
    assert!(headers.contains("\r\nCache-Control: no-store\r\n"));
    assert!(headers.contains(&format!("\r\nContent-Length: {}\r\n", body.len())));
    assert_eq!(
        body,
        r#"{"online":0,"registered":0,"matches":0,"rooms":0,"in_rooms":0,"queued":0,"last_match_ends_in":0,"normal_matches":0,"last_normal_match_ends_in":0}"#
    );
}

#[test]
fn the_launchers_page_and_its_fresh_numbers_come_with_the_launchers_policy() {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::Duration;
    let world = world();
    world
        .told
        .matches
        .store(3, std::sync::atomic::Ordering::Relaxed);
    // A Team Deathmatch on Rudnya in play.
    *world.told.live.locked() = vec![crate::LiveMatch {
        map_id: survarium::v026g::maps::MapId::new(117),
        kind: crate::LiveKind::Normal,
        phase: crate::LivePhase::Playing,
        players: [4, 3],
        played: Some(Duration::from_secs(130)),
        time_left: Some(Duration::from_secs(770)),
        standing: Some(crate::LiveStanding {
            points: [96, 91],
            leader: Some(0),
            age: Duration::from_secs(3),
        }),
    }];
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let targets = [
        "/launcher/v2/survarium/?lang=ua",
        "/launcher/places/uk",
        "/launcher/places/en",
        "/",
    ];
    let server = std::thread::spawn(move || {
        for _ in targets {
            let (stream, _) = listener.accept().unwrap();
            world.web.serve(stream);
        }
    });
    let answers: Vec<(String, String)> = targets
        .iter()
        .map(|target| {
            let mut client = TcpStream::connect(address).unwrap();
            client
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            client
                .write_all(format!("GET {target} HTTP/1.0\r\n\r\n").as_bytes())
                .unwrap();
            let mut response = String::new();
            client.read_to_string(&mut response).unwrap();
            let (headers, body) = response.split_once("\r\n\r\n").unwrap();
            assert!(headers.starts_with("HTTP/1.0 200 OK\r\n"), "{target}");
            assert!(
                headers.contains("\r\nCache-Control: no-store\r\n"),
                "{target}"
            );
            (headers.to_owned(), body.to_owned())
        })
        .collect();
    server.join().unwrap();
    let launchers = format!(
        "\r\nContent-Security-Policy: {}\r\n",
        crate::launcher::policy()
    );
    let (page, fresh_uk, fresh_en, home) = (&answers[0], &answers[1], &answers[2], &answers[3]);
    assert!(page.0.contains(&launchers));
    assert!(page.1.contains("<script type=\"text/javascript\">"));
    assert!(page.1.contains("<b>3</b><span>матчів зараз</span>"));
    let score = "<td class=e>&le; 13 хв</td><td class=c><b>96</b> : 91</td>";
    assert!(page.1.contains(score));
    // The fresh numbers are the four places of that page, each behind its
    // name, and nothing more.
    for (fresh, matches) in [(fresh_uk, "матчів зараз"), (fresh_en, "matches now")] {
        assert!(fresh.0.contains(&launchers));
        assert!(
            fresh
                .0
                .contains("\r\nContent-Type: text/html; charset=utf-8\r\n")
        );
        let parts: Vec<&str> = fresh.1.split("<hr>").collect();
        assert_eq!(parts.len(), 8);
        assert_eq!(
            [parts[0], parts[2], parts[4], parts[6]],
            ["board", "live", "now", "totals"]
        );
        assert!(parts[5].contains(&format!("<b>3</b><span>{matches}</span>")));
        for banned in ["<script", "<style", "<html", "<body"] {
            assert!(!fresh.1.contains(banned), "{banned}");
        }
    }
    let parts: Vec<&str> = fresh_uk.1.split("<hr>").collect();
    assert!(parts[3].contains(score));
    for part in &parts {
        assert!(page.1.contains(part));
    }
    // Every other page keeps the site's policy: no script at all.
    assert!(home.0.contains(&format!(
        "\r\nContent-Security-Policy: {}\r\n",
        crate::POLICY
    )));
    assert!(!home.0.contains("script-src"));
}

fn offered(n: u32, sha: char, urls: &[&str]) -> crate::OfferedPatch {
    crate::OfferedPatch {
        name: format!("patch_{n}"),
        sha256: sha.to_string().repeat(64),
        size: 1,
        urls: urls.iter().map(|url| (*url).to_owned()).collect(),
    }
}

/// `GET /patches` over a socket, as the players' updater asks it: the
/// head and the body.
fn patches_over_http(web: Web, request: &'static [u8]) -> (String, String) {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::Duration;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        web.serve(stream);
    });
    let mut client = TcpStream::connect(address).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    client.write_all(request).unwrap();
    let mut response = String::new();
    client.read_to_string(&mut response).unwrap();
    server.join().unwrap();
    let (head, body) = response.split_once("\r\n\r\n").unwrap();
    (head.to_owned(), body.to_owned())
}

#[test]
fn the_patches_are_listed_for_the_updater_as_json() {
    // None: an empty list, which the updater takes (a 404 would keep PLAY
    // off for everyone).
    let empty = world();
    assert_eq!(empty.web.route(&get("/patches"), "t").body, "{}");
    let (head, body) = patches_over_http(empty.web, b"GET /patches HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(head.starts_with("HTTP/1.0 200 OK\r\n"), "{head}");
    assert!(
        head.contains("\r\nContent-Type: application/json\r\n"),
        "{head}"
    );
    assert!(head.contains("\r\nCache-Control: no-store\r\n"), "{head}");
    assert_eq!(body, "{}");

    // Those of the game data, in its order, each with its sha256 and its
    // URLs in their order (`urls` always, one or several). Public: no
    // token, no admin page, any language.
    let mut world = world();
    world.web.token = None;
    world.web.admin_path = None;
    world.web.game.downloads = Arc::new(crate::Downloads::new(
        vec![
            offered(
                14,
                'a',
                &[
                    "http://203.0.113.5/patches/resources.db.patch_14",
                    "https://drive.usercontent.google.com/download?id=abc&export=download&confirm=t",
                ],
            ),
            offered(16, '0', &["https://files.example/db/resources.db.patch_16"]),
        ],
        None,
        None,
    ));
    let expected = format!(
        "{{\"patch_14\":{{\"sha256\":\"{}\",\"urls\":[\"http://203.0.113.5/patches/resources.db.patch_14\",\
         \"https://drive.usercontent.google.com/download?id=abc&export=download&confirm=t\"]}},\
         \"patch_16\":{{\"sha256\":\"{}\",\"urls\":[\"https://files.example/db/resources.db.patch_16\"]}}}}",
        "a".repeat(64),
        "0".repeat(64)
    );
    assert_eq!(world.web.route(&get("/patches"), "t").body, expected);
    assert_eq!(
        world.web.route(&post("/patches", &[]), "t").status,
        "404 Not Found"
    );
    let (head, body) = patches_over_http(world.web, b"GET /patches?lang=uk HTTP/1.0\r\n\r\n");
    assert!(
        head.contains("\r\nContent-Type: application/json\r\n"),
        "{head}"
    );
    assert!(head.contains(&format!("\r\nContent-Length: {}\r\n", body.len())));
    assert_eq!(body, expected);
}

/// The patches' sizes at `/patch-sizes`, apart from the list (whose
/// entries the updaters already installed take only as exactly `sha256`
/// and `urls`): each one by its name, with its SHA-256, wherever
/// `/patches` is answered.
#[test]
fn the_patches_sizes_are_offered_apart_from_the_list() {
    let empty = world();
    assert_eq!(empty.web.route(&get("/patch-sizes"), "t").body, "{}");
    let mut world = world();
    world.web.token = None;
    world.web.admin_path = None;
    let mut big = offered(14, 'a', &["http://203.0.113.5/p14"]);
    big.size = 3_700_000_000;
    let mut small = offered(16, '0', &["https://files.example/p16"]);
    small.size = 40_387_410;
    world.web.game.downloads = Arc::new(crate::Downloads::new(vec![big, small], None, None));
    let expected = format!(
        "{{\"patch_14\":{{\"sha256\":\"{}\",\"size\":3700000000}},\
         \"patch_16\":{{\"sha256\":\"{}\",\"size\":40387410}}}}",
        "a".repeat(64),
        "0".repeat(64)
    );
    let sizes = world.web.route(&get("/patch-sizes"), "t");
    assert_eq!((sizes.status, sizes.body.as_str()), ("200 OK", expected.as_str()));
    // The list is as before: no size in it.
    let list = world.web.route(&get("/patches"), "t").body;
    assert!(!list.contains("size"), "{list}");
    assert!(list.contains("\"patch_14\":{\"sha256\":"), "{list}");
    assert_eq!(
        world.web.route(&post("/patch-sizes", &[]), "t").status,
        "404 Not Found"
    );
    let (head, body) = patches_over_http(world.web, b"GET /patch-sizes HTTP/1.0\r\n\r\n");
    assert!(
        head.contains("\r\nContent-Type: application/json\r\n"),
        "{head}"
    );
    assert!(head.contains("\r\nCache-Control: no-store\r\n"), "{head}");
    assert_eq!(body, expected);
}

/// The game's archive at `/game`, apart from the patches: a 404 when the
/// data names none (the updater then uses the addresses built into it).
#[test]
fn the_games_archive_is_offered_apart_from_the_patches() {
    let mut world = world();
    assert_eq!(world.web.route(&get("/game"), "t").status, "404 Not Found");
    let archive = crate::OfferedPatch {
        name: "survarium-026g.7z".into(),
        sha256: "7".repeat(64),
        size: 2_906_544_103,
        urls: vec![
            "http://203.0.113.5:8090/survarium-026g.7z".into(),
            "https://archive.org/download/x/survarium_full_026g0.7z".into(),
        ],
    };
    world.web.game.downloads = Arc::new(crate::Downloads::new(
        vec![offered(14, 'a', &["http://203.0.113.5/p14"])],
        Some(archive),
        None,
    ));
    let game = world.web.route(&get("/game"), "t");
    assert_eq!(game.status, "200 OK");
    assert_eq!(
        game.body,
        format!(
            "{{\"sha256\":\"{}\",\"size\":2906544103,\"urls\":[\"http://203.0.113.5:8090/survarium-026g.7z\",\
             \"https://archive.org/download/x/survarium_full_026g0.7z\"]}}",
            "7".repeat(64)
        )
    );
    // Not among the patches: every member there is one.
    assert_eq!(
        world.web.route(&get("/patches"), "t").body,
        format!(
            "{{\"patch_14\":{{\"sha256\":\"{}\",\"urls\":[\"http://203.0.113.5/p14\"]}}}}",
            "a".repeat(64)
        )
    );
    let (head, body) = patches_over_http(world.web, b"GET /game HTTP/1.0\r\n\r\n");
    assert!(
        head.contains("\r\nContent-Type: application/json\r\n"),
        "{head}"
    );
    assert!(body.contains("\"size\":2906544103"));
}

#[test]
fn a_patch_list_string_is_always_escaped() {
    // srp-game-data writes nothing that needs it; were it ever there, the
    // list would still be JSON.
    let odd = crate::OfferedPatch {
        name: "patch_1".into(),
        sha256: "a\"b\\c\n".into(),
        size: 1,
        urls: vec!["http://x/y".into(), "http://x/\"".into()],
    };
    assert_eq!(
        crate::patches::json(&[odd]),
        r#"{"patch_1":{"sha256":"a\"b\\c\u000a","urls":["http://x/y","http://x/\""]}}"#
    );
}

#[test]
fn the_damage_calculator_is_a_026g_page_under_the_sites_header() {
    let world = world();
    let home = world.web.route(&get("/"), "t").body;
    assert!(home.contains(
        "<nav><a href=\"/?lang=en\" aria-current=page>Home</a><a href=\"/wiki?lang=en\">Wiki</a>"
    ));
    let page = world.web.route(&get(crate::damage::PATH), "t");
    assert_eq!(page.status, "200 OK");
    assert!(
        page.body
            .starts_with("<!doctype html>\n<html lang=\"en\">\n")
    );
    assert!(
        page.body
            .contains("<a class=brand href=\"/?lang=en\">СХІД</a>")
    );
    assert!(
        page.body
            .contains("<a href=\"/wiki?lang=en\" aria-current=page>Wiki</a>")
    );
    assert!(page.body.contains("<nav><a href=\"/?lang=en\">Home</a>"));
    assert!(
        page.body
            .contains("<a href=\"?lang=uk\" lang=uk hreflang=uk>Українська</a>")
    );
    assert!(!page.body.contains("{{LANG}}") && !page.body.contains("<!--SITE-HEADER-->"));
    // Nothing inline runs and nothing is fetched from elsewhere.
    assert!(!page.body.contains("<script>") && !page.body.contains("https://"));
    let mut uk = get(crate::damage::PATH);
    uk.lang = Lang::Uk;
    let uk = world.web.route(&uk, "t").body;
    assert!(uk.starts_with("<!doctype html>\n<html lang=\"uk\">\n"));
    assert!(uk.contains(" aria-current=page>Вікі</a>"));
    assert!(uk.contains(
        "<p class=breadcrumb><a href=\"/wiki?lang=uk\">Вікі</a> / Калькулятор шкоди</p>"
    ));
}

#[test]
fn every_file_the_calculator_names_is_served_to_be_kept() {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::Duration;
    let world = world();
    // What the page and its script ask for: /damage/... before a ?v=.
    fn named(text: &str) -> Vec<String> {
        text.match_indices("/damage/")
            .filter_map(|(at, _)| text[at..].split_once("?v="))
            .map(|(path, _)| path.to_owned())
            .filter(|path| !path.contains(['"', ' ', '<', '\n']))
            .collect()
    }
    let page = world.web.route(&get(crate::damage::PATH), "t").body;
    let mut wanted = named(&page);
    let (script_type, script) = crate::damage::file("/damage/calc.js").unwrap();
    assert_eq!(script_type, "text/javascript; charset=utf-8");
    wanted.extend(named(std::str::from_utf8(script).unwrap()));
    for ending in [".js", ".woff2", ".webp"] {
        assert!(wanted.iter().any(|path| path.ends_with(ending)), "{ending}");
    }
    for path in &wanted {
        let (_, bytes) = crate::damage::file(path).unwrap_or_else(|| panic!("{path}"));
        assert!(!bytes.is_empty(), "{path}");
    }

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let asks = [
        "GET /damage/calc.js?v=0 HTTP/1.0",
        "HEAD /damage/maps/level_01.webp HTTP/1.0",
        "GET /wiki/calculator?lang=uk HTTP/1.0",
        "GET /damage/missing.js HTTP/1.0",
    ];
    let server = std::thread::spawn(move || {
        for _ in asks {
            let (stream, _) = listener.accept().unwrap();
            world.web.serve(stream);
        }
    });
    let answers: Vec<Vec<u8>> = asks
        .iter()
        .map(|ask| {
            let mut client = TcpStream::connect(address).unwrap();
            client
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            client
                .write_all(format!("{ask}\r\n\r\n").as_bytes())
                .unwrap();
            let mut got = Vec::new();
            client.read_to_end(&mut got).unwrap();
            got
        })
        .collect();
    server.join().unwrap();
    let head = |answer: &[u8]| {
        let at = answer.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        (
            String::from_utf8(answer[..at].to_vec()).unwrap(),
            answer.len() - at,
        )
    };
    let (script_head, script_len) = head(&answers[0]);
    assert!(
        script_head
            .starts_with("HTTP/1.0 200 OK\r\nContent-Type: text/javascript; charset=utf-8\r\n")
    );
    assert!(script_head.contains("\r\nCache-Control: public, max-age=31536000, immutable\r\n"));
    assert!(script_head.contains(&format!("\r\nContent-Length: {}\r\n", script.len())));
    assert_eq!(script_len, script.len());
    let (map_head, map_len) = head(&answers[1]);
    assert!(map_head.contains("\r\nContent-Type: image/webp\r\n"));
    assert_eq!(map_len, 0, "a HEAD gets no body");
    let (page_head, _) = head(&answers[2]);
    assert!(page_head.contains("\r\nCache-Control: no-store\r\n"));
    assert!(page_head.contains(&format!(
        "\r\nContent-Security-Policy: {}\r\n",
        crate::damage::POLICY
    )));
    assert!(String::from_utf8_lossy(&answers[2]).contains("<html lang=\"uk\">"));
    assert!(
        head(&answers[3])
            .0
            .starts_with("HTTP/1.0 404 Not Found\r\n")
    );
}

#[test]
fn the_maps_are_a_026g_page_under_the_sites_header() {
    let world = world();
    let page = world.web.route(&get(crate::maps::PATH), "t");
    assert_eq!(page.status, "200 OK");
    assert!(
        page.body
            .starts_with("<!doctype html>\n<html lang=\"en\">\n")
    );
    assert!(
        page.body
            .contains("<a href=\"/wiki?lang=en\" aria-current=page>Wiki</a>")
    );
    assert!(
        page.body
            .contains("<p class=breadcrumb><a href=\"/wiki?lang=en\">Wiki</a> / Maps</p>")
    );
    assert!(!page.body.contains("{{LANG}}") && !page.body.contains("<!--SITE-HEADER-->"));
    assert!(!page.body.contains("<script>") && !page.body.contains("https://"));
    let mut uk = get(crate::maps::PATH);
    uk.lang = Lang::Uk;
    let uk = world.web.route(&uk, "t").body;
    assert!(uk.starts_with("<!doctype html>\n<html lang=\"uk\">\n"));
    assert!(uk.contains(" aria-current=page>Вікі</a>"));
}

#[test]
fn wiki_routes_use_the_sites_navigation_and_language() {
    let world = world();
    for path in [
        "/wiki",
        "/wiki/weapons",
        "/wiki/modifiers",
        "/wiki/equipment",
        "/wiki/faction-wars",
        "/wiki/artefacts",
        "/wiki/supplies",
        "/wiki/camouflages",
        "/wiki/decals",
        "/wiki/calculator",
        "/wiki/maps",
        "/wiki/skills",
        "/wiki/quests",
        "/wiki/formulas",
    ] {
        for lang in [Lang::En, Lang::Uk] {
            let mut request = get(path);
            request.lang = lang;
            let response = world.web.route(&request, "t");
            assert_eq!(response.status, "200 OK");
            assert!(
                response
                    .body
                    .contains(&format!("<html lang=\"{}\">", lang.code()))
            );
            assert!(response.body.contains(&format!(
                "href=\"/wiki?lang={}\" aria-current=page",
                lang.code()
            )));
        }
    }
    // The index leads to every section, in its order, each tile with its
    // picture: files the site serves, or a drawing.
    for lang in Lang::ALL {
        let mut request = get("/wiki");
        request.lang = lang;
        let index = world.web.route(&request, "t").body;
        let tiles: Vec<&str> = index.split("<a class=wiki-link href=\"").skip(1).collect();
        let order: Vec<&str> = tiles
            .iter()
            .map(|tile| tile.split_once('?').unwrap().0)
            .collect();
        assert_eq!(
            order,
            [
                "/wiki/skills",
                "/wiki/weapons",
                "/wiki/equipment",
                "/wiki/modifiers",
                "/wiki/supplies",
                "/wiki/camouflages",
                "/wiki/decals",
                "/wiki/modes",
                "/wiki/faction-wars",
                "/wiki/maps",
                "/wiki/artefacts",
                "/wiki/quests",
                "/wiki/formulas",
                "/wiki/calculator",
                "/wiki/simulators",
            ],
            "{lang:?}"
        );
        for (path, tile) in order.iter().zip(&tiles) {
            assert!(tile.starts_with(&format!("{path}?lang={}\">", lang.code())));
            let picture = tile
                .split_once("<div class=wiki-pic>")
                .and_then(|(_, rest)| rest.split_once("<h2>"))
                .unwrap_or_else(|| panic!("{path}: no picture box"))
                .0;
            let files: Vec<&str> = picture
                .match_indices("?v=")
                .map(|(at, _)| {
                    // An address starts after a quote, or after the space
                    // before it in a srcset.
                    let start = picture[..at].rfind(['"', '\'', ' ']).unwrap() + 1;
                    &picture[start..at]
                })
                .collect();
            let drawn = picture.starts_with("<svg") && picture.ends_with("</svg>");
            assert!(drawn || !files.is_empty(), "{path}: no picture");
            if path == &"/wiki/modifiers" {
                assert_eq!(files.len(), 6, "{path}: a glyph left out");
            }
            if path == &"/wiki/camouflages" || path == &"/wiki/decals" {
                assert_eq!(files.len(), 3, "{path}: an icon left out");
            }
            for file in files {
                let (kind, bytes) = crate::static_file(file).expect(file);
                assert!(
                    kind.starts_with("image/") && !bytes.is_empty(),
                    "{path}: {file}"
                );
            }
            if picture.starts_with("<img") {
                assert!(picture.contains(" loading=lazy"), "{path}");
            }
        }
    }
    assert_eq!(
        world.web.route(&get("/wiki/unknown"), "t").status,
        "404 Not Found"
    );
}

/// The stats are a tab of their own beside the wiki, on every page of the
/// 0.26g site: a frame for their script, which may ask the site for JSON.
#[test]
fn the_stats_page_is_a_tab_of_its_own() {
    let world = world();
    for lang in [Lang::En, Lang::Uk] {
        let mut request = get("/stats");
        request.lang = lang;
        let page = world.web.route(&request, "t");
        assert_eq!(page.status, "200 OK");
        let code = lang.code();
        assert!(page.body.contains(&format!("<html lang=\"{code}\">")));
        assert!(page.body.contains(&format!("href=\"/stats?lang={code}\" aria-current=page")));
        assert!(!page.body.contains(&format!("href=\"/wiki?lang={code}\" aria-current=page")));
        assert!(page.body.contains("<div id=stats data-locale="));
        // Its words are the server's, in the page's language, handed to the script as data.
        let text = page.body.split_once("<script type=application/json id=stats-text>").unwrap().1;
        let text = text.split_once("</script>").unwrap().0;
        assert!(!text.contains('<'));
        let leaders = if lang == Lang::Uk { "\"today\":\"Лідери дня\"" } else { "\"today\":\"Daily leaders\"" };
        assert!(text.contains(leaders), "{text}");
        let script = page.body.split_once("<script src=\"").unwrap().1;
        let script = script.split_once("?v=").unwrap().0;
        assert!(crate::history::file(script).is_some_and(|(_, bytes)| !bytes.is_empty()));
    }
    for path in ["/", "/wiki", "/wiki/weapons"] {
        assert!(world.web.route(&get(path), "t").body.contains("href=\"/stats?lang=en\">Stats</a>"), "{path}");
    }
    assert!(!world.web.route(&get("/wiki"), "t").body.contains("wiki-link href=\"/stats"));
    assert!(crate::history::POLICY.contains("connect-src 'self'"));
}

#[test]
fn the_calculators_and_the_maps_old_addresses_lead_into_the_wiki() {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    let world = world();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let asks = [
        (
            "GET /damage?lang=uk HTTP/1.0",
            Some("/wiki/calculator?lang=uk"),
        ),
        ("HEAD /maps HTTP/1.0", Some("/wiki/maps?lang=en")),
        // Their files keep their addresses.
        ("GET /maps/maps.js HTTP/1.0", None),
    ];
    let server = std::thread::spawn(move || {
        for _ in asks {
            let (stream, _) = listener.accept().unwrap();
            world.web.serve(stream);
        }
    });
    for (ask, location) in asks {
        let mut client = TcpStream::connect(address).unwrap();
        client
            .write_all(format!("{ask}\r\n\r\n").as_bytes())
            .unwrap();
        let mut got = String::new();
        client.read_to_string(&mut got).unwrap();
        match location {
            Some(location) => {
                assert!(
                    got.starts_with("HTTP/1.0 301 Moved Permanently\r\n"),
                    "{ask}"
                );
                assert!(
                    got.contains(&format!("\r\nLocation: {location}\r\n")),
                    "{ask}"
                );
                assert!(got.ends_with("\r\n\r\n"), "{ask}: no body");
            }
            None => assert!(got.starts_with("HTTP/1.0 200 OK\r\n"), "{ask}"),
        }
    }
    server.join().unwrap();
}

/// A standalone local review of the real HTTP routes, with in-memory test
/// accounts and a made-up match history (`history::tests::preview`). Does
/// not start or connect to login, lobby or match servers.
#[test]
#[ignore = "local browser preview; serves until stopped"]
fn serve_wiki_preview() {
    // SRP_GAME_DATA: the pages from that server data (a release's, as srp runs
    // on), not the tests' archive; it must be read before anything else is.
    if std::env::var_os("SRP_GAME_DATA").is_some() {
        survarium::v026g::game_data::init().expect("SRP_GAME_DATA reads as srp's game data");
    }
    let dir = std::env::temp_dir().join(format!("srp-wiki-preview-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SRP_PREVIEW_CROWD: that many more players in the history, for long lists.
    let crowd = std::env::var("SRP_PREVIEW_CROWD")
        .map(|text| text.parse().expect("SRP_PREVIEW_CROWD is a number of players"))
        .unwrap_or(0);
    let mut world = world_with(crate::history::tests::preview(
        &dir,
        crate::unix_now(),
        crowd,
    ));
    world.web.game.replays =
        Some(Arc::new(crate::history::tests::preview_replays(&dir)));
    // The admin page: /admin, boss / pw (its logs: SRP_LOG_DIR), seen
    // from an address for the views that show one.
    let boss = crate::admin_auth::make_admin(&world.web.store, "boss", "pw");
    world.web.store.signed_in_from(boss, "91.198.174.192".parse().unwrap());
    // SRP_PREVIEW_PORT: another port, for two previews side by side.
    let port = std::env::var("SRP_PREVIEW_PORT").unwrap_or_else(|_| "24583".to_owned());
    let listener = std::net::TcpListener::bind(format!("127.0.0.1:{port}")).unwrap();
    eprintln!("Wiki preview: http://127.0.0.1:{port}/wiki, stats: http://127.0.0.1:{port}/stats");
    for stream in listener.incoming() {
        world.web.serve(stream.unwrap());
    }
}

#[test]
fn every_file_the_maps_name_is_served() {
    // What the page and its script ask for, before a ?v=: its own files,
    // the calculator's renders and fonts and the rooms' map pictures.
    fn named(text: &str) -> Vec<String> {
        ["/maps/", "/damage/", "/wiki/icons/"]
            .iter()
            .flat_map(|prefix| text.match_indices(prefix))
            // "/damage/maps/..." and "/wiki/icons/maps/..." hold a "/maps/" too.
            .filter(|&(at, _)| !text[..at].ends_with("/damage") && !text[..at].ends_with("/icons"))
            .filter_map(|(at, _)| text[at..].split_once("?v="))
            .map(|(path, _)| path.to_owned())
            .filter(|path| !path.contains(['"', ' ', '<', '\n']))
            .collect()
    }
    let world = world();
    let page = world.web.route(&get(crate::maps::PATH), "t").body;
    let mut wanted = named(&page);
    let (script_type, script) = crate::maps::file("/maps/maps.js").unwrap();
    assert_eq!(script_type, "text/javascript; charset=utf-8");
    wanted.extend(named(std::str::from_utf8(script).unwrap()));
    assert!(wanted.iter().any(|path| path.starts_with("/maps/minimap/")));
    assert!(wanted.iter().any(|path| path.starts_with("/maps/icons/")));
    assert!(wanted.iter().any(|path| path.starts_with("/damage/maps/")));
    assert!(wanted.iter().any(|path| path.starts_with("/wiki/icons/maps/")));
    for path in &wanted {
        let (_, bytes) = crate::maps::file(path)
            .or_else(|| crate::damage::file(path))
            .or_else(|| crate::icons::file(path))
            .unwrap_or_else(|| panic!("{path}"));
        assert!(!bytes.is_empty(), "{path}");
    }
}

#[test]
fn the_site_pages_are_built_from_the_offered_patches() {
    // A live release rebuilds the pages from the game data players have (release/build-site):
    // the patches their base is made of, the listed ones over it, less what the base leaves
    // out. Its record commits them with release/patches.tsv; this fails a PR that changes one
    // without the other.
    let rows = |text: &str| -> Vec<(String, String)> {
        text.lines()
            .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
            .map(|line| {
                let mut fields = line.split('\t');
                (
                    fields.next().unwrap().to_owned(),
                    fields.next().unwrap().to_owned(),
                )
            })
            .collect()
    };
    // The base's record: the base, the db it is made of, its patches, then its leave-out rows.
    let base = rows(include_str!("../../../../../release/base.tsv"));
    let listed = rows(include_str!("../../../../../release/patches.tsv"));
    let of_base = |start: &'static str| base.iter().filter(move |(name, _)| name.starts_with(start)).cloned();
    let players: Vec<(String, String)> = of_base("resources.db.patch_")
        .chain(listed)
        .chain(of_base("leave-out"))
        .collect();
    for (page, built) in [
        ("the Maps tab", include_str!("../../maps/built-from.tsv")),
        ("the calculator", include_str!("../../damage/built-from.tsv")),
        ("the skills", include_str!("../../skills/built-from.tsv")),
    ] {
        assert_eq!(
            rows(built),
            players,
            "{page} is built from other game data than release/base.tsv and release/patches.tsv name: rebuild the pages (release/build-site --tree .)"
        );
    }
}

/// The value of the hidden field `name` the page shows (a plan's one-time
/// token).
fn hidden(body: &str, name: &str) -> String {
    let start = format!("name={name} value=");
    let at = body
        .find(&start)
        .unwrap_or_else(|| panic!("no {name} in {body}"))
        + start.len();
    body[at..]
        .chars()
        .take_while(char::is_ascii_hexdigit)
        .collect()
}

/// A world whose 0.26g accounts are kept in a repository in memory.
fn kept_world() -> (World, session::v026g::MemoryGameRepository) {
    let repository = session::v026g::MemoryGameRepository::default();
    let accounts = GameAccounts::with_repository(Box::new(repository.clone())).unwrap();
    (world_with(accounts), repository)
}

/// Every field sent, then the confirm with the plan the preview showed.
fn confirmed<'a>(
    fields: &[(&'a str, &'a str)],
    plan_field: &'a str,
    plan: &'a str,
) -> Vec<(&'a str, &'a str)> {
    let mut all = fields.to_vec();
    all.extend([(plan_field, plan), ("confirm", "1")]);
    all
}

#[test]
fn money_is_taken_after_a_preview_and_never_below_zero() {
    let (world, repository) = kept_world();
    let id = world.player("pain", "secret");
    let other = world.player("bystander", "secret");
    world.accounts.get(id).unwrap().locked().generic_money = 480_000;
    world.accounts.flush();
    let others = world.balance(other);
    let asked = [
        ("user", "pain"),
        ("silver", "-500000"),
        ("money_reason", "farmed silver"),
    ];

    // The preview: before and after, what is really taken; nothing changed.
    let preview = world.admin(&asked);
    assert!(preview.contains("Check the change below"), "{preview}");
    assert!(
        preview.contains("480 000 → 0 (-480 000); -500 000 asked, never below 0"),
        "{preview}"
    );
    assert!(preview.contains("no: it sees the change at its next sign-in"));
    assert!(
        preview.contains("name=confirm value=1>Apply to pain"),
        "{preview}"
    );
    // Enter in a field presses the form's first button: the preview's.
    let first = preview.find("<button").unwrap();
    assert!(preview[first..].starts_with("<button>"), "{preview}");
    assert_eq!(world.balance(id), 480_000);
    let plan = hidden(&preview, "money_plan");

    // The confirm without the plan, or with another, is a preview again.
    for wrong in ["", "00"] {
        let body = world.admin(&confirmed(&asked, "money_plan", wrong));
        assert!(body.contains("nothing was changed"), "{body}");
        assert_eq!(world.balance(id), 480_000);
    }
    // Without a reason nothing is applied.
    let no_reason = [("user", "pain"), ("silver", "-500000")];
    let body = world.admin(&confirmed(&no_reason, "money_plan", &plan));
    assert!(body.contains("A reason is required"), "{body}");
    assert!(!body.contains("name=confirm value=1"));
    assert_eq!(world.balance(id), 480_000);
    assert!(world.told.changed.locked().is_empty());

    // A confirm uses its token up, applied or not: a new preview's.
    let used = world.admin(&confirmed(&asked, "money_plan", &plan));
    assert!(used.contains("used already or is older"), "{used}");
    assert_eq!(world.balance(id), 480_000);
    let plan = hidden(&used, "money_plan");
    let done = world.admin(&confirmed(&asked, "money_plan", &plan));
    assert!(
        done.contains("pain: silver 480 000 → 0 (-480 000)."),
        "{done}"
    );
    assert!(!done.contains("name=confirm value=1"));
    assert_eq!(world.balance(id), 0);
    // Written at once, with its audit row; the open game is told.
    assert_eq!(repository.get(id).unwrap().generic_money, 0);
    let actions = repository.all_admin_actions();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].account_id, id);
    assert_eq!(actions[0].kind, "money");
    assert_eq!(actions[0].reason, "farmed silver");
    assert_eq!(actions[0].change, "silver -480000 (asked -500000)");
    assert_eq!(actions[0].before, "480000 silver");
    assert_eq!(actions[0].after, "0 silver");
    assert_eq!(world.told.changed.locked()[..], [id]);

    // A reload of the confirm changes nothing more.
    let reload = world.admin(&confirmed(&asked, "money_plan", &plan));
    assert!(reload.contains("nothing was changed") || reload.contains("Nothing would change"));
    assert_eq!(world.balance(id), 0);
    assert_eq!(repository.all_admin_actions().len(), 1);
    // The audit trail is shown with the account.
    assert!(
        reload.contains("Earlier moderation of this account"),
        "{reload}"
    );
    assert!(reload.contains("farmed silver"));

    // Silver by id, the other account untouched.
    let given = [
        ("user", &*format!("#{id}")),
        ("silver", "+10"),
        ("money_reason", "a refund"),
    ];
    let preview = world.admin(&given);
    let plan = hidden(&preview, "money_plan");
    let done = world.admin(&confirmed(&given, "money_plan", &plan));
    assert!(done.contains("silver 0 → 10 (+10)"), "{done}");
    assert_eq!(world.balance(id), 10);
    assert_eq!(world.balance(other), others);
    assert_eq!(repository.all_admin_actions().len(), 2);
}

#[test]
fn money_of_an_online_account_reaches_its_game() {
    let world = world();
    let id = world.player("Mandalorienc", "secret");
    let session = world.web.store.create_session(id);
    let _held = world.web.store.hold(session).unwrap();
    let asked = [
        ("user", "mandalorienc"),
        ("silver", "-100"),
        ("money_reason", "farmed silver"),
    ];
    world.accounts.get(id).unwrap().locked().generic_money = 250;
    let preview = world.admin(&asked);
    assert!(
        preview.contains("yes: its game is sent the change at once"),
        "{preview}"
    );
    let plan = hidden(&preview, "money_plan");
    // The game spends silver between the preview and the confirm: the plan
    // no longer fits, and nothing is taken.
    world.accounts.get(id).unwrap().locked().generic_money = 240;
    let late = world.admin(&confirmed(&asked, "money_plan", &plan));
    assert!(
        late.contains("The account changed since the preview"),
        "{late}"
    );
    assert_eq!(world.balance(id), 240);
    let plan = hidden(&late, "money_plan");
    world.admin(&confirmed(&asked, "money_plan", &plan));
    assert_eq!(world.balance(id), 140);
    assert_eq!(world.told.changed.locked()[..], [id]);
}

#[test]
fn moderation_needs_the_token_the_address_and_a_known_account() {
    let world = world();
    let id = world.player("tester", "secret");
    world.accounts.get(id).unwrap().locked().generic_money = 2_000;
    let before = world.balance(id);
    let asked = [("user", "tester"), ("silver", "-5"), ("money_reason", "x")];
    let plan = hidden(&world.admin(&asked), "money_plan");
    let mut fields = vec![("token", "bad")];
    fields.extend(confirmed(&asked, "money_plan", &plan));
    let refused = world.web.route(&post("/hidden", &fields), "t");
    assert!(refused.body.contains("Wrong token"));
    assert!(!refused.body.contains("money_plan"));
    let mut fields = vec![("token", "tok")];
    fields.extend(confirmed(&asked, "money_plan", &plan));
    let mut elsewhere = post("/hidden", &fields);
    elsewhere.client = "203.0.113.5".parse().ok();
    assert_eq!(world.web.route(&elsewhere, "t").status, "404 Not Found");
    // Items alike.
    let item = world.accounts.get(id).unwrap().locked().inventory[0].item_id;
    let take = item.to_string();
    let mut fields = vec![
        ("token", "bad"),
        ("tab", "items"),
        ("items_user", "tester"),
        ("take", &take),
        ("items_reason", "x"),
        ("confirm", "1"),
    ];
    assert!(
        world
            .web
            .route(&post("/hidden", &fields), "t")
            .body
            .contains("Wrong token")
    );
    fields[0] = ("token", "tok");
    let mut elsewhere = post("/hidden", &fields);
    elsewhere.client = "203.0.113.5".parse().ok();
    assert_eq!(world.web.route(&elsewhere, "t").status, "404 Not Found");
    assert_eq!(world.balance(id), before);
    assert!(
        world
            .accounts
            .get(id)
            .unwrap()
            .locked()
            .item(item)
            .is_some()
    );
    assert!(world.told.changed.locked().is_empty());

    // Unknown accounts.
    for user in ["ghost", "#999999", "999999"] {
        let body = world.admin(&[("user", user), ("silver", "-5"), ("money_reason", "x")]);
        assert!(
            body.contains("No account has that id"),
            "{user}: {body}"
        );
        assert!(!body.contains("money_plan"));
        let body = world.admin(&[("tab", "items"), ("items_user", user)]);
        assert!(!body.contains("name=take"), "{user}");
    }
}

#[test]
fn items_are_listed_previewed_and_taken_off_every_kit() {
    let (world, repository) = kept_world();
    let id = world.player("Fasojib", "secret");
    let other = world.player("bystander", "secret");
    let (pistol, ammo, units, kept) = {
        let account = world.accounts.get(id).unwrap();
        let mut account = account.locked();
        let pistol = account.inventory[0].item_id;
        // Five medkits, one in the first kit's pocket.
        let medkit = Dictionary::shared().item_named("medkit").unwrap().dict_id;
        let medkits = account.add_item(medkit, 5);
        account.kits[0].slots[13] = Some(session::v026g::account::KitSlot { item_id: medkits, count: 1 });
        let ammo = account.item(medkits).unwrap().clone();
        // The pistol is worn by every kit.
        let slot = account.kits[0].slot_of(pistol).unwrap();
        let worn = account.kits[0].slots[slot];
        for kit in &mut account.kits {
            kit.slots[slot] = worn;
        }
        let kept = account.inventory[2].item_id;
        (pistol, ammo.item_id, ammo.condition_or_stack, kept)
    };
    let others = world.accounts.get(other).unwrap().locked().clone();
    world.accounts.flush();

    // The listing.
    let list = world.admin(&[("tab", "items"), ("items_user", "fasojib")]);
    assert!(list.contains("Tick the items to take"), "{list}");
    assert!(
        list.contains(&format!("name=take value={pistol} ")),
        "{list}"
    );
    assert!(list.contains(&format!("name=u{ammo} ")), "{list}");
    assert!(list.contains("kit 1*, slot"), "{list}");
    assert!(list.contains("kit 3, slot"), "{list}");
    assert!(!list.contains("items_plan"));

    // The pistol whole, and all but 1 unit of the ammo.
    let pistol_text = pistol.to_string();
    let ammo_text = ammo.to_string();
    let ammo_units = format!("u{ammo}");
    let leave_one = (units - 1).to_string();
    let asked = [
        ("tab", "items"),
        ("items_user", "Fasojib"),
        ("take", pistol_text.as_str()),
        ("take", ammo_text.as_str()),
        (ammo_units.as_str(), leave_one.as_str()),
        ("items_reason", "duped"),
    ];
    let preview = world.admin(&asked);
    assert!(preview.contains("Would be taken"), "{preview}");
    assert!(preview.contains("taken off its kits"), "{preview}");
    assert!(preview.contains("(1 left)"), "{preview}");
    assert!(preview.contains(&format!("name=take value={pistol} checked")));
    assert!(preview.contains("name=confirm value=1>Apply: take them from Fasojib"));
    let first = preview.find("<button").unwrap();
    assert!(preview[first..].starts_with("<button>"));
    let plan = hidden(&preview, "items_plan");
    assert!(
        world
            .accounts
            .get(id)
            .unwrap()
            .locked()
            .item(pistol)
            .is_some()
    );

    // Another choice than the preview's: nothing is taken.
    let fewer = [
        ("tab", "items"),
        ("items_user", "Fasojib"),
        ("take", pistol_text.as_str()),
        ("items_reason", "duped"),
    ];
    let body = world.admin(&confirmed(&fewer, "items_plan", &plan));
    assert!(body.contains("nothing was"), "{body}");
    assert!(
        world
            .accounts
            .get(id)
            .unwrap()
            .locked()
            .item(pistol)
            .is_some()
    );
    assert!(world.told.changed.locked().is_empty());

    // That confirm used the token up: a new preview's.
    let plan = hidden(&world.admin(&asked), "items_plan");
    let done = world.admin(&confirmed(&asked, "items_plan", &plan));
    assert!(done.contains("Fasojib: 2 item(s) taken."), "{done}");
    assert!(!done.contains("name=confirm value=1"));
    {
        let account = world.accounts.get(id).unwrap();
        let account = account.locked();
        assert!(account.item(pistol).is_none());
        assert_eq!(account.item(ammo).unwrap().condition_or_stack, 1);
        assert!(account.item(kept).is_some());
        assert!(account.kits.iter().all(|kit| kit.slot_of(pistol).is_none()));
        let worn = account.kits[0].slot_of(ammo).unwrap();
        assert_eq!(account.kits[0].slots[worn].unwrap().count, 1);
        // The kits are valid: a repair finds nothing to change.
        assert!(!account.clone().repair());
        // Written at once.
        assert_eq!(repository.get(id).unwrap(), *account);
    }
    assert_eq!(world.told.changed.locked()[..], [id]);
    assert_eq!(*world.accounts.get(other).unwrap().locked(), others);
    let actions = repository.all_admin_actions();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].kind, "items");
    assert_eq!(actions[0].reason, "duped");
    assert!(
        actions[0].change.contains(&format!("item {pistol})")),
        "{:?}",
        actions[0]
    );

    // A reload: the pistol is gone, nothing more is taken.
    let reload = world.admin(&confirmed(&asked, "items_plan", &plan));
    assert!(
        reload.contains(&format!("no item {pistol} now")),
        "{reload}"
    );
    assert_eq!(
        world
            .accounts
            .get(id)
            .unwrap()
            .locked()
            .item(ammo)
            .unwrap()
            .condition_or_stack,
        1
    );
    assert_eq!(repository.all_admin_actions().len(), 1);
    assert_eq!(world.told.changed.locked().len(), 1);
}

#[test]
fn a_moderation_the_database_refused_says_so() {
    let (world, repository) = kept_world();
    let id = world.player("pain", "secret");
    world.accounts.get(id).unwrap().locked().generic_money = 2_000;
    world.accounts.flush();
    repository.fail_saves(true);
    let asked = [
        ("user", "pain"),
        ("silver", "-100"),
        ("money_reason", "farmed"),
    ];
    let plan = hidden(&world.admin(&asked), "money_plan");
    let done = world.admin(&confirmed(&asked, "money_plan", &plan));
    assert!(
        done.contains("Error: the change stands in memory only"),
        "{done}"
    );
    assert_eq!(world.balance(id), 1_900);
    // The saver writes it once the database takes it again.
    repository.fail_saves(false);
    world.accounts.flush();
    assert_eq!(repository.get(id).unwrap().generic_money, 1_900);
    assert_eq!(repository.all_admin_actions().len(), 1);
}

#[test]
fn a_used_confirm_changes_nothing_even_once_the_account_is_back() {
    let (world, repository) = kept_world();
    let id = world.player("pain", "secret");
    world.accounts.get(id).unwrap().locked().generic_money = 500;
    let asked = [
        ("user", "pain"),
        ("silver", "-100"),
        ("money_reason", "farmed"),
    ];
    let plan = hidden(&world.admin(&asked), "money_plan");
    let confirm = confirmed(&asked, "money_plan", &plan);
    world.admin(&confirm);
    assert_eq!(world.balance(id), 400);
    // The game gives the 100 back: the account is as at the preview.
    world.accounts.get(id).unwrap().locked().generic_money = 500;
    let again = world.admin(&confirm);
    assert!(again.contains("used already or is older"), "{again}");
    assert_eq!(world.balance(id), 500);
    assert_eq!(repository.all_admin_actions().len(), 1);

    // Items alike: part of a stack, the stack made whole again.
    let (ammo, units) = {
        let account = world.accounts.get(id).unwrap();
        let mut account = account.locked();
        let medkit = Dictionary::shared().item_named("medkit").unwrap().dict_id;
        let medkits = account.add_item(medkit, 5);
        (medkits, 5)
    };
    let ammo_text = ammo.to_string();
    let ammo_units = format!("u{ammo}");
    let asked = [
        ("tab", "items"),
        ("items_user", "pain"),
        ("take", ammo_text.as_str()),
        (ammo_units.as_str(), "1"),
        ("items_reason", "duped"),
    ];
    let plan = hidden(&world.admin(&asked), "items_plan");
    let confirm = confirmed(&asked, "items_plan", &plan);
    let stack = || {
        world
            .accounts
            .get(id)
            .unwrap()
            .locked()
            .item(ammo)
            .unwrap()
            .condition_or_stack
    };
    assert!(world.admin(&confirm).contains("1 item(s) taken"));
    assert_eq!(stack(), units - 1);
    world
        .accounts
        .get(id)
        .unwrap()
        .locked()
        .inventory
        .iter_mut()
        .find(|item| item.item_id == ammo)
        .unwrap()
        .condition_or_stack = units;
    let again = world.admin(&confirm);
    assert!(again.contains("used already or is older"), "{again}");
    assert_eq!(stack(), units);
    assert_eq!(repository.all_admin_actions().len(), 2);

    // A preview older than its life is refused, money and items.
    let money = [
        ("user", "pain"),
        ("silver", "-100"),
        ("money_reason", "farmed"),
    ];
    let plan = hidden(&world.admin(&money), "money_plan");
    let items_plan = hidden(&world.admin(&asked), "items_plan");
    world.web.plans.expire_all();
    let late = world.admin(&confirmed(&money, "money_plan", &plan));
    assert!(late.contains("older than 10 minutes"), "{late}");
    let late = world.admin(&confirmed(&asked, "items_plan", &items_plan));
    assert!(late.contains("older than 10 minutes"), "{late}");
    assert_eq!(world.balance(id), 500);
    assert_eq!(stack(), units);
    assert_eq!(repository.all_admin_actions().len(), 2);
}

#[test]
fn bare_digits_are_an_id_or_a_name_and_several_are_listed_never_guessed() {
    let world = world();
    world.accounts.get_or_create(1337, "Bystander");
    world.accounts.get_or_create(4242, "Other");
    for login in ["first", "second"] {
        let id = world.player(login, "secret");
        world.accounts.get(id).unwrap().locked().name = "1337".into();
    }
    // A user name in digits that has not signed in to 0.26g yet.
    world
        .web
        .store
        .sign_in_with_digest_from(
            &"4242".parse().unwrap(),
            &sha1_hex(b"secret"),
            "127.0.0.1".parse().unwrap(),
            Instant::now(),
        )
        .unwrap();
    let money =
        |user: &str| world.admin(&[("user", user), ("silver", "-5"), ("money_reason", "x")]);
    let items = |user: &str| world.admin(&[("tab", "items"), ("items_user", user)]);
    // `1337` is account 1337 and the two whose character is named so: all
    // three listed, none of them taken.
    for body in [money("1337"), items("1337")] {
        assert!(body.contains("Several accounts match"), "{body}");
        assert!(body.contains("#1337 Bystander") && body.matches("1337 (").count() == 2, "{body}");
        assert!(!body.contains("0x539") && !body.contains("money_plan") && !body.contains("name=take"));
    }
    // `4242` is account 4242 and the user name of another.
    for body in [money("4242"), items("4242")] {
        assert!(body.contains("Several accounts match") && body.contains("#4242 Other"), "{body}");
        assert!(!body.contains("money_plan") && !body.contains("name=take"));
    }
    for body in [money("#1337"), items("#1337")] {
        assert!(
            body.contains("Bystander") && body.contains("1337 (0x539)"),
            "{body}"
        );
    }
}

#[test]
fn a_take_value_that_is_no_item_id_says_so() {
    let world = world();
    let id = world.player("tester", "secret");
    let before = world.accounts.get(id).unwrap().locked().clone();
    let body = world.admin(&[
        ("tab", "items"),
        ("items_user", "tester"),
        ("take", "12abc"),
        ("items_reason", "x"),
    ]);
    assert!(
        body.contains("&quot;12abc&quot; is not an item id"),
        "{body}"
    );
    assert!(!body.contains("Units are a whole number"), "{body}");
    assert_eq!(*world.accounts.get(id).unwrap().locked(), before);
}

#[test]
fn a_moderation_waits_for_a_busy_saver_once_only() {
    let (world, repository) = kept_world();
    let id = world.player("pain", "secret");
    let other = world.player("bystander", "secret");
    world.accounts.get(id).unwrap().locked().generic_money = 2_000;
    world.accounts.flush();
    let asked = [
        ("user", "pain"),
        ("silver", "-100"),
        ("money_reason", "farmed"),
    ];
    let plan = hidden(&world.admin(&asked), "money_plan");
    // The saver is in a long pass: it holds the database.
    let held = repository.hold_saves();
    world.accounts.get(other).unwrap().locked().generic_money = 1;
    world.accounts.mark_dirty(other);
    std::thread::scope(|scope| {
        let saver = scope.spawn(|| world.accounts.flush());
        while repository.saves_held() == 0 {
            std::thread::yield_now();
        }
        let started = Instant::now();
        let done = world.admin(&confirmed(&asked, "money_plan", &plan));
        let waited = started.elapsed();
        assert!(done.contains("The database was busy"), "{done}");
        assert!(
            done.contains("the database is busy; shown next time"),
            "{done}"
        );
        assert!(
            waited < session::RESET_WRITE_WAIT + session::RESET_WRITE_WAIT / 2,
            "waited {waited:?}"
        );
        drop(held);
        saver.join().unwrap();
    });
    assert_eq!(world.balance(id), 1_900);
    world.accounts.flush();
    assert_eq!(repository.get(id).unwrap().generic_money, 1_900);
    assert_eq!(repository.all_admin_actions().len(), 1);
}

/// A bots' desk in memory: two groups (one with a shown-only knob), the
/// expected rates of two classes (one not measured), and what it was asked.
struct Desk {
    view: Mutex<session::v026g::bot_desk::DeskView>,
    asked: Mutex<Vec<String>>,
}

impl Desk {
    fn new() -> Self {
        use session::v026g::bot_desk::{
            ClassLine, ClassRates, DeskView, Group, Kept, Knob, KnobState, RatePoint, Rates, Text,
        };
        let knob = |key: &str, state: KnobState, value: &str| Knob {
            key: key.to_owned(),
            label: Text {
                en: "A <knob>",
                uk: "Параметр",
            },
            state,
            value: value.to_owned(),
            default: value.to_owned(),
            limits: "0.01–0.5".to_owned(),
            beside: None,
        };
        let view = DeskView {
            source: "the shipped defaults".to_owned(),
            kept: Kept::Memory,
            refused: None,
            groups: vec![
                Group {
                    key: "brackets",
                    title: Text {
                        en: "Skill by the players' equipment",
                        uk: "Навичка",
                    },
                    note: Some(Text {
                        en: "Shown only.",
                        uk: "Лише показано.",
                    }),
                    source: None,
                    knobs: vec![knob("skill.max", KnobState::Shown, "1")],
                },
                Group {
                    key: "hits",
                    title: Text {
                        en: "Hits a shot at skill 1",
                        uk: "Влучання",
                    },
                    note: None,
                    source: Some("PR #1089 <bench>".to_owned()),
                    knobs: vec![Knob {
                        beside: Some("factor at skill 1: 1.32".to_owned()),
                        ..knob("aim.class_aim.rifle", KnobState::Settable, "18.5")
                    }],
                },
                Group {
                    key: "balance",
                    title: Text {
                        en: "Self-balancing",
                        uk: "Самобалансування",
                    },
                    note: None,
                    source: None,
                    knobs: vec![
                        knob("skill.step", KnobState::Settable, "0.15"),
                        knob("skill.every_s", KnobState::Settable, "30"),
                    ],
                },
            ],
            rates: Rates {
                method: Text {
                    en: "On the <line>.",
                    uk: "На лінії.",
                },
                source: "PR #1089 <bench>".to_owned(),
                points: vec![
                    RatePoint {
                        band: Text {
                            en: "Skill",
                            uk: "Навичка",
                        },
                        what: None,
                        skill: 1.0,
                    },
                    RatePoint {
                        band: Text {
                            en: "Equipment 6-10",
                            uk: "Спорядження 6–10",
                        },
                        what: Some(Text {
                            en: "ceiling",
                            uk: "стеля",
                        }),
                        skill: 0.8,
                    },
                ],
                classes: vec![
                    ClassRates {
                        label: Text {
                            en: "Rifles",
                            uk: "Гвинтівки",
                        },
                        line: ClassLine::Pooled(vec![18.6, 18.2]),
                        bar: Some("bar at skill 1: 18–20 %".to_owned()),
                    },
                    ClassRates {
                        label: Text {
                            en: "Pistols",
                            uk: "Пістолети",
                        },
                        line: ClassLine::Unknown(Text {
                            en: "not <measured>",
                            uk: "не виміряно",
                        }),
                        bar: None,
                    },
                ],
            },
            audit: Vec::new(),
        };
        Self {
            view: Mutex::new(view),
            asked: Mutex::new(Vec::new()),
        }
    }
}

impl session::v026g::bot_desk::BotDesk for Desk {
    fn view(&self) -> session::v026g::bot_desk::DeskView {
        self.view.locked().clone()
    }

    fn set(
        &self,
        changes: &[(String, String)],
        from: &str,
    ) -> Result<Vec<session::v026g::bot_desk::Change>, String> {
        self.asked.locked().push(format!("set {changes:?} from {from}"));
        if let Some((key, _)) = changes.iter().find(|(_, text)| text == "<bad>") {
            return Err(format!("{key}: `<bad>` is not a number"));
        }
        let mut view = self.view.locked();
        let mut made = Vec::new();
        for (key, text) in changes {
            let knob = view
                .groups
                .iter_mut()
                .flat_map(|group| &mut group.knobs)
                .find(|knob| &knob.key == key)
                .ok_or("no such knob")?;
            made.push(session::v026g::bot_desk::Change {
                at: 1_761_998_400,
                from: from.to_owned(),
                key: key.clone(),
                old: knob.value.clone(),
                new: text.clone(),
            });
            knob.value = text.clone();
        }
        let older = std::mem::replace(&mut view.audit, made.clone());
        view.audit.extend(older);
        Ok(made)
    }

    /// The edits a set would make; the rifles' rate at skill 1 is the value
    /// typed, and their 0.8 point moves by 0.6 of the change.
    fn preview(
        &self,
        changes: &[(String, String)],
    ) -> Result<session::v026g::bot_desk::Preview, String> {
        use session::v026g::bot_desk::{ClassLine, Edit, Preview};
        self.asked.locked().push(format!("preview {changes:?}"));
        if let Some((key, _)) = changes.iter().find(|(_, text)| text == "<bad>") {
            return Err(format!("{key}: `<bad>` is not a number"));
        }
        let view = self.view.locked();
        let mut edits = Vec::new();
        let mut after = view.rates.clone();
        for (key, text) in changes {
            let knob = view
                .groups
                .iter()
                .flat_map(|group| &group.knobs)
                .find(|knob| &knob.key == key)
                .ok_or("no such knob")?;
            if &knob.value != text {
                edits.push(Edit {
                    key: key.clone(),
                    old: knob.value.clone(),
                    new: text.clone(),
                });
            }
            if key == "aim.class_aim.rifle" {
                let new: f32 = text.parse().map_err(|_| "not a number")?;
                if let ClassLine::Pooled(at) = &mut after.classes[0].line {
                    let old = at[0];
                    at[0] = new;
                    at[1] += 0.6 * (new - old);
                }
                if new > 20.0 {
                    after.classes[0].bar = Some(format!("{new:.1} % at skill 1, above its bar 18–20 %"));
                }
            }
        }
        Ok(Preview {
            edits,
            before: view.rates.clone(),
            after,
        })
    }

    fn reset(
        &self,
        group: Option<&str>,
        from: &str,
    ) -> Result<Vec<session::v026g::bot_desk::Change>, String> {
        self.asked.locked().push(format!("reset {group:?} from {from}"));
        let mut view = self.view.locked();
        let mut made = Vec::new();
        for taken in view
            .groups
            .iter_mut()
            .filter(|taken| group.is_none_or(|key| key == taken.key))
        {
            for knob in &mut taken.knobs {
                if knob.value != knob.default {
                    made.push(session::v026g::bot_desk::Change {
                        at: 1_761_998_460,
                        from: from.to_owned(),
                        key: knob.key.clone(),
                        old: knob.value.clone(),
                        new: knob.default.clone(),
                    });
                    knob.value = knob.default.clone();
                }
            }
        }
        let older = std::mem::replace(&mut view.audit, made.clone());
        view.audit.extend(older);
        Ok(made)
    }
}

#[test]
fn the_bots_tab_previews_a_save_sets_it_on_apply_and_resets_after_a_confirm() {
    let mut world = world();
    // A server without the bots' tuning says so.
    let off = world.admin(&[("tab", "bots")]);
    assert!(off.contains("The bots' tuning is not on this server."), "{off}");
    let desk = Arc::new(Desk::new());
    world.web.game.bots = Some(desk.clone());
    // Before the token: the tab, and nothing of the desk.
    let page = world.web.route(&get("/hidden"), "t").body;
    assert!(page.contains("id=tab-bots") && page.contains("Shown once the token is right."));
    assert!(!page.contains("skill.step"));
    // The tab: each group, a field for a settable knob only, the defaults, the limits, the resets.
    let shown = world.admin(&[("tab", "bots")]);
    assert!(shown.contains("id=tab-bots checked"), "{shown}");
    assert!(shown.contains("name=\"bot.skill.step\" value=\"0.15\""), "{shown}");
    assert!(shown.contains("name=\"was.skill.step\" value=\"0.15\""), "{shown}");
    assert!(!shown.contains("name=\"bot.skill.max\""), "{shown}");
    assert!(shown.contains("Shown only.") && shown.contains("A &lt;knob&gt;") && shown.contains("0.01–0.5"));
    assert!(shown.contains("value=\"reset:balance\"") && !shown.contains("value=\"reset:brackets\""));
    assert!(shown.contains("value=\"reset:all\"") && shown.contains("No changes yet."));
    // A hit rate's row: its factor beside the value, the group's calibration source, escaped.
    assert!(shown.contains("name=\"bot.aim.class_aim.rifle\" value=\"18.5\""), "{shown}");
    assert!(shown.contains("<small>factor at skill 1: 1.32</small>"), "{shown}");
    assert!(shown.contains("Calibration: PR #1089 &lt;bench&gt;"), "{shown}");
    // [A266] The expected rates: a class a row, the bands over their points, the method and the source, escaped; a
    // class not measured says why.
    assert!(shown.contains("<h2>Expected hits a shot, by class and skill</h2>"), "{shown}");
    assert!(
        shown.contains("<th colspan=1>Skill</th><th colspan=1>Equipment 6-10</th></tr><tr><th>1</th><th>ceiling 0.8</th></tr>"),
        "{shown}"
    );
    assert!(
        shown.contains("<tr><td>Rifles<br><small>not measured on its own yet: partly the pool's numbers</small><br><small>bar at skill 1: 18–20 %</small></td><td>18.6</td><td>18.2</td></tr>"),
        "{shown}"
    );
    assert!(shown.contains("<td colspan=2><small>not &lt;measured&gt;</small></td>"), "{shown}");
    assert!(shown.contains("On the &lt;line&gt;.") && shown.contains("Source: PR #1089 &lt;bench&gt;"), "{shown}");
    assert!(desk.asked.locked().is_empty());
    // A save first shows what changes and the expected rates old → new, the values typed kept in their fields (with
    // what they showed); only the fields changed are asked, and nothing is set.
    let rifles = [
        ("tab", "bots"),
        ("bot.aim.class_aim.rifle", "19"),
        ("was.aim.class_aim.rifle", "18.5"),
        ("bot.skill.step", "0.15"),
        ("was.skill.step", "0.15"),
    ];
    let previewed = world.admin(&rifles);
    assert!(
        previewed.contains("Not applied yet: check the change and the expected hit rates, then apply. aim.class_aim.rifle 18.5 → 19"),
        "{previewed}"
    );
    assert!(
        previewed.contains("</small></td><td><b>18.6 → 19.0</b></td><td><b>18.2 → 18.4</b></td></tr>"),
        "{previewed}"
    );
    assert!(previewed.contains("value=apply") && previewed.contains("value=cancel"), "{previewed}");
    assert!(previewed.contains("name=\"bot.aim.class_aim.rifle\" value=\"19\""), "{previewed}");
    assert!(previewed.contains("name=\"was.aim.class_aim.rifle\" value=\"18.5\""), "{previewed}");
    assert!(!previewed.contains("by class and skill"), "the preview's table stands in for the standing one");
    assert_eq!(
        desk.asked.locked().as_slice(),
        [r#"preview [("aim.class_aim.rifle", "19")]"#]
    );
    // Apply sets the same fields; the message says what changed and from when.
    let mut apply = rifles.to_vec();
    apply.push(("bots_do", "apply"));
    let applied = world.admin(&apply);
    assert!(
        applied.contains("Saved, from the next match: aim.class_aim.rifle 18.5 → 19"),
        "{applied}"
    );
    assert_eq!(
        desk.asked.locked().last().unwrap(),
        r#"set [("aim.class_aim.rifle", "19")] from on the server page from t"#
    );
    let saved = world.admin(&[
        ("tab", "bots"),
        ("bots_do", "apply"),
        ("bot.skill.step", "0.2"),
        ("was.skill.step", "0.15"),
        ("bot.skill.every_s", "30"),
        ("was.skill.every_s", "30"),
    ]);
    assert!(
        saved.contains("Saved, from the next match: skill.step 0.15 → 0.2"),
        "{saved}"
    );
    assert_eq!(
        desk.asked.locked().last().unwrap(),
        r#"set [("skill.step", "0.2")] from on the server page from t"#
    );
    // The audit, the newest first.
    assert!(saved.contains("2025-11-01 12:00"), "{saved}");
    // A refused value changes nothing, at the preview or the apply, and the reason is escaped.
    for pressed in ["save", "apply"] {
        let refused = world.admin(&[
            ("tab", "bots"),
            ("bots_do", pressed),
            ("bot.skill.every_s", "<bad>"),
            ("was.skill.every_s", "30"),
        ]);
        assert!(
            refused.contains("Refused, nothing changed: skill.every_s: `&lt;bad&gt;`"),
            "{refused}"
        );
        assert!(!refused.contains("value=apply"), "{refused}");
    }
    // A reset shows what goes back and waits for its confirm.
    let before = desk.asked.locked().len();
    let asked = world.admin(&[("tab", "bots"), ("bots_do", "reset:balance")]);
    assert!(
        asked.contains("Confirm below to put these back to their defaults: skill.step 0.2 → 0.15"),
        "{asked}"
    );
    assert!(asked.contains("value=\"confirm:balance\""), "{asked}");
    assert_eq!(desk.asked.locked().len(), before);
    let cancelled = world.admin(&[("tab", "bots"), ("bots_do", "cancel")]);
    assert!(!cancelled.contains("confirm:balance"));
    let done = world.admin(&[("tab", "bots"), ("bots_do", "confirm:balance")]);
    assert!(
        done.contains("Reset, from the next match: skill.step 0.2 → 0.15"),
        "{done}"
    );
    assert_eq!(
        desk.asked.locked().last().unwrap(),
        r#"reset Some("balance") from on the server page from t"#
    );
    // The whole tab's reset asks for no group; then nothing is left to reset.
    let all = world.admin(&[("tab", "bots"), ("bots_do", "reset:all")]);
    assert!(all.contains("aim.class_aim.rifle 19 → 18.5"), "{all}");
    world.admin(&[("tab", "bots"), ("bots_do", "confirm:all")]);
    assert_eq!(desk.asked.locked().last().unwrap(), "reset None from on the server page from t");
    let nothing = world.admin(&[("tab", "bots"), ("bots_do", "reset:all")]);
    assert!(nothing.contains("Nothing to reset"), "{nothing}");
    // Without the token nothing is asked.
    let before = desk.asked.locked().len();
    let wrong = world.web.route(
        &post(
            "/hidden",
            &[("token", "bad"), ("tab", "bots"), ("bots_do", "confirm:all")],
        ),
        "t",
    );
    assert!(wrong.body.contains("Wrong token"));
    assert_eq!(desk.asked.locked().len(), before);
}

#[test]
fn the_admin_mutes_and_unmutes_a_chat_with_its_audit_rows() {
    let (world, repository) = kept_world();
    let id = world.player("loud", "secret");
    world.player("bystander", "secret");
    let page = world.admin(&[("tab", "mute")]);
    assert!(page.contains("value=mute id=tab-mute checked"), "{page}");

    // A mute needs a reason and whole hours: nothing is done without them.
    let body = world.admin(&[("tab", "mute"), ("mute_user", "loud"), ("mute_reason", " ")]);
    assert!(body.contains("A reason is required"), "{body}");
    let body = world.admin(&[
        ("tab", "mute"),
        ("mute_user", "loud"),
        ("mute_hours", "soon"),
        ("mute_reason", "spam"),
    ]);
    assert!(body.contains("Hours: a whole number"), "{body}");
    let body = world.admin(&[
        ("tab", "mute"),
        ("mute_user", "ghost"),
        ("mute_reason", "x"),
    ]);
    assert!(body.contains("No account has that id"), "{body}");
    assert!(world.web.store.chat_ban(id).is_none());
    assert!(repository.all_admin_actions().is_empty());

    let body = world.admin(&[
        ("tab", "mute"),
        ("mute_user", "loud"),
        ("mute_hours", "2"),
        ("mute_reason", "<spam>"),
    ]);
    // One POST, one line a script greps for.
    let ban = world.web.store.chat_ban(id).expect("muted");
    assert_eq!(ban.reason, "<spam>");
    let until = ban.until.expect("timed");
    let said = format!(
        "loud's chat muted until {} {} UTC.",
        session::utc::date(until),
        session::utc::clock(until)
    );
    assert!(body.contains(&said), "{body}");
    let actions = repository.all_admin_actions();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].account_id, id);
    assert_eq!(actions[0].kind, "chat_mute");
    assert_eq!(actions[0].change, "chat muted");
    assert_eq!(actions[0].reason, "<spam>");
    assert_eq!(actions[0].before, "not muted");
    assert!(
        actions[0].after.starts_with("until "),
        "{}",
        actions[0].after
    );
    // The Mute tab lists it, escaped, with who muted it and its button.
    let list = world.admin(&[("tab", "mute")]);
    assert!(
        list.contains("Chat mutes") && list.contains("&lt;spam&gt;"),
        "{list}"
    );
    assert!(list.contains(&format!("name=unmute_id value=\"#{id}\"")), "{list}");
    assert!(list.contains("<td class=nowrap>on the server page</td>"), "{list}");

    // For good replaces it.
    let body = world.admin(&[
        ("tab", "mute"),
        ("mute_user", "loud"),
        ("mute_reason", "spam"),
    ]);
    assert!(body.contains("loud's chat muted for good."), "{body}");
    assert_eq!(
        world.web.store.chat_ban(id).map(|ban| ban.until),
        Some(None)
    );

    // A row's button lifts it, whatever the fields hold.
    let body = world.admin(&[("tab", "mute"), ("mute_user", "bystander"), ("unmute_id", &format!("#{id}"))]);
    assert!(body.contains(&format!("#{id} loud's chat unmuted.")), "{body}");
    assert!(world.web.store.chat_ban(id).is_none());
    let body = world.admin(&[("tab", "mute"), ("mute_user", "loud"), ("unmute", "1")]);
    assert!(body.contains("loud's chat was not muted."), "{body}");
    let actions = repository.all_admin_actions();
    assert_eq!(actions.len(), 3);
    assert!(actions.iter().any(|action| action.change == "chat unmuted"
        && action.before == "for good"
        && action.after == "not muted"));
    // Nothing of the account's game changes, and the other account is not muted.
    assert!(world.told.changed.locked().is_empty());
    assert!(world.web.store.chat_bans().is_empty());
}
