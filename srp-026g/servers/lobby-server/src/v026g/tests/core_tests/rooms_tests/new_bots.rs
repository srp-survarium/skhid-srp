//! A room's match with bots that asks for one more while it is played (`MatchHost::wanted_bots`): the lobby makes it as
//! those the match started with and adds its place, after any member who waits and never into the places kept for
//! players. The match server's half: `match_server`'s `late_join` tests of a new bot.

use session::MAX_PLAYERS_PER_MATCH;
use session::matchmaking_policy::{BotRefill, BotSeats};
use session::v026g::level_stats;
use session::v026g::rewards::Reward;
use survarium::v026g::faces::Faces;
use survarium::v026g::loadouts::{BotRole, bot_equipment_of};

use super::alone_with_bots::{bots, made, members, vote_and_start, world_of_bots_alone};
use super::made_with_bots::Made;
use super::*;
use crate::v026g::play::server_bot;

/// One bot, for team 0.
const ONE: BotSeats = BotSeats::Teams([1, 0]);

/// The match asks for `wanted` of the server's bots.
fn asks(world: &World, ticket: u32, wanted: BotSeats) {
    world.host.wanted.locked().insert(ticket, wanted);
}

/// The match of `room` takes players and asks for one bot, and the lobby's rooms have their tick.
fn asked(room: &mut Made) {
    let (ticket, _) = room.playing.expect("a match");
    room.tells();
    asks(&room.world, ticket, ONE);
    room.world.advance(Duration::from_secs(2));
}

/// The places the match has, as the lobby and the match server have them.
fn places(room: &Made) -> usize {
    let running = room.running();
    let (ticket, _) = room.playing.expect("a match");
    let made = room.world.host.made.locked();
    let setup = &made.iter().find(|(id, _)| *id == ticket).expect("a match the lobby made").1;
    let count = running.seats.len();
    assert_eq!((running.strengths.len(), running.names.len(), setup.players.len()), (count, count, count));
    count
}

/// The bots the rooms' list says are in the match of `room`.
fn listed_bots(room: &mut Made) -> usize {
    let list = rows(&mut room.world, room.owner, ROOMS_LIST, 32);
    let row = list.iter().find(|row| row.starts_with(&format!("{};", room.key))).expect("its row");
    row.split(';').nth(10).unwrap().parse().unwrap()
}

/// The place `member`'s session has in the match.
fn seat(room: &Made, member: usize) -> Option<usize> {
    let (_, id) = room.playing.expect("a match");
    let (match_id, place) = room.world.store.matchmaking().seat(room.world.ids[member].1)?;
    (match_id == id).then_some(place)
}

/// Takes the ammo out of `member`'s kit: it cannot play.
fn without_ammo(world: &mut World, member: usize) {
    world.change(member, |account| {
        for slot in [8, 9, 11, 12, 19, 20, 21, 22] {
            account.kits[0].slots[slot] = None;
        }
    });
}

/// One ask is one new place, also when the rooms tick twice within a second: a bot made as the match's own, with the
/// next number, name and face, the match's equipment and its team's next role, counted as an average player.
#[test]
fn a_matchs_ask_becomes_one_bot_made_as_those_it_started_with() {
    let mut room = Made::new(6);
    room.starts();
    let (ticket, _) = room.playing.expect("a match");
    // A bot of team 0 is out of the match, as one that left for a newcomer: its place stays.
    let gone = *room.on(0).last().unwrap();
    assert!(room.running().server_bots.contains(&gone));
    room.present &= !(1 << gone);
    room.tells();
    let (members, free, to_play) = room.listed();
    asks(&room.world, ticket, ONE);
    let now = room.world.now;
    room.world.core.room_tick(now);
    room.world.core.room_tick(now);

    assert_eq!(places(&room), 13);
    let running = room.running();
    assert_eq!((running.server_bots.len(), running.server_bots.last()), (12, Some(&12)));
    assert_eq!(running.seats[12], (0, 0), "no client's, on the team asked for");
    assert_eq!(running.strengths[12], level_stats::BOT_STRENGTH);
    assert_eq!(running.names[12], "Bot-12");
    let new_bots = running.new_bots.expect("a match that grows");
    let setup = room.world.host.made.locked().last().unwrap().1.clone();
    let faces = Faces::shared();
    let equipment = new_bots.bots.equipment;
    // Bot-1, one of those it started with.
    assert_eq!(setup.players[1].profile.face, faces.bot_face(new_bots.made_at, 1));
    assert_eq!(bot_equipment_of(&setup.players[1].profile).map(|(equipment, _)| equipment), Some(equipment));
    // Team 0 has had 5 bots, the match 11.
    let role = BotRole::nth(5);
    assert_ne!(role, BotRole::nth(11), "the team's round, not all bots'");
    let face = faces.bot_face(new_bots.made_at, 12);
    assert_eq!(setup.players[12], server_bot(12, 0, role, equipment, face));
    assert_eq!(room.listed(), (members, free, to_play - 1), "one place fewer to play in");
}

