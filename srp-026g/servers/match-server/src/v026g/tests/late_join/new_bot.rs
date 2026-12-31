//! A side that lacks players and has no bot of its own out asks for a new one, which comes on a new place
//! (`MatchRegistry::add_bot`, `game/late_join/refill.rs`): every game installs the place, then the bot is made and enters, or
//! the place is dropped.

use super::bot_refill::{Filled, SOON_MS, entries, off, on};
use super::*;
use crate::v026g::MatchEnd;
use crate::v026g::drive::key;
use crate::v026g::game::Handover;
use crate::v026g::registry::{BotIdentity, Open};
use crate::v026g::tests::driven::walking_map;
use session::matchmaking_policy::BotSeats;
use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, bot_profile};
use survarium::v026g::match_msgs::PlayerInput;
use survarium::v026g::match_msgs::rules::state;
use survarium::v026g::match_msgs::snapshot::Tdm;

/// A new bot of `team` for the place `place`, as the lobby hands one over.
fn new_bot(place: usize, team: u8) -> MatchPlayer {
    let equipment = BotEquipment::of(BotTier::Low, RusherKits::default());
    MatchPlayer {
        session_id: 0,
        account_id: 0,
        profile: bot_profile(place, team, BotRole::nth(place), equipment),
        bot: false,
        driven: true,
    }
}

/// The bots the match asks the registry for; `None` while its admission is closed.
fn asked(bench: &Bench) -> Option<BotSeats> {
    bench.registry.wanted_bots(bench.match_id, bench.now())
}

const ONE_FOR_THE_FIRST: Option<BotSeats> = Some(BotSeats::Teams([1, 0]));
const ONE_FOR_THE_SECOND: Option<BotSeats> = Some(BotSeats::Teams([0, 1]));
const NO_BOT: Option<BotSeats> = Some(BotSeats::NONE);

/// The lobby's part: gives the match the new bot of `team` it asks for, and gives its place. A game that never connects
/// stands at the place's index, so that the players after it keep theirs.
fn add_bot(bench: &mut Bench, team: u8) -> usize {
    let place = bench.clients.len();
    bench.registry.add_bot(bench.match_id, new_bot(place, team)).expect("the match asks for it");
    let map_id = bench.clients[0].sim.map_id;
    bench.clients.push(Client::growing(0x9000 + place as u32, place + 1, map_id));
    bench.addrs.push(super::direct_peer(40_000 + place as u16));
    place
}

/// Two teams of three with the players 0 and 2 on the first and 1 on the second, the player `leaver` gone by his own word:
/// the match asks for a bot for his side, which has none out.
fn a_side_short(leaver: usize) -> Filled {
    let mut filled = Filled::teams(3, 3, on());
    filled.play(&[0, 1, 2]);
    assert_eq!(asked(&filled.bench), NO_BOT, "the match is full");
    filled.bench.clients[leaver].leave();
    let wanted = if leaver == 1 { ONE_FOR_THE_SECOND } else { ONE_FOR_THE_FIRST };
    assert!(filled.bench.until(SOON_MS, |b| asked(b) == wanted), "{:?}", asked(&filled.bench));
    filled
}

#[test]
fn every_game_installs_a_new_bots_place_and_only_then_it_enters() {
    let mut filled = a_side_short(2);
    filled.bench.clients[1].auto_prepare = false;
    let place = add_bot(&mut filled.bench, 0);
    assert_eq!(asked(&filled.bench), None, "one ask gives one place");
    // Past the grace after which a game that keeps a player out is let go.
    filled.bench.run(16_000);
    assert_eq!(entries(&filled.bench, place), 0, "a game has not installed it");
    assert_eq!(asked(&filled.bench), None, "the match takes nobody while it installs");
    assert!(filled.present(place), "it is to come");
    assert!(!filled.bench.clients[1].disconnected, "no game is let go for a bot");
    filled.bench.clients[1].auto_prepare = true;
    assert!(filled.comes_back(place, SOON_MS), "{}", filled.bench.stages());
    filled.bench.run(2_000);
    assert_eq!(filled.bench.game().live_now(filled.bench.now()).players, [3, 3]);
    assert!(filled.present(place));
    assert_eq!(asked(&filled.bench), NO_BOT);
    assert_eq!(filled.bench.game().resyncs(0) + filled.bench.game().resyncs(1), 0);
    filled.bench.assert_no_faults();
}

