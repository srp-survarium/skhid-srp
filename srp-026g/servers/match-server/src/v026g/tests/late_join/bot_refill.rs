//! The server's bots come back when humans leave the match (`game/late_join/refill.rs`), and what stays as it was with
//! that off.

use super::*;
use crate::v026g::Timing;
use crate::v026g::drive::key;
use crate::v026g::tests::driven::walking_map;
use session::matchmaking_policy::BotRefill;
use std::ops::Range;
use survarium::v026g::match_msgs::PlayerInput;

/// The wait for a player, of the default setting.
const WAIT_MS: u32 = 30_000;
/// How long a test waits for what the server does once a world tells it it may: a lone game is asked for one every
/// 5 s, and whether a team respawns is read from a fresh one.
pub(super) const SOON_MS: u64 = 8_000;

pub(super) fn on() -> Settings {
    Settings::default()
}

pub(super) fn off() -> Settings {
    Settings { timing: Timing { bot_refill: BotRefill::Off, ..Timing::default() }, ..Settings::default() }
}

fn on_first(place: usize) -> MatchPlayer {
    let mut player = player(place);
    player.profile.team = 0;
    player
}

fn on_second(place: usize) -> MatchPlayer {
    let mut player = player(place);
    player.profile.team = 1;
    player
}

pub(super) fn entries(bench: &Bench, place: usize) -> usize {
    bench.clients[0].entered().iter().filter(|&&who| usize::from(who) == place).count()
}

fn leaves(bench: &Bench, place: usize) -> usize {
    bench.clients[0].left().iter().filter(|&&who| usize::from(who) == place).count()
}

/// A match the server's bots fill, the players of its start at its first places.
pub(super) struct Filled {
    pub(super) bench: Bench,
    /// The places of the start that are the bots'.
    bots: Range<usize>,
    /// Where every player is alone: each place's kills in the worlds the games upload.
    pub(super) kills: Vec<u16>,
}

impl Filled {
    /// Two teams of `a_side`, the places of each in turn: the first `humans` are players', the rest the bots'.
    pub(super) fn teams(a_side: usize, humans: usize, settings: Settings) -> Self {
        Self::of(Self::of_two_teams(MAP_BATTERIES, a_side), humans, settings, Vec::new())
    }

    /// Two teams of two, the first `humans` places players', the bots with minds of their own on the walking map.
    pub(super) fn with_minds(humans: usize) -> Self {
        let mut setup = Self::of_two_teams(MAP_TDM, 2);
        seat_bots(&mut setup, &(humans..4).collect::<Vec<_>>());
        let settings = Settings { maps: Some(walking_map()), ..on() };
        Self::of(setup, humans, settings, Vec::new())
    }

    fn of_two_teams(map: MapId, a_side: usize) -> MatchSetup {
        let mut setup = setup(2 * a_side, map);
        setup.room_minimum = Some(1);
        setup.kind = MatchKind::WithBots(BotsFrom::Standing);
        setup.bots = Some(match_bots(BotFill::Teams(TeamFill { a_side })));
        setup
    }

    /// Every player alone, a place for each of `kills`: the first `humans` are players'.
    pub(super) fn alone(humans: usize, kills: &[u16], settings: Settings) -> Self {
        let map = maps::playable_in(maps::GameMode::FreeForAll).next().expect("a free-for-all");
        let mut setup = setup(kills.len(), map.id);
        setup.kind = MatchKind::WithBots(BotsFrom::Standing);
        setup.bots = Some(match_bots(BotFill::Own(OwnFill { start_in_all: kills.len(), cap_in_all: MAX_PLAYERS })));
        Self::of(setup, humans, settings, kills.to_vec())
    }

    fn of(setup: MatchSetup, humans: usize, settings: Settings, kills: Vec<u16>) -> Self {
        let bots = humans..setup.players.len();
        let bench = Bench::with_setup(setup, settings, &[], &bots.clone().collect::<Vec<_>>(), true);
        Self { bench, bots, kills }
    }

    /// What every game's worlds say: the start's bots lie dead (a dead bot may leave), and the kills.
    pub(super) fn tell(&mut self) {
        let mut records: Vec<_> =
            self.kills.iter().map(|&kills| KillsDeaths { kills, ..KillsDeaths::default() }).collect();
        // A world of kills and no deaths is not believed.
        if let Some(first) = records.first_mut() {
            first.deaths = self.kills.iter().sum();
        }
        // Each with its own place's items: a world with another's is refused.
        let dead: Vec<_> = self
            .bots
            .clone()
            .map(|place| Some(survarium::v026g::match_msgs::players::PlayerState { items: self.bench.untouched_items(place), ..dead_body() }))
            .collect();
        for client in &mut self.bench.clients {
            client.sim.player_states[self.bots.clone()].clone_from_slice(&dead);
            if !records.is_empty() {
                client.sim.kd_from = Some((0, records.clone()));
            }
        }
    }

