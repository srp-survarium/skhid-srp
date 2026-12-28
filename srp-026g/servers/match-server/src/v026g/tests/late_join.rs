//! Exercise the real registry, game and transport. Scripted clients model
//! background resource completion independently of transport delivery; native
//! resource loading still needs its separate executable integration test.

use super::*;
use crate::v026g::JoinError;
use crate::v026g::reward_caps::Farming;
use session::matchmaking_policy::{BotFill, Closed, OwnFill, TeamFill};
use session::v026g::match_kind::{BotsFrom, Entry, MatchKind};
use survarium::v026g::maps;
use survarium::v026g::match_msgs::late_join::{Prepare, Prepared, Status};
use survarium::v026g::match_msgs::snapshot::KillsDeaths;
use survarium::v026g::match_msgs::{MAX_PLAYERS, ServerMessage, id, rules::state};
use survarium::v026g::match_msgs::static_info::{Privacy, parse_options};

fn running() -> Bench {
    let mut bench = Bench::growing(2, MAP_BATTERIES, Settings::default());
    bench.join_all();
    bench.run_long(25_000);
    assert_eq!(bench.game().rule_state(), state::IN_PROCESS);
    assert!(bench.game().admitting());
    bench
}

#[test]
fn admission_closes_at_the_end_of_the_match_and_stale_publications_expire() {
    let bench = running();
    let deadline = bench.game().admission_deadline(bench.now()).unwrap();
    assert!(
        bench
            .game()
            .admission_deadline(deadline - Duration::from_millis(1))
            .is_some()
    );
    assert!(bench.game().admission_deadline(deadline).is_none());
    assert!(
        bench
            .game()
            .admission_deadline(deadline + Duration::from_millis(1))
            .is_none()
    );
    assert!(
        bench
            .registry
            .admits(bench.match_id, deadline - Duration::from_millis(1))
    );
    assert!(!bench.registry.admits(bench.match_id, deadline));
    // No game-loop update is needed to reject a reservation after its deadline.
    bench
        .registry
        .set_admitting(bench.match_id, 2, Ok(Instant::now()), bench.game().live_phase());
    assert_eq!(
        bench.registry.join_running(bench.match_id, player(2)),
        Err(JoinError::Unavailable)
    );
    assert_eq!(
        bench.registry.formed(bench.match_id).unwrap().places.len(),
        2
    );
}

fn player(place: usize) -> MatchPlayer {
    MatchPlayer {
        session_id: session_of(place),
        account_id: 100 + place as u32,
        profile: profile(&format!("new-player-{place}"), (place % 2) as u8),
        bot: false,
        driven: false,
        language: None,
        called: Default::default(),
    }
}

/// A newcomer whose kit holds six grenades: a game's world's game objects
/// have one for each once that game has its place.
fn grenadier(place: usize) -> MatchPlayer {
    let mut player = player(place);
    let grenade = Dictionary::shared()
        .item_named("rgd-5")
        .expect("the grenade of the 0.26g dictionary")
        .dict_id;
    let index = player.profile.items.len() as u16;
    player.profile.items.push(MatchItem {
        instance_id: 2,
        dict_id: grenade,
        condition_or_stack: 6,
        ..MatchItem::default()
    });
    player.profile.kits[0].slots[13] = Some((index, 6));
    player
}

pub(super) fn reserve(bench: &mut Bench) -> usize {
    reserve_as(bench, player)
}

fn reserve_as(bench: &mut Bench, newcomer: fn(usize) -> MatchPlayer) -> usize {
    let place = bench.clients.len();
    let ticket = bench
        .registry
        .join_running(bench.match_id, newcomer(place))
        .unwrap();
    assert_eq!(ticket.match_id, bench.match_id);
    let map_id = bench.clients[0].sim.map_id;
    bench
        .clients
        .push(Client::growing(session_of(place), place + 1, map_id));
    bench
        .addrs
        .push(super::direct_peer(40_000 + place as u16));
    place
}

#[test]
fn a_genuinely_new_player_waits_for_resources_then_gets_a_post_barrier_snapshot() {
    let mut bench = running();
    let syncs = [bench.clients[0].model.syncs, bench.clients[1].model.syncs];
    bench.clients[1].auto_prepare = false;
    let place = reserve(&mut bench);
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    bench.clients[place].ready();
    assert!(bench.until(1_000, |b| !b.clients[1].prepares.is_empty()));
    let prepare = bench.clients[1].prepares[0].clone();
    assert_eq!(prepare.profile.name, "new-player-2");
    assert_eq!(prepare.proposal.place, 2);

    // E4's transport acknowledgement alone must never admit the newcomer.
    // Existing players still exchange movement/fire inputs during the wait.
    let clock_before = bench.clock();
    for _ in 0..60 {
        bench.clients[0].input(50, 0x21);
        bench.run(50);
    }
    assert!(bench.clock() >= clock_before + 3_000);
    assert!(bench.clients[1].relays_of(0).len() >= 50);
    assert!(bench.clients[place].snapshots().is_empty());
    assert!(!bench.clients[0].entered().contains(&2));
    assert_eq!(&bench.stages()[..2], "LL");

    // Neither a readiness message for another proposal nor Busy passes.
    let mut stale = Prepared {
        proposal: prepare.proposal,
        status: Status::Installed,
    };
    stale.proposal.serial += 100;
    bench.clients[1].send(id::LEAVE, &stale.encode().unwrap(), true);
    bench.clients[1].prepared(&prepare, Status::Busy);
    bench.run(1_200);
    assert!(bench.clients[place].snapshots().is_empty());

    let barrier_clock = bench.clock();
    bench.clients[1].prepared(&prepare, Status::Installed);
    assert!(bench.until(8_000, |b| b.stages() == "LLL"));
    let snapshots = bench.clients[place].snapshots();
    assert_eq!(snapshots.len(), 1);
    assert!(
        snapshots[0].1 >= barrier_clock,
        "{snapshots:?}, barrier {barrier_clock}"
    );
    assert!(bench.until(500, |b| b.clients.iter().all(|c| c.entered().contains(&2))));
    assert_eq!(
        [bench.clients[0].model.syncs, bench.clients[1].model.syncs],
        syncs
    );
    bench.run(5_000);
    assert_eq!(bench.game().resyncs(0), 0);
    assert_eq!(bench.game().resyncs(1), 0);
    assert_eq!(bench.game().resyncs(2), 0);
    // Right from its first report: its world was never asked for.
    assert_eq!(bench.clients[place].upload_requests, 0);
    bench.assert_no_faults();
}

/// A newcomer whose account has face 2 (`face-choice.md`).
fn faced(place: usize) -> MatchPlayer {
    let mut player = player(place);
    player.profile.face = survarium::v026g::faces::Faces::shared().face(2).unwrap();
    player
}

#[test]
fn a_newcomers_face_reaches_the_games_in_with_its_proposal_and_its_own_with_the_options() {
    let mut bench = running();
    let face = faced(0).profile.face;
    let place = reserve_as(&mut bench, faced);
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    let options = bench.clients[place].model.options.clone().unwrap();
    assert_eq!(options.players[place].face, face);
    bench.clients[place].ready();
    assert!(bench.until(1_000, |b| !b.clients[1].prepares.is_empty()));
    assert_eq!(bench.clients[1].prepares[0].profile.face, face);
    assert!(bench.until(8_000, |b| b.stages() == "LLL"));
    bench.assert_no_faults();
}

#[test]
fn a_roster_grows_across_both_mask_boundaries_and_stops_at_twenty() {
    let mut bench = running();
    for expected in 2..20 {
        assert!(bench.until(2_000, |b| b.game().admitting()));
        let place = reserve(&mut bench);
        assert_eq!(place, expected);
        bench.join(place);
        assert!(
            bench.until(8_000, |b| b
                .clients
                .iter()
                .all(|c| c.entered().contains(&(place as u8)))),
            "place {place}"
        );
        bench.clients[place].input(50, 0x21);
        bench.run(100);
        assert!(!bench.clients[0].relays_of(place as u8).is_empty());
        assert_eq!(bench.clients[0].model.syncs, 1);
        assert_eq!(bench.game().resyncs(0), 0);
        bench.assert_no_faults();
    }
    assert!(!bench.game().admitting());
    assert_eq!(
        bench.registry.join_running(bench.match_id, player(20)),
        Err(JoinError::Full)
    );
}

/// A bot's body in a world, dead.
fn dead_body() -> survarium::v026g::match_msgs::players::PlayerState {
    survarium::v026g::match_msgs::players::PlayerState {
        current_index: 0,
        target_index: 0,
        pickup: weapon_pickup::Record::EMPTY,
        items: vec![990_000],
        alive: false,
        has_to_die: false,
        look_pitch: 0.0,
        rotation_y: 0.0,
        actions_mask: 0,
        effects: 0,
    }
}

/// Two teams with bots stay at the room's size, in a public round and in the match of a room made with bots alike: each
/// newcomer takes one bot's place on its own side, that bot leaves once the newcomer is in, and the match takes newcomers
/// until its 20 places are given: 8 in 6 v 6, 4 in 8 v 8, none in 10 v 10. A bot that lives and would not respawn stays,
/// whoever waits. A newcomer that never comes costs its place, no bot, and the first player none of its pay: the farm caps
/// hold from the second human who is in.
#[test]
fn a_bot_leaves_its_team_for_each_newcomer_after_catchup() {
    for (size, takes, from, map) in [
        (8, 4, BotsFrom::Standing, MAP_BATTERIES),
        (8, 4, BotsFrom::Room(Entry::Open), MAP_TDM),
        (6, 8, BotsFrom::Room(Entry::Pin), MAP_TDM),
        (10, 0, BotsFrom::Room(Entry::Pin), MAP_BATTERIES),
    ] {
        let start = 2 * size;
        let mut setup = setup(start, map);
        setup.room_minimum = Some(1);
        setup.kind = MatchKind::WithBots(from);
        setup.bot_fill = Some(BotFill::Teams(TeamFill { a_side: size }));
        let driven: Vec<usize> = (1..start).collect();
        let mut bench = Bench::with_setup(setup, Settings::default(), &[], &driven, true);
        let bodies = |bench: &mut Bench, alive: bool| {
            let body = survarium::v026g::match_msgs::players::PlayerState { alive, ..dead_body() };
            for client in &mut bench.clients {
                client.sim.player_states[1..start].fill(Some(body.clone()));
                client.sim.team_respawn_from = alive.then_some((0, [false, false]));
            }
        };
        bench.join(0);
        bodies(&mut bench, false);
        bench.run_long(25_000);
        assert_eq!(bench.game().rule_state(), state::IN_PROCESS);
        let sides = [size as u8; 2];
        assert_eq!(bench.game().live_now(bench.now()).players, sides);
        let never_comes = (from == BotsFrom::Standing).then_some(0);
        let mut left = 0;
        for newcomer in 0..takes {
            assert!(bench.until(3_000, |b| b.game().admitting()), "{size} v {size}: newcomer {newcomer}");
            let place = reserve(&mut bench);
            assert_eq!(place, start + newcomer);
            if left == 0 {
                assert_eq!(bench.game().farming(), Farming::Alone, "one human in it, another given a place");
            }
            if never_comes == Some(newcomer) {
                bench.run_long(21_000);
                assert!(bench.registry.seat(session_of(place)).is_none());
                assert_eq!(bench.clients[0].left().len(), left);
                assert_eq!(bench.game().farming(), Farming::Alone, "who never came feeds nobody");
                continue;
            }
            let waits = left == 1;
            bodies(&mut bench, waits);
            bench.run(200);
            assert_eq!(bench.clients[0].left().len(), left, "nobody leaves before the newcomer is in");
            bench.join(place);
            if waits {
                bench.run(2_000);
                assert!(!bench.clients[0].entered().contains(&(place as u8)), "no bot can leave safely");
                assert_eq!(bench.clients[0].left().len(), left);
                bodies(&mut bench, false);
            }
            assert!(bench.until(8_000, |b| b.clients[0].entered().contains(&(place as u8))), "place {place}");
            bench.run(400);
            assert_eq!(bench.game().live_now(bench.now()).players, sides, "{size} v {size}: place {place} is in");
            assert_eq!(bench.game().farming(), Farming::Capped);
            let gone = bench.clients[0].left();
            left += 1;
            assert_eq!(gone.len(), left);
            let last = usize::from(gone[left - 1]);
            assert!((1..start).contains(&last), "a bot left: {gone:?}");
            let formed = bench.registry.formed(bench.match_id).unwrap();
            assert_eq!(formed.places[last].team, formed.places[place].team, "of the newcomer's side");
        }
        bench.run_long(3_000);
        assert_eq!(bench.game().closed_to_joiners(), Some(Closed::Full), "{size} v {size}: its 20 places are given");
        assert_eq!(bench.registry.join_running(bench.match_id, player(20)), Err(JoinError::Full));
        assert_eq!(bench.game().resyncs(0), 0);
        bench.assert_no_faults();
    }
}

