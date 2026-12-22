//! Matches with the server's bots where every player is alone (`docs/notes/ffa.md`): filled to a size in all, whatever a
//! room's size a side; a member who comes while its room's is played goes in, and a bot leaves for it; the one Player vs
//! Bots makes is its player's alone.

use session::matchmaking_policy::Closed;
use session::v026g::match_kind::{BotsFrom, MatchKind};
use session::v026g::rooms::{Card, Row};
use survarium::v026g::loadouts::{BotRole, bot_of};
use survarium::v026g::lobby::rooms::{ROOM_CREATE_BOTS, RoomSize, rules};
use survarium::v026g::twist::Played;

use super::standing_bots::with_maps;
use super::*;
use crate::v026g::MatchSetup;
use crate::v026g::pvb::{Choice, HOLD, Hold};
use crate::v026g::rooms::RoomBots;

/// The size the bots fill a room's match to.
fn size() -> usize {
    usize::from(rules().pvb.ffa.as_ref().expect("the test data's sizes").default())
}

/// A plain free-for-all.
fn played() -> Played {
    let map = maps::playable_in(maps::GameMode::FreeForAll).next().expect("a free-for-all");
    Played::plain(maps::MatchMap::of(map.id).expect("a playable map"))
}

/// Room `key`'s match on a free-for-all card of `row`, made as its start makes one its bots may play: its ticket and
/// what the match server was asked for.
fn start(world: &mut World, key: u32, row: Row) -> (u32, MatchSetup) {
    let card = Card { row, played: played() };
    let room = world.core.rooms.get(key).expect("the room");
    let bots = RoomBots {
        from: row.bots_from(room.spec.door).expect("bots"),
        fill: room.bot_fill(card).expect("a size"),
    };
    let now = world.now;
    world.core.room_make_match(key, card, Some(bots), now);
    world.advance(Duration::from_millis(100));
    let made = world.host.made.locked().last().expect("a match").clone();
    assert_eq!(made.1.played, card.played);
    made
}

/// `count` new players in level room `key`.
fn members(world: &mut World, key: u32, count: usize) -> Vec<usize> {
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
fn bots(setup: &MatchSetup) -> usize {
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
    let mut world = with_maps();
    let alice = world.connect("Alice");
    rows(&mut world, alice, ROOM_PIN_BASE + 1234, 1);
    let made = rows(&mut world, alice, ROOM_CREATE_BOTS, 1);
    let key: u32 = header(&made)[KEY].parse().unwrap();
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

    let (ticket, setup) = start(&mut world, key, Row::Room);
    assert_eq!(setup.kind, MatchKind::WithBots(BotsFrom::Room(Entry::Pin)));
    assert_eq!((setup.players.len(), bots(&setup)), (size(), size() - 2));
    for member in [alice, bob] {
        assert_eq!(sent_to_match(&world.take(member)).map(|sent| sent.0), Some(ticket));
    }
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
    let mut world = with_maps();
    world.advance(Duration::from_secs(2));
    let key = world.core.rooms.level_room(15).unwrap().key;
    let alice = members(&mut world, key, 1)[0];
    let (ticket, setup) = start(&mut world, key, Row::Bots);
    assert_eq!(setup.kind, MatchKind::WithBots(BotsFrom::Standing));
    assert_eq!(setup.room_minimum, Some(1));
    assert_eq!((setup.players.len(), bots(&setup)), (size(), size() - 1));
    assert_eq!(sent_to_match(&world.take(alice)).map(|sent| sent.0), Some(ticket));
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
        if let Some(bot) = running.server_bots.clone().find(|&bot| in_match >> bot & 1 != 0) {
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
    let mut world = with_maps();
    world.advance(Duration::from_secs(2));
    let key = world.core.rooms.level_room(15).unwrap().key;
    let count = size() + 2;
    members(&mut world, key, count);
    let (ticket, setup) = start(&mut world, key, Row::Bots);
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
    let mut world = with_maps();
    world.advance(Duration::from_secs(2));
    let key = world.core.rooms.level_room(15).unwrap().key;
    members(&mut world, key, 1);
    let (ticket, _) = start(&mut world, key, Row::Bots);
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

/// Player vs Bots: the size chosen is the players in all, the player among them; nobody else comes in.
#[test]
fn a_free_for_all_chosen_against_bots_has_its_size_in_all() {
    let mut world = super::super::pvb_tests::world_with(5);
    for places in [8_u8, 10] {
        let player = world.connect(&format!("Player{places}"));
        let choice = Choice { size: RoomSize::InAll(places), played: played() };
        let hold = Hold { choice, until: world.now + HOLD };
        world.core.pvb_holds.insert(world.ids[player].0, hold);
        world.take(player);
        world.ask(player, request::play(1));
        world.advance(Duration::from_secs(1));
        let (ticket, _) = sent_to_match(&world.take(player)).expect("a match");
        let setup = world.host.made.locked().last().unwrap().1.clone();
        assert_eq!(setup.kind, MatchKind::WithBots(BotsFrom::Play));
        assert_eq!(setup.played.map().id, played().map().id);
        assert_eq!((setup.players.len(), bots(&setup)), (usize::from(places), usize::from(places) - 1));
        let running = world.core.matches.values().find(|running| running.ticket.match_id == ticket).unwrap();
        assert!(running.fixed_teams, "one player's");
    }
}