    /// The players at `places` join, and play begins.
    pub(super) fn play(&mut self, places: &[usize]) {
        for &place in places {
            self.bench.join(place);
        }
        self.tell();
        assert!(self.bench.until(60_000, |b| b.game().rule_state() == state::IN_PROCESS), "no play");
    }

    /// A newcomer on `team` is given a place; its game has not connected.
    pub(super) fn reserve(&mut self, team: u8) -> usize {
        assert!(self.bench.until(3_000, |b| b.game().admitting()), "no newcomer is taken: {}", self.bench.stages());
        let place = reserve_as(&mut self.bench, if team == 0 { on_first } else { on_second });
        self.tell();
        place
    }

    /// A newcomer on `team` comes and enters.
    pub(super) fn newcomer(&mut self, team: u8) -> usize {
        let place = self.reserve(team);
        self.bench.run(200);
        self.bench.join(place);
        assert!(self.bench.until(8_000, |b| entries(b, place) == 1), "place {place} did not enter");
        self.bench.run(400);
        place
    }

    /// Every game's worlds from now on: the body of the bot of `place`, a place added to the match, lies dead.
    pub(super) fn lies_dead(&mut self, place: usize) {
        let items = self.bench.untouched_items(place);
        for client in self.bench.clients.iter_mut().filter(|client| client.sim.player_states.len() > place) {
            client.sim.player_states[place] =
                Some(survarium::v026g::match_msgs::players::PlayerState { items: items.clone(), ..dead_body() });
        }
    }

    /// A newcomer on `team` comes and enters, and a bot leaves for it: the newcomer's place and the bot's.
    fn newcomer_for_a_bot(&mut self, team: u8) -> (usize, usize) {
        let before = self.bench.clients[0].left().len();
        let place = self.newcomer(team);
        let left = self.bench.clients[0].left();
        assert_eq!(left.len(), before + 1, "a bot leaves for the newcomer: {left:?}");
        (place, usize::from(left[before]))
    }

    /// A newcomer's game loads until a bot's leave for it is sent: the newcomer's place and the bot's. What a game reports
    /// of its ticks lags its present, so none has shown it played the leave yet.
    fn newcomer_until_a_bot_leaves(&mut self) -> (usize, usize) {
        let before = self.bench.clients[0].left().len();
        let place = self.reserve(0);
        self.bench.run(200);
        self.bench.clients[place].connect();
        assert!(self.bench.until(1_000, |b| b.clients[place].model.options.is_some()));
        self.bench.clients[place].ready();
        assert!(self.bench.until(30_000, |b| b.clients[0].left().len() > before), "no bot left");
        (place, usize::from(self.bench.clients[0].left()[before]))
    }

    /// Whether the entry of the place's bot is sent within `limit_ms`.
    pub(super) fn comes_back(&mut self, bot: usize, limit_ms: u64) -> bool {
        let before = entries(&self.bench, bot);
        self.bench.until(limit_ms, |b| entries(b, bot) > before)
    }

    /// Whether the match says the place's player is in it or to come (`Live::present`): a bot that is out is not.
    pub(super) fn present(&self, place: usize) -> bool {
        self.bench.game().live_now(self.bench.now()).present >> place & 1 != 0
    }

    /// Nothing comes back to the place of the bot that is out, for `ms`.
    fn stays_out(&mut self, bot: usize, ms: u64) {
        let before = entries(&self.bench, bot);
        self.bench.run(ms);
        assert_eq!(entries(&self.bench, bot), before, "bot {bot} came back");
        assert!(!self.present(bot), "bot {bot} is on its way back");
    }

    /// How long play has gone on, in ms.
    fn played(&self) -> u32 {
        let played = self.bench.game().live_now(self.bench.now()).played.expect("play began");
        u32::try_from(played.as_millis()).expect("a match's length")
    }

    /// Lets the match go on till the bots' tactics, built on a thread of their own, are with them.
    pub(super) fn wait_for_the_bot_map(&mut self) {
        let started = Instant::now();
        while !self.bench.game().bots_have_map() {
            assert!(started.elapsed().as_secs() < 60, "no tactics");
            std::thread::sleep(Duration::from_millis(2));
            self.bench.step(5);
        }
    }