#[test]
fn a_place_not_installed_in_time_is_dropped_and_the_match_asks_no_more() {
    let mut filled = a_side_short(2);
    filled.bench.clients[1].auto_prepare = false;
    let place = add_bot(&mut filled.bench, 0);
    filled.bench.run(19_000);
    assert!(filled.present(place), "installing");
    filled.bench.run(2_000);
    assert!(!filled.present(place), "dropped");
    assert_eq!(asked(&filled.bench), NO_BOT, "though the side is short");
    assert!(!filled.bench.clients[1].disconnected);
    // Once every game has the place the match can tell how its teams stand again, and still asks for nothing.
    filled.bench.clients[1].auto_prepare = true;
    assert!(!filled.bench.until(SOON_MS, |b| asked(b) != NO_BOT), "{:?}", asked(&filled.bench));
    assert_eq!(entries(&filled.bench, place), 0);
    // A player still comes in, to the place after it.
    assert_eq!(filled.newcomer(0), place + 1);
    filled.bench.assert_no_faults();
}

/// The player is noted back in his place by hand: by the games' road he gets a world only once every game has the new
/// place, and the new bot is judged by then.
#[test]
fn a_place_whose_side_fills_without_it_is_dropped_and_the_match_may_ask_again() {
    let mut filled = a_side_short(2);
    filled.bench.clients[1].auto_prepare = false;
    let place = add_bot(&mut filled.bench, 0);
    let note = |filled: &mut Filled, is_in: bool| {
        let clock = filled.bench.clock();
        filled.bench.server.games.get_mut(&filled.bench.match_id).expect("the match").note_player(2, is_in, clock);
    };
    note(&mut filled, true);
    filled.bench.run(200);
    assert!(!filled.present(place), "the side is full without it, installed or not");
    filled.bench.clients[1].auto_prepare = true;
    filled.bench.run(SOON_MS);
    assert_eq!((entries(&filled.bench, place), asked(&filled.bench)), (0, NO_BOT));
    note(&mut filled, false);
    assert!(filled.bench.until(SOON_MS, |b| asked(b) == ONE_FOR_THE_FIRST), "no place ran out of time");
    filled.bench.assert_no_faults();
}

#[test]
fn a_place_installed_once_its_team_respawns_no_more_is_dropped() {
    let mut filled = a_side_short(1);
    filled.bench.clients[2].auto_prepare = false;
    let place = add_bot(&mut filled.bench, 1);
    filled.second_team(false, 3, false);
    filled.bench.run(SOON_MS);
    assert!(filled.present(place), "judged once every game has it");
    filled.bench.clients[2].auto_prepare = true;
    filled.bench.run(2_000);
    assert!(!filled.present(place));
    assert_eq!((entries(&filled.bench, place), asked(&filled.bench)), (0, NO_BOT));
    filled.second_team(true, 3, false);
    assert!(filled.bench.until(SOON_MS, |b| asked(b) == ONE_FOR_THE_SECOND));
}

#[test]
fn a_place_installed_only_in_the_last_seconds_is_dropped() {
    let mut filled = a_side_short(2);
    loop {
        let left = filled.bench.game().live_now(filled.bench.now()).time_left.expect("play has a limit");
        if left <= Duration::from_secs(35) {
            break;
        }
        // The players are not idle.
        for place in [0, 1] {
            filled.bench.clients[place].input(50, 0x21);
        }
        let wait = (left - Duration::from_secs(35)).min(Duration::from_secs(5));
        filled.bench.run_long(u64::try_from(wait.as_millis()).expect("a few seconds"));
    }
    filled.bench.clients[1].auto_prepare = false;
    let place = add_bot(&mut filled.bench, 0);
    filled.bench.run(6_000);
    assert!(filled.present(place), "installing");
    filled.bench.clients[1].auto_prepare = true;
    filled.bench.run(2_000);
    assert!(!filled.present(place));
    assert_eq!(entries(&filled.bench, place), 0);
}