/// The player who comes after a new bot takes the place after it, and the results have a row for each: the bot's pays
/// nobody.
#[test]
fn the_player_after_a_new_bot_has_its_own_seat_and_result_row() {
    let mut room = Made::new(6);
    room.starts();
    asked(&mut room);
    assert_eq!(places(&room), 13);
    room.present |= 1 << 12;
    let bob = room.comes("Bob");
    assert_eq!(room.goes_in(bob), Some(1));
    assert_eq!(seat(&room, bob), Some(13));
    assert_eq!(places(&room), 14);
    let account = room.world.ids[bob].0;
    let (ticket, _) = room.playing.expect("a match");
    room.world.end_match(ticket, 0);
    let report = room.world.results.take_unseen(account).expect("its result").report;
    assert_eq!(report.player_of_row(14).map(|row| row.account_id), Some(account));
    let bot = report.player_of_row(13).expect("the new bot's row");
    assert_eq!((bot.account_id, &bot.reward), (0, &Reward::default()));
    let row = report.stats.rows.iter().find(|row| row.player_id == 13).expect("on the screen");
    assert_eq!(row.name, "Bot-12");
}

/// A match may ask again and again (it drops a new place no game installs in time, and may ask anew): it gets bots only
/// while the places kept for players stay.
#[test]
fn bots_come_only_down_to_the_places_kept_for_players() {
    let mut room = Made::new(6);
    room.starts();
    for (keep, roster) in [(Some("6"), 14), (None, 18)] {
        room.world.core.settings.bot_refill = BotRefill::default().keeping(keep).expect("a number of places");
        for _ in 0..8 {
            asked(&mut room);
        }
        assert_eq!(places(&room), roster, "{keep:?} kept");
        assert_eq!(room.listed().2, MAX_PLAYERS_PER_MATCH - roster);
    }
}

#[test]
fn with_the_rule_off_no_bot_comes_however_often_the_match_asks() {
    for (refill, roster) in [(BotRefill::Off, 12), (BotRefill::default(), 13)] {
        let mut room = Made::new(6);
        room.world.core.settings.bot_refill = refill;
        room.starts();
        asked(&mut room);
        assert_eq!(places(&room), roster, "{refill:?}");
    }
}

/// A member who can go in comes first, also while its wait after joining still runs; the bot comes after it.
#[test]
fn a_member_who_can_go_in_comes_before_a_bot() {
    let mut room = Made::new(6);
    room.starts();
    let bob = room.comes("Bob");
    asked(&mut room);
    assert_eq!(places(&room), 12, "it waits for the member");
    assert_eq!(room.goes_in(bob), Some(1));
    assert_eq!(seat(&room, bob), Some(12));
    room.world.advance(Duration::from_secs(2));
    assert_eq!(places(&room), 14);
    assert_eq!(room.running().server_bots.last(), Some(&13));
}

#[test]
fn a_member_who_cannot_go_in_holds_no_bot_back() {
    let mut room = Made::new(6);
    room.starts();
    let bob = room.comes("Bob");
    without_ammo(&mut room.world, bob);
    room.world.take(bob);
    asked(&mut room);
    assert_eq!(room.running().server_bots.last(), Some(&12));
    assert_eq!(sent_to_match(&room.world.take(bob)), None);
}

/// Members let in who cannot go in yet hold a place each: no bot takes it, and each goes in once it can.
#[test]
fn bots_leave_a_place_to_each_member_let_in() {
    let mut room = Made::new(6);
    room.starts();
    let waiting = ["Bob", "Carol", "Dave"].map(|name| {
        let member = room.comes(name);
        let kits = room.world.account(member).kits.clone();
        without_ammo(&mut room.world, member);
        room.world.take(member);
        (member, kits)
    });
    for _ in 0..8 {
        asked(&mut room);
    }
    assert_eq!(places(&room), MAX_PLAYERS_PER_MATCH - waiting.len());
    for (n, (member, kits)) in waiting.into_iter().enumerate() {
        room.world.change(member, |account| account.kits = kits);
        room.tells();
        room.world.advance(Duration::from_secs(17));
        assert_eq!(seat(&room, member), Some(17 + n));
    }
}