    /// Every game's worlds from now on: the body of the bot of `place` lives and stands where its mind can walk it.
    pub(super) fn shows_alive(&mut self, place: usize) {
        let items = self.bench.untouched_items(place);
        let now = self.bench.clock();
        // A game that left before the place was added has no roster with it.
        for client in self.bench.clients.iter_mut().filter(|client| client.sim.player_states.len() > place) {
            client.sim.player_states[place] =
                Some(survarium::v026g::match_msgs::players::PlayerState { alive: true, items: items.clone(), ..dead_body() });
            client.sim.player_tails[place] = Some(survarium::v026g::match_msgs::motion::Tail {
                time_ms: 0,
                speed: 0.0,
                health: 1.0,
                inserted_time_ms: now,
                physics_position: Some([-20.0, 0.9, 0.0]),
                crouching: false,
                sprinting: false,
                recent_hits: Vec::new(),
                leg_damage_ends: [None, None],
                leg_last_hits: [0; 2],
            });
        }
    }

    fn run_to_played(&mut self, ms: u32) {
        self.bench.run_long(u64::from(ms.saturating_sub(self.played())));
    }

    /// Every game's worlds from now on: whether the second team respawns, and whether the bot of `place` lives.
    pub(super) fn second_team(&mut self, respawns: bool, place: usize, alive: bool) {
        for client in &mut self.bench.clients {
            client.sim.team_respawn_from = Some((0, [true, respawns]));
            client.sim.player_states[place] = Some(survarium::v026g::match_msgs::players::PlayerState { alive, ..dead_body() });
        }
    }
}

#[test]
fn a_bot_comes_back_when_the_newcomer_it_left_for_leaves_by_its_own_word() {
    let mut filled = Filled::teams(2, 1, on());
    filled.play(&[0]);
    let (newcomer, bot) = filled.newcomer_for_a_bot(1);
    assert!(!filled.present(bot));
    filled.bench.clients[newcomer].leave();
    assert!(filled.comes_back(bot, SOON_MS), "{}", filled.bench.stages());
    filled.bench.run(2_000);
    assert_eq!(filled.bench.game().live_now(filled.bench.now()).players, [2, 2]);
    assert!(filled.present(bot) && !filled.present(newcomer));
    assert_eq!(leaves(&filled.bench, bot), 1, "it stays");
    assert_eq!(filled.bench.game().resyncs(0), 0);
    filled.bench.assert_no_faults();
}

/// The same where every player is alone, and the match's result has the bot that came back in at the end.
#[test]
fn a_bot_comes_back_where_every_player_is_alone_and_is_in_the_result_at_the_end() {
    let mut filled = Filled::alone(1, &[0, 2, 1, 3, 2], on());
    filled.play(&[0]);
    let (newcomer, bot) = filled.newcomer_for_a_bot(0);
    assert_eq!(bot, 2, "the bot with the fewest kills");
    filled.bench.clients[newcomer].leave();
    assert!(filled.comes_back(bot, SOON_MS), "{}", filled.bench.stages());
    filled.bench.run(2_000);
    assert!(filled.present(bot) && !filled.present(newcomer));
    assert_eq!(filled.bench.game().resyncs(0), 0);
    filled.bench.assert_no_faults();
    // As many kills as end the match are believed only once it has lasted.
    filled.bench.run_long(60_000);
    filled.kills[3] = 30;
    filled.tell();
    filled.bench.run_long(30_000);
    let result = filled.bench.results.try_recv().expect("the goal ended the match");
    let of = |place: usize| (result.players[place].left, result.players[place].on_roster_at_end);
    assert_eq!(of(bot), (true, true), "it went and came back");
    assert_eq!(of(newcomer), (true, false));
    assert_eq!(of(1), (false, true));
    // The match's recording keeps it, under the same name.
    let note = crate::v026g::game::result_note(&result);
    assert_eq!(note["players"][bot]["on_roster_at_end"], true);
    assert_eq!(note["players"][newcomer]["on_roster_at_end"], false);
}

/// A bot that comes back is made again: in its second entry it walks and turns by its own mind, where a place with no
/// bot in it stands, and one driven by the script turns a quarter at a time.
#[test]
fn a_bot_that_comes_back_has_its_mind_again() {
    let mut filled = Filled::with_minds(1);
    filled.bench.join(0);
    filled.tell();
    filled.wait_for_the_bot_map();
    filled.play(&[]);
    let (newcomer, bot) = filled.newcomer_for_a_bot(1);
    filled.bench.clients[newcomer].leave();
    assert!(filled.comes_back(bot, SOON_MS), "{}", filled.bench.stages());
    let who = u8::try_from(bot).expect("a place");
    let before = filled.bench.clients[0].relays_of(who).len();
    filled.shows_alive(bot);
    let yaw = |input: &PlayerInput| {
        crate::v026g::drive::half_value(u16::from_le_bytes([input.rotation[0], input.rotation[1]]))
    };
    let walked = |bench: &Bench| {
        let inputs = bench.clients[0].relays_of(who);
        let since = &inputs[before..];
        since.iter().any(|input| input.actions & key::FORWARD != 0) && since.iter().filter(|input| yaw(input) != 0.0).count() >= 3
    };
    assert!(filled.bench.until(30_000, walked), "{:?}", &filled.bench.clients[0].relays_of(who)[before..]);
    let inputs = filled.bench.clients[0].relays_of(who);
    assert!(inputs[before..].iter().all(|input| yaw(input).abs() < 1.0), "{:?}", &inputs[before..]);
    filled.bench.assert_no_faults();
}

