use super::*;
use session::v026g::match_kind::{BotsFrom, MatchKind};

fn with_maps() -> World {
    let mut world = World::with_settings(Settings::local("127.0.0.1:0"));
    world.core.settings.pvb.enabled = true;
    world.core.settings.pvb.bot_maps = world
        .core
        .room_entries()
        .iter()
        .filter(|entry| crate::v026g::pvb::MAPS.contains(&entry.map_id))
        .map(|entry| entry.map_id)
        .take(4)
        .collect();
    assert_eq!(world.core.settings.pvb.bot_maps_ready().len(), 4);
    world
}

#[test]
fn one_permanent_bot_room_beside_ffa_entered_only_by_choice() {
    let mut world = with_maps();
    let alice = world.connect("Alice");
    let bob = world.connect("Bob");
    world.advance(Duration::from_secs(2));
    let key = world.core.rooms.bot_room().unwrap().key;
    let list = rows(&mut world, alice, ROOMS_LIST, 32);
    assert_eq!(list.len(), 3);
    assert_eq!(list[1].split(';').nth(9), Some("FFA-only"));
    assert_eq!(list[2].split(';').nth(9), Some("BOT"));
    assert_ne!(play_into_room(&mut world, alice), key.to_string());
    rows(&mut world, bob, ROOM_JOIN_BASE + key, 1);
    rows(&mut world, bob, ROOM_LEAVE, 1);
    world.advance(QUICK_START * 2);
    let room = world.core.rooms.bot_room().unwrap();
    assert_eq!(room.key, key);
    assert!(room.members.is_empty());
    assert!(world.host.made.locked().is_empty());
}

#[test]
fn no_bot_room_without_enabled_and_ready_maps() {
    let mut world = with_maps();
    world.core.settings.pvb.enabled = false;
    world.advance(Duration::from_secs(2));
    assert!(world.core.rooms.bot_room().is_none());
    world.core.settings.pvb.enabled = true;
    world.core.settings.pvb.bot_maps.clear();
    world.advance(Duration::from_secs(2));
    assert!(world.core.rooms.bot_room().is_none());
    assert!(world.core.rooms.standing().is_some());
}

#[test]
fn a_squad_can_start_together_against_bots() {
    let mut world = with_maps();
    let alice = world.connect("Alice");
    let bob = world.connect("Bob");
    form_squad(&mut world, alice, bob);
    world.advance(Duration::from_secs(2));
    let key = world.core.rooms.bot_room().unwrap().key;
    rows(&mut world, alice, ROOM_JOIN_BASE + key, 1);
    room_match_starts(&mut world, &[alice, bob], QUICK_START);
    let made = world.host.made.locked();
    let players = &made[0].1.players;
    assert_eq!(players.len(), 10);
    assert_eq!(players.iter().filter(|p| p.driven).count(), 8);
    assert_eq!(players[0].profile.team, players[1].profile.team);
}

#[test]
fn every_round_starts_with_only_the_bots_needed_for_five_per_team() {
    for count in [3, 9, 10, 12, 16] {
        let mut world = with_maps();
        world.advance(Duration::from_secs(2));
        let key = world.core.rooms.bot_room().unwrap().key;
        let players: Vec<_> = (0..count)
            .map(|i| {
                let member = world.connect(&format!("Player{i}"));
                rows(&mut world, member, ROOM_JOIN_BASE + key, 1);
                member
            })
            .collect();
        room_match_starts(&mut world, &players, QUICK_START);
        let made = world.host.made.locked();
        let roster = &made[0].1.players;
        assert_eq!(roster.len(), count.max(10));
        assert_eq!(
            roster.iter().filter(|p| p.driven).count(),
            10_usize.saturating_sub(count)
        );
    }
}

#[test]
fn solo_start_six_additions_four_replacements_then_queue_for_next_map() {
    let mut world = with_maps();
    let alice = world.connect("Alice");
    world.advance(Duration::from_secs(2));
    let key = world.core.rooms.bot_room().unwrap().key;
    rows(&mut world, alice, ROOM_JOIN_BASE + key, 1);
    let vote = state(&mut world, alice);
    assert_eq!(header(&vote)[17], "9");
    let room = world.core.rooms.get(key).unwrap();
    assert!(!room.cards.is_empty());
    assert!(
        room.cards
            .iter()
            .all(|c| world.core.settings.pvb.bot_maps.contains(&c.map().id))
    );
    let ticket = room_match_starts(&mut world, &[alice], QUICK_START);
    let room = world.core.rooms.get(key).unwrap();
    let Stage::InMatch {
        roster, match_id, ..
    } = room.stage
    else {
        panic!()
    };
    assert_eq!(roster, 10);
    {
        let made = world.host.made.locked();
        let setup = &made[0].1;
        assert_eq!(setup.kind, MatchKind::WithBots(BotsFrom::Standing));
        assert_eq!(setup.room_minimum, Some(1));
        assert_eq!(setup.players.iter().filter(|p| p.driven).count(), 9);
        assert_eq!(
            setup.players.iter().filter(|p| p.profile.team == 0).count(),
            5
        );
    }
    let mut present = (1_u32 << 10) - 1;
    let mut sides = [5_usize; 2];
    for (place, name) in (10..20).zip([
        "Bob", "Carol", "Dave", "Erin", "Frank", "Grace", "Hugo", "Ivy", "Jane", "Kate",
    ]) {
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
        let running = &world.core.matches[&match_id];
        assert_eq!(running.seats.len(), place + 1);
        let (session, team) = running.seats[place];
        assert_eq!(
            world.core.store.matchmaking().seat(session),
            Some((match_id, place))
        );
        let side = usize::from(team);
        if place < 16 {
            sides[side] += 1;
            assert!(sides[0].abs_diff(sides[1]) <= 1);
        } else {
            assert_eq!(sides, [8, 8]);
            let bot = running
                .server_bots
                .clone()
                .find(|&i| present >> i & 1 != 0 && running.seats[i].1 == team)
                .unwrap();
            present &= !(1 << bot);
        }
        present |= 1 << place;
    }
    assert_eq!(world.core.rooms.get(key).unwrap().free_places(), 0);
    let waiting = world.connect("Luke");
    world.host.live.locked().get_mut(&ticket).unwrap().present = present;
    let list = rows(&mut world, waiting, ROOMS_LIST, 32);
    assert!(list.iter().any(|row| row.ends_with(";BOT;5;1")), "{list:?}");
    rows(&mut world, waiting, ROOM_JOIN_BASE + key, 1);
    assert_eq!(
        world.core.rooms.queue_place(world.ids[waiting].0),
        Some((key, 1))
    );
    world.end_match(ticket, 0);
    world.advance(Duration::from_secs(2));
    let room = world.core.rooms.bot_room().unwrap();
    assert_eq!(room.key, key);
    assert!(room.members.contains(&world.ids[waiting].0));
    assert!(matches!(room.stage, Stage::Vote { .. }));
}