/// A bot the match does not take leaves no place in the store, the lobby's lists, the room's count or the match.
#[test]
fn a_bot_the_match_refuses_leaves_no_place_anywhere() {
    let mut room = Made::new(6);
    room.starts();
    let (ticket, _) = room.playing.expect("a match");
    let (listed, its_bots) = (room.listed(), room.running().server_bots.clone());
    room.world.host.rejecting.locked().insert(ticket);
    asked(&mut room);
    assert_eq!(places(&room), 12);
    assert_eq!(room.running().server_bots, its_bots);
    assert_eq!(room.listed(), listed);
    room.world.host.rejecting.locked().clear();
    room.world.host.wanted.locked().clear();
    // The store's roster: the next player takes the place after the last there was.
    let bob = room.comes("Bob");
    assert!(room.goes_in(bob).is_some());
    assert_eq!(seat(&room, bob), Some(12));
}

#[test]
fn no_bot_comes_with_a_maintenance_near() {
    let mut room = Made::new(6);
    room.starts();
    room.world.store.set_maintenance(Some(session::v026g::quests::now() + 20 * 60));
    asked(&mut room);
    assert_eq!(places(&room), 12);
    room.world.store.set_maintenance(None);
    asked(&mut room);
    assert_eq!(places(&room), 13);
}

/// The list counts a new bot while the match says it is present (its place is being installed in the games), and no
/// more once the match has dropped it; the roster keeps the place.
#[test]
fn the_list_counts_a_new_bot_as_the_match_says_it_is_present() {
    let mut room = Made::new(6);
    room.starts();
    assert_eq!(listed_bots(&mut room), 11);
    asked(&mut room);
    let to_play = room.listed().2;
    room.present |= 1 << 12;
    room.tells();
    assert_eq!(listed_bots(&mut room), 12);
    room.present &= !(1 << 12);
    room.tells();
    assert_eq!(listed_bots(&mut room), 11);
    assert_eq!(room.listed().2, to_play);
}

/// Where every player is alone, a new bot's role is the next of all the match's bots' and its side the shorter one
/// then; a public room has one place fewer free for each.
#[test]
fn where_every_player_is_alone_a_new_bot_takes_the_next_role_and_the_shorter_side() {
    let mut world = world_of_bots_alone();
    world.advance(Duration::from_secs(2));
    let key = world.core.rooms.level_room(15).unwrap().key;
    let alice = members(&mut world, key, 1)[0];
    let (ticket, setup) = vote_and_start(&mut world, key, &[alice]);
    let roster = setup.players.len();
    let free = world.core.rooms.get(key).unwrap().free_places();
    for _ in 0..2 {
        world.host.admitting.locked().insert(ticket);
        asks(&world, ticket, BotSeats::Own(1));
        world.advance(Duration::from_secs(2));
    }
    // `bots` holds their roles to one list, the new ones' with the rest.
    assert_eq!(bots(&made(&world, ticket)), roster - 1 + 2);
    let running = world.core.matches.values().next().expect("the match");
    assert_eq!(running.seats.len(), roster + 2);
    assert_ne!(running.seats[roster].1, running.seats[roster + 1].1, "each to the side shorter then");
    assert_eq!(world.core.rooms.get(key).unwrap().free_places(), free - 2);
}

/// A room with bots that is full of players, its match just started.
fn started_full(refill: BotRefill) -> Made {
    let mut room = Made::new(6);
    room.world.core.settings.bot_refill = refill;
    for n in 0..11 {
        room.comes(&format!("Member{n}"));
    }
    room.starts();
    assert!(room.running().server_bots.is_empty());
    room
}

/// The match that may get a bot is one of the most the server's bots play in at once, so that its first bot never makes
/// one more than that; with the rule off it never gets one and is none of them.
#[test]
fn a_match_full_of_players_is_a_bot_match_while_it_may_get_one() {
    for (refill, bot_matches) in [(BotRefill::default(), 1), (BotRefill::Off, 0)] {
        assert_eq!(started_full(refill).world.core.pvb_running(), bot_matches, "{refill:?}");
    }
}

/// A room full of players starts without a bot; the one its match asks for is Bot-1.
#[test]
fn a_match_that_started_without_bots_gets_its_first() {
    let mut room = started_full(BotRefill::default());
    asked(&mut room);
    let running = room.running();
    assert_eq!(running.server_bots, [12]);
    assert_eq!(running.names[12], "Bot-1");
    let setup = room.world.host.made.locked().last().unwrap().1.clone();
    assert_eq!(bot_equipment_of(&setup.players[12].profile).map(|(_, role)| role), Some(BotRole::nth(0)));
    assert_eq!(room.world.core.pvb_running(), 1);
}