/// A player whose link is lost keeps his place: with no newcomer on the way it is not read as given up.
#[test]
fn a_lost_link_is_waited_for_and_the_player_back_sends_a_bot_out() {
    let mut filled = Filled::teams(2, 1, on());
    filled.play(&[0]);
    let (newcomer, bot) = filled.newcomer_for_a_bot(1);
    filled.bench.clients[newcomer].drop_link();
    assert!(filled.bench.until(20_000, |b| leaves(b, newcomer) == 1));
    filled.stays_out(bot, u64::from(WAIT_MS) - 2_000);
    assert!(filled.comes_back(bot, SOON_MS), "the wait is over");
    let left = filled.bench.clients[0].left().len();
    filled.bench.restart(newcomer);
    filled.tell();
    filled.bench.join(newcomer);
    assert!(filled.bench.until(10_000, |b| b.clients[0].left().len() == left + 1), "one over with the player back");
    let gone = usize::from(filled.bench.clients[0].left()[left]);
    assert!(filled.bots.contains(&gone) && gone % 2 == 1, "a bot of his side: {gone}");
    filled.bench.run(2_000);
    assert_eq!(filled.bench.game().live_now(filled.bench.now()).players, [2, 2]);
    assert!(filled.present(newcomer) && !filled.present(gone));
    assert_eq!(filled.bench.game().resyncs(0), 0);
    filled.bench.assert_no_faults();
}

#[test]
fn a_newcomer_still_loading_sends_no_bot_out_and_keeps_one_from_coming() {
    let mut filled = Filled::teams(2, 1, on());
    filled.play(&[0]);
    let (first, bot) = filled.newcomer_for_a_bot(1);
    let second = filled.reserve(1);
    filled.bench.clients[second].connect();
    assert!(filled.bench.until(1_000, |b| b.clients[second].model.options.is_some()));
    let left = filled.bench.clients[0].left();
    filled.bench.run(3_000);
    assert_eq!(filled.bench.clients[0].left(), left, "the side is not over with it on its way");
    filled.bench.clients[first].leave();
    filled.stays_out(bot, 3_000);
    filled.bench.clients[second].leave();
    assert!(filled.comes_back(bot, SOON_MS), "its side is short now");
    filled.bench.assert_no_faults();
}

/// A side of three with a player of the start at place 1, and two newcomers beside him, the second of whom sends a bot out
/// and goes: that bot's place. The player of place 1 has not connected.
fn a_starter_is_missing() -> (Filled, usize) {
    let mut filled = Filled::teams(3, 2, on());
    filled.play(&[0]);
    filled.newcomer(1);
    let (second, bot) = filled.newcomer_for_a_bot(1);
    filled.bench.clients[second].leave();
    assert!(filled.played() < 15_000, "the newcomers came early in play: {}", filled.played());
    filled.bench.run(1_000);
    assert!(!filled.present(bot));
    (filled, bot)
}

#[test]
fn a_player_of_the_start_who_never_connects_gets_a_bot_after_the_wait_from_the_start_of_play() {
    let (mut filled, bot) = a_starter_is_missing();
    filled.run_to_played(WAIT_MS - 1_000);
    filled.stays_out(bot, 100);
    assert!(filled.comes_back(bot, SOON_MS), "waited for no longer");
}

/// His game connects 20 s into play: kept for the wait from then. It connects again 20 s later, which changes nothing.
#[test]
fn a_player_of_the_start_is_waited_for_once_more_from_his_first_connection() {
    let (mut filled, bot) = a_starter_is_missing();
    filled.run_to_played(20_000);
    filled.bench.clients[1].connect();
    assert!(filled.bench.until(1_000, |b| b.clients[1].model.options.is_some()));
    filled.run_to_played(40_000);
    filled.stays_out(bot, 100);
    filled.bench.restart(1);
    filled.tell();
    filled.bench.clients[1].connect();
    assert!(filled.bench.until(1_000, |b| b.clients[1].model.options.is_some()));
    filled.run_to_played(20_000 + WAIT_MS - 1_000);
    filled.stays_out(bot, 100);
    assert!(filled.comes_back(bot, SOON_MS), "kept for twice the wait at most");
}

