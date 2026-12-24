//! A room's match that does not start tells every member why, once (`RoomCode`, `docs/notes/lobby.md`): the state's code,
//! and its numbers in the row `X`. So does a room with bots that may not be made yet.

use std::sync::atomic::Ordering;

use survarium::v026g::lobby::rooms::{PoolPick, PrivateKind, RoomCreate};

use super::standing_bots::with_maps;
use super::*;

const PIN: u16 = 1234;

/// The text of a create of a room with bots of 6 a side, every map in.
fn create_text(world: &World) -> String {
    let pool = (0..world.core.room_entries().len()).fold(PoolPick::default(), PoolPick::with);
    RoomCreate { pin: Some(PIN), kind: PrivateKind::WithBots { size: 6, version: None }, pool }.text()
}

/// A room with bots of a new player `name`: the player, and its key.
fn room_of(world: &mut World, name: &str) -> (usize, u32) {
    let owner = world.connect(name);
    let text = create_text(world);
    let made = create_in_one(world, owner, &text);
    (owner, header(&made[0])[KEY].parse().expect("a room"))
}

/// The state's code, and its row of numbers.
pub(super) fn told(state: &[String]) -> (String, Option<&str>) {
    let head = header(state);
    let code = if head[1] == "R" { &head[CODE] } else { &head[2] };
    (code.clone(), state.iter().find_map(|row| row.strip_prefix("X;")))
}

/// What `member` is told in its state now.
fn code_of(world: &mut World, member: usize) -> (String, Option<String>) {
    let state = state(world, member);
    let (code, numbers) = told(&state);
    (code, numbers.map(str::to_owned))
}

/// The state the owner's Start is answered with, among what else its game is told (a match server that fails: the lobby
/// again).
fn answer_to_start(world: &mut World, owner: usize) -> Vec<String> {
    let addr = world.clients[owner].0;
    let before = world.core.links[&addr].pushed.len();
    let now = world.now;
    world.core.handle(addr, ClientMessage::QueryRanking { start: ROOM_START, count: 1 }, now);
    let mut client = survarium::v026g::lobby::client_model::Client::signed_in();
    let pushed = world.core.links[&addr].pushed[before..].iter().map(|message| client.receive(message).unwrap());
    let states = pushed.filter_map(|decoded| match decoded {
        Decoded::EloList(rows) => Some(rows.into_iter().map(|row| row.0).collect()),
        _ => None,
    });
    states.last().expect("a state")
}

fn nothing() -> (String, Option<String>) {
    ("0".to_owned(), None)
}

/// A room with bots and two members, whose owner's Start is refused for each reason there is: its answer says which, the
/// other member's next state too, both once; the reason gone, the same Start makes the match.
#[test]
fn a_start_that_makes_no_match_tells_every_member_why() {
    type Change = fn(&mut World);
    let cases: [(&str, &str, Option<&str>, Change, Change); 4] = [
        // Another room's match is the one the server allows.
        ("as many matches with bots as allowed", "18", Some("1;1"), |world| world.core.settings.pvb.max_matches = 1, |world| {
            world.core.settings.pvb.max_matches = 2;
        }),
        ("the bots are off", "19", None, |world| world.core.settings.pvb.enabled = false, |world| {
            world.core.settings.pvb.enabled = true;
        }),
        ("no match server", "21", None, |world| world.host.fail.store(true, Ordering::Relaxed), |world| {
            world.host.fail.store(false, Ordering::Relaxed);
        }),
        (
            "a maintenance near",
            "9",
            None,
            |world| world.store.set_maintenance(Some(session::v026g::quests::now() + 20 * 60)),
            |world| world.store.set_maintenance(None),
        ),
    ];
    for (reason, code, numbers, comes, goes) in cases {
        let mut world = with_maps();
        world.core.settings.pvb.max_matches = 2;
        let (carol, _) = room_of(&mut world, "Carol");
        sent_to_match(&press_start(&mut world, carol)).expect("Carol's match");
        let (alice, key) = room_of(&mut world, "Alice");
        let bob = world.connect("Bob");
        rows(&mut world, bob, ROOM_PIN_BASE + u32::from(PIN), 1);
        rows(&mut world, bob, ROOM_JOIN_BASE + key, 1);
        world.take(bob);

        comes(&mut world);
        let answer = answer_to_start(&mut world, alice);
        assert_eq!(header(&answer)[1], "R", "{reason}: still in its room");
        assert_eq!(told(&answer), (code.to_owned(), numbers), "{reason}: {answer:?}");
        assert_eq!(code_of(&mut world, bob), (code.to_owned(), numbers.map(str::to_owned)), "{reason}: a member too");
        for member in [alice, bob] {
            assert_eq!(code_of(&mut world, member), nothing(), "{reason}: once");
        }
        assert_eq!(world.core.rooms.key_of(world.ids[bob].0), Some(key), "{reason}: the room stays");
        assert_eq!(world.host.made.locked().len(), 1, "{reason}: Carol's match alone");

        goes(&mut world);
        assert!(sent_to_match(&press_start(&mut world, alice)).is_some(), "{reason}: gone");
    }
}