/// As a player's place no game can install: a roster only grows at its end.
#[test]
fn a_game_that_cannot_install_a_new_bots_place_closes_the_match_to_joiners() {
    let mut filled = a_side_short(2);
    filled.bench.clients[1].auto_prepare = false;
    let place = add_bot(&mut filled.bench, 0);
    assert!(filled.bench.until(2_000, |b| !b.clients[1].prepares.is_empty()));
    let prepare = filled.bench.clients[1].prepares[0].clone();
    filled.bench.clients[1].prepared(&prepare, Status::Failed);
    filled.bench.run(1_000);
    assert_eq!(filled.bench.game().closed_to_joiners(), Some(Closed::Full));
    assert!(!filled.present(place));
    filled.bench.run(SOON_MS);
    assert_eq!(entries(&filled.bench, place), 0);
}

#[test]
fn no_new_bot_is_asked_for_while_a_game_loads() {
    let mut filled = a_side_short(2);
    filled.bench.clients[1].drop_link();
    assert!(filled.bench.until(20_000, |b| b.clients[0].left().contains(&1)));
    filled.bench.restart(1);
    filled.tell();
    filled.bench.clients[1].connect();
    assert!(filled.bench.until(1_000, |b| b.clients[1].model.options.is_some()));
    assert_eq!(asked(&filled.bench), None);
    filled.bench.clients[1].ready();
    assert!(filled.bench.until(SOON_MS, |b| asked(b) == ONE_FOR_THE_FIRST), "{:?}", asked(&filled.bench));
}

#[test]
fn with_the_refill_off_no_new_bot_is_asked_for() {
    let mut filled = Filled::teams(3, 3, off());
    filled.play(&[0, 1, 2]);
    filled.bench.clients[2].leave();
    assert!(filled.bench.until(SOON_MS, |b| b.clients[0].left().contains(&2)));
    for _ in 0..40 {
        filled.bench.run(1_000);
        assert!(matches!(asked(&filled.bench), Some(BotSeats::Teams([0, 0]))), "{:?}", asked(&filled.bench));
    }
}

/// Two teams of two players with the bots' minds, in play with the map there, and player 3 of the second team gone: the
/// match asks for a bot for it.
fn players_short() -> Filled {
    let mut filled = Filled::with_minds(4);
    for place in 0..4 {
        filled.bench.join(place);
    }
    filled.tell();
    filled.wait_for_the_bot_map();
    filled.play(&[]);
    filled.bench.clients[3].leave();
    assert!(filled.bench.until(SOON_MS, |b| asked(b) == ONE_FOR_THE_SECOND), "{:?}", asked(&filled.bench));
    filled
}

/// With no bot in it a match asks its games for a world only every few seconds: for a place that waits to be judged it
/// asks at once.
#[test]
fn a_new_bot_enters_as_soon_as_every_game_has_its_place() {
    let mut filled = players_short();
    filled.bench.clients[1].auto_prepare = false;
    let place = add_bot(&mut filled.bench, 1);
    let asked_of_games = |bench: &Bench| bench.clients.iter().map(|client| client.upload_requests).sum::<u32>();
    // Two seconds after one of the seldom asks: its world is stale by then, and the next of them is seconds off.
    let before = asked_of_games(&filled.bench);
    assert!(filled.bench.until(SOON_MS, |b| asked_of_games(b) > before), "no world is asked for");
    filled.bench.run(2_000);
    let before = asked_of_games(&filled.bench);
    filled.bench.clients[1].auto_prepare = true;
    assert!(filled.comes_back(place, 2_000), "{}", filled.bench.stages());
    assert!(asked_of_games(&filled.bench) > before, "a world is asked for at once");
    filled.bench.assert_no_faults();
}