/// A free-for-all of one player and the server's bots, its places after the first, made at `from`.
fn alone_with_bots(places: usize, from: BotsFrom) -> Bench {
    let map = maps::playable_in(maps::GameMode::FreeForAll).next().expect("a free-for-all");
    let mut setup = setup(places, map.id);
    setup.kind = MatchKind::WithBots(from);
    setup.bot_fill = Some(BotFill::Own(OwnFill { start_in_all: places, cap_in_all: MAX_PLAYERS }));
    Bench::with_setup(setup, Settings::default(), &[], &(1..places).collect::<Vec<_>>(), true)
}

/// Where every player is alone, a bot leaves for each human who comes, in a public round and in the match of a room made
/// with bots alike: the one with the fewest kills, once the newcomer is in. The one who leads stays, and the last human
/// plays beside it. With two thirds of the kills that win the match takes nobody.
#[test]
fn a_bot_leaves_for_each_human_where_every_player_is_alone() {
    const PLACES: usize = 5;
    // Bots 2, 4 and 1 leave in that order; 3 leads.
    let kills = |leader: u16| [0, 3, 1, leader, 2];
    let tell = |bench: &mut Bench, leader: u16| {
        let mut records = kills(leader).map(|kills| KillsDeaths { kills, ..KillsDeaths::default() }).to_vec();
        // Of the player: a world of kills and no deaths is not believed.
        records[0].deaths = kills(leader).iter().sum();
        for client in &mut bench.clients {
            client.sim.kd_from = Some((0, records.clone()));
            client.sim.player_states[1..PLACES].fill(Some(dead_body()));
        }
    };
    for from in [BotsFrom::Standing, BotsFrom::Room(Entry::Pin), BotsFrom::Room(Entry::Open)] {
        let mut bench = alone_with_bots(PLACES, from);
        bench.join(0);
        tell(&mut bench, 9);
        bench.run_long(60_000);
        assert_eq!(bench.game().rule_state(), state::IN_PROCESS);
        let mut left = Vec::new();
        for leaves in [Some(2), Some(4), Some(1), None] {
            assert!(bench.until(3_000, |b| b.game().admitting()), "{from:?}: {left:?} left");
            let place = reserve(&mut bench);
            tell(&mut bench, 9);
            bench.run(200);
            assert_eq!(bench.clients[0].left(), left, "nobody leaves before the newcomer is in");
            bench.join(place);
            assert!(bench.until(8_000, |b| b.clients[0].entered().contains(&(place as u8))), "place {place}");
            bench.run(400);
            left.extend(leaves);
            assert_eq!(bench.clients[0].left(), left, "{from:?}: for place {place}");
            let present = bench.game().live_now(bench.now()).present.count_ones() as usize;
            assert_eq!(present, PLACES + usize::from(leaves.is_none()));
        }
        tell(&mut bench, 20);
        bench.run_long(12_000);
        assert_eq!(bench.game().closed_to_joiners(), Some(Closed::RaceLate));
        assert_eq!(bench.game().resyncs(0), 0);
        bench.assert_no_faults();
    }
}

/// A private room's 1 v 0 (a room minimum of one) takes a late joiner on
/// its empty side, as any room's match.
#[test]
fn a_1_v_0_room_match_takes_a_late_joiner_on_its_empty_side() {
    let mut bench = Bench::room(&[0], MAP_BATTERIES, Settings::default(), 1);
    bench.join_all();
    bench.run_long(25_000);
    assert_eq!(bench.game().rule_state(), state::IN_PROCESS);
    assert!(bench.game().admitting());
    let place = reserve(&mut bench);
    bench.join(place);
    assert!(bench.until(8_000, |b| {
        b.clients
            .iter()
            .all(|c| c.entered().contains(&(place as u8)))
    }));
    let formed = bench.registry.formed(bench.match_id).unwrap();
    assert_eq!(
        formed.places.iter().map(|p| p.team).collect::<Vec<_>>(),
        [0, 1]
    );
    bench.run_long(5_000);
    assert_eq!(bench.game().resyncs(0), 0);
    assert_eq!(bench.game().resyncs(place), 0);
    bench.assert_no_faults();
}

/// A match made for one place plays from its first entry (`static_info::Start::AtOnce`): it has
/// no countdown for anybody to come into. A newcomer in what was the countdown's time joins a
/// match in play, as into any; so does its first player, back after it left. The games agree on
/// the time rule (its state and the start of play: the first entry's time) and none is resynced.
#[test]
fn a_match_of_one_plays_at_once_and_its_late_joiners_join_it_in_play() {
    let mut bench = Bench::room(&[0], MAP_BATTERIES, Settings::default(), 1);
    bench.join_all();
    assert!(bench.until(2_000, |b| b.game().rule_state() == state::IN_PROCESS));
    let rule = |b: &Bench, place: usize| b.clients[place].sim.rule_at(b.clock());
    let started = rule(&bench, 0).start;
    assert_eq!(rule(&bench, 0).state, state::IN_PROCESS);
    assert_eq!(started, bench.game().events().first().map(|(at, _, _)| *at), "play began with the entry");

    // Three seconds in: the countdown would have 17 s to go.
    bench.run(3_000);
    assert!(bench.game().admitting());
    let place = reserve(&mut bench);
    bench.join(place);
    assert!(bench.until(8_000, |b| b.clients.iter().all(|c| c.entered().contains(&(place as u8)))));
    bench.run_long(5_000);
    for game in [0, place] {
        assert_eq!((rule(&bench, game).state, rule(&bench, game).start), (state::IN_PROCESS, started), "game {game}");
    }

    // The first player's game goes and is started anew: back into the same match in play.
    bench.clients[0].drop_link();
    assert!(bench.until(1_000, |b| b.clients[place].left() == [0]));
    bench.run(2_000);
    bench.restart(0);
    bench.clients[0].connect();
    assert!(bench.until(1_000, |b| b.clients[0].model.options.is_some()));
    bench.clients[0].ready();
    assert!(bench.until(10_000, |b| b.stages() == "LL"));
    bench.run_long(5_000);
    for game in [0, place] {
        assert_eq!((rule(&bench, game).state, rule(&bench, game).start), (state::IN_PROCESS, started), "game {game}");
    }
    assert_eq!(bench.game().rule_state(), state::IN_PROCESS);
    assert_eq!((bench.game().resyncs(0), bench.game().resyncs(place)), (0, 0));
    bench.assert_no_faults();
}

#[test]
fn tdm_newcomer_reloads_its_reset_tickets_without_reloading_existing_players() {
    use survarium::v026g::match_msgs::snapshot::Tdm;
    let mut bench = Bench::growing(2, MAP_TDM, Settings::default());
    bench.join_all();
    bench.run_long(25_000);
    assert_eq!(bench.game().rule_state(), state::IN_PROCESS);
    assert!(bench.game().admitting());
    let standing = Some((
        bench.clock() / 50 * 50 + 100,
        Tdm {
            tickets: [88, 78],
            alive_players_mask: 0b11,
            active_players_mask: 0b11,
        },
    ));
    for client in &mut bench.clients {
        client.sim.tdm_from = standing;
    }
    bench.run_long(6_000);
    let place = reserve(&mut bench);
    bench.clients[place].sim.tdm_from = standing;
    bench.join(place);
    assert!(bench.until(8_000, |b| {
        b.clients
            .iter()
            .all(|c| c.entered().contains(&(place as u8)))
    }));
    assert_eq!(bench.clients[0].model.syncs, 1);
    assert_eq!(bench.clients[1].model.syncs, 1);
    assert_eq!(bench.game().resyncs(0), 0);
    assert_eq!(bench.game().resyncs(1), 0);
    assert_eq!(bench.game().reloads(place), 1);
    assert_eq!(bench.clients[place].model.syncs, 2);
    bench.run_long(5_000);
    assert_eq!(bench.game().resyncs(place), 0);
    bench.assert_no_faults();
}

#[test]
fn growing_dialect_requires_an_explicit_client_capability() {
    let mut bench = Bench::growing(1, MAP_BATTERIES, Settings::default());
    bench.clients[0] = Client::new(session_of(0), true, 1, MAP_BATTERIES);
    bench.clients[0].connect();
    assert!(bench.until(1_000, |b| b.clients[0].disconnected));
    assert!(bench.clients[0].model.options.is_none());
    let mut bench = Bench::new(1, MAP_BATTERIES, Settings::default());
    bench.clients[0] = Client::growing(session_of(0), 1, MAP_BATTERIES);
    bench.clients[0].connect();
    assert!(bench.until(1_000, |b| b.clients[0].disconnected));
}

#[test]
fn stock_debug_flag_is_not_a_growing_roster_capability() {
    use survarium::v026g::match_msgs::late_join::{
        has_carried_replay, has_connect_capability, has_exact_worlds, has_world_receipts,
    };
    for flag in 0..=u8::MAX {
        let dialect = matches!(flag, 0x80..=0x8F);
        assert_eq!(has_connect_capability(flag), dialect);
        assert_eq!(has_world_receipts(flag), dialect && flag & 0x02 != 0);
        assert_eq!(has_exact_worlds(flag), dialect && flag & 0x04 != 0);
        assert_eq!(has_carried_replay(flag), dialect && flag & 0x08 != 0);
    }
    for growing in [false, true] {
        let mut bench = if growing {
            Bench::growing(1, MAP_BATTERIES, Settings::default())
        } else {
            Bench::new(1, MAP_BATTERIES, Settings::default())
        };
        let mut payload = session_of(0).to_le_bytes().to_vec();
        payload.push(0xff);
        bench.clients[0].send(id::CONNECT, &payload, true);
        if growing {
            assert!(bench.until(1_000, |b| b.clients[0].disconnected));
        } else {
            assert!(bench.until(1_000, |b| b.clients[0].model.options.is_some()));
            assert!(!bench.clients[0].disconnected);
        }
    }
}

#[test]
fn failed_preparation_disconnects_only_the_newcomer() {
    let mut bench = running();
    bench.clients[1].auto_prepare = false;
    let place = reserve(&mut bench);
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    bench.clients[place].ready();
    assert!(bench.until(1_000, |b| !b.clients[1].prepares.is_empty()));
    let prepare = bench.clients[1].prepares[0].clone();
    bench.clients[1].prepared(&prepare, Status::Failed);
    assert!(bench.until(1_000, |b| b.clients[place].disconnected));
    bench.run(2_000);
    assert_eq!(&bench.stages()[..2], "LL");
    assert!(bench.clients[0].snapshots().len() == 1);
    assert!(!bench.clients[0].entered().contains(&2));
    // A partially installed descriptor is retained, never recycled for a
    // different account under the same slot.
    assert_eq!(
        bench
            .registry
            .formed(bench.match_id)
            .unwrap()
            .profiles
            .len(),
        3
    );
    assert!(bench.registry.seat(session_of(place)).is_none());
    bench.assert_no_faults();
}