/// Fewer than the match takes can play: the owner alone in its room with bots, its kit without ammo, where one is enough.
#[test]
fn a_match_with_too_few_who_can_play_says_how_many_it_takes() {
    let mut world = with_maps();
    let (alice, _) = room_of(&mut world, "Alice");
    let slots = world.account(alice).kits[0].slots;
    world.change(alice, |account| {
        for slot in [8, 9, 11, 12, 19, 20, 21, 22] {
            account.kits[0].slots[slot] = None;
        }
    });
    let answer = rows(&mut world, alice, ROOM_START, 1);
    assert_eq!(told(&answer), ("22".to_owned(), Some("0;1")), "{answer:?}");
    world.change(alice, |account| account.kits[0].slots = slots);
    assert!(sent_to_match(&press_start(&mut world, alice)).is_some());
}

/// Why the match of a room did not start is no news to one who has left it, nor in the room it went to.
#[test]
fn a_reason_goes_with_its_room() {
    let mut world = with_maps();
    let (alice, key) = room_of(&mut world, "Alice");
    let [bob, dave] = ["Bob", "Dave"].map(|name| world.connect(name));
    for member in [bob, dave] {
        rows(&mut world, member, ROOM_PIN_BASE + u32::from(PIN), 1);
        rows(&mut world, member, ROOM_JOIN_BASE + key, 1);
    }
    let (_, other) = room_of(&mut world, "Carol");
    world.core.settings.pvb.enabled = false;
    rows(&mut world, alice, ROOM_START, 1);
    // Its next request is the leave itself: the answer says nothing of the room it left.
    let left = rows(&mut world, bob, ROOM_LEAVE, 1);
    assert_eq!(told(&left), ("0".to_owned(), None), "{left:?}");
    world.core.rooms.leave(world.ids[dave].0);
    rows(&mut world, dave, ROOM_PIN_BASE + u32::from(PIN), 1);
    let joined = rows(&mut world, dave, ROOM_JOIN_BASE + other, 1);
    assert_eq!(header(&joined)[KEY], other.to_string(), "{joined:?}");
    assert_eq!(told(&joined), ("0".to_owned(), None), "{joined:?}");
}

/// In the pause after an AFK kick from a match with bots no room with bots is made, in one request or in the steps of an
/// older movie, and the answer says for how long yet. It is not the refusal of a create without a map.
#[test]
fn a_room_with_bots_in_the_afk_pause_says_the_seconds_left() {
    use survarium::v026g::lobby::rooms::ROOM_CREATE_BOTS;
    let mut world = with_maps();
    let alice = world.connect("Alice");
    let account = world.ids[alice].0;
    world.inbox.idle_removed(0x42, account, "Alice", true);
    world.settle();
    world.take(alice);
    let left = |world: &World| world.core.pvb_cooldown_remaining(account, world.now).expect("a pause").as_secs();
    // The state among what a create is answered with (the chat's line beside it).
    let state_of = |answers: Vec<Decoded>| {
        let mut states = answers.into_iter().filter_map(|answer| match answer {
            Decoded::EloList(rows) => Some(rows.into_iter().map(|row| row.0).collect::<Vec<_>>()),
            _ => None,
        });
        states.next_back().expect("a state")
    };
    let text = create_text(&world);
    let secs = left(&world);
    assert!(secs > 200, "{secs}");
    world.ask(alice, request::find_players(&text));
    let answer = state_of(world.take(alice));
    let shown = |answer: &[String]| {
        assert_eq!(answer[0], "S1;N;20;0;0", "{answer:?}");
        let secs = answer[1].strip_prefix("X;").and_then(|row| row.strip_suffix(";0")).expect("its seconds");
        secs.parse::<u64>().unwrap()
    };
    assert!(shown(&answer).abs_diff(secs) <= 1, "{answer:?}");

    world.advance(Duration::from_secs(100));
    world.take(alice);
    let secs = left(&world);
    world.ask(alice, request::ranking(ROOM_PIN_BASE + u32::from(PIN), 1));
    world.ask(alice, request::ranking(ROOM_CREATE_BOTS, 1));
    let answer = state_of(world.take(alice));
    assert!(shown(&answer).abs_diff(secs) <= 1, "{answer:?}");

    world.advance(Duration::from_secs(secs + 2));
    world.take(alice);
    let made = create_in_one(&mut world, alice, &text);
    assert_eq!(header(&made[0])[1], "R", "the pause over: {made:?}");
}