#[test]
fn a_place_no_world_lets_the_match_judge_in_time_is_dropped_and_the_match_may_ask_again() {
    let mut filled = players_short();
    filled.bench.clients[1].auto_prepare = false;
    let place = add_bot(&mut filled.bench, 1);
    let uploads = |filled: &mut Filled, no: bool| {
        filled.bench.clients.iter_mut().for_each(|client| client.no_uploads = no);
    };
    uploads(&mut filled, true);
    filled.bench.run(2_000);
    filled.bench.clients[1].auto_prepare = true;
    filled.bench.run(8_000);
    assert!(filled.present(place), "every game has it: it waits for a world");
    assert_eq!(filled.bench.game().closed_to_joiners(), Some(Closed::Joining), "its bot is still to be made");
    filled.bench.run(11_000);
    assert!(!filled.present(place));
    assert_eq!(entries(&filled.bench, place), 0);
    uploads(&mut filled, false);
    assert!(filled.bench.until(SOON_MS, |b| asked(b) == ONE_FOR_THE_SECOND), "every game installed it");
}

#[test]
fn a_late_bot_is_armed_as_the_match_arms_a_late_joiner() {
    let mut filled = players_short();
    let place = add_bot(&mut filled.bench, 1);
    let formed = filled.bench.registry.formed(filled.bench.match_id).expect("the roster");
    let at = survarium::v026g::skills::modifier_index("artefact_power").expect("the modifier");
    let drawn = u32::from(formed.keeper.draw()) << 9;
    let bits: Vec<u32> = formed.profiles.iter().map(|profile| profile.kits[0].modifiers[at] as u32).collect();
    let mut expected = vec![drawn; place];
    expected.push(drawn | survarium::v026g::keeper::LATE);
    assert_eq!(bits, expected, "Keeper of the Artifacts' late gift");
    assert!(filled.comes_back(place, SOON_MS), "{}", filled.bench.stages());
    assert!(filled.bench.game().has_bot_at(place));
    filled.bench.assert_no_faults();
}

#[test]
fn a_bot_on_a_late_place_leaves_for_a_human_and_comes_back() {
    let mut filled = players_short();
    let place = add_bot(&mut filled.bench, 1);
    assert!(filled.comes_back(place, SOON_MS), "{}", filled.bench.stages());
    filled.bench.run(1_000);
    let before = filled.bench.clients[0].left().len();
    let newcomer = filled.reserve(1);
    filled.lies_dead(place);
    filled.bench.run(200);
    filled.bench.join(newcomer);
    assert!(filled.bench.until(SOON_MS, |b| entries(b, newcomer) == 1), "{}", filled.bench.stages());
    assert_eq!(filled.bench.clients[0].left()[before..], [u8::try_from(place).expect("a place")]);
    assert!(!filled.present(place));
    filled.bench.run(1_000);
    filled.bench.clients[newcomer].leave();
    assert!(filled.comes_back(place, SOON_MS), "{}", filled.bench.stages());
    assert!(filled.bench.game().has_bot_at(place));
    let who = u8::try_from(place).expect("a place");
    let before = filled.bench.clients[0].relays_of(who).len();
    filled.shows_alive(place);
    assert!(filled.bench.until(30_000, |b| b.clients[0].relays_of(who).len() > before), "it is driven again");
    filled.bench.assert_no_faults();
}

