//! A room's matches with the server's bots where every player is alone (`docs/notes/ffa.md`): filled to a size in all,
//! whatever the room's size a side; a member who comes while one is played goes in, and a bot leaves for it.

use session::matchmaking_policy::Closed;
use session::v026g::match_kind::{BotsFrom, MatchKind};
use survarium::v026g::loadouts::{BotRole, bot_of};
use survarium::v026g::lobby::rooms::{PoolPick, PrivateKind, ROOM_CREATE_BOTS, RoomCreate, rules};
use survarium::v026g::twist::{Pick, Twist, Version};

use super::standing_bots::with_maps;
use super::*;
use crate::v026g::MatchSetup;

/// The size the bots fill a room's match to.
pub(super) fn size() -> usize {
    usize::from(rules().pvb.ffa.as_ref().expect("the test data's sizes").default())
}

/// A lobby whose bots have free-for-alls alone, each card dealt a version of its own.
pub(super) fn world_of_bots_alone() -> World {
    let mut world = with_maps();
    let alone = crate::v026g::pvb::offered_maps().filter(|map| map.mode.sides() == maps::Sides::Own);
    world.core.settings.pvb.bot_maps = alone.map(|map| map.id).collect();
    world
}

/// The match made last, `ticket`'s, of a card of room `key` with bots.
pub(super) fn made(world: &World, ticket: u32) -> MatchSetup {
    let (id, setup) = world.host.made.locked().last().expect("a match").clone();
    assert_eq!((id, setup.played.mode().sides()), (ticket, maps::Sides::Own));
    setup
}

/// Level room `key`'s `players`, all of its members, vote for its first card, one of its bots', and its match starts.
pub(super) fn vote_and_start(world: &mut World, key: u32, players: &[usize]) -> (u32, MatchSetup) {
    let card = world.core.rooms.get(key).unwrap().cards[0];
    assert!(card.bots());
    for &player in players {
        rows(world, player, ROOM_VOTE_BASE, 1);
    }
    // What its match will have is told before it: its size in all, or its members past it.
    let expected = size().max(players.len()).to_string();
    assert_eq!(in_all(&state(world, players[0])), Some(expected.as_str()));
    let wait = if players.len() == 1 { LONE_START } else { QUICK_START };
    let ticket = room_match_starts(world, players, wait);
    let setup = made(world, ticket);
    assert_eq!(setup.played, card.played);
    (ticket, setup)
}

/// `count` new players in level room `key`.
pub(super) fn members(world: &mut World, key: u32, count: usize) -> Vec<usize> {
    (0..count)
        .map(|n| {
            let member = world.connect(&format!("Member{n}"));
            rows(world, member, ROOM_JOIN_BASE + key, 1);
            world.take(member);
            member
        })
        .collect()
}

/// The setup's bots: how many, their roles one list and not one a side of the lobby's seating.
pub(super) fn bots(setup: &MatchSetup) -> usize {
    let bots: Vec<_> = setup.players.iter().filter(|player| player.driven).collect();
    let roles: Vec<BotRole> = bots.iter().map(|bot| bot_of(&bot.profile).expect("a bot's kit").1).collect();
    assert_eq!(roles, (0..bots.len()).map(BotRole::nth).collect::<Vec<_>>());
    bots.len()
}

/// Who is in the match now, a bit a place.
fn present(world: &World, ticket: u32, present: u32) {
    let view = LiveView {
        present,
        points: None,
        kills: [0, 0],
        played: Some(Duration::from_secs(60)),
        time_left: Some(Duration::from_secs(600)),
    };
    world.host.live.locked().insert(ticket, view);
}

/// The state's row of the match's players in all.
fn in_all(state: &[String]) -> Option<&str> {
    state.iter().find_map(|row| row.strip_prefix("Z;"))
}

