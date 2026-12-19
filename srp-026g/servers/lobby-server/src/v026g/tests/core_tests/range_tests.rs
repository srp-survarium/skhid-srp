//! The shooting range (`range`): the ask (`4E 06 SR1;...`), the polls (`3B` at `RANGE_START`)
//! and their `R1` rows, the link and the token online, the match offline, the mark and the
//! account's stored rows, which no range changes.

use session::v026g::persist::{GameRepository, MemoryGameRepository};
use session::v026g::range_desk::{RangeDesk, Refused};
use session::v026g::range_setup::RangeSetup;
use survarium::v026g::lobby::range::RANGE_START;
use survarium::v026g::match_msgs::static_info::{KIT_NOT_LOADED, KIT_USABLE};

use survarium::v026g::maps::MapId;

use super::*;
use crate::v026g::Profile;
use crate::v026g::range::{Config, FETCH_WAIT, MARK_WITHOUT_LINK, PREPARE_WAIT};

/// The range's map of these tests: a Team Deathmatch map of the test data (it has no range map; the
/// lobby takes the map its settings name, `Config::map`).
fn range_map() -> MapId {
    maps::playable_in(maps::GameMode::TeamDeathmatch).next().expect("a TDM map").id
}

fn settings(profile: Profile) -> Settings {
    let mut settings = super::two_team_settings();
    settings.range = Config {
        enabled: true,
        map: Some(range_map()),
        min_revision: PATCH_REVISION,
    };
    settings.profile = profile;
    settings
}

/// An online lobby with its token desk.
fn online() -> (World, &'static RangeDesk) {
    online_with(GameAccounts::new())
}

fn online_with(accounts: GameAccounts) -> (World, &'static RangeDesk) {
    let mut world = World::with_accounts(settings(Profile::Online), accounts);
    let desk: &'static RangeDesk = Box::leak(Box::new(RangeDesk::new()));
    world.core.range_desk = Some(desk);
    (world, desk)
}

/// The movie's poll: `(9E text, R1 row)`.
fn poll(world: &mut World, index: usize) -> (Option<String>, String) {
    world.take(index);
    world.ask(index, request::ranking(RANGE_START, 1));
    // The online counts may come with it (`9F`): the poll's answer is the rest.
    let decoded: Vec<Decoded> = world
        .take(index)
        .into_iter()
        .filter(|message| matches!(message, Decoded::EloList(_) | Decoded::VideoLink { .. }))
        .collect();
    let (link, rows) = match &decoded[..] {
        [Decoded::EloList(rows)] => (None, rows),
        [Decoded::VideoLink { show, url }, Decoded::EloList(rows)] => {
            assert!(!show, "the link is never shown");
            (Some(url.clone()), rows)
        }
        other => panic!("not an R1 answer: {other:?}"),
    };
    let [(name, place, 0, 0)] = &rows[..] else {
        panic!("not one row: {rows:?}");
    };
    assert_eq!(*place, RANGE_START);
    (link, name.clone())
}

/// The stock first kit's gun (the TT-33): `(dict id, item id)`.
fn worn_gun(world: &World, index: usize) -> (u16, u32) {
    let account = world.account(index);
    let item = account.kits[0].slots[7].expect("the stock pistol").item_id;
    (account.item(item).unwrap().dict_id, item)
}

/// Ask with `text`; the ask itself is never answered (no search list, no row, no link).
fn ask(world: &mut World, index: usize, text: &str) {
    world.take(index);
    world.ask(index, request::find_players(text));
    let answered = world.take(index);
    assert!(
        answered.iter().all(|message| !matches!(
            message,
            Decoded::EloList(_) | Decoded::VideoLink { .. } | Decoded::Friendship(_) | Decoded::ConnectToMatch { .. }
        )),
        "an ask is answered by the polls alone: {answered:?}"
    );
}

/// The `82` among `decoded`: `(host, port, match id, team, match session)`.
fn connect(decoded: &[Decoded]) -> Option<(String, u16, u32, u8, u32)> {
    find(decoded, |message| match message {
        Decoded::ConnectToMatch {
            host,
            port,
            match_id,
            team,
            match_session,
        } => Some((host.clone(), *port, *match_id, *team, *match_session)),
        _ => None,
    })
}