#[test]
fn a_side_short_by_two_gets_two_bots_one_after_the_other() {
    let mut filled = Filled::teams(3, 5, on());
    filled.play(&[0, 1, 2, 3, 4]);
    filled.bench.clients[2].leave();
    filled.bench.clients[4].leave();
    assert!(filled.bench.until(SOON_MS, |b| asked(b) == Some(BotSeats::Teams([2, 0]))), "{:?}", asked(&filled.bench));
    let first = add_bot(&mut filled.bench, 0);
    assert_eq!(asked(&filled.bench), None, "one at a time");
    assert!(filled.comes_back(first, SOON_MS), "{}", filled.bench.stages());
    assert!(filled.bench.until(SOON_MS, |b| asked(b) == ONE_FOR_THE_FIRST), "{:?}", asked(&filled.bench));
    let second = add_bot(&mut filled.bench, 0);
    assert!(filled.comes_back(second, SOON_MS), "{}", filled.bench.stages());
    filled.bench.run(2_000);
    assert_eq!(filled.bench.game().live_now(filled.bench.now()).players, [3, 3]);
    assert_eq!(asked(&filled.bench), NO_BOT);
    filled.bench.assert_no_faults();
}

#[test]
fn each_side_short_by_one_gets_its_bot() {
    let mut filled = Filled::teams(3, 5, on());
    filled.play(&[0, 1, 2, 3, 4]);
    filled.bench.clients[2].leave();
    filled.bench.clients[1].leave();
    assert!(filled.bench.until(SOON_MS, |b| asked(b) == Some(BotSeats::Teams([1, 1]))), "{:?}", asked(&filled.bench));
    let first = add_bot(&mut filled.bench, 0);
    assert!(filled.comes_back(first, SOON_MS), "{}", filled.bench.stages());
    assert!(filled.bench.until(SOON_MS, |b| asked(b) == ONE_FOR_THE_SECOND), "{:?}", asked(&filled.bench));
    let second = add_bot(&mut filled.bench, 1);
    assert!(filled.comes_back(second, SOON_MS), "{}", filled.bench.stages());
    filled.bench.run(2_000);
    assert_eq!(filled.bench.game().live_now(filled.bench.now()).players, [3, 3]);
    assert_eq!(asked(&filled.bench), NO_BOT);
    filled.bench.assert_no_faults();
}

/// A game that connects for the first time, and one that connects again, has the new place in its roster: while it
/// installs, and after it was dropped.
#[test]
fn a_game_that_connects_while_a_new_place_installs_or_once_it_is_dropped_holds_nothing_up() {
    for dropped in [false, true] {
        let mut filled = Filled::teams(4, 4, on());
        filled.play(&[0, 1, 2]);
        filled.bench.clients[2].leave();
        assert!(filled.bench.until(SOON_MS, |b| asked(b) == ONE_FOR_THE_FIRST), "{:?}", asked(&filled.bench));
        filled.bench.clients[0].auto_prepare = false;
        let place = add_bot(&mut filled.bench, 0);
        if dropped {
            filled.bench.run(21_000);
            assert!(!filled.present(place), "out of time");
        }
        filled.bench.clients[1].drop_link();
        filled.bench.restart(1);
        filled.tell();
        for game in [3, 1] {
            filled.bench.clients[game].connect();
            assert!(filled.bench.until(1_000, |b| b.clients[game].model.options.is_some()));
            filled.bench.clients[game].ready();
        }
        filled.bench.run(1_000);
        assert_eq!(entries(&filled.bench, place), 0);
        filled.bench.clients[0].auto_prepare = true;
        let all_in = |b: &Bench| [0, 1, 3].iter().all(|&at| b.stages().as_bytes()[at] == b'L');
        assert!(filled.bench.until(SOON_MS, all_in), "{}", filled.bench.stages());
        if dropped {
            filled.bench.run(SOON_MS);
            assert_eq!((entries(&filled.bench, place), asked(&filled.bench)), (0, NO_BOT));
        } else {
            assert!(filled.bench.until(SOON_MS, |b| entries(b, place) == 1), "{}", filled.bench.stages());
        }
        filled.bench.assert_no_faults();
    }
}