/// A private room with bots of 8 a side: its free-for-all is filled to its own size and not to 16. Who comes while it is
/// played is told when the race is too far gone; else goes in, behind the bots.
#[test]
fn a_private_rooms_free_for_all_is_filled_to_its_size_in_all_and_takes_a_newcomer() {
    let mut world = world_of_bots_alone();
    let alice = world.connect("Alice");
    rows(&mut world, alice, ROOM_PIN_BASE + 1234, 1);
    let room = rows(&mut world, alice, ROOM_CREATE_BOTS, 1);
    let key: u32 = header(&room)[KEY].parse().unwrap();
    let join = |world: &mut World, name: &str| {
        let member = world.connect(name);
        rows(world, member, ROOM_PIN_BASE + 1234, 1);
        rows(world, member, ROOM_JOIN_BASE + key, 1);
        world.take(member);
        member
    };
    let bob = join(&mut world, "Bob");
    assert_eq!(world.core.rooms.get(key).unwrap().capacity(), 16);
    assert_eq!(in_all(&state(&mut world, alice)), None, "no match yet, and no vote");

    world.take(bob);
    let (ticket, _) = sent_to_match(&press_start(&mut world, alice)).expect("a match");
    let setup = made(&world, ticket);
    assert_eq!(setup.kind, MatchKind::WithBots(BotsFrom::Room(Entry::Pin)));
    assert_eq!((setup.players.len(), bots(&setup)), (size(), size() - 2));
    assert_eq!(sent_to_match(&world.take(bob)).map(|sent| sent.0), Some(ticket));
    let shown = size().to_string();
    assert_eq!(in_all(&state(&mut world, alice)), Some(shown.as_str()));

    let carol = join(&mut world, "Carol");
    world.host.closed.locked().insert(ticket, Closed::RaceLate);
    assert_eq!(join_row(&state(&mut world, carol)), Some("J;-1;9"));
    world.advance(Duration::from_secs(17));
    assert_eq!(sent_to_match(&world.take(carol)), None, "she waits for the next match");
    world.host.closed.locked().clear();
    world.host.admitting.locked().insert(ticket);
    world.advance(Duration::from_secs(1));
    assert_eq!(sent_to_match(&world.take(carol)).map(|sent| sent.0), Some(ticket));
    let running = world.core.matches.values().next().expect("the match");
    assert_eq!(running.seats.len(), size() + 1);
    assert_eq!(running.seats[size()].0, world.ids[carol].1, "behind the bots");
    // One of the bots has left for her: as many as before.
    present(&world, ticket, ((1 << (size() + 1)) - 1) & !(1 << 2));
    assert_eq!(in_all(&state(&mut world, alice)), Some(shown.as_str()));
    world.assert_clean();
}

/// A public room's: one player and the bots; then the match's ten places left take ten more, one at a time, a bot leaving
/// for each while there are any, humans alone from then on. The next one waits for the next match.
#[test]
fn a_public_free_for_all_keeps_its_size_as_humans_take_the_bots_places() {
    let mut world = world_of_bots_alone();
    world.advance(Duration::from_secs(2));
    let key = world.core.rooms.level_room(15).unwrap().key;
    let alice = members(&mut world, key, 1)[0];
    let (ticket, setup) = vote_and_start(&mut world, key, &[alice]);
    assert_eq!(setup.kind, MatchKind::WithBots(BotsFrom::Standing));
    assert_eq!(setup.room_minimum, Some(1));
    assert_eq!((setup.players.len(), bots(&setup)), (size(), size() - 1));
    let list = rows(&mut world, alice, ROOMS_LIST, 32);
    let row: Vec<&str> = list.iter().find(|row| row.contains(";Level 3;")).unwrap().split(';').collect();
    let listed = |at: usize| row[at].parse::<usize>().unwrap();
    assert_eq!((listed(4), listed(10), listed(11), listed(12)), (1, size() - 1, 20 - size(), size()), "{row:?}");

    let mut in_match = (1_u32 << size()) - 1;
    for place in size()..20 {
        present(&world, ticket, in_match);
        world.host.admitting.locked().insert(ticket);
        let member = world.connect(&format!("Late{place}"));
        rows(&mut world, member, ROOM_JOIN_BASE + key, 1);
        world.take(member);
        world.advance(Duration::from_secs(17));
        assert_eq!(sent_to_match(&world.take(member)).map(|sent| sent.0), Some(ticket), "place {place}");
        let running = world.core.matches.values().next().expect("the match");
        assert_eq!(running.seats.len(), place + 1);
        if let Some(bot) = running.server_bots.iter().copied().find(|&bot| in_match >> bot & 1 != 0) {
            in_match &= !(1 << bot);
        }
        in_match |= 1 << place;
        let humans = 2 + place - size();
        assert_eq!(in_match.count_ones() as usize, humans.max(size()));
    }
    let room = world.core.rooms.get(key).unwrap();
    assert_eq!((room.members.len(), room.free_places()), (21 - size(), 0));
    let next = world.connect("Next");
    rows(&mut world, next, ROOM_JOIN_BASE + key, 1);
    assert_eq!(world.core.rooms.queue_place(world.ids[next].0), Some((key, 1)));
}

/// More members than its size: all play and no bot does, still a match against bots; one more goes in beside them.
#[test]
fn a_free_for_all_with_bots_never_leaves_a_member_out() {
    let mut world = world_of_bots_alone();
    world.advance(Duration::from_secs(2));
    let key = world.core.rooms.level_room(15).unwrap().key;
    let count = size() + 2;
    let players = members(&mut world, key, count);
    let (ticket, setup) = vote_and_start(&mut world, key, &players);
    assert_eq!(setup.kind, MatchKind::WithBots(BotsFrom::Standing));
    assert_eq!((setup.players.len(), bots(&setup)), (count, 0));
    world.host.admitting.locked().insert(ticket);
    let late = world.connect("Late");
    let joined = rows(&mut world, late, ROOM_JOIN_BASE + key, 1);
    assert_eq!(in_all(&joined), Some((count + 1).to_string().as_str()));
    world.take(late);
    world.advance(Duration::from_secs(17));
    assert_eq!(sent_to_match(&world.take(late)).map(|sent| sent.0), Some(ticket));
}