#[test]
fn an_unverified_recent_snapshot_does_not_release_a_new_player() {
    let mut bench = running();
    bench.clients[1].no_hashes = true;
    let place = reserve(&mut bench);
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    bench.clients[place].ready();
    bench.run(8_000);
    assert!(bench.clients[place].snapshots().is_empty());
    assert_eq!(&bench.stages()[..2], "LL");
    bench.clients[1].no_hashes = false;
    assert!(bench.until(8_000, |b| b.stages() == "LLL"));
    bench.assert_no_faults();
}

#[test]
fn snapshot_delivery_is_not_enough_the_newcomer_must_demonstrate_catchup() {
    let mut bench = running();
    let place = reserve(&mut bench);
    bench.clients[place].no_hashes = true;
    bench.join(place);
    bench.run(2_000);
    assert_eq!(bench.clients[place].snapshots().len(), 1);
    assert!(!bench.clients[0].entered().contains(&(place as u8)));
    let relays = bench.clients[0].relays_of(place as u8).len();
    bench.clients[place].input(50, 0x21);
    bench.run(100);
    assert_eq!(bench.clients[0].relays_of(place as u8).len(), relays);
    // Its wrong world must not count as a vote against the existing world.
    bench.clients[place].no_hashes = false;
    bench.clients[place].sim.salt_from = Some((0, 7));
    bench.run(1_000);
    assert!(!bench.clients[0].entered().contains(&(place as u8)));
    assert_eq!(bench.game().resyncs(0), 0);
    assert_eq!(bench.game().resyncs(1), 0);
    // Wrong for a second, it is started once more, and that world (the
    // scripted game's salt goes with a load) is right.
    assert!(bench.until(8_000, |b| {
        b.clients
            .iter()
            .all(|c| c.entered().contains(&(place as u8)))
    }));
    assert_eq!(bench.clients[place].snapshots().len(), 2);
    assert_eq!(bench.game().resyncs(0), 0);
    assert_eq!(bench.game().resyncs(1), 0);
    bench.assert_no_faults();
}

/// One game of three does not install a newcomer's place the other two
/// have: it is let go after `INSTALL_GRACE` (15 s), not the newcomer, and
/// comes again with the whole roster. Until 2026-10-19 the newcomer timed
/// out after 60 s.
#[test]
fn a_game_that_does_not_install_a_place_is_let_go_and_the_newcomer_enters() {
    let mut bench = running_three();
    bench.clients[1].auto_prepare = false;
    let place = reserve(&mut bench);
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    bench.clients[place].ready();
    bench.run_long(14_000);
    assert!(!bench.clients[1].disconnected);
    assert!(!bench.clients[0].entered().contains(&(place as u8)));
    assert!(bench.until(10_000, |b| b.clients[0].entered().contains(&(place as u8))));
    assert!(bench.clients[1].disconnected);
    assert!(!bench.clients[place].disconnected);
    for index in [0, 2] {
        assert!(!bench.clients[index].disconnected);
        assert_eq!(bench.clients[index].model.syncs, 1);
        assert_eq!(bench.game().resyncs(index), 0);
    }
    bench.assert_no_faults();
}

/// One game of two does not install the place: half the match would go, so
/// nobody is let go for it, and the newcomer runs out by its own time.
#[test]
fn a_resource_timeout_frees_the_newcomer_without_reloading_existing_players() {
    let mut bench = running();
    bench.clients[1].auto_prepare = false;
    let place = reserve(&mut bench);
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    bench.clients[place].ready();
    bench.run_long(61_000);
    assert!(bench.clients[place].disconnected);
    assert!(bench.registry.seat(session_of(place)).is_none());
    assert_eq!(&bench.stages()[..2], "LL");
    assert_eq!(bench.clients[0].model.syncs, 1);
    assert_eq!(bench.clients[1].model.syncs, 1);
    assert!(!bench.clients[0].entered().contains(&(place as u8)));
    bench.assert_no_faults();
}

/// No game of the match installs the place: the place is the trouble, so no
/// game is let go; the newcomer runs out by its own time.
#[test]
fn a_place_no_game_installs_lets_no_game_go() {
    let mut bench = running_three();
    for index in 0..3 {
        bench.clients[index].auto_prepare = false;
    }
    let place = reserve(&mut bench);
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    bench.clients[place].ready();
    bench.run_long(61_000);
    assert!(bench.clients[place].disconnected);
    assert!(bench.registry.seat(session_of(place)).is_none());
    assert_eq!(&bench.stages()[..3], "LLL");
    for index in 0..3 {
        assert!(!bench.clients[index].disconnected);
        assert_eq!(bench.clients[index].model.syncs, 1);
        assert_eq!(bench.game().resyncs(index), 0);
    }
    bench.assert_no_faults();
}

/// A group of two: the first member's game never comes, the second waits.
/// A game stuck on the first member's place holds the second back too: it
/// is let go after `INSTALL_GRACE` from the second's wait, though the place
/// it is stuck on is not the waiting one.
#[test]
fn a_game_stuck_on_an_earlier_place_of_a_group_is_let_go() {
    let mut bench = running_three();
    bench.clients[1].auto_prepare = false;
    let places = reserve_group(&mut bench, 2);
    bench.clients[places[1]].connect();
    assert!(bench.until(1_000, |b| b.clients[places[1]].model.options.is_some()));
    bench.clients[places[1]].ready();
    bench.run_long(13_000);
    assert!(!bench.clients[1].disconnected);
    assert!(bench.until(5_000, |b| b.clients[1].disconnected));
    for index in [0, 2] {
        assert!(!bench.clients[index].disconnected);
        assert_eq!(bench.clients[index].model.syncs, 1);
        assert_eq!(bench.game().resyncs(index), 0);
    }
    bench.assert_no_faults();
}

/// Its replacement has the newcomer's place from its static info: the
/// newcomer goes in from the other game's world without waiting for it, and
/// the old connection's acknowledgement changes nothing.
#[test]
fn readiness_from_an_old_connection_cannot_ready_its_replacement() {
    let mut bench = running();
    bench.clients[1].auto_prepare = false;
    let place = reserve(&mut bench);
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    bench.clients[place].ready();
    assert!(bench.until(1_000, |b| !b.clients[1].prepares.is_empty()));
    let old = bench.clients[1].prepares[0].proposal;
    bench.clients[1] = Client::growing(session_of(1), 3, MAP_BATTERIES);
    bench.addrs[1] = super::direct_peer(41_001);
    bench.clients[1].connect();
    assert!(bench.until(1_000, |b| b.clients[1].model.options.is_some()));
    let ack = Prepared {
        proposal: old,
        status: Status::Installed,
    }
    .encode()
    .unwrap();
    bench.clients[1].send(id::LEAVE, &ack, true);
    assert!(bench.until(8_000, |b| b.clients[0].entered().contains(&(place as u8))));
    assert_eq!(bench.clients[0].model.syncs, 1);
    bench.clients[1].ready();
    assert!(bench.until(10_000, |b| b.stages() == "LLL"));
    assert!(bench.clients[1].prepares.is_empty());
    bench.assert_no_faults();
}

#[test]
fn registry_admission_is_atomic_and_rejects_invalid_profiles() {
    let mut bench = running();
    let before = bench.registry.formed(bench.match_id).unwrap();
    let mut bad = player(2);
    bad.profile.name = "x".repeat(64);
    assert!(matches!(
        bench.registry.join_running(bench.match_id, bad),
        Err(JoinError::StaticInfo(_))
    ));
    assert!(Arc::ptr_eq(
        &before,
        &bench.registry.formed(bench.match_id).unwrap()
    ));
    assert!(bench.registry.seat(session_of(2)).is_none());
    reserve(&mut bench);
    // Even a stale game-loop observation cannot admit a second player.
    bench.registry.set_admitting(
        bench.match_id,
        2,
        Ok(bench.now() + Duration::from_secs(600)),
        bench.game().live_phase(),
    );
    assert_eq!(
        bench.registry.join_running(bench.match_id, player(3)),
        Err(JoinError::Unavailable)
    );
    assert_eq!(before.profiles.len(), 2);
    assert_eq!(
        bench
            .registry
            .formed(bench.match_id)
            .unwrap()
            .profiles
            .len(),
        3
    );
}

#[test]
fn admission_is_closed_while_waiting_open_from_the_countdown_and_closed_at_the_end() {
    let mut bench = Bench::growing(2, MAP_BATTERIES, Settings::default());
    assert_eq!(
        bench.registry.join_running(bench.match_id, player(2)),
        Err(JoinError::Unavailable)
    );
    bench.join_all();
    assert_ne!(bench.game().rule_state(), state::IN_PROCESS);
    // The countdown takes joiners (the owner's of 2026-10-18), once every
    // game in it has loaded.
    assert!(
        bench.until(30_000, |b| b.game().rule_state() == state::COUNTDOWN
            && b.game().admitting())
    );
    bench.run_long(130_000);
    assert!(bench.game().admitting());
    let at = bench.clock() / 50 * 50 + 100;
    for client in &mut bench.clients {
        client.sim.points_from = Some((at, [10, 0]));
    }
    assert!(bench.until(12_000, |b| b.clients.iter().all(|c| c.closed)));
    assert!(
        bench
            .registry
            .join_running(bench.match_id, player(2))
            .is_err()
    );
    let result = bench.results.try_recv().unwrap();
    assert_eq!(result.end, crate::v026g::MatchEnd::ModeRule);
    assert_eq!(result.team_points, [10, 0]);
    bench.assert_no_faults();
}

#[test]
fn departure_during_preparation_does_not_leave_a_resource_barrier() {
    let mut bench = running();
    bench.clients[1].auto_prepare = false;
    let place = reserve(&mut bench);
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    bench.clients[place].ready();
    assert!(bench.until(1_000, |b| !b.clients[1].prepares.is_empty()));
    bench.clients[1].leave();
    assert!(bench.until(10_000, |b| b.clients[0].entered().contains(&(place as u8))));
    assert!(bench.clients[0].left().contains(&1));
    assert_eq!(bench.clients[0].model.syncs, 1);
    bench.run(2_000);
    assert_eq!(bench.game().resyncs(0), 0);
    assert_eq!(bench.game().resyncs(place), 0);
    bench.assert_no_faults();
}

#[test]
fn departed_newcomers_disappear_and_the_next_join_uses_a_new_slot() {
    let mut bench = running();
    let place = reserve(&mut bench);
    bench.join(place);
    assert!(bench.until(2_000, |b| b.clients[0].entered().contains(&(place as u8))));
    bench.clients[place].leave();
    assert!(bench.until(2_000, |b| {
        b.clients[..2]
            .iter()
            .all(|c| c.left().contains(&(place as u8)))
    }));
    assert!(bench.until(2_000, |b| b.game().admitting()));
    let next = reserve(&mut bench);
    assert_eq!(next, place + 1);
    bench.join(next);
    assert!(bench.until(2_000, |b| b.clients[0].entered().contains(&(next as u8))));
    bench.run(2_000);
    for index in [0, 1, next] {
        let mask = bench.clients[index].sim.rule_at(bench.clock()).mask;
        assert_eq!(mask & (1 << place), 0);
        assert_ne!(mask & (1 << next), 0);
        assert_eq!(bench.game().resyncs(index), 0);
    }
    bench.assert_no_faults();
}