/// Where every player is alone, a place installed once the leader is near the goal is dropped, and none is asked for.
#[test]
fn a_new_place_is_dropped_once_the_leader_is_near_the_goal() {
    let settings = Settings { maps: Some(walking_map()), ..on() };
    let mut filled = Filled::alone(2, &[0, 0], settings);
    filled.play(&[0, 1]);
    // Kills near the goal are believed only once the match has lasted.
    filled.bench.run_long(60_000);
    filled.bench.clients[1].leave();
    assert!(filled.bench.until(SOON_MS, |b| asked(b) == Some(BotSeats::Own(1))), "{:?}", asked(&filled.bench));
    filled.bench.clients[0].auto_prepare = false;
    let place = add_bot(&mut filled.bench, 0);
    filled.kills[0] = 22;
    filled.tell();
    filled.bench.run(6_000);
    assert!(filled.present(place), "judged once every game has it");
    filled.bench.clients[0].auto_prepare = true;
    filled.bench.run(2_000);
    assert!(!filled.present(place));
    // Near its goal the match takes nobody, a player no more than a bot.
    assert_eq!((entries(&filled.bench, place), asked(&filled.bench)), (0, None));
}

/// A match ends by its mode's rule with a game live while a new place is on its way, not yet in that game or in it and
/// not judged: no bot is made or entered, and none is asked for.
#[test]
fn a_match_that_ends_while_a_new_place_is_on_its_way_makes_no_bot() {
    for installed in [false, true] {
        let mut filled = Filled::with_minds(2);
        filled.bench.join(0);
        filled.bench.join(1);
        filled.tell();
        filled.wait_for_the_bot_map();
        filled.play(&[]);
        filled.bench.clients[1].leave();
        assert!(filled.bench.until(SOON_MS, |b| asked(b) == ONE_FOR_THE_SECOND), "{:?}", asked(&filled.bench));
        filled.bench.clients[0].auto_prepare = false;
        let place = add_bot(&mut filled.bench, 1);
        // No world judges the place before the one that ends the match: the last one is stale by the time the game
        // installs it.
        filled.bench.clients[0].no_uploads = true;
        filled.bench.run(3_000);
        filled.bench.clients[0].auto_prepare = installed;
        filled.bench.run(3_000);
        assert!(filled.present(place) && !filled.bench.game().has_bot_at(place));
        // The second team is out of tickets with nobody alive.
        let out = Tdm { tickets: [58, 0], alive_players_mask: 0b0001, active_players_mask: 0b0101 };
        filled.bench.clients[0].sim.tdm_from = Some((0, out));
        filled.bench.clients[0].no_uploads = false;
        assert!(filled.bench.until(20_000, |b| b.clients[0].told_to_leave), "installed {installed}: the match goes on");
        filled.bench.clients[0].auto_prepare = true;
        filled.bench.run(3_000);
        assert_eq!(filled.bench.results.try_recv().expect("a result").end, MatchEnd::ModeRule);
        assert!(!filled.bench.game().has_bot_at(place), "installed {installed}");
        assert_eq!((entries(&filled.bench, place), asked(&filled.bench)), (0, None), "installed {installed}");
        let formed = filled.bench.registry.formed(filled.bench.match_id).expect("the roster");
        assert_eq!(formed.places.len(), place + 1);
    }
}