/// A squad comes together, though in the match its two are nobody's mates.
#[test]
fn a_squad_goes_into_a_free_for_all_with_bots_together() {
    let mut world = world_of_bots_alone();
    world.advance(Duration::from_secs(2));
    let key = world.core.rooms.level_room(15).unwrap().key;
    let players = members(&mut world, key, 1);
    let (ticket, _) = vote_and_start(&mut world, key, &players);
    let bob = world.connect("Bob");
    let carol = world.connect("Carol");
    form_squad(&mut world, bob, carol);
    world.host.admitting.locked().insert(ticket);
    rows(&mut world, bob, ROOM_JOIN_BASE + key, 1);
    world.take(bob);
    world.take(carol);
    world.advance(Duration::from_secs(17));
    for member in [bob, carol] {
        assert_eq!(sent_to_match(&world.take(member)).map(|sent| sent.0), Some(ticket));
    }
}

/// The version its maker chose is what every free-for-all card of a room with bots plays, and its match. The room is its
/// maker's next create window, its size and version with it, until a room of players alone is. A create that names no
/// version, an older movie's, is dealt them.
#[test]
fn a_version_chosen_is_played_and_kept_for_the_next_window() {
    let mut world = world_of_bots_alone();
    let alice = world.connect("Alice");
    let entries = world.core.room_entries().len();
    let pool = (0..entries).fold(PoolPick::default(), PoolPick::with);
    let kept = |world: &mut World| header(&rows(world, alice, ROOM_FORM, 1))[8..].to_vec();
    let versions = |world: &World| -> Vec<Option<Version>> {
        let room = world.core.rooms.of(world.ids[alice].0).unwrap();
        room.cards.iter().map(|card| card.played.version()).collect()
    };
    assert_eq!(kept(&mut world), ["", "0", "0"], "no room made yet");
    let racket = Some(Version::Twist(Twist::Racket));
    let create = RoomCreate { pin: None, kind: PrivateKind::WithBots { size: 8, version: Some(Pick::Racket) }, pool };
    assert!(create.text().ends_with(";8;9"), "{}", create.text());
    let made_room = create_in_one(&mut world, alice, &create.text());
    assert_eq!(header(&made_room[0])[1], "R", "{made_room:?}");
    let cards = versions(&world);
    assert!(!cards.is_empty() && cards.iter().all(|&version| version == racket), "{cards:?}");
    world.take(alice);
    let (ticket, _) = sent_to_match(&press_start(&mut world, alice)).expect("a match");
    assert_eq!(made(&world, ticket).played.version(), racket);
    assert_eq!(kept(&mut world), ["", "8", "9"]);
    // One kept at 10 a side, which is offered no more: the nearest size.
    world.change(alice, |account| {
        account.room_settings.as_mut().expect("the last room").kind = PrivateKind::WithBots { size: 10, version: Some(Pick::Racket) };
    });
    assert_eq!(kept(&mut world), ["", "8", "9"]);

    world.end_match(ticket, 0);
    world.advance(Duration::from_secs(2));
    rows(&mut world, alice, ROOM_LEAVE, 1);
    let any = RoomCreate { pin: Some(42), kind: PrivateKind::WithBots { size: 6, version: None }, pool };
    assert!(any.text().ends_with(";6"), "an older movie's text: {}", any.text());
    create_in_one(&mut world, alice, &any.text());
    let cards = versions(&world);
    assert!(cards.iter().any(|&version| version != cards[0]), "dealt: {cards:?}");
    assert_eq!(kept(&mut world), ["0042", "6", "0"]);

    // Players alone, on free-for-alls alone: the plain one.
    let listed = world.core.room_entries();
    let alone = (0..entries).filter(|&at| maps::map_mode(listed[at].map_id).unwrap().mode == maps::GameMode::FreeForAll);
    let players = RoomCreate { pin: Some(43), kind: PrivateKind::Players, pool: alone.fold(PoolPick::default(), PoolPick::with) };
    create_in_one(&mut world, alice, &players.text());
    let cards = versions(&world);
    assert!(!cards.is_empty() && cards.iter().all(|&version| version == Some(Version::Plain)), "{cards:?}");
    assert_eq!(kept(&mut world), ["0043", "0", "0"]);
}