#[test]
fn a_newcomer_can_reconnect_during_catchup_without_duplicate_entry() {
    let mut bench = running();
    let place = reserve(&mut bench);
    bench.clients[place].no_hashes = true;
    bench.join(place);
    assert!(!bench.clients[0].entered().contains(&(place as u8)));
    bench.clients[place] = Client::growing(session_of(place), place + 1, MAP_BATTERIES);
    bench.addrs[place] = super::direct_peer(42_000 + place as u16);
    bench.join(place);
    assert!(bench.until(2_000, |b| b.clients[0].entered().contains(&(place as u8))));
    bench.run(2_000);
    for client in &bench.clients {
        assert_eq!(
            client
                .taken
                .iter()
                .filter(|message| matches!(message,
                    ServerMessage::PlayerEntered { player, .. } if *player == place as u8
                ))
                .count(),
            1
        );
    }
    assert_eq!(bench.clients[0].model.syncs, 1);
    bench.assert_no_faults();
}

#[test]
fn lost_preparations_and_snapshot_packets_are_retried_without_reloading_peers() {
    let mut bench = running();
    for client in &mut bench.clients {
        let mut packets = 0;
        client.lose = Some(Box::new(move |_| {
            packets += 1;
            packets % 4 == 0
        }));
    }
    let place = reserve(&mut bench);
    let mut packets = 0;
    bench.clients[place].lose = Some(Box::new(move |_| {
        packets += 1;
        packets % 3 == 0
    }));
    bench.join(place);
    assert!(bench.until(10_000, |b| {
        b.clients
            .iter()
            .all(|c| c.entered().contains(&(place as u8)))
    }));
    assert_eq!(bench.clients[0].model.syncs, 1);
    assert_eq!(bench.clients[1].model.syncs, 1);
    bench.assert_no_faults();
}

#[test]
fn failed_catchup_times_out_without_entering_or_voting_against_existing_players() {
    let mut bench = running();
    let place = reserve(&mut bench);
    bench.clients[place].no_hashes = true;
    bench.join(place);
    // Its world has objects no game of the match has, also after a load.
    bench.clients[place].sim.stray_objects_from = Some((0, 7));
    bench.clients[place].no_hashes = false;
    // Started once more, once only, with 30 s more to catch up in.
    bench.run_long(61_000);
    assert!(!bench.clients[place].disconnected);
    assert_eq!(bench.clients[place].snapshots().len(), 2);
    assert_eq!(bench.clients[place].upload_requests, 1);
    bench.run_long(30_000);
    assert_eq!(bench.clients[place].snapshots().len(), 2);
    assert!(bench.clients[place].disconnected);
    assert!(bench.registry.seat(session_of(place)).is_none());
    assert!(!bench.clients[0].entered().contains(&(place as u8)));
    for index in 0..2 {
        assert_eq!(bench.clients[index].model.syncs, 1);
        assert_eq!(bench.game().resyncs(index), 0);
    }
    bench.assert_no_faults();
}

#[test]
fn a_newcomer_wrong_from_its_world_on_is_saved_and_started_once_more() {
    let dir = std::env::current_exe()
        .unwrap()
        .with_file_name(format!("joiner-worlds-{}", std::process::id()));
    let settings = Settings {
        snapshot_dir: Some(dir.clone()),
        ..Settings::default()
    };
    let mut bench = Bench::growing(2, MAP_BATTERIES, settings);
    bench.join_all();
    bench.run_long(25_000);
    let place = reserve(&mut bench);
    bench.clients[place].no_hashes = true;
    bench.join(place);
    let uploads = bench.clients[place].uploads;
    // Its world is not the others' from its first report on.
    bench.clients[place].sim.salt_from = Some((0, 7));
    bench.clients[place].no_hashes = false;
    assert!(bench.until(5_000, |b| b.clients[place].upload_requests == 1));
    assert!(!bench.clients[0].entered().contains(&(place as u8)));
    assert_eq!(bench.clients[place].snapshots().len(), 1);
    // Its world comes, and is saved, not counted: no report of it is kept
    // to judge the others by.
    assert!(bench.until(1_000, |b| b.clients[place].uploads == uploads + 1));
    bench.run(50);
    assert_eq!(bench.game().hash_reports_of(place), 0);
    // Started once more from a world from then on (the scripted game's
    // salt goes with a load), it is right and enters.
    assert!(bench.until(10_000, |b| {
        b.clients
            .iter()
            .all(|c| c.entered().contains(&(place as u8)))
    }));
    assert_eq!(bench.clients[place].snapshots().len(), 2);
    assert_eq!(bench.clients[place].upload_requests, 1);
    for index in 0..2 {
        assert_eq!(bench.clients[index].model.syncs, 1);
        assert_eq!(bench.game().resyncs(index), 0);
    }
    let saved: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains(&format!("_p{place}_joiner_")))
        .collect();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(saved.len(), 1, "{saved:?}");
    bench.assert_no_faults();
}

#[test]
fn joins_preserve_living_dead_and_respawned_player_snapshots() {
    use survarium::v026g::match_msgs::players::PlayerState;
    let mut bench = running();
    for alive in [true, false, true] {
        let head = PlayerState {
            current_index: 0,
            target_index: 0,
            pickup: weapon_pickup::Record::EMPTY,
            items: vec![990_000],
            alive,
            has_to_die: false,
            look_pitch: 0.25,
            rotation_y: 1.5,
            actions_mask: 0,
            effects: 0,
        };
        for client in &mut bench.clients {
            client.sim.player_states[0] = Some(head.clone());
        }
        assert!(bench.until(2_000, |b| b.game().admitting()));
        let place = reserve(&mut bench);
        bench.clients[place].sim.player_states[0] = Some(head.clone());
        bench.join(place);
        assert!(bench.until(2_000, |b| {
            b.clients
                .iter()
                .all(|c| c.entered().contains(&(place as u8)))
        }));
        let body = bench.clients[place]
            .taken
            .iter()
            .find_map(|message| match message {
                ServerMessage::Snapshot { body, .. } => Some(body),
                _ => None,
            })
            .unwrap();
        let blocks = survarium::v026g::match_msgs::players::blocks(body).unwrap();
        assert_eq!(blocks[0].place, 0);
        assert_eq!(PlayerState::read(blocks[0].state, 1), Some(head));
        bench.run(2_000);
        let time = bench.clock() / 50 * 50;
        assert_eq!(
            bench.clients[0].sim.world(time),
            bench.clients[place].sim.world(time)
        );
        assert_eq!(bench.clients[0].model.syncs, 1);
        for index in 0..bench.clients.len() {
            assert_eq!(bench.game().resyncs(index), 0);
        }
        bench.assert_no_faults();
    }
}

#[test]
fn ending_a_match_while_resources_load_never_enters_the_newcomer() {
    let mut bench = running();
    bench.run_long(110_000);
    bench.clients[1].auto_prepare = false;
    let place = reserve(&mut bench);
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    bench.clients[place].ready();
    let at = bench.clock() / 50 * 50 + 100;
    for client in &mut bench.clients {
        client.sim.points_from = Some((at, [10, 0]));
    }
    assert!(bench.until(12_000, |b| b.clients[..2].iter().all(|c| c.closed)));
    assert!(!bench.clients[0].entered().contains(&(place as u8)));
    assert!(bench.clients[place].snapshots().is_empty());
    assert!(
        bench
            .registry
            .join_running(bench.match_id, player(3))
            .is_err()
    );
    let result = bench.results.try_recv().unwrap();
    assert_eq!(result.end, crate::v026g::MatchEnd::ModeRule);
    assert!(!result.players[place].present_at_end);
    bench.assert_no_faults();
}

#[test]
fn duplicate_accounts_and_sessions_cannot_reserve_a_second_place() {
    let bench = running();
    for duplicate_session in [false, true] {
        let mut newcomer = player(2);
        if duplicate_session {
            newcomer.session_id = session_of(0);
        } else {
            newcomer.account_id = 100;
        }
        assert_eq!(
            bench.registry.join_running(bench.match_id, newcomer),
            Err(JoinError::AlreadyPlaying)
        );
        assert_eq!(
            bench.registry.formed(bench.match_id).unwrap().places.len(),
            2
        );
        assert!(bench.registry.seat(session_of(2)).is_none());
    }
}

#[test]
fn a_decided_match_closes_admission_before_the_results_delay() {
    let settings = Settings {
        timing: crate::v026g::Timing {
            end_delay_ms: 30_000,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bench = Bench::growing(2, MAP_BATTERIES, settings);
    bench.join_all();
    bench.run_long(130_000);
    let at = bench.clock() / 50 * 50 + 100;
    for client in &mut bench.clients {
        client.sim.points_from = Some((at, [10, 0]));
    }
    bench.run_long(10_000);
    assert!(bench.clients.iter().all(|client| !client.closed));
    assert_eq!(
        bench.registry.join_running(bench.match_id, player(2)),
        Err(JoinError::Unavailable)
    );
    bench.assert_no_faults();
}

#[test]
fn repeated_failure_acknowledgements_cannot_reject_the_same_account_again() {
    let mut bench = running();
    bench.clients[1].auto_prepare = false;
    let place = reserve(&mut bench);
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    bench.clients[place].ready();
    assert!(bench.until(1_000, |b| !b.clients[1].prepares.is_empty()));
    let prepare = bench.clients[1].prepares[0].clone();
    bench.clients[1].prepared(&prepare, Status::Failed);
    assert!(bench.until(1_000, |b| b.clients[place].disconnected));
    assert!(bench.registry.seat(session_of(place)).is_none());
    bench.clients[1].prepared(&prepare, Status::Failed);
    let now = bench.now();
    for datagram in bench.clients[1].poll(bench.ms) {
        bench.server.receive(bench.addrs[1], &datagram, now);
    }
    assert!(
        bench
            .server
            .games
            .get_mut(&bench.match_id)
            .unwrap()
            .take_rejected_joins()
            .is_empty()
    );
    bench.assert_no_faults();
}

fn reserve_pair(bench: &mut Bench) {
    bench
        .registry
        .join_running_group(bench.match_id, vec![player(2), player(3)])
        .unwrap();
    for place in 2..4 {
        bench
            .clients
            .push(Client::growing(session_of(place), 4, MAP_BATTERIES));
        bench
            .addrs
            .push(super::direct_peer(40_000 + place as u16));
        bench.clients[place].connect();
    }
    assert!(bench.until(1_000, |b| {
        b.clients[2..].iter().all(|c| c.model.options.is_some())
    }));
    for client in &mut bench.clients[2..] {
        client.ready();
    }
}

#[test]
fn a_reserved_group_enters_on_one_tick_after_every_member_catches_up() {
    let mut bench = running();
    reserve_pair(&mut bench);
    bench.clients[3].no_hashes = true;
    assert!(bench.until(10_000, |b| b.stages() == "LLLL"));
    bench.run(2_000);
    assert!(!bench.clients[0].entered().contains(&2));
    assert!(!bench.clients[0].entered().contains(&3));
    bench.clients[3].no_hashes = false;
    assert!(bench.until(3_000, |b| {
        b.clients.iter().all(|c| c.entered().contains(&3))
    }));
    for client in &bench.clients {
        let entries: Vec<_> = client
            .taken
            .iter()
            .filter_map(|message| match message {
                ServerMessage::PlayerEntered { tick, player } if *player >= 2 => {
                    Some((*tick, *player))
                }
                _ => None,
            })
            .collect();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].0, entries[1].0);
    }
    assert_eq!(bench.clients[0].model.syncs, 1);
    bench.assert_no_faults();
}