#[test]
fn a_human_who_comes_while_the_bot_is_returning_keeps_it_out() {
    let mut filled = Filled::alone(2, &[3, 2, 0, 1], on());
    filled.play(&[0, 1]);
    let (newcomer, bot) = filled.newcomer_until_a_bot_leaves();
    filled.bench.clients[1].no_hashes = true;
    assert!(filled.bench.until(8_000, |b| entries(b, newcomer) == 1));
    filled.bench.clients[newcomer].leave();
    filled.bench.run(200);
    assert!(filled.present(bot), "it is to come back");
    let before = entries(&filled.bench, bot);
    let second = filled.reserve(0);
    filled.stays_out(bot, 4_000);
    assert_eq!(entries(&filled.bench, bot), before);
    filled.bench.clients[1].no_hashes = false;
    filled.bench.clients[second].connect();
    assert!(filled.bench.until(1_000, |b| b.clients[second].model.options.is_some()));
    filled.bench.clients[second].leave();
    assert!(filled.comes_back(bot, SOON_MS));
}

/// The player who left is back in his own place while the bot taken back for another is on its way: it stays out.
#[test]
fn a_player_back_in_his_own_place_while_the_bot_is_returning_keeps_it_out() {
    let mut filled = Filled::alone(3, &[3, 2, 0, 1], on());
    filled.play(&[0, 1, 2]);
    filled.bench.clients[2].drop_link();
    assert!(filled.bench.until(20_000, |b| leaves(b, 2) == 1));
    filled.bench.run(2_000);
    filled.newcomer(0);
    let (newcomer, bot) = filled.newcomer_until_a_bot_leaves();
    filled.bench.clients[1].no_hashes = true;
    assert!(filled.bench.until(8_000, |b| entries(b, newcomer) == 1));
    filled.bench.run_long(u64::from(WAIT_MS));
    assert!(!filled.present(bot), "the match is full without it");
    filled.bench.restart(2);
    filled.tell();
    filled.bench.clients[2].connect();
    assert!(filled.bench.until(1_000, |b| b.clients[2].model.options.is_some()));
    let before = (entries(&filled.bench, bot), entries(&filled.bench, 2));
    filled.bench.clients[newcomer].leave();
    filled.bench.run(100);
    assert!(filled.present(bot), "it is to come back");
    filled.bench.clients[2].ready();
    assert!(filled.bench.until(1_500, |b| entries(b, 2) > before.1), "{}", filled.bench.stages());
    filled.bench.run(SOON_MS);
    assert_eq!(entries(&filled.bench, bot), before.0, "bot {bot} came back");
    assert!(!filled.present(bot));
}

/// Where every player is alone, no bot comes back once the leader is near the mode's goal.
#[test]
fn no_bot_comes_back_once_the_race_is_near_its_goal() {
    let mut filled = Filled::alone(1, &[0, 2, 1, 3, 2], on());
    filled.play(&[0]);
    let (newcomer, bot) = filled.newcomer_for_a_bot(0);
    // So many kills are believed only once the match has lasted.
    filled.bench.run_long(60_000);
    filled.kills[3] = 22;
    filled.tell();
    filled.bench.run(SOON_MS);
    filled.bench.clients[newcomer].leave();
    filled.stays_out(bot, SOON_MS);
}

/// A player leaves while the bots still wait for their map: the bots that wait count as their sides' (by which the
/// refill judges what a side lacks), the leaver alone does not, and each bot enters once.
#[test]
fn a_player_who_leaves_while_the_bots_wait_for_their_map_changes_nothing_for_them() {
    let mut filled = Filled::with_minds(2);
    let id = filled.bench.match_id;
    let handover = |filled: &mut Filled, handover| {
        filled.bench.server.games.get_mut(&id).expect("the match").set_bots_handover(handover);
    };
    filled.bench.clients[0].connect();
    assert!(filled.bench.until(1_000, |b| b.clients[0].model.options.is_some()));
    handover(&mut filled, crate::v026g::game::Handover::Held);
    filled.bench.clients[0].ready();
    filled.bench.join(1);
    filled.tell();
    assert!(filled.bench.until(30_000, |b| entries(b, 0) == 1 && entries(b, 1) == 1), "{}", filled.bench.stages());
    filled.bench.clients[1].leave();
    filled.bench.run(2_000);
    assert!(filled.bots.clone().all(|bot| entries(&filled.bench, bot) == 0), "the bots wait for their map");
    assert!(filled.bots.clone().all(|bot| filled.present(bot)), "they are to come");
    assert!(filled.present(0) && !filled.present(1), "the side lacks the leaver");
    handover(&mut filled, crate::v026g::game::Handover::Now);
    filled.wait_for_the_bot_map();
    filled.bench.run(SOON_MS);
    for bot in filled.bots.clone() {
        assert_eq!((entries(&filled.bench, bot), leaves(&filled.bench, bot)), (1, 0), "bot {bot}");
    }
    filled.bench.assert_no_faults();
}