/// A match that started with players alone has the bots' side from the start, with no bot in it: the one that comes later
/// walks and turns by its own mind, and a late player's place before it is told the bots nothing.
#[test]
fn a_new_bot_in_a_match_that_started_full_of_players_has_a_mind() {
    let mut filled = Filled::with_minds(4);
    for place in 0..4 {
        filled.bench.join(place);
    }
    filled.tell();
    filled.wait_for_the_bot_map();
    filled.play(&[]);
    assert!(filled.bench.registry.formed(filled.bench.match_id).expect("the roster").has_or_may_get_bots(on().timing.bot_refill));
    let late = filled.newcomer(0);
    filled.bench.clients[3].leave();
    assert!(filled.bench.until(SOON_MS, |b| asked(b) == ONE_FOR_THE_SECOND), "{:?}", asked(&filled.bench));
    let place = add_bot(&mut filled.bench, 1);
    assert!(!filled.bench.game().has_bot_at(place), "made once every game has the place");
    assert!(filled.comes_back(place, SOON_MS), "{}", filled.bench.stages());
    let game = filled.bench.game();
    assert!(game.has_bot_at(place) && game.bots_told_of(place) && !game.bots_told_of(late));
    let who = u8::try_from(place).expect("a place");
    let before = filled.bench.clients[0].relays_of(who).len();
    filled.shows_alive(place);
    let yaw = |input: &PlayerInput| {
        crate::v026g::drive::half_value(u16::from_le_bytes([input.rotation[0], input.rotation[1]]))
    };
    let walked = |bench: &Bench| {
        let inputs = bench.clients[0].relays_of(who);
        let since = &inputs[before..];
        since.iter().any(|input| input.actions & key::FORWARD != 0) && since.iter().filter(|input| yaw(input) != 0.0).count() >= 3
    };
    assert!(filled.bench.until(30_000, walked), "{:?}", &filled.bench.clients[0].relays_of(who)[before..]);
    // Not the stage 0 script, which turns a quarter at a time.
    assert!(filled.bench.clients[0].relays_of(who)[before..].iter().all(|input| yaw(input).abs() < 1.0));
    filled.bench.assert_no_faults();
}

/// Player 0's game joins with the bots' map held back from the match.
fn join_with_the_map_held(bench: &mut Bench) {
    bench.clients[0].connect();
    assert!(bench.until(1_000, |b| b.clients[0].model.options.is_some()));
    let id = bench.match_id;
    bench.server.games.get_mut(&id).expect("the match").set_bots_handover(Handover::Held);
    bench.clients[0].ready();
}

/// A bot that came before the map would only stand: the match asks for none, and keeps no player out, until it has it.
#[test]
fn a_new_bot_is_asked_for_only_once_its_map_is_there() {
    let mut filled = Filled::with_minds(4);
    join_with_the_map_held(&mut filled.bench);
    for place in 1..4 {
        filled.bench.join(place);
    }
    filled.tell();
    filled.play(&[]);
    filled.bench.clients[3].leave();
    assert!(!filled.bench.until(SOON_MS, |b| asked(b) != NO_BOT && asked(b).is_some()), "{:?}", asked(&filled.bench));
    assert!(filled.bench.game().admitting(), "a player may come");
    let id = filled.bench.match_id;
    filled.bench.server.games.get_mut(&id).expect("the match").set_bots_handover(Handover::Now);
    assert!(filled.bench.until(SOON_MS, |b| asked(b) == ONE_FOR_THE_SECOND), "{:?}", asked(&filled.bench));
    let place = add_bot(&mut filled.bench, 1);
    assert!(filled.comes_back(place, 2_000), "{}", filled.bench.stages());
    filled.bench.assert_no_faults();
}

/// No map is waited for where no bot is to come: a room of players alone, whose match may take a bot later, starts with
/// stand-ins as any other.
#[test]
fn a_room_of_players_alone_starts_with_stand_ins_though_its_match_may_get_bots() {
    let mut setup = setup(4, MAP_TDM);
    for (place, player) in setup.players.iter_mut().enumerate() {
        player.profile.team = u8::from(place % 2 == 1);
    }
    setup.room_minimum = Some(2);
    setup.kind = MatchKind::WithBots(BotsFrom::Standing);
    setup.bots = Some(match_bots(BotFill::Teams(TeamFill { a_side: 2 })));
    let settings = Settings { maps: Some(walking_map()), ..on() };
    let mut bench = Bench::with_setup(setup, settings, &[], &[], true);
    join_with_the_map_held(&mut bench);
    bench.join(1);
    bench.run_long(25_000);
    assert!(bench.until(8_000, |b| b.game().rule_state() == state::COUNTDOWN), "{:?}", bench.game().events());
}