/// A group of newcomers reserved together (as the lobby's late placement
/// does, `join_running_group`): their clients, not connected.
fn reserve_group(bench: &mut Bench, count: usize) -> Vec<usize> {
    let first = bench.clients.len();
    let places: Vec<usize> = (first..first + count).collect();
    bench
        .registry
        .join_running_group(
            bench.match_id,
            places.iter().map(|place| player(*place)).collect(),
        )
        .unwrap();
    for place in &places {
        bench.clients.push(Client::growing(
            session_of(*place),
            first + count,
            MAP_BATTERIES,
        ));
        bench
            .addrs
            .push(super::direct_peer(40_000 + *place as u16));
    }
    places
}

#[test]
fn a_group_member_whose_game_never_comes_is_left_out_and_the_rest_enter() {
    let mut bench = running();
    let places = reserve_group(&mut bench, 2);
    // Only the first comes; it catches up at once, and waits for the other.
    bench.join(places[0]);
    bench.run_long(15_000);
    assert!(!bench.clients[0].entered().contains(&(places[0] as u8)));
    // 20 s after the reservation the other is let go: the first enters
    // (2 v 1 then, as the sides may be).
    assert!(bench.until(8_000, |b| {
        b.clients[..2]
            .iter()
            .all(|c| c.entered().contains(&(places[0] as u8)))
    }));
    assert!(!bench.clients[0].entered().contains(&(places[1] as u8)));
    assert!(bench.registry.seat(session_of(places[1])).is_none());
    assert!(bench.registry.seat(session_of(places[0])).is_some());
    bench.run(3_000);
    for index in 0..2 {
        assert_eq!(bench.clients[index].model.syncs, 1);
        assert_eq!(bench.game().resyncs(index), 0);
    }
    bench.assert_no_faults();
}

#[test]
fn a_member_started_once_more_gives_its_caught_up_group_its_extra_time() {
    let mut bench = running();
    let reserved = bench.ms;
    let places = reserve_group(&mut bench, 2);
    bench.join(places[0]);
    // The second's world is not the others' from its first report on: it
    // is started once more, with 30 s more to catch up in.
    bench.clients[places[1]].no_hashes = true;
    bench.join(places[1]);
    bench.clients[places[1]].sim.salt_from = Some((0, 7));
    bench.clients[places[1]].no_hashes = false;
    assert!(bench.until(10_000, |b| b.clients[places[1]].upload_requests == 1));
    // From then on it reports nothing for a while.
    bench.clients[places[1]].no_hashes = true;
    assert!(bench.until(5_000, |b| b.clients[places[1]].snapshots().len() == 2));
    // The first caught up long ago; it waits past its own 60 s, for as
    // long as the second may take.
    while bench.ms < reserved + 65_000 {
        bench.step(25);
    }
    for place in &places {
        assert!(!bench.clients[*place].disconnected, "{place}");
        assert!(bench.registry.seat(session_of(*place)).is_some(), "{place}");
    }
    assert!(!bench.clients[0].entered().contains(&(places[0] as u8)));
    // The second catches up: both enter.
    bench.clients[places[1]].no_hashes = false;
    assert!(bench.until(10_000, |b| {
        b.clients[..2].iter().all(|c| {
            places
                .iter()
                .all(|place| c.entered().contains(&(*place as u8)))
        })
    }));
    bench.assert_no_faults();
}

#[test]
fn a_group_member_that_leaves_is_left_out_and_the_rest_enter() {
    let mut bench = running();
    let places = reserve_group(&mut bench, 2);
    bench.clients[places[1]].no_hashes = true;
    for place in &places {
        bench.join(*place);
    }
    // The second leaves before it is in; the first waits for it a while.
    bench.clients[places[1]].leave();
    bench.run_long(10_000);
    assert!(!bench.clients[0].entered().contains(&(places[0] as u8)));
    assert!(bench.until(15_000, |b| {
        b.clients[..2]
            .iter()
            .all(|c| c.entered().contains(&(places[0] as u8)))
    }));
    assert!(!bench.clients[0].entered().contains(&(places[1] as u8)));
    bench.assert_no_faults();
}

#[test]
fn a_part_of_a_group_that_would_unbalance_the_sides_does_not_enter_alone() {
    // Three in play, 2 v 1; the group is one for each side.
    let mut bench = Bench::growing(3, MAP_BATTERIES, Settings::default());
    bench.join_all();
    bench.run_long(25_000);
    assert!(bench.game().admitting());
    let places = reserve_group(&mut bench, 2);
    assert_eq!(places, [3, 4]);
    // The one for the side that has fewer never comes: the other alone
    // would make it 3 v 1.
    bench.join(places[1]);
    bench.run_long(30_000);
    assert!(!bench.clients[0].entered().contains(&(places[1] as u8)));
    // So it waits out its time.
    bench.run_long(31_000);
    assert!(bench.clients[places[1]].disconnected);
    assert!(!bench.clients[0].entered().contains(&(places[1] as u8)));
    bench.assert_no_faults();
}

#[test]
fn group_reservation_validates_every_member_before_changing_any_seat() {
    let bench = running();
    let before = bench.registry.formed(bench.match_id).unwrap();
    let mut bad = player(3);
    bad.profile.name = "x".repeat(64);
    assert!(matches!(
        bench
            .registry
            .join_running_group(bench.match_id, vec![player(2), bad]),
        Err(JoinError::StaticInfo(_))
    ));
    assert_eq!(
        bench
            .registry
            .join_running_group(bench.match_id, vec![player(2), player(2)]),
        Err(JoinError::AlreadyPlaying)
    );
    assert_eq!(
        bench.registry.join_running_group(bench.match_id, vec![]),
        Err(JoinError::EmptyGroup)
    );
    assert!(Arc::ptr_eq(
        &before,
        &bench.registry.formed(bench.match_id).unwrap()
    ));
    assert!(bench.registry.seat(session_of(2)).is_none());
    assert!(bench.registry.seat(session_of(3)).is_none());
}

#[test]
fn a_group_member_failing_catchup_is_left_out_and_the_rest_get_their_entry_check() {
    let mut bench = running();
    reserve_pair(&mut bench);
    bench.clients[3].no_hashes = true;
    bench.run_long(61_000);
    // The member that never caught up is let go at the group's deadline ...
    assert!(bench.clients[3].disconnected);
    assert!(bench.registry.seat(session_of(3)).is_none());
    assert!(!bench.clients[0].entered().contains(&3));
    // ... and the one that did is not let go with it unchecked: the group
    // is smaller, and the sides 2 v 1 are no further apart than one
    // player, so it enters (`entry_keeps_balance`).
    assert!(!bench.clients[2].disconnected);
    assert!(bench.clients[0].entered().contains(&2));
    assert_eq!(&bench.stages()[..3], "LLL");
    assert_eq!(bench.clients[0].model.syncs, 1);
    bench.assert_no_faults();
}

#[test]
fn a_cancelled_admission_cannot_later_remove_the_accounts_new_match_seat() {
    let mut bench = Bench::growing(2, MAP_BATTERIES, Settings::default());
    let shared = store();
    let (sink, _) = channel();
    bench.server = Server::new(
        1236,
        bench.registry.clone(),
        shared.clone(),
        Box::new(sink),
        Settings::default(),
        bench.now(),
    );
    bench.join_all();
    bench.run_long(25_000);
    let place = reserve(&mut bench);
    bench.clients[place].no_hashes = true;
    bench.join(place);
    bench.clients[place].leave();
    bench.run(100);
    assert!(bench.registry.seat(session_of(place)).is_none());
    let newcomer = session::Player {
        session_id: session_of(place),
        account_id: 102,
        profile_id: 1,
    };
    let other = session::Player {
        session_id: 0x5000,
        account_id: 500,
        profile_id: 1,
    };
    let new_match = shared
        .matchmaking()
        .seat_teams([&[newcomer], &[other]], bench.now())
        .unwrap();
    bench.run_long(61_000);
    assert_eq!(
        shared.matchmaking().seat(newcomer.session_id),
        Some((new_match, 0))
    );
}

/// Three games in a match being played: a tick two of them name alike has
/// a majority.
fn running_three() -> Bench {
    let mut bench = Bench::growing(3, MAP_BATTERIES, Settings::default());
    bench.join_all();
    bench.run_long(25_000);
    assert_eq!(bench.game().rule_state(), state::IN_PROCESS);
    assert!(bench.game().admitting());
    bench
}

/// A newcomer is reserved and loading; game 1 has not installed its place
/// yet. Returns the place and what game 1 was asked to install.
fn reserve_with_one_game_still_installing(
    bench: &mut Bench,
    newcomer: fn(usize) -> MatchPlayer,
) -> (usize, Prepare) {
    bench.clients[1].auto_prepare = false;
    let place = reserve_as(bench, newcomer);
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    bench.clients[place].ready();
    assert!(bench.until(1_000, |b| !b.clients[1].prepares.is_empty()));
    let prepare = bench.clients[1].prepares[0].clone();
    (place, prepare)
}

#[test]
fn a_roster_change_while_a_newcomers_world_is_on_its_way_reaches_it_after_the_world() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use udp_transport::wire;
    use udp_transport::{Direction, Table};
    let mut bench = running_three();
    let place = reserve(&mut bench);
    // The newcomer's world is held up on its way.
    let holding = Arc::new(AtomicBool::new(true));
    let held = holding.clone();
    bench.clients[place].lose = Some(Box::new(move |datagram| {
        held.load(Ordering::Relaxed)
            && wire::parse(Table::Match, Direction::ToClient, datagram, 20).is_ok_and(|parsed| {
                parsed
                    .messages
                    .iter()
                    .any(|message| message.id == id::SNAPSHOT)
            })
    }));
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    bench.clients[place].ready();
    assert!(bench.until(8_000, |b| b.stages().ends_with('s')));
    // A player leaves meanwhile. The newcomer gets it after its world: the
    // client's 0xEA handler crashes before its load (live, 2026-10-14).
    bench.clients[2].leave();
    bench.run(300);
    holding.store(false, Ordering::Relaxed);
    assert!(bench.until(8_000, |b| {
        b.clients[..2]
            .iter()
            .all(|c| c.entered().contains(&(place as u8)))
    }));
    let taken = &bench.clients[place].taken;
    let left = taken
        .iter()
        .position(|message| matches!(message, ServerMessage::PlayerLeft { player: 2, .. }))
        .expect("the leave");
    let world = taken
        .iter()
        .position(|message| matches!(message, ServerMessage::Snapshot { .. }))
        .unwrap();
    assert!(left > world, "{left} {world}");
    for index in 0..2 {
        assert_eq!(bench.game().resyncs(index), 0);
    }
    assert_eq!(bench.clients[place].snapshots().len(), 1);
    bench.assert_no_faults();
}

#[test]
fn games_that_install_a_place_seconds_apart_are_not_resynced_for_it() {
    let mut bench = running_three();
    // The newcomer's kits have six grenades. A game's world has a byte for
    // each once it has the place; the newcomer's own from its start.
    let (place, prepare) = reserve_with_one_game_still_installing(&mut bench, grenadier);
    assert_eq!(bench.clients[place].sim.bound(), place + 1);
    assert!(bench.until(1_000, |b| {
        b.clients[0].sim.bound() == place + 1 && b.clients[2].sim.bound() == place + 1
    }));
    // Game 1 loads the newcomer's kits five seconds longer than the other
    // two: all that time its reports are the minority's, and it is right.
    bench.run(5_000);
    assert_eq!(bench.clients[1].sim.bound(), place);
    assert_eq!(bench.game().resyncs(1), 0);
    assert_eq!(&bench.stages()[..3], "LLL");
    bench.clients[1].prepared(&prepare, Status::Installed);
    assert!(bench.until(8_000, |b| b.stages() == "LLLL"));
    assert!(bench.until(500, |b| {
        b.clients
            .iter()
            .all(|c| c.entered().contains(&(place as u8)))
    }));
    // The reports of those seconds are judged at no later time either.
    bench.run(6_000);
    for index in 0..4 {
        assert_eq!(bench.game().resyncs(index), 0, "player {index}");
    }
    bench.assert_no_faults();
}