/// The entry waits for a game that has not played the bot's leave, and that game is started again after the cap. One bot
/// comes back for the one player short, though two are out.
#[test]
fn a_returning_bots_entry_waits_for_a_game_that_has_not_played_its_leave() {
    let mut filled = Filled::alone(2, &[3, 2, 0, 1, 1], on());
    filled.play(&[0, 1]);
    let (first, bot) = filled.newcomer_until_a_bot_leaves();
    filled.bench.clients[1].no_hashes = true;
    assert!(filled.bench.until(8_000, |b| entries(b, first) == 1));
    let (_, other) = filled.newcomer_for_a_bot(0);
    filled.bench.clients[first].leave();
    let before = (entries(&filled.bench, bot), entries(&filled.bench, other));
    filled.bench.run(1_500);
    assert_eq!((entries(&filled.bench, bot), entries(&filled.bench, other)), before, "not before the cap");
    assert!(filled.present(bot) && !filled.present(other), "one is to come back, the longest out");
    assert!(filled.bench.until(3_000, |b| entries(b, bot) > before.0), "{}", filled.bench.stages());
    assert!(filled.bench.game().resyncs(1) > 0, "the game behind is started again");
    filled.bench.clients[1].no_hashes = false;
    filled.stays_out(other, SOON_MS);
}

#[test]
fn with_one_human_a_returning_bots_entry_waits_for_his_game() {
    let mut filled = Filled::alone(1, &[3, 0, 1], on());
    filled.play(&[0]);
    let (newcomer, bot) = filled.newcomer_until_a_bot_leaves();
    filled.bench.clients[0].no_hashes = true;
    assert!(filled.bench.until(8_000, |b| entries(b, newcomer) == 1));
    filled.bench.clients[newcomer].leave();
    let before = entries(&filled.bench, bot);
    filled.bench.run(6_000);
    assert_eq!(entries(&filled.bench, bot), before, "nobody else can give his game a world");
    assert!(filled.present(bot));
    assert_eq!(filled.bench.game().resyncs(0), 0);
    filled.bench.clients[0].no_hashes = false;
    assert!(filled.comes_back(bot, SOON_MS));
}

/// A player back after the wait enters before the bot that took his place has been in every game: that bot stays until it
/// has, or the game behind would drop its leave. Three players of the start, so that two vouch for the worlds while the
/// third is behind.
#[test]
fn a_bot_that_came_back_is_not_sent_out_before_every_game_has_played_its_entry() {
    let mut filled = Filled::alone(3, &[3, 2, 2, 0], on());
    filled.play(&[0, 1, 2]);
    let (newcomer, bot) = filled.newcomer_for_a_bot(0);
    filled.bench.clients[newcomer].drop_link();
    assert!(filled.bench.until(20_000, |b| leaves(b, newcomer) == 1));
    assert!(filled.comes_back(bot, u64::from(WAIT_MS) + SOON_MS));
    // Its world goes no further, short of the entry's tick.
    let stopped = filled.bench.clients[1].clock();
    filled.bench.clients[1].frozen_at = Some(stopped);
    filled.bench.restart(newcomer);
    filled.tell();
    filled.bench.join(newcomer);
    assert!(filled.bench.until(8_000, |b| b.game().resyncs(1) == 1 || leaves(b, bot) == 2), "{}", filled.bench.stages());
    assert_eq!(leaves(&filled.bench, bot), 1, "a game has not played its entry: it is started again first");
    assert!(filled.bench.until(5_000, |b| leaves(b, bot) == 2), "{}", filled.bench.stages());
    filled.bench.run(6_000);
    assert_eq!(filled.bench.game().resyncs(1), 1, "once");
}