/// An online ask of the worn gun up to "ready" on `port`: the token and the setup.
fn to_the_range(world: &mut World, desk: &RangeDesk, index: usize, port: u16) -> (String, RangeSetup) {
    let (dict, item) = worn_gun(world, index);
    ask(world, index, &format!("SR1;{dict};{item}"));
    let (link, row) = poll(world, index);
    assert_eq!(row, "R1;prepare");
    let token = link.expect("the link before the first prepare").strip_prefix("range ").expect("a range link").to_owned();
    let bytes = desk.take_setup(&token, world.now).expect("the setup, once");
    let setup = RangeSetup::decode(&bytes).expect("a setup");
    desk.ready(&token, port, world.now).expect("ready");
    world.advance(Duration::from_millis(1500));
    (token, setup)
}

#[test]
fn every_refusal_has_its_code() {
    // No ask yet.
    let (mut world, _) = online();
    let alice = world.connect("Alice");
    assert_eq!(poll(&mut world, alice), (None, "R1;none".into()));
    let (dict, item) = worn_gun(&world, alice);
    let good = format!("SR1;{dict};{item}");

    // Bad asks: 2.
    for bad in [
        "SR1;x".to_owned(),
        "SR1;60000;1".to_owned(),
        format!("SR1;{dict};{}", item + 1000),
        // A module the gun does not take, an ammunition it does not fire, parts on a gun with none.
        format!("SR1;{dict};{item};69;0;0;0;0;0;"),
        format!("SR1;{dict};{item};0;0;0;0;0;{dict};"),
        format!("SR1;{dict};{item};0;0;0;0;0;0;2682"),
    ] {
        ask(&mut world, alice, &bad);
        assert_eq!(poll(&mut world, alice), (None, "R1;no;2".into()), "{bad}");
    }
    // An item of the account's of another weapon is not that weapon's (an account's item ids are its own: another
    // account's are the same numbers).
    let other = world.account(alice).inventory.iter().find(|owned| owned.dict_id != dict).expect("its stash").item_id;
    ask(&mut world, alice, &format!("SR1;{dict};{other}"));
    assert_eq!(poll(&mut world, alice).1, "R1;no;2");
    let bob = world.connect("Bob");

    // Busy: in a squad with others.
    form_squad(&mut world, alice, bob);
    ask(&mut world, alice, &good);
    assert_eq!(poll(&mut world, alice).1, "R1;no;3");

    // Too old: a game under the least revision, or of none known.
    let carol = world.connect_revision("Carol", PATCH_REVISION - 1);
    let (dict, item) = worn_gun(&world, carol);
    ask(&mut world, carol, &format!("SR1;{dict};{item}"));
    assert_eq!(poll(&mut world, carol).1, "R1;no;4");
    let ids = signed_in(world.store, "Dave");
    let dave = world.connect_session(ids);
    let (dict, item) = worn_gun(&world, dave);
    ask(&mut world, dave, &format!("SR1;{dict};{item}"));
    assert_eq!(poll(&mut world, dave).1, "R1;no;4");

    // No range map: 6; switched off: 8.
    for (config, code) in [
        (Config { map: None, ..settings(Profile::Online).range }, "R1;no;6"),
        (Config { enabled: false, ..settings(Profile::Online).range }, "R1;no;8"),
    ] {
        let mut changed = settings(Profile::Online);
        changed.range = config;
        let mut world = World::with_settings(changed);
        world.core.range_desk = Some(Box::leak(Box::new(RangeDesk::new())));
        let erin = world.connect("Erin");
        let (dict, item) = worn_gun(&world, erin);
        ask(&mut world, erin, &format!("SR1;{dict};{item}"));
        assert_eq!(poll(&mut world, erin).1, code);
        assert!(world.host.made.locked().is_empty());
        world.assert_clean();
    }
    assert!(world.host.made.locked().is_empty(), "no match is ever made online");
    world.assert_clean();
}