#[test]
fn a_game_out_of_step_while_a_place_is_installed_is_resynced_afterwards() {
    let mut bench = running_three();
    let (_, prepare) = reserve_with_one_game_still_installing(&mut bench, player);
    // Game 2's world goes its own way while game 1 still loads the place.
    let from = bench.clients[2].clock();
    bench.clients[2].sim.salt_from = Some((from, 7));
    bench.run(5_000);
    assert_eq!(bench.game().resyncs(2), 0);
    // Every game has the place: reports are judged as ever from here.
    bench.clients[1].prepared(&prepare, Status::Installed);
    assert!(bench.until(10_000, |b| b.game().resyncs(2) == 1));
    assert_eq!(bench.game().resyncs(0), 0);
    assert_eq!(bench.game().resyncs(1), 0);
    assert!(bench.until(8_000, |b| b.stages() == "LLLL"));
    bench.assert_no_faults();
}

/// A player that left by its own word (0xE0) comes into the match again
/// as a new place (the owner's of 2026-10-19): not while its place has a
/// seat; once it left, the registry takes the account once more, and its
/// game, connecting from the address it had, gets the new place with a
/// fresh state, never the one it left.
#[test]
fn a_player_that_left_by_its_own_word_comes_again_as_a_new_place() {
    let mut bench = running();
    let again = MatchPlayer {
        session_id: session_of(1),
        account_id: 101,
        profile: profile("player1", 1),
        bot: false,
        driven: false,
        language: None,
        called: Default::default(),
    };
    assert_eq!(
        bench.registry.join_running(bench.match_id, again.clone()),
        Err(JoinError::AlreadyPlaying)
    );
    bench.clients[1].leave();
    assert!(bench.until(2_000, |b| b.clients[0].left().contains(&1)));
    assert!(bench.registry.seat(session_of(1)).is_none());
    assert!(bench.until(2_000, |b| b.game().admitting()));
    bench.registry.join_running(bench.match_id, again).unwrap();
    assert_eq!(
        bench.registry.seat(session_of(1)),
        Some(crate::v026g::Seat {
            match_id: bench.match_id,
            place: 2
        })
    );
    // Its game connects again from the address it had: the place it left
    // still has that address's link, gone.
    assert_eq!(bench.game().gone_session(1), Some(session_of(1)));
    let addr = bench.addrs[1];
    bench.addrs[1] = super::direct_peer(43_001);
    bench
        .clients
        .push(Client::growing(session_of(1), 3, MAP_BATTERIES));
    bench.addrs.push(addr);
    bench.join(2);
    assert!(bench.until(2_000, |b| b.clients[0].entered().contains(&2)));
    bench.run(2_000);
    assert_eq!(bench.stages().as_bytes()[2], b'L', "{}", bench.stages());
    assert_ne!(bench.stages().as_bytes()[1], b'L', "{}", bench.stages());
    for client in [0, 2] {
        let mask = bench.clients[client].sim.rule_at(bench.clock()).mask;
        assert_eq!(mask & (1 << 1), 0);
        assert_ne!(mask & (1 << 2), 0);
    }
    assert_eq!(bench.game().resyncs(0), 0);
    bench.assert_no_faults();
}

/// Live, 2026-10-19 (room 2168, match 0x43f058c5): a newcomer that failed
/// (here: its game never came) kept every later joiner out until the end of
/// the match, 10 minutes with players waiting in the room.
#[test]
fn a_late_joiner_that_failed_does_not_close_the_match_to_joiners() {
    let mut bench = running();
    let place = reserve(&mut bench);
    bench.run(100);
    assert!(!bench.game().admitting());
    // Its game never connects: let go after 20 s.
    bench.run_long(21_000);
    assert!(bench.registry.seat(session_of(place)).is_none());
    assert!(!bench.clients[0].entered().contains(&(place as u8)));
    assert!(
        bench.until(2_000, |b| b.game().admitting()),
        "the match takes no joiner after one failed"
    );
    // And the next one gets in.
    let next = reserve(&mut bench);
    bench.join(next);
    assert!(bench.until(2_000, |b| b.clients[0].entered().contains(&(next as u8))));
    bench.assert_no_faults();
}

/// Live, 2026-10-19 (match 0x43f058c5): a player's game crashed, and the
/// account signed in again every minute or so; each new game connected and
/// never loaded. A newcomer let in while it was away (bigrus, place 11) then
/// waited for that game, which never came, and timed out after 60 s.
#[test]
fn a_game_that_connects_again_and_never_loads_does_not_keep_a_newcomer_out() {
    const NEW_SESSION: u32 = 0x2001;
    let mut bench = running_three();
    bench.clients[1].drop_link();
    assert!(bench.until(5_000, |b| b.clients[0].left().contains(&1)));
    assert!(bench.until(2_000, |b| b.game().admitting()));
    let place = reserve(&mut bench);
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    // Player 1's account signs in again: its new game connects, never loads.
    assert!(
        bench
            .registry
            .reseat(bench.match_id, 101, NEW_SESSION)
            .is_some()
    );
    let roster = bench.clients.len();
    bench.clients[1] = Client::growing(NEW_SESSION, roster, MAP_BATTERIES);
    bench.addrs[1] = super::direct_peer(43_001);
    bench.clients[1].connect();
    assert!(bench.until(1_000, |b| b.clients[1].model.options.is_some()));
    bench.clients[place].ready();
    assert!(
        bench.until(15_000, |b| b.clients[0].entered().contains(&(place as u8))),
        "the newcomer waited for a game that is not playing: {}",
        bench.stages()
    );
    assert!(!bench.clients[place].disconnected);
    bench.assert_no_faults();
}

/// A game that loads past `LOADING_GRACE` (30 s) closes the match to joiners
/// no longer; a joiner taken meanwhile goes in without it, and when it
/// loads without the joiner's place it is let go, to come again with the
/// whole roster (it would start from a world with a player it lacks).
#[test]
fn a_game_still_loading_after_thirty_seconds_holds_no_joiner_back() {
    const NEW_SESSION: u32 = 0x2001;
    let mut bench = running_three();
    bench.clients[1].drop_link();
    assert!(bench.until(5_000, |b| b.clients[0].left().contains(&1)));
    assert!(
        bench
            .registry
            .reseat(bench.match_id, 101, NEW_SESSION)
            .is_some()
    );
    bench.clients[1] = Client::growing(NEW_SESSION, 3, MAP_BATTERIES);
    bench.addrs[1] = super::direct_peer(43_001);
    bench.clients[1].connect();
    assert!(bench.until(1_000, |b| b.clients[1].model.options.is_some()));
    // Loading: no joiner is taken for now, and the lobby is told why.
    bench.run(1_000);
    assert!(!bench.game().admitting());
    assert_eq!(
        bench.registry.closed(bench.match_id, bench.now()),
        Some(Closed::Loading)
    );
    bench.run_long(27_000);
    assert!(!bench.game().admitting());
    bench.run_long(3_000);
    assert!(bench.until(1_000, |b| b.game().admitting()));
    let place = reserve(&mut bench);
    bench.join(place);
    assert!(bench.until(2_000, |b| b.clients[0].entered().contains(&(place as u8))));
    // It loads at last, without the joiner's place: let go.
    bench.clients[1].ready();
    assert!(bench.until(2_000, |b| b.clients[1].disconnected));
    assert!(bench.clients[1].model.options.is_some());
    assert_eq!(bench.clients[0].model.syncs, 1);
    assert_eq!(bench.game().resyncs(0), 0);
    bench.assert_no_faults();
}

/// Why the match takes nobody, as the lobby reads it (`closed`, the owner's
/// of 2026-10-20: a room's waiting member is told): a joiner on its way in
/// from its reservation until it entered, nothing while it takes one, the
/// last 30 s, and its end.
#[test]
fn the_registry_says_why_a_match_takes_no_joiner() {
    let mut bench = running();
    let id = bench.match_id;
    assert_eq!(bench.registry.closed(id, bench.now()), None);
    let place = reserve(&mut bench);
    assert_eq!(
        bench.registry.closed(id, bench.now()),
        Some(Closed::Joining)
    );
    bench.run(1_000);
    assert_eq!(
        bench.registry.closed(id, bench.now()),
        Some(Closed::Joining)
    );
    bench.join(place);
    assert!(bench.until(2_000, |b| b.clients[0].entered().contains(&(place as u8))));
    assert!(bench.until(1_000, |b| b.registry.closed(id, b.now()).is_none()));
    // Its last 30 s: past the deadline, without the match saying more.
    let deadline = bench.game().admission_deadline(bench.now()).unwrap();
    assert_eq!(bench.game().admission(deadline), Err(Closed::LastSeconds));
    assert_eq!(
        bench.registry.closed(id, deadline),
        Some(Closed::LastSeconds)
    );
    // Its mode's rule ends it (enough play for ten batteries first).
    bench.run_long(110_000);
    let at = bench.clock() / 50 * 50 + 100;
    for client in &mut bench.clients {
        client.sim.points_from = Some((at, [10, 0]));
    }
    assert!(bench.until(15_000, |b| b.registry.closed(id, b.now())
        == Some(Closed::Ending)));
    bench.assert_no_faults();
}

/// 1 v 1: a newcomer waits on a game that does not install its place, which
/// is not let go for it (it is half the match); the newcomer runs out by its
/// own time and fails alone. Its place is settled: the game still to install
/// it holds the match closed no longer (it held it `Joining` to its end), and
/// the next joiner goes in once that game installs both places.
#[test]
fn a_place_that_failed_alone_does_not_hold_the_match_closed() {
    let mut bench = running();
    bench.clients[1].auto_prepare = false;
    let place = reserve(&mut bench);
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    bench.clients[place].ready();
    bench.run_long(61_000);
    assert!(bench.clients[place].disconnected);
    assert!(!bench.clients[1].disconnected);
    assert!(
        bench.until(2_000, |b| b.game().admitting()),
        "{:?}",
        bench.game().admission(bench.now())
    );
    // The slow game installs at last: the next joiner goes in.
    bench.clients[1].auto_prepare = true;
    let next = reserve(&mut bench);
    bench.join(next);
    assert!(bench.until(5_000, |b| b.clients[0].entered().contains(&(next as u8))));
    assert!(!bench.clients[0].entered().contains(&(place as u8)));
    bench.assert_no_faults();
}

/// The game that did not install a place says it cannot only after the
/// place's newcomer failed alone: its install stops as when that came
/// first (no proposal is sent again, and the match takes nobody: `Full`),
/// whatever the order. Until now the proposal went every second to the end
/// of the match.
#[test]
fn a_game_that_cannot_install_a_place_that_failed_alone_stops_its_install() {
    let mut bench = running();
    bench.clients[1].auto_prepare = false;
    let place = reserve(&mut bench);
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    bench.clients[place].ready();
    bench.run_long(61_000);
    assert!(bench.clients[place].disconnected);
    let prepare = bench.clients[1].prepares[0].clone();
    bench.clients[1].prepared(&prepare, Status::Failed);
    bench.run(1_000);
    let received = bench.clients[1].prepares_received;
    bench.run_long(5_000);
    assert_eq!(bench.clients[1].prepares_received, received);
    assert_eq!(bench.game().admission(bench.now()), Err(Closed::Full));
    assert_eq!(
        bench.registry.closed(bench.match_id, bench.now()),
        Some(Closed::Full)
    );
    assert_eq!(&bench.stages()[..2], "LL");
    bench.assert_no_faults();
}