/// A newcomer waits for a bot's departure, and the bot for a game that stands, its world not going on: not before a
/// leave is wanted (the bot comes back while the game stands), then that game is started again, once. The bot leaves
/// when it has loaded, not before, and the newcomer is in: the restart is capped, the leave is not.
#[test]
fn a_newcomers_bot_leaves_once_a_standing_game_that_was_started_again_has_loaded() {
    let mut filled = Filled::teams(3, 3, on());
    filled.play(&[0, 1, 2]);
    let (first, bot) = filled.newcomer_for_a_bot(0);
    filled.bench.run(2_000);
    let stopped = filled.bench.clients[2].clock();
    filled.bench.clients[2].frozen_at = Some(stopped);
    filled.bench.clients[first].leave();
    assert!(filled.comes_back(bot, SOON_MS), "{}", filled.bench.stages());
    filled.bench.run(6_000);
    assert_eq!(filled.bench.game().resyncs(2), 0, "no leave is wanted");
    let second = filled.reserve(0);
    filled.bench.run(200);
    filled.bench.join(second);
    // From here on it does not say it has a world it is sent: its load is not done.
    filled.bench.clients[2].mute_acks = true;
    assert!(filled.bench.until(8_000, |b| b.game().resyncs(2) == 1), "{}", filled.bench.stages());
    filled.bench.run(6_000);
    assert_eq!(filled.bench.game().resyncs(2), 1, "once");
    assert_eq!((leaves(&filled.bench, bot), entries(&filled.bench, second)), (1, 0), "not before it has loaded");
    filled.bench.clients[2].frozen_at = None;
    filled.bench.clients[2].mute_acks = false;
    assert!(
        filled.bench.until(10_000, |b| leaves(b, bot) == 2 && entries(b, second) == 1),
        "{}",
        filled.bench.stages()
    );
    assert_eq!(filled.bench.game().resyncs(2), 1);
}

#[test]
fn no_bot_comes_back_into_a_team_that_respawns_no_more() {
    let mut filled = Filled::teams(2, 1, on());
    filled.play(&[0]);
    let (newcomer, bot) = filled.newcomer_for_a_bot(1);
    filled.second_team(false, bot, false);
    filled.bench.run(SOON_MS);
    filled.bench.clients[newcomer].leave();
    filled.stays_out(bot, SOON_MS);
    filled.second_team(true, bot, false);
    assert!(filled.comes_back(bot, SOON_MS));
}

#[test]
fn no_bot_comes_back_in_the_last_seconds() {
    let mut filled = Filled::teams(2, 1, on());
    filled.play(&[0]);
    let (newcomer, bot) = filled.newcomer_for_a_bot(1);
    loop {
        let left = filled.bench.game().live_now(filled.bench.now()).time_left.expect("play has a limit");
        if left <= Duration::from_secs(29) {
            break;
        }
        // The players are not idle.
        for place in [0, newcomer] {
            filled.bench.clients[place].input(50, 0x21);
        }
        let wait = (left - Duration::from_secs(29)).min(Duration::from_secs(5));
        filled.bench.run_long(u64::try_from(wait.as_millis()).expect("a few seconds"));
    }
    assert_eq!(leaves(&filled.bench, newcomer), 0, "the newcomer is in yet");
    filled.bench.clients[newcomer].leave();
    filled.stays_out(bot, SOON_MS);
}

#[test]
fn no_bot_comes_back_to_a_match_that_is_ending() {
    let settings = Settings { timing: Timing { end_delay_ms: 30_000, ..Timing::default() }, ..Settings::default() };
    let mut filled = Filled::teams(2, 1, settings);
    filled.play(&[0]);
    // A world with a side's points at the goal is believed only once play has lasted.
    filled.bench.run_long(130_000);
    let (newcomer, bot) = filled.newcomer_for_a_bot(1);
    let at = filled.bench.clock() / 50 * 50 + 100;
    for client in &mut filled.bench.clients {
        client.sim.points_from = Some((at, [10, 0]));
    }
    filled.bench.run_long(5_000);
    assert!(!filled.bench.game().admitting() && !filled.bench.clients[0].closed, "decided, not over");
    filled.bench.clients[newcomer].leave();
    filled.stays_out(bot, SOON_MS);
}

/// The one player of the start loses his link and his game is loading again as the newcomer goes: no game is in the match.
#[test]
fn no_bot_comes_back_while_no_human_is_in() {
    let mut filled = Filled::teams(2, 1, on());
    filled.play(&[0]);
    let (newcomer, bot) = filled.newcomer_for_a_bot(1);
    filled.bench.clients[0].drop_link();
    assert!(filled.bench.until(20_000, |b| b.clients[newcomer].left().contains(&0)));
    filled.bench.restart(0);
    filled.tell();
    filled.bench.clients[0].connect();
    assert!(filled.bench.until(1_000, |b| b.clients[0].model.options.is_some()));
    filled.bench.clients[newcomer].leave();
    filled.bench.run(3_000);
    assert!(!filled.present(bot), "nobody is in to see it come");
}