#[test]
fn a_good_ask_gets_the_link_the_setup_once_and_the_range_after_ready() {
    let (mut world, desk) = online();
    let alice = world.connect("Alice");
    let bob = world.connect("Bob");
    let session = world.ids[alice].1;
    let (dict, item) = worn_gun(&world, alice);
    ask(&mut world, alice, &format!("SR1;{dict};{item}"));
    let (link, row) = poll(&mut world, alice);
    assert_eq!(row, "R1;prepare");
    let link = link.expect("a 9E just before the first prepare");
    let token = link.strip_prefix("range ").unwrap().to_owned();
    assert_eq!(token.len(), 32);
    assert!(token.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')));
    assert_eq!(poll(&mut world, alice), (None, "R1;prepare".into()), "the link once");
    // Bob's polls are his own.
    assert_eq!(poll(&mut world, bob), (None, "R1;none".into()));

    // The setup, once, by its token.
    let bytes = desk.take_setup(&token, world.now).expect("the setup");
    assert_eq!(desk.take_setup(&token, world.now), None);
    let setup = RangeSetup::decode(&bytes).unwrap();
    assert_eq!((setup.match_session, setup.map), (session, range_map()));
    assert!(setup.match_id != 0 && setup.match_id & 0x8000_0000 == 0);
    let kit = &setup.profile.kits[0];
    assert_eq!(kit.state, KIT_USABLE);
    let (gun, _) = kit.slots[7].unwrap();
    assert_eq!(setup.profile.items[usize::from(gun)].instance_id, item);
    assert!(kit.slots[10].is_none(), "no weapon 2");
    assert!(setup.profile.kits[1..].iter().all(|kit| kit.state == KIT_NOT_LOADED));
    // Busy while its host is prepared.
    ask(&mut world, alice, &format!("SR1;{dict};{item}"));
    assert_eq!(poll(&mut world, alice).1, "R1;prepare");

    // Ready: "match found", then 82 to 127.0.0.1 at the host's port, with the setup's match id and the session.
    desk.ready(&token, 47_301, world.now).unwrap();
    world.advance(Duration::from_millis(1500));
    let decoded = world.take(alice);
    assert!(matches!(queue_state(&decoded), Some(ClientState::InQueue { place: 0, .. })));
    assert_eq!(connect(&decoded), Some(("127.0.0.1".into(), 47_301, setup.match_id, 0, session)));
    assert_eq!(poll(&mut world, alice), (None, "R1;starting".into()));
    assert!(world.host.made.locked().is_empty(), "the real server makes no match");
    assert!(world.core.matches.is_empty());

    // At the range: busy as in a match. No room, no squad invite reaches it, Play starts nothing.
    world.ask(alice, request::find_players("S1C;P1234;1"));
    assert!(world.core.rooms.of(world.ids[alice].0).is_none());
    world.take(bob);
    world.ask(bob, request::important("Alice", 2, "invite"));
    assert!(world.take(alice).iter().all(|message| !matches!(message, Decoded::Important { kind: 2, .. })));
    world.ask(alice, request::play(1));
    assert!(world.core.rooms.of(world.ids[alice].0).is_none());
    assert!(world.core.at_range(session));

    // The leave: 85 state 0, the mark ends, the polls say none.
    world.take(alice);
    world.ask(alice, request::leave(0, true));
    assert_eq!(queue_state(&world.take(alice)), Some(ClientState::Lobby));
    assert!(!world.core.at_range(session));
    assert_eq!(poll(&mut world, alice), (None, "R1;none".into()));
    assert!(world.host.made.locked().is_empty());
    world.assert_clean();
}

#[test]
fn a_new_lobby_link_of_the_session_keeps_the_mark_until_the_leave() {
    let (mut world, desk) = online();
    let alice = world.connect("Alice");
    let ids = world.ids[alice];
    to_the_range(&mut world, desk, alice, 47_302);
    assert!(world.core.at_range(ids.1));
    // The link drops (a short server gap): the game connects again with its session.
    world.clients[alice].1 = std::mem::replace(&mut world.clients[alice].1, TestClient::new()).reconnected();
    world.clients[alice].0 = Peer::direct("127.0.0.1:49997".parse().unwrap());
    world.client(alice).sign_in_as_held(ids.1);
    world.advance(Duration::from_secs(3));
    assert!(world.client(alice).model.is_signed_in());
    assert!(world.core.at_range(ids.1), "the mark is the session's");
    assert_eq!(poll(&mut world, alice).1, "R1;starting");
    // A link that goes silent longer (the game loads the range, or the server restarts) costs neither the link's
    // session nor the mark: a match's rule.
    let silent = std::mem::replace(&mut world.clients[alice].1, TestClient::new());
    drop(silent);
    world.clients[alice].0 = Peer::direct("127.0.0.1:49995".parse().unwrap());
    world.advance(Duration::from_secs(130));
    assert!(world.core.links.is_empty(), "its link went");
    assert!(!world.store.has_ended(ids.1));
    assert!(world.core.at_range(ids.1));
    world.client(alice).sign_in(ids.1, false);
    world.settle();
    assert!(world.client(alice).model.is_signed_in());
    assert!(world.core.at_range(ids.1));
    assert_eq!(poll(&mut world, alice).1, "R1;starting");
    world.take(alice);
    world.ask(alice, request::leave(0, true));
    assert!(!world.core.at_range(ids.1));
    world.assert_clean();
}

#[test]
fn the_mark_ends_with_the_session_or_long_after_ready_without_a_link() {
    let (mut world, desk) = online();
    let alice = world.connect("Alice");
    let ids = world.ids[alice];
    to_the_range(&mut world, desk, alice, 47_303);
    // The game is gone: no link for ten minutes after "ready", the mark ends; then the session.
    let gone = std::mem::replace(&mut world.clients[alice].1, TestClient::new());
    drop(gone);
    world.clients[alice].0 = Peer::direct("127.0.0.1:49996".parse().unwrap());
    world.advance(Duration::from_secs(180));
    assert!(world.core.at_range(ids.1), "kept while its game may come back");
    assert!(!world.store.has_ended(ids.1));
    world.advance(MARK_WITHOUT_LINK);
    assert!(!world.core.at_range(ids.1));
    world.advance(Duration::from_secs(70));
    assert!(world.store.has_ended(ids.1));
    assert!(world.core.ranges.is_empty());
}

#[test]
fn no_ready_in_time_is_code_7_and_a_failed_host_code_5() {
    let (mut world, desk) = online();
    let alice = world.connect("Alice");
    let bob = world.connect("Bob");
    let (dict, item) = worn_gun(&world, alice);
    ask(&mut world, alice, &format!("SR1;{dict};{item}"));
    let token = poll(&mut world, alice).0.unwrap().strip_prefix("range ").unwrap().to_owned();
    world.advance(FETCH_WAIT + Duration::from_secs(2));
    assert_eq!(poll(&mut world, alice).1, "R1;no;7", "no updater fetched the setup");
    assert_eq!(desk.take_setup(&token, world.now), None, "the token is withdrawn");
    assert!(!world.core.at_range(world.ids[alice].1));
    // An updater that fetched it is waited for longer: its host may make the game data first.
    ask(&mut world, alice, &format!("SR1;{dict};{item}"));
    let token = poll(&mut world, alice).0.unwrap().strip_prefix("range ").unwrap().to_owned();
    desk.take_setup(&token, world.now).unwrap();
    world.advance(PREPARE_WAIT - Duration::from_secs(5));
    assert_eq!(poll(&mut world, alice).1, "R1;prepare");
    world.advance(Duration::from_secs(7));
    assert_eq!(poll(&mut world, alice).1, "R1;no;7");
    assert_eq!(desk.ready(&token, 47_306, world.now), Err(Refused::Unknown), "the token is withdrawn");
    assert!(!world.core.at_range(world.ids[alice].1));
    // A host ready late, within the wait, is still played on.
    ask(&mut world, alice, &format!("SR1;{dict};{item}"));
    let token = poll(&mut world, alice).0.unwrap().strip_prefix("range ").unwrap().to_owned();
    desk.take_setup(&token, world.now).unwrap();
    world.advance(PREPARE_WAIT - Duration::from_secs(5));
    desk.ready(&token, 47_307, world.now).unwrap();
    world.advance(Duration::from_millis(1500));
    assert_eq!(poll(&mut world, alice).1, "R1;starting");

    let (dict, item) = worn_gun(&world, bob);
    ask(&mut world, bob, &format!("SR1;{dict};{item}"));
    let token = poll(&mut world, bob).0.unwrap().strip_prefix("range ").unwrap().to_owned();
    desk.take_setup(&token, world.now).unwrap();
    desk.failed(&token, 1, world.now).unwrap();
    world.advance(Duration::from_millis(1500));
    assert_eq!(poll(&mut world, bob).1, "R1;no;5");
    assert!(connect(&world.take(bob)).is_none());
    // Refused, it may ask again.
    ask(&mut world, bob, &format!("SR1;{dict};{item}"));
    assert_eq!(poll(&mut world, bob).1, "R1;prepare");
    world.assert_clean();
}

#[test]
fn offline_the_lobby_makes_the_match_and_its_end_frees_the_player() {
    let mut world = World::with_settings(settings(Profile::Offline));
    let alice = world.connect("Alice");
    let ids = world.ids[alice];
    let (dict, item) = worn_gun(&world, alice);
    world.take(alice);
    world.ask(alice, request::find_players(&format!("SR1;{dict};{item}")));
    let decoded = world.take(alice);
    assert!(decoded.iter().all(|message| !matches!(message, Decoded::VideoLink { .. })), "no link offline");
    let made = world.host.made.locked().clone();
    let [(match_id, setup)] = &made[..] else { panic!("one match: {made:?}") };
    assert_eq!(setup.kind, session::v026g::match_kind::MatchKind::ShootingRange);
    assert_eq!(setup.played.map().id, range_map());
    assert_eq!(setup.players.len(), 9);
    let player = &setup.players[0];
    assert_eq!((player.session_id, player.account_id, player.driven, player.profile.team), (ids.1, ids.0, false, 0));
    for (n, target) in setup.players[1..].iter().enumerate() {
        assert!(target.driven && !target.bot && target.profile.team == 1);
        assert_eq!(target.profile.name, format!("Target {}", n + 1));
    }
    assert_eq!(connect(&decoded), Some(("127.0.0.1".into(), super::super::MATCH_PORT, *match_id, 0, ids.1)));
    assert_eq!(poll(&mut world, alice), (None, "R1;starting".into()));
    assert!(world.core.at_range(ids.1));

    // Its end (the player left by the menu, or it went quiet): no result, the player is free.
    world.host.open.locked().remove(match_id);
    world.inbox.match_finished(MatchFinished { match_id: *match_id, not_made: false });
    world.settle();
    assert_eq!(queue_state(&world.take(alice)), Some(ClientState::Lobby));
    assert!(!world.core.at_range(ids.1));
    assert_eq!(poll(&mut world, alice).1, "R1;none");
    world.assert_clean();
}

/// Nothing of the account is charged, worn or written by a range: its stored rows are the same
/// after an owned gun's range and a shop gun's sandbox range, and nothing was saved.
#[test]
fn the_accounts_stored_rows_are_the_same_before_and_after() {
    let mut repository = MemoryGameRepository::default();
    let accounts = GameAccounts::with_repository(Box::new(repository.clone())).unwrap();
    let (mut world, desk) = online_with(accounts);
    let alice = world.connect("Alice");
    world.accounts.flush();
    let rows = repository.load_all().unwrap();
    let saves = repository.saves();
    let (account, kept) = {
        let account = world.account(alice);
        (account.clone(), account.clone())
    };

    // The owned gun as it is.
    to_the_range(&mut world, desk, alice, 47_304);
    world.ask(alice, request::leave(0, true));
    // A shop gun the account does not own, stock, its usual round.
    let owned: Vec<u16> = account.inventory.iter().map(|item| item.dict_id).collect();
    let shop = shop_offers::price_list()
        .iter()
        .map(|price| price.dict_id)
        .find(|&dict| {
            !owned.contains(&dict)
                && Dictionary::shared().fits(dict, 7)
                && survarium::v026g::item_params::item_params(dict).is_some_and(|params| params.gun.is_some())
        })
        .expect("a gun of the shop");
    ask(&mut world, alice, &format!("SR1;{shop};0;0;0;0;0;0;0;"));
    let (link, row) = poll(&mut world, alice);
    assert_eq!(row, "R1;prepare");
    let token = link.unwrap().strip_prefix("range ").unwrap().to_owned();
    let setup = RangeSetup::decode(&desk.take_setup(&token, world.now).unwrap()).unwrap();
    let (gun, _) = setup.profile.kits[0].slots[7].unwrap();
    let gun = &setup.profile.items[usize::from(gun)];
    assert_eq!((gun.dict_id, gun.modifications.clone()), (shop, Vec::new()), "a stock gun");
    desk.ready(&token, 47_305, world.now).unwrap();
    world.advance(Duration::from_millis(1500));
    world.ask(alice, request::leave(0, true));

    world.accounts.flush();
    assert_eq!(*world.account(alice), kept, "the account in memory");
    assert_eq!(repository.load_all().unwrap(), rows, "the stored rows");
    assert_eq!(repository.saves(), saves, "nothing was written");
    world.assert_clean();
}

/// The range's poll is the range's, and kit 0's quick keys are left as they were.
#[test]
fn the_poll_is_the_ranges_and_no_quick_keys() {
    let (mut world, _) = online();
    let alice = world.connect("Alice");
    let keys = world.account(alice).kits[0].quick_order;
    assert_eq!(poll(&mut world, alice).1, "R1;none");
    assert_eq!(world.account(alice).kits[0].quick_order, keys);
    world.assert_clean();
}

/// Kit 0's quick-key order of code 1 000 000 (`lobby::presets::QUICK_KEYS_BASE` + 1 000 000, the
/// range's poll start once) is saved as every other order, and the range's poll still answers.
#[test]
fn kit_0s_quick_key_order_1_000_000_is_saved() {
    use survarium::v026g::lobby::presets::QUICK_KEYS_BASE;

    let (mut world, _) = online();
    let alice = world.connect("Alice");
    let order = quick_order::Order::of_code(1_000_000).expect("a valid order");
    assert_ne!(world.account(alice).kits[0].quick_order, order);
    world.take(alice);
    world.ask(alice, request::ranking(QUICK_KEYS_BASE + 1_000_000, 1));
    world.take(alice);
    assert_eq!(world.account(alice).kits[0].quick_order, order);
    assert_eq!(poll(&mut world, alice).1, "R1;none");
    world.assert_clean();
}