/// A slow machine loading the match from its start (the owner's players
/// have slow disks: game starts of minutes) is never left behind: the
/// match takes no joiner until it has loaded, and it plays.
#[test]
fn a_game_loading_the_match_from_its_start_is_waited_for() {
    let mut bench = Bench::growing(3, MAP_BATTERIES, Settings::default());
    bench.join(0);
    bench.join(2);
    bench.clients[1].connect();
    assert!(bench.until(1_000, |b| b.clients[1].model.options.is_some()));
    bench.run_long(40_000);
    assert!(matches!(
        bench.game().rule_state(),
        state::COUNTDOWN | state::IN_PROCESS
    ));
    assert_eq!(bench.game().admission(bench.now()), Err(Closed::Loading));
    bench.clients[1].ready();
    assert!(
        bench.until(10_000, |b| b.stages() == "LLL"),
        "{}",
        bench.stages()
    );
    assert!(!bench.clients[1].disconnected);
    assert!(bench.until(2_000, |b| b.game().admitting()));
    bench.assert_no_faults();
}

/// A game let go once for loading behind (a joiner went in while it
/// loaded) is not left behind again: on its next load joiners wait for it,
/// and it plays. Until now a slow machine was let go on every load while
/// joiners kept coming.
#[test]
fn a_game_let_go_for_loading_behind_is_waited_for_on_its_next_load() {
    const NEW_SESSION: u32 = 0x2001;
    let mut bench = running_three();
    bench.clients[1].drop_link();
    assert!(bench.until(5_000, |b| b.clients[0].left().contains(&1)));
    assert!(
        bench
            .registry
            .reseat(bench.match_id, 101, NEW_SESSION)
            .is_some()
    );
    bench.clients[1] = Client::growing(NEW_SESSION, 3, MAP_BATTERIES);
    bench.addrs[1] = super::direct_peer(43_001);
    bench.clients[1].connect();
    assert!(bench.until(1_000, |b| b.clients[1].model.options.is_some()));
    bench.run_long(31_000);
    assert!(bench.until(1_000, |b| b.game().admitting()));
    let place = reserve(&mut bench);
    bench.join(place);
    assert!(bench.until(2_000, |b| b.clients[0].entered().contains(&(place as u8))));
    bench.clients[1].ready();
    assert!(bench.until(2_000, |b| b.clients[1].disconnected));
    // It comes again, as slow: this time it is waited for.
    let roster = bench.clients.len();
    bench.clients[1] = Client::growing(NEW_SESSION, roster, MAP_BATTERIES);
    bench.addrs[1] = super::direct_peer(43_002);
    bench.clients[1].connect();
    assert!(bench.until(1_000, |b| b.clients[1].model.options.is_some()));
    bench.run_long(40_000);
    assert_eq!(bench.game().admission(bench.now()), Err(Closed::Loading));
    bench.clients[1].ready();
    assert!(
        bench.until(10_000, |b| b.stages() == "LLLL"),
        "{}",
        bench.stages()
    );
    assert!(!bench.clients[1].disconnected);
    bench.assert_no_faults();
}

/// A newcomer whose game comes again (it crashed and loads anew) waits from
/// its new load: a game slow to install its place gets its 15 s
/// (`INSTALL_GRACE`) from then, not from the old wait, and is let go after.
#[test]
fn a_newcomer_that_loads_again_gives_the_games_their_install_grace_again() {
    let mut bench = running_three();
    bench.clients[1].auto_prepare = false;
    let place = reserve(&mut bench);
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    bench.clients[place].ready();
    bench.run_long(10_000);
    // Its game crashes and comes again; it loads 2 s later.
    bench.clients[place] = Client::growing(session_of(place), place + 1, MAP_BATTERIES);
    bench.addrs[place] = super::direct_peer(42_000 + place as u16);
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    bench.run(2_000);
    bench.clients[place].ready();
    // 15 s from its first wait are over, not from this one.
    bench.run_long(12_000);
    assert!(!bench.clients[1].disconnected);
    assert!(bench.until(5_000, |b| b.clients[1].disconnected));
    assert!(bench.until(10_000, |b| b.clients[0].entered().contains(&(place as u8))));
    assert!(!bench.clients[place].disconnected);
    bench.assert_no_faults();
}

/// A newcomer reserved whose game has loaded: it waits for the games of the
/// match to install its place.
fn reserve_loaded(bench: &mut Bench) -> usize {
    let place = reserve(bench);
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    bench.clients[place].ready();
    place
}

/// The game at `index`, let go, comes again with the whole roster and plays;
/// it installs no newcomer's place after.
fn comes_again_installing_nothing(bench: &mut Bench, index: usize) {
    bench.restart(index);
    let roster = bench.clients.len();
    bench.clients[index] = Client::growing(session_of(index), roster, MAP_BATTERIES);
    bench.clients[index].auto_prepare = false;
    bench.join(index);
}

/// The match's one game (a room's 1 v 0) installs no newcomer's place. The
/// first newcomer runs out by its own time: the place may be the trouble.
/// The second shows the game is the common factor, but the match's world is
/// in that game alone: let go, it would leave nobody to give a world, and
/// the match would be lost. So it plays on, and once the second newcomer
/// runs out the match takes no joiner (`NoWorld`): they play the room's next
/// match rather than each wait out his time.
#[test]
fn a_lone_game_that_installs_no_newcomers_place_plays_on_and_its_match_takes_no_more() {
    let mut bench = Bench::room(&[0], MAP_BATTERIES, Settings::default(), 1);
    bench.join_all();
    bench.run_long(25_000);
    assert!(bench.game().admitting());
    bench.clients[0].auto_prepare = false;
    let first = reserve_loaded(&mut bench);
    bench.run_long(61_000);
    assert!(bench.clients[first].disconnected);
    assert!(bench.until(2_000, |b| b.game().admitting()));
    let second = reserve_loaded(&mut bench);
    bench.run_long(61_000);
    assert!(bench.clients[second].disconnected);
    assert!(bench.until(2_000, |b| {
        b.registry.closed(b.match_id, b.now()) == Some(Closed::NoWorld)
    }));
    assert_eq!(bench.game().admission(bench.now()), Err(Closed::NoWorld));
    assert!(!bench.clients[0].disconnected);
    assert_eq!(bench.clients[0].model.syncs, 1);
    assert_eq!(bench.game().resyncs(0), 0);
    bench.assert_no_faults();
}

/// One game of two installs no newcomer's place. The first newcomer runs
/// out by its own time: the game is half the match, and the place may be
/// the trouble. The second newcomer shows the game is the common factor: it
/// is let go after `INSTALL_GRACE`, and the newcomer enters.
#[test]
fn one_game_of_two_that_installs_no_newcomers_place_is_let_go_for_the_second() {
    let mut bench = running();
    bench.clients[1].auto_prepare = false;
    let first = reserve_loaded(&mut bench);
    bench.run_long(61_000);
    assert!(bench.clients[first].disconnected);
    assert!(!bench.clients[1].disconnected);
    assert!(bench.until(2_000, |b| b.game().admitting()));
    let second = reserve_loaded(&mut bench);
    bench.run_long(14_000);
    assert!(!bench.clients[1].disconnected);
    assert!(bench.until(10_000, |b| b.clients[0].entered().contains(&(second as u8))));
    assert!(bench.clients[1].disconnected);
    assert!(!bench.clients[second].disconnected);
    assert_eq!(bench.clients[0].model.syncs, 1);
    assert_eq!(bench.game().resyncs(0), 0);
    bench.assert_no_faults();
}

/// Two games of three install no newcomer's place together: more than half
/// of the match, so the first newcomer runs out by its own time. The second
/// shows both are the common factor: both are let go after the grace, and
/// the newcomer enters from the third game's world.
#[test]
fn most_games_of_a_match_that_install_no_newcomers_place_are_let_go_for_the_second() {
    let mut bench = running_three();
    for index in [1, 2] {
        bench.clients[index].auto_prepare = false;
    }
    let first = reserve_loaded(&mut bench);
    bench.run_long(61_000);
    assert!(bench.clients[first].disconnected);
    assert!(!bench.clients[1].disconnected && !bench.clients[2].disconnected);
    assert!(bench.until(2_000, |b| b.game().admitting()));
    let second = reserve_loaded(&mut bench);
    bench.run_long(14_000);
    assert!(!bench.clients[1].disconnected && !bench.clients[2].disconnected);
    assert!(bench.until(10_000, |b| b.clients[0].entered().contains(&(second as u8))));
    assert!(bench.clients[1].disconnected && bench.clients[2].disconnected);
    assert!(!bench.clients[second].disconnected);
    assert_eq!(bench.clients[0].model.syncs, 1);
    assert_eq!(bench.game().resyncs(0), 0);
    bench.assert_no_faults();
}

/// One game of three installs no newcomer's place: let go after the grace
/// as the outlier, and the newcomer enters, as before. It comes again with
/// the whole roster and installs no place again: the next newcomer does not
/// wait the grace for it; it is let go as soon as that newcomer's game has
/// loaded and the others have its place.
#[test]
fn a_game_let_go_for_a_newcomers_place_does_not_make_the_next_wait_the_grace() {
    let mut bench = running_three();
    bench.clients[1].auto_prepare = false;
    let first = reserve_loaded(&mut bench);
    bench.run_long(14_000);
    assert!(!bench.clients[1].disconnected);
    assert!(bench.until(10_000, |b| b.clients[0].entered().contains(&(first as u8))));
    assert!(bench.clients[1].disconnected);
    comes_again_installing_nothing(&mut bench, 1);
    assert!(bench.until(2_000, |b| b.game().admitting()));
    let second = reserve_loaded(&mut bench);
    // Well within `INSTALL_GRACE` (15 s) of its load.
    assert!(bench.until(5_000, |b| b.clients[0].entered().contains(&(second as u8))));
    assert!(bench.clients[1].disconnected);
    for index in [0, 2, first, second] {
        assert!(!bench.clients[index].disconnected, "{index}");
    }
    assert_eq!(bench.clients[0].model.syncs, 1);
    assert_eq!(bench.game().resyncs(0), 0);
    bench.assert_no_faults();
}

/// A game that kept one newcomer out (half the match: not let go for it)
/// and installs the next newcomer's place a few seconds late, within the
/// grace, is not let go: only a second newcomer kept past the grace makes
/// it the common factor.
#[test]
fn a_game_that_kept_one_newcomer_out_and_is_a_few_seconds_late_with_the_next_stays() {
    let mut bench = running();
    bench.clients[1].auto_prepare = false;
    let first = reserve_loaded(&mut bench);
    bench.run_long(61_000);
    assert!(bench.clients[first].disconnected);
    assert!(bench.until(2_000, |b| b.game().admitting()));
    let second = reserve_loaded(&mut bench);
    bench.run_long(10_000);
    // It installs both places now, ten seconds into the second's wait.
    bench.clients[1].auto_prepare = true;
    assert!(bench.until(4_000, |b| b.clients[0].entered().contains(&(second as u8))));
    bench.run_long(5_000);
    assert!(!bench.clients[1].disconnected);
    assert!(bench.clients[1].entered().contains(&(second as u8)));
    assert_eq!(bench.game().resyncs(1), 0);
    bench.assert_no_faults();
}

/// What the static info the match server holds for the bench's match says
/// of its room.
fn privacy_of(bench: &Bench) -> Privacy {
    let formed = bench.registry.formed(bench.match_id).unwrap();
    parse_options(formed.info.options(), survarium::v026g::dictionary::Dictionary::shared()).unwrap().privacy
}