/// Where every player is alone, a match that started with players alone gives the bot that comes a side of its own.
#[test]
fn a_new_bot_where_every_player_is_alone_gets_its_side() {
    let settings = Settings { maps: Some(walking_map()), ..on() };
    let mut filled = Filled::alone(3, &[0, 0, 0], settings);
    filled.play(&[0, 1, 2]);
    filled.bench.clients[2].leave();
    assert!(filled.bench.until(SOON_MS, |b| asked(b) == Some(BotSeats::Own(1))), "{:?}", asked(&filled.bench));
    let place = add_bot(&mut filled.bench, 0);
    assert!(filled.comes_back(place, SOON_MS), "{}", filled.bench.stages());
    assert!(filled.bench.game().has_bot_at(place));
    filled.bench.run(SOON_MS);
    assert_eq!(filled.bench.game().live_now(filled.bench.now()).present.count_ones(), 3);
    filled.bench.assert_no_faults();
}

#[test]
fn the_registry_appends_only_the_new_bot_its_open_admission_asks_for() {
    let made = |players, bots: bool| {
        let registry = MatchRegistry::new("127.0.0.1", 1236);
        let mut made = setup(players, MAP_BATTERIES);
        made.kind = MatchKind::WithBots(BotsFrom::Standing);
        made.bots = bots.then(|| match_bots(BotFill::Teams(TeamFill { a_side: 8 })));
        let id = registry.create_growing(made).expect("a match").match_id;
        (registry, id)
    };
    let phase = crate::v026g::registry::LivePhase::Playing;
    let wanting = |wants| Ok(Open { until: Instant::now() + Duration::from_secs(60), wants });
    let (registry, id) = made(2, true);
    let refused = |team| registry.add_bot(id, new_bot(2, team)) == Err(JoinError::Unavailable);

    assert!(refused(1), "the match has not said it is open");
    registry.set_admitting(id, 2, wanting(BotSeats::NONE), phase);
    assert!(refused(1), "it asks for none");
    registry.set_admitting(id, 2, Err(Closed::Joining), phase);
    assert!(refused(1), "closed");
    let second = BotSeats::Teams([0, 1]);
    registry.set_admitting(id, 2, Ok(Open { until: Instant::now(), wants: second }), phase);
    assert!(refused(1), "no longer open");
    registry.set_admitting(id, 2, wanting(second), phase);
    assert_eq!(registry.wanted_bots(id, Instant::now()), Some(second));
    assert!(refused(0), "the other side's");
    assert_eq!(registry.add_bot(id, player(2)), Err(JoinError::Unavailable), "no bot");

    registry.add_bot(id, new_bot(2, 1)).expect("asked for");
    let formed = registry.formed(id).expect("the roster");
    let equipment = BotEquipment::of(BotTier::Low, RusherKits::default());
    assert_eq!(formed.places.len(), 3);
    assert!(formed.places[2].driven);
    assert_eq!(formed.places[2].bot_identity, Some(BotIdentity { equipment, role: BotRole::nth(2) }));
    assert!(registry.seat(0).is_none(), "a bot has no seat");
    assert_eq!(registry.wanted_bots(id, Instant::now()), None, "the ask is gone with the append");
    assert!(refused(1));
    registry.set_admitting(id, 2, wanting(second), phase);
    assert!(refused(1), "what was seen of the smaller roster is not taken");

    registry.set_admitting(id, 3, wanting(BotSeats::NONE), phase);
    registry.join_running(id, player(3)).expect("a player after it");
    assert!(!registry.formed(id).expect("the roster").places[3].driven);
    assert!(registry.seat(session_of(3)).is_some());

    let (without, id) = made(2, false);
    without.set_admitting(id, 2, wanting(second), phase);
    assert_eq!(without.add_bot(id, new_bot(2, 1)), Err(JoinError::Unavailable), "a match with no bots");
    let (full, id) = made(MAX_PLAYERS, true);
    full.set_admitting(id, MAX_PLAYERS, wanting(second), phase);
    assert_eq!(full.add_bot(id, new_bot(MAX_PLAYERS - 1, 1)), Err(JoinError::Full));
}