/// The second team is one over, its bot alive where nobody respawns, so it cannot leave; the first team takes its bot back
/// all the same.
#[test]
fn a_side_over_with_no_bot_to_leave_does_not_hold_up_the_other_sides_bot() {
    let mut filled = Filled::teams(2, 2, on());
    filled.play(&[0, 1]);
    let (of_second, second_bot) = filled.newcomer_for_a_bot(1);
    let (of_first, first_bot) = filled.newcomer_for_a_bot(0);
    filled.bench.clients[of_second].drop_link();
    assert!(filled.bench.until(20_000, |b| leaves(b, of_second) == 1));
    assert!(filled.comes_back(second_bot, u64::from(WAIT_MS) + SOON_MS));
    filled.bench.restart(of_second);
    filled.tell();
    filled.second_team(false, second_bot, true);
    filled.bench.join(of_second);
    filled.bench.run(2_000);
    assert_eq!(leaves(&filled.bench, second_bot), 1, "it lives and would not respawn");
    filled.bench.clients[of_first].leave();
    assert!(filled.comes_back(first_bot, SOON_MS), "{}", filled.bench.stages());
    assert_eq!(leaves(&filled.bench, second_bot), 1);
    filled.second_team(false, second_bot, false);
    assert!(filled.bench.until(5_000, |b| leaves(b, second_bot) == 2), "dead, it leaves");
}

#[test]
fn a_bot_comes_back_to_a_match_all_of_whose_bots_are_out() {
    let mut filled = Filled::teams(2, 1, on());
    filled.play(&[0]);
    let (first, bot) = filled.newcomer_for_a_bot(1);
    filled.newcomer_for_a_bot(1);
    filled.newcomer_for_a_bot(0);
    assert!(filled.bots.clone().all(|bot| !filled.present(bot)), "every bot is out");
    filled.bench.clients[first].leave();
    assert!(filled.comes_back(bot, SOON_MS), "{}", filled.bench.stages());
}

#[test]
fn a_player_who_leaves_a_side_no_bot_left_brings_back_no_bot_of_the_other() {
    let mut filled = Filled::teams(2, 2, on());
    filled.play(&[0, 1]);
    let (_, bot) = filled.newcomer_for_a_bot(0);
    filled.bench.clients[1].leave();
    filled.stays_out(bot, SOON_MS);
    assert_eq!(leaves(&filled.bench, 3), 0, "the second team's bot plays on alone");
}

/// Where every player is alone, a bot that leads at a newcomer's entry stays, the match one over. How long it stays once it
/// no longer leads is the refill's: whether it left.
fn a_bot_that_no_longer_leads(settings: Settings) -> usize {
    let mut filled = Filled::alone(1, &[1, 3], settings);
    filled.play(&[0]);
    filled.newcomer(0);
    filled.bench.run(3_000);
    assert_eq!(leaves(&filled.bench, 1), 0, "it leads");
    filled.kills = vec![5, 3];
    filled.tell();
    filled.bench.run(SOON_MS * 2);
    filled.bench.assert_no_faults();
    leaves(&filled.bench, 1)
}

#[test]
fn a_bot_that_led_at_a_newcomers_entry_leaves_once_it_no_longer_leads() {
    assert_eq!(a_bot_that_no_longer_leads(on()), 1);
}

#[test]
fn with_the_refill_off_no_bot_leaves_between_newcomers() {
    assert_eq!(a_bot_that_no_longer_leads(off()), 0);
}

/// A player of the second team loses his link for longer than the wait, and a newcomer comes to his side. Off, his seat
/// counts and a bot leaves; on, he is away and the bot stays.
#[test]
fn with_the_refill_off_a_seat_that_stands_counts_at_a_newcomers_entry() {
    for (settings, gone) in [(off(), 1), (on(), 0)] {
        let mut filled = Filled::teams(2, 2, settings);
        filled.play(&[0, 1]);
        filled.bench.clients[1].drop_link();
        assert!(filled.bench.until(20_000, |b| leaves(b, 1) == 1));
        filled.bench.run_long(u64::from(WAIT_MS) + 10_000);
        filled.newcomer(1);
        filled.bench.run(2_000);
        assert_eq!(leaves(&filled.bench, 3), gone, "{gone}");
    }
}

#[test]
fn with_the_refill_off_no_bot_comes_back() {
    let mut filled = Filled::teams(2, 1, off());
    filled.play(&[0]);
    let (newcomer, bot) = filled.newcomer_for_a_bot(1);
    filled.bench.clients[newcomer].leave();
    filled.stays_out(bot, u64::from(WAIT_MS) + 10_000);
    filled.bench.assert_no_faults();
}