/// A room with a PIN's match (`MatchKind::PrivateRoom`): its result says so,
/// a late joiner's place in it too, so the rewards pay none of them (the
/// owner's of 2026-10-20); and its games are told so, the late
/// joiner too (the static info's private room entry: the collision
/// view).
#[test]
fn a_private_rooms_result_says_so_with_its_late_joiner() {
    let mut private = setup(2, MAP_BATTERIES);
    private.kind = session::v026g::match_kind::MatchKind::PrivateRoom;
    let mut bench = Bench::with_setup(private, Settings::default(), &[], &[], true);
    bench.join_all();
    bench.run_long(135_000);
    assert!(bench.game().admitting());
    let place = reserve(&mut bench);
    bench.clients[place].connect();
    assert!(bench.until(1_000, |b| b.clients[place].model.options.is_some()));
    assert_eq!(privacy_of(&bench), Privacy::PrivateRoom, "the static info the match holds");
    let told = |client: &Client| client.model.options.as_ref().map(|options| options.privacy);
    assert!(bench.clients.iter().all(|client| told(client) == Some(Privacy::PrivateRoom)),
            "every game told, the late joiner's 0xE4 too");
    bench.clients[place].ready();
    let at = bench.clock() / 50 * 50 + 100;
    for client in &mut bench.clients {
        client.sim.points_from = Some((at, [10, 0]));
    }
    assert!(bench.until(12_000, |b| b.clients[..place].iter().all(|c| c.closed)));
    let result = bench.results.try_recv().unwrap();
    assert_eq!(result.kind, session::v026g::match_kind::MatchKind::PrivateRoom);
    assert_eq!(result.players.len(), 3);
    assert_eq!(result.players[place].account_id, 100 + place as u32);

    // Any other match's does not.
    let bench = Bench::growing(2, MAP_BATTERIES, Settings::default());
    assert_eq!(privacy_of(&bench), Privacy::Public);
    assert_eq!(
        bench.registry.formed(bench.match_id).unwrap().kind,
        session::v026g::match_kind::MatchKind::Normal
    );
}

/// The upload check of `body` ([`crate::v026g::world_validation::check`]), asserting that the check that keeps the
/// places' views (`check_kept`, the match's) gives the same verdict.
fn same_verdict_kept(
    body: &[u8],
    time: u32,
    formed: &crate::v026g::registry::Formed,
) -> Result<(), crate::v026g::world_validation::Refused> {
    use crate::v026g::world_validation::{Roster, check, check_kept};
    let plain = check(body, time, srp_validate::MAX_PLAYERS, Roster::of(formed));
    let kept = check_kept(body, time, srp_validate::MAX_PLAYERS, Roster::of(formed)).map(drop);
    assert_eq!(
        plain.as_ref().map_err(ToString::to_string),
        kept.as_ref().map_err(ToString::to_string)
    );
    plain
}

#[test]
fn an_upload_is_one_of_a_game_that_has_installed_the_newcomers_or_not() {
    let mut bench = running_three();
    let (place, prepare) = reserve_with_one_game_still_installing(&mut bench, grenadier);
    assert!(bench.until(1_000, |b| b.clients[0].sim.bound() == place + 1));
    assert_eq!(bench.clients[1].sim.bound(), place);
    let formed = bench.registry.formed(bench.match_id).unwrap();
    let check = |body: &[u8], time| same_verdict_kept(body, time, &formed);
    let time = bench.clients[0].clock();
    // A game with the newcomer's six grenades, and one without them yet.
    let installed = bench.clients[0].sim.world(time);
    let installing = bench.clients[1].sim.world(time);
    assert!(check(&installed, time).is_ok());
    assert!(check(&installing, time).is_ok());
    // Grenades no place has, or an artefact container holding an artefact
    // past the map's: no game's world.
    let objects = |body: &[u8]| {
        let frame = srp_validate::world::frame(body, srp_validate::MAX_PLAYERS).unwrap();
        let section = frame.objects();
        (section.at, section.bytes.len())
    };
    let mut stray = bench.clients[0].sim.clone();
    stray.stray_objects_from = Some((0, 1));
    let refusal = check(&stray.world(time), time).unwrap_err().to_string();
    assert!(refusal.contains("game objects"), "{refusal}");
    // The first anomaly's first container, in an untouched world: after the
    // six grenades, the map's zones and the anomalies before it, and the
    // anomaly's pending byte, energy, no state, flags and u32.
    let map = formed.played.map().world_objects;
    let first = map
        .anomalies
        .iter()
        .position(|anomaly| anomaly.artefacts.is_some_and(|a| a.containers > 0))
        .expect("the map has a container");
    let before = survarium::v026g::maps::untouched_objects(
        std::iter::repeat_n(srp_validate::world::Held::Grenade, 6),
        &srp_validate::world::Map {
            anomalies: &map.anomalies[..first],
            ..*map
        },
    );
    let (at, len) = objects(&installed);
    assert!(before.len() + 11 < len);
    let mut forged = installed.clone();
    forged[at + before.len() + 11 + 1] = 0xFE;
    let refusal = check(&forged, time).unwrap_err().to_string();
    assert!(refusal.contains("names artefact 254"), "{refusal}");
    bench.clients[1].prepared(&prepare, Status::Installed);
    bench.assert_no_faults();
}

/// Notes of places that are out (exe patch 425), good and bad, in a whole world: the upload is taken with each of them,
/// what is wrong is told for the log, and everything before the notes is read as strictly as without them.
#[test]
fn an_upload_is_taken_whatever_its_notes_of_the_places_that_are_out() {
    use crate::v026g::world_validation::{Roster, check_kept};
    use srp_validate::world::{BadNote, Kept, Stored, departed_block};
    use survarium::v026g::match_msgs::players::PlayerState;
    let mut bench = running_three();
    // Place 1 in the world, in its kit 0 with its one item; place 2 out of it.
    bench.clients[0].sim.player_states[1] = Some(PlayerState {
        current_index: 0,
        target_index: 0,
        pickup: weapon_pickup::Record::EMPTY,
        items: vec![1],
        alive: true,
        has_to_die: false,
        look_pitch: 0.0,
        rotation_y: 0.0,
        actions_mask: 0,
        effects: 0,
    });
    let formed = bench.registry.formed(bench.match_id).unwrap();
    let time = bench.clients[0].clock();
    let world = bench.clients[0].sim.world(time);
    let places = srp_validate::MAX_PLAYERS;
    let check = |body: &[u8]| {
        let plain = same_verdict_kept(body, time, &formed);
        let kept = check_kept(body, time, places, Roster::of(&formed));
        plain.and(kept).map(|checked| checked.bad_note)
    };
    // The statistics end with patch 165's two tables of no entries, then `notes`.
    let section = srp_validate::world::frame(&world, places).unwrap().statistics();
    let (at, end) = (section.at, section.at + section.bytes.len());
    let table = [&[1, places as u8, 0][..], &vec![0; places]].concat();
    let with = |tables: &[u8], notes: &[u8]| {
        let statistics = [&world[at..end], tables, notes].concat();
        let mut body = world[..at - 2].to_vec();
        body.extend((statistics.len() as u16).to_le_bytes());
        body.extend(statistics);
        body.extend(&world[end..]);
        body
    };
    let tables = [&table[..], &table].concat();
    let note = |place: u8, kit: u8, items: &[u32]| {
        let mut left = departed_block::Table::NONE;
        let stored = Stored::of(items.iter().copied()).unwrap();
        let kept = Kept::new(weapon_pickup::Kit::new(kit).unwrap(), weapon_pickup::Record::EMPTY, stored);
        left.note(srp_validate::Place::new(place).unwrap(), kept);
        departed_block::encode(&left, &mut [0; departed_block::MAX_BLOCK]).to_vec()
    };
    let place = |place| srp_validate::Place::new(place).unwrap();
    let good = note(2, 0, &[2_000_000]);
    for (notes, bad) in [
        (Vec::new(), None),
        (vec![1, 0, 0], None),
        (good.clone(), None),
        (note(1, 0, &[1]), Some(BadNote::InTheWorld(place(1)))),
        (note(2, 1, &[1]), Some(BadNote::Kit(place(2)))),
        (note(2, 0, &[1, 1]), Some(BadNote::Items(place(2)))),
    ] {
        assert_eq!(check(&with(&tables, &notes)).unwrap(), bad, "{notes:?}");
    }
    // Every byte of it broken, and the notes cut at every length: each such world is taken.
    let mut unread = 0;
    for broken in (0..good.len()).flat_map(|at| [1, 0x80, 0xFF].map(|bits| (at, bits))) {
        let mut notes = good.clone();
        notes[broken.0] ^= broken.1;
        unread += usize::from(matches!(check(&with(&tables, &notes)).unwrap(), Some(BadNote::Unread(_))));
    }
    assert!(unread > good.len(), "{unread}");
    for len in 1..good.len() {
        assert!(matches!(check(&with(&tables, &good[..len])).unwrap(), Some(BadNote::Unread(_))), "{len}");
    }
    // The tables before the notes, and a world with neither, are held as before.
    let mut other = tables.clone();
    other[table.len()] = 2;
    assert!(check(&with(&other, &good)).is_err());
    assert!(check(&with(&[], &good)).is_err());
}

#[test]
fn an_upload_whose_player_state_reads_otherwise_than_its_kit_is_refused() {
    let mut bench = running_three();
    // Place 1 in game 0's worlds, alive in its kit 0 (its pistol).
    bench.clients[0].sim.player_states[1] = Some(survarium::v026g::match_msgs::players::PlayerState {
        current_index: 0,
        target_index: 0,
        pickup: weapon_pickup::Record::EMPTY,
        items: vec![1],
        alive: true,
        has_to_die: false,
        look_pitch: 0.0,
        rotation_y: 0.0,
        actions_mask: 0,
        effects: 0,
    });
    let formed = bench.registry.formed(bench.match_id).unwrap();
    let time = bench.clients[0].clock();
    let world = bench.clients[0].sim.world(time);
    let check = |body: &[u8]| same_verdict_kept(body, time, &formed);
    assert!(check(&world).is_ok());
    // The bots read place 1 from the views the check kept: its pistol in slot 7 at condition 1.0, its body.
    let kept = crate::v026g::world_validation::check_kept(
        &world,
        time,
        srp_validate::MAX_PLAYERS,
        crate::v026g::world_validation::Roster::of(&formed),
    )
    .unwrap();
    let place = kept.places[1].as_ref().expect("place 1 is read");
    assert!(place.supplies.inventory_read && place.supplies.alive);
    let pistol = place.supplies.items.iter().find(|item| item.slot == Some(7)).expect("the pistol's slot");
    assert_eq!(pistol.condition, Some(1.0));
    assert!(place.motion.as_ref().is_some_and(|motion| motion.alive && motion.damage.is_some()));
    // Place 1's pistol (slot 7, condition 1.0) saved as owned by its kit 2,
    // which has no player; or as the item of another slot.
    let pistol = [0, 0, 0x80, 0x3F, 1, 0, 7];
    let at = world
        .windows(pistol.len())
        .position(|window| window == pistol)
        .expect("place 1's pistol");
    let mut owner = world.clone();
    owner[at + 5] = 2;
    let refusal = check(&owner).unwrap_err().to_string();
    assert!(refusal.contains("owned by place 1 kit 2"), "{refusal}");
    let mut slot = world.clone();
    slot[at + 6] = 8;
    let refusal = check(&slot).unwrap_err().to_string();
    assert!(refusal.contains("player 1"), "{refusal}");
}
