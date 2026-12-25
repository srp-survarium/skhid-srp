//! A scripted 0.26g match client: the client's side of the transport (its
//! own datagram builder, the crate's parser), the
//! `match_msgs::client_model` deciding what it takes, and a stand-in for
//! the simulation that gives every client in step the same world for the
//! same tick. The tests drive it; the test bot (`srp-bot`) drives one that
//! simulates nothing ([`Client::idle`]).
//!
//! Anything a real client would drop or choke on lands in `faults`; a
//! correct server leaves it empty.

use std::collections::{BTreeMap, VecDeque};

use survarium::v026g::dictionary::Dictionary;
use mission_rule::{Entry, Place, Value};
use srp_validate::panel::{Line, Said};
use srp_validate::report::Report;
use srp_validate::world::{Death, Held, Item, death_block, own_gun_id};
use weapon_pickup::WeaponSlot;
use survarium::v026g::match_msgs::static_info::{MatchKit, MatchProfile, OptionsBeyond, Start};
use survarium::v026g::maps::{self, RuleMode};
use survarium::v026g::match_msgs::client_model::{ClientModel, Skip, Taken};
use survarium::v026g::match_msgs::late_join::{CONNECT_CAPABILITY, Prepare, Prepared, Status};
use survarium::v026g::match_msgs::motion;
use survarium::v026g::match_msgs::players::{self, InHands, PlayerState};
use survarium::v026g::match_msgs::rules::{
    END_DELAY_MS, RESEARCH_POINT, TimelimitParams, TimelimitRule, state,
};
use survarium::v026g::match_msgs::snapshot::{
    self, Battery, Container, Gather, KillsDeaths, PlayerStatistics, Research, ResearchUnit,
    Respawn, Rules, Sections, SrpState, Statistics, StatisticsTail, Tdm, Timed, Timelimit, VictoryItemStatus,
    WeaponCounts,
};
use survarium::v026g::match_msgs::{
    PlayerInput, ServerMessage, TICK_MS, UploadWanted, WireTime, id, tick_byte, upload,
};
use survarium::v026g::weapons::weapon;
use udp_transport::seq::{Recorded, Window};
use udp_transport::wire::{self, low_level};
use udp_transport::{Class, Direction, Table, ack};

/// The client's event horizon: `max_ping_time_in_ms` + 250.
pub const HORIZON_MS: u32 = 500;
/// How far back patch 211's ring of hashed worlds reaches: 32 ticks
/// (`client-patches/rust/patches/src/exact_world.rs`, `SLOTS`).
pub const EXACT_RING_MS: u32 = 32 * TICK_MS;
/// The initial world's time in the tests.
pub const INITIAL_MS: u32 = 50;

/// What an engine beside the clients made of a tick ([`Sim::shows`]).
#[derive(Clone, Debug)]
pub struct EngineTick {
    /// By place.
    pub players: Vec<EnginePlayer>,
    /// The mission's rule, which knows the dead.
    pub mission: mission_rule::State,
}

/// A player in such a tick.
#[derive(Clone, Debug)]
pub struct EnginePlayer {
    pub head: PlayerState,
    pub tail: motion::Tail,
    /// What the gun in his hands holds, and what he carries for it.
    pub magazine: u8,
    pub spare: u16,
}

/// The stand-in for a client's simulation: its world at a tick, the same
/// bytes on every client that has the same history.
#[derive(Clone, Debug)]
pub struct Sim {
    pub players: usize,
    pub snapshot_players: usize,
    pub map_id: maps::MapId,
    /// The timelimit rule as the last snapshot gave it, or as the match
    /// was made ready.
    base: TimelimitRule,
    base_time: u32,
    /// Roster changes taken since: time, player, entered.
    events: Vec<(u32, u8, bool)>,
    /// From a tick on: the points in the statistics.
    pub points_from: Option<(u32, [u16; 2])>,
    /// From a tick on: Team Deathmatch's rule.
    pub tdm_from: Option<(u32, Tdm)>,
    /// From a tick on: whether each team may still respawn (the rules'
    /// `team_respawn`; both may otherwise).
    pub team_respawn_from: Option<(u32, [bool; 2])>,
    /// From a tick on: kills of player 0 and deaths of player 1.
    pub kills_from: Option<(u32, u16)>,
    /// From a tick on: arbitrary per-place KD records, including their
    /// matching kill/death statistics (terminal-standings regression).
    pub kd_from: Option<(u32, Vec<KillsDeaths>)>,
    /// The batteries as this game's statistics have them.
    pub battery_book: BatteryBook,
    /// Each at its tick: a place finds this new battery where it lies and puts it into its
    /// container, alone.
    pub brought: Vec<(u32, usize, usize)>,
    /// Each from its tick on: a place's count of an event, in kit 0.
    pub events_from: Vec<(u32, usize, usize, u16)>,
    /// From a tick on the game counts per weapon too (exe patch 165):
    /// each place's weapons, after the statistics' tail, and after them who
    /// killed whom, of `kills_from`'s kills.
    pub weapons_from: Option<(u32, Vec<Vec<WeaponCounts>>)>,
    /// From a tick on the world differs from the others' by this byte.
    pub salt_from: Option<(u32, u8)>,
    /// Extra bytes in every world (a bigger upload): valid bullet records,
    /// as pellets in flight make them (the sections grow, patch 98; the body
    /// stays under `world_frame::MAX_BODY`).
    pub ballast: usize,
    profile_items: Vec<usize>,
    /// By place, the grenades and traps of each place this game has bound
    /// (its options' places; a late joiner's from its install on): a
    /// world's game objects begin with them, the newest place first.
    held: Vec<Vec<Held>>,
    /// By place, its kits' items as its game cooked them: a player's state
    /// saves its current kit's.
    kits: Vec<[Vec<Item<'static>>; 3]>,
    /// By place and kit, its guns as a spawn loads them.
    loaded: Vec<[Vec<InHands>; 3]>,
    /// From a tick on the world's game objects have this many zero bytes
    /// more in front: objects no game of the match has.
    pub stray_objects_from: Option<(u32, usize)>,
    /// By place: the head of its player's state, for a place whose player
    /// block is in every world (alive, and what it has in store of each
    /// item of its profile).
    pub player_states: Vec<Option<PlayerState>>,
    /// By place: the end of its player's state (a body where the world
    /// has it, `motion::Tail`), at the world's time; with none the state
    /// ends at the head and an opaque inventory.
    pub player_tails: Vec<Option<motion::Tail>>,
    /// By place: a player's whole state as a real client wrote it (a
    /// recorded one, with its inventory), used as it is for a place whose
    /// head is in `player_states`.
    pub player_raw: Vec<Option<Vec<u8>>>,
    /// By time, what an engine beside the clients made of the last ticks.
    engine: BTreeMap<u32, EngineTick>,
    /// No world was loaded yet: the next is this game's first.
    first_world: bool,
    /// From a tick on the statistics have the tickets of the match's
    /// start: the 0.26g client's own defect, which a game has from a first
    /// world that is a Team Deathmatch in play until its next world
    /// (match.md section 21; `Decoded::first_load_loses_the_standing`).
    stale_tickets_from: Option<u32>,
    /// What the match is beyond its mode.
    kind: OptionsBeyond,
    /// The mission's rule as the last snapshot gave it, or as the match was made ready.
    mission: mission_rule::State,
    /// The values taken since that a mission's rule plays: time, lane.
    mission_values: Vec<(u32, Place, Value)>,
}

/// What a game's statistics keep of the batteries (`victory_item_event_manager`), as far as the
/// tests need it: as of `at`, a loaded world's or the match's start.
#[derive(Clone, Debug, Default)]
pub struct BatteryBook {
    at: u32,
    /// By battery, its `first_finder`. Nobody in a game that was just started; one that played a
    /// battery match before still has that match's, until it loads a world.
    pub finders: Vec<u8>,
    /// By place: batteries found, put in, and found and brought home alone.
    counts: Vec<[u16; 3]>,
}

impl BatteryBook {
    const EVENTS: [usize; 3] = [
        snapshot::event::VICTORY_ITEM_FOUND,
        snapshot::event::PUT_VICTORY_ITEM_IN_CONTAINER,
        snapshot::event::SOLO_DELIVERY,
    ];

    fn new(batteries: usize) -> Self {
        Self {
            finders: vec![VictoryItemStatus::NOBODY; batteries],
            ..Self::default()
        }
    }

    /// As the game counts a new battery found and put in by `place` (0x334AC0, 0x334D00): found
    /// only when it has no finder yet, brought home only by its finder.
    fn bring(&mut self, battery: usize, place: usize) {
        if self.counts.len() <= place {
            self.counts.resize(place + 1, [0; 3]);
        }
        let [found, put_in, alone] = &mut self.counts[place];
        let finder = &mut self.finders[battery];
        if *finder == VictoryItemStatus::NOBODY {
            *finder = place as u8;
            *found += 1;
        }
        *put_in += 1;
        *alone += u16::from(usize::from(*finder) == place);
    }

    fn load(&mut self, time: u32, statistics: &Statistics) {
        self.at = time;
        self.finders = statistics.victory_items.iter().map(|battery| battery.first_finder).collect();
        self.counts = statistics
            .players
            .iter()
            .map(|player| Self::EVENTS.map(|event| player.events[event][0]))
            .collect();
    }
}

impl Sim {
    pub fn new(players: usize, map_id: maps::MapId) -> Self {
        let map = maps::map_mode(map_id).expect("a map of the tests");
        let mut base = TimelimitRule::new(TimelimitParams::of(map, players as u8, Start::Countdown));
        base.on_match_ready(INITIAL_MS);
        let batteries = if map.mode.rules().has_batteries() { map.victory_items_count as usize } else { 0 };
        Self {
            battery_book: BatteryBook::new(batteries),
            brought: Vec::new(),
            players,
            snapshot_players: players,
            map_id,
            base,
            base_time: INITIAL_MS,
            events: Vec::new(),
            points_from: None,
            tdm_from: None,
            team_respawn_from: None,
            kills_from: None,
            weapons_from: None,
            kd_from: None,
            events_from: Vec::new(),
            salt_from: None,
            ballast: 0,
            profile_items: Vec::new(),
            held: Vec::new(),
            kits: Vec::new(),
            loaded: Vec::new(),
            stray_objects_from: None,
            player_states: vec![None; players],
            player_raw: Vec::new(),
            player_tails: vec![None; players],
            engine: BTreeMap::new(),
            first_world: true,
            stale_tickets_from: None,
            kind: OptionsBeyond::Plain,
            mission: mission_rule::State::EMPTY,
            mission_values: Vec::new(),
        }
    }

    /// The places this game has bound: its options' places.
    pub fn bound(&self) -> usize {
        self.held.len()
    }

    /// A team's tickets at the start (`tickets_count`).
    fn tickets_count(&self) -> u16 {
        maps::map_mode(self.map_id).map_or(0, |map| map.tickets_count as u16)
    }

    fn game_mode(&self) -> RuleMode {
        maps::map_mode(self.map_id).map_or(RuleMode::Batteries, |map| map.mode.rules())
    }

    fn batteries(&self) -> usize {
        if self.game_mode().has_batteries() {
            maps::map_mode(self.map_id).map_or(0, |map| map.victory_items_count as usize)
        } else {
            0
        }
    }

    /// The timelimit rule as it stands at `time`.
    pub fn rule_at(&self, time: u32) -> TimelimitRule {
        self.played(time, |_, _| {}).0
    }

    /// The game finds that the fire of the player at `by` took `pain` pools off the man at `victim`, who is on his side
    /// (exe patch 621).
    pub fn hurts_own(&mut self, victim: u8, by: u8, pain: f32) {
        let OptionsBeyond::Mission(tables) = &self.kind else { panic!("a mission's game") };
        let at = |place| Place::new(place).expect("a place");
        self.mission.hurt_own(tables, at(victim), at(by), pain, false);
    }

    /// The mission's rule as it stands at `time`.
    pub fn mission_at(&self, time: u32) -> mission_rule::State {
        self.played(time, |_, _| {}).1
    }

    /// The mission's commands that the game has played by `time`, with the tick of each.
    pub fn commands_until(&self, time: u32) -> Vec<(u32, mission_rule::Command)> {
        let mut commands = Vec::new();
        self.played(time, |at, command| commands.push((at, command)));
        commands
    }

    /// The clip that the body at `place` plays of a motion at `time`.
    pub fn motion_at(&self, time: u32, place: mission_rule::Place) -> Option<mission_rule::Playing> {
        let OptionsBeyond::Mission(tables) = &self.kind else {
            return None;
        };
        self.mission_at(time).motion(tables, place, time, 0)
    }

    /// The timelimit rule, which knows who is in the match, and the mission's rule, which says what body comes into it. In a
    /// tick the game plays the entries and leaves before the values.
    fn played(&self, time: u32, mut done: impl FnMut(u32, mission_rule::Command)) -> (TimelimitRule, mission_rule::State) {
        let since = |at: u32| at > self.base_time && at <= time;
        let mut rule = self.base;
        let mut mission = self.mission;
        let mut play = |mission: &mut mission_rule::State, at, lane, value| {
            if let OptionsBeyond::Mission(tables) = &self.kind {
                if let mission_rule::Stepped::Done(command) = mission.step(tables, at, lane, value) {
                    done(at, command);
                }
            }
        };
        let mut events: Vec<_> = self
            .events
            .iter()
            .filter(|(at, _, _)| since(*at))
            .copied()
            .collect();
        // As the game takes a tick's roster changes: by place, an entry
        // before a leave (0x2D2180).
        events.sort_by_key(|&(at, player, entered)| (at, player, !entered));
        let mut values: Vec<_> = self.mission_values.iter().filter(|(at, ..)| since(*at)).collect();
        values.sort_by_key(|(at, lane, _)| (*at, lane.get()));
        let mut values = values.into_iter().peekable();
        for (at, player, entered) in events {
            while let Some(&(of, lane, value)) = values.next_if(|(of, ..)| *of < at) {
                play(&mut mission, of, lane, value);
            }
            rule.tick(at);
            if entered {
                if self.lets_in(&rule, &mut mission, player) {
                    rule.on_player_entered(player, at);
                }
            } else {
                rule.on_player_left(player, at);
            }
        }
        rule.tick(time);
        for &(of, lane, value) in values {
            play(&mut mission, of, lane, value);
        }
        (rule, mission)
    }

    /// Whether the place comes into the match when it is let in. In a mission's a body comes for a whole life that waits for
    /// it and for no other (exe patch 600), and the life is begun then.
    fn lets_in(&self, rule: &TimelimitRule, mission: &mut mission_rule::State, player: u8) -> bool {
        let (OptionsBeyond::Mission(tables), Some(place)) = (&self.kind, Place::new(player)) else {
            return true;
        };
        let is_in = rule.mask >> player & 1 == 1;
        let comes = !is_in && mission.entry(place, tables) != Entry::Nobody;
        if comes {
            mission.entered(place);
        }
        comes
    }

    /// The gun in this weapon slot of a place's kit, with the rounds of a spawn: nobody fires in these worlds.
    fn loaded_gun(&self, place: usize, kit: u8, slot: u8) -> InHands {
        let guns = self.loaded.get(place).and_then(|kits| kits.get(usize::from(kit)));
        let gun = guns.and_then(|guns| guns.iter().find(|gun| gun.slot == slot));
        gun.copied().unwrap_or(InHands { slot, magazine: 0, spare: 0 })
    }

    /// The world of the tick `time` has the players and the mission's rule as this engine made them, whatever else a test
    /// says of them. An upload or a hash asks for no world older than [`EXACT_RING_MS`].
    pub fn shows(&mut self, time: u32, tick: EngineTick) {
        self.engine.insert(time, tick);
        self.engine = self.engine.split_off(&time.saturating_sub(EXACT_RING_MS));
    }

    /// The entries taken since the last snapshot: time, player.
    pub fn entries(&self) -> impl Iterator<Item = (u32, u8)> {
        let entries = self.events.iter().filter(|(_, _, entered)| *entered);
        entries.map(|&(at, player, _)| (at, player))
    }

    /// No simulation at all, for a client that has none ([`Client::idle`]):
    /// never asked for a world.
    fn none() -> Self {
        let map = maps::playable_in(maps::GameMode::Batteries)
            .next()
            .expect("the game has battery maps");
        Self::new(1, map.id)
    }

    /// The time rule's times are the options': the game builds its rule from the static info
    /// (its countdown 0 s in a match that plays at once, exe patch 310).
    fn take_start(&mut self, start: Start) {
        let map = maps::map_mode(self.map_id).expect("a map of the tests");
        let TimelimitParams { roster, fraction, .. } = self.base.params;
        self.base.params = TimelimitParams { fraction, ..TimelimitParams::of(map, roster, start) };
    }

    /// The share of its places that the match waits for: its map's, unless a test's map has another
    /// than the game data's.
    pub fn waits_for(&self) -> f32 {
        self.base.params.fraction
    }

    pub fn wait_for(&mut self, share: f32) {
        self.base.params.fraction = share;
    }

    /// The rule is as `rule` from now on, whatever came before (a test's
    /// shortcut past the countdown).
    pub fn force_rule(&mut self, rule: TimelimitRule) {
        self.base = rule;
        self.base_time = u32::MAX;
    }

    /// From tick `from` on: `kills` of player 0, all of player 1, with one gun, as a game
    /// that counts per weapon tells them (`weapons_from`).
    pub fn feed_from(&mut self, from: u32, kills: u16) {
        let dict_id = Dictionary::shared().items[0].dict_id;
        let killer = WeaponCounts { dict_id, kills, ..WeaponCounts::default() };
        let victim = WeaponCounts { deaths: kills, ..WeaponCounts::default() };
        self.kills_from = Some((from, kills));
        self.weapons_from = Some((from, vec![vec![killer], vec![victim]]));
    }

    /// The world's body at `time`.
    pub fn world(&self, time: u32) -> Vec<u8> {
        let since = |from: u32| from <= time;
        let rule = self.rule_at(time);
        let engine = self.engine.get(&time);
        let mut players = vec![PlayerStatistics::default(); self.snapshot_players];
        let mut kills_deaths = vec![KillsDeaths::default(); self.snapshot_players];
        if let Some((_, kills)) = self.kills_from.filter(|(from, _)| since(*from)) {
            players[0].events[snapshot::event::KILL][0] = kills;
            kills_deaths[0].kills = kills;
            if let Some(victim) = players.get_mut(1) {
                victim.events[snapshot::event::DEATH][0] = kills;
                kills_deaths[1].deaths = kills;
            } else {
                players[0].events[snapshot::event::DEATH][0] = kills;
                kills_deaths[0].deaths = kills;
            }
        }
        if let Some((_, records)) = self.kd_from.as_ref().filter(|(from, _)| since(*from)) {
            for ((kd, player), record) in kills_deaths.iter_mut().zip(&mut players).zip(records) {
                *kd = *record;
                player.events[snapshot::event::KILL][0] = record.kills;
                player.events[snapshot::event::DEATH][0] = record.deaths;
            }
        }
        let mut book = self.battery_book.clone();
        for &(at, battery, place) in &self.brought {
            if at > book.at && since(at) {
                book.bring(battery, place);
            }
        }
        for (player, counts) in players.iter_mut().zip(&book.counts) {
            for (event, count) in BatteryBook::EVENTS.into_iter().zip(counts) {
                player.events[event][0] = *count;
            }
        }
        for &(_, place, event, count) in self.events_from.iter().filter(|set| since(set.0)) {
            players[place].events[event][0] = count;
        }
        let tdm = (self.game_mode() == RuleMode::TeamDeathmatch).then(|| {
            self.tdm_from.filter(|(from, _)| since(*from)).map_or(
                Tdm {
                    tickets: [100, 100],
                    alive_players_mask: rule.mask,
                    active_players_mask: rule.mask,
                },
                |(_, tdm)| tdm,
            )
        });
        let points = match tdm {
            // The client's defect: the rule has the tickets, the
            // statistics the ones of the start.
            Some(_) if self.stale_tickets_from.is_some_and(since) => [self.tickets_count(); 2],
            Some(tdm) => tdm.tickets,
            None => self
                .points_from
                .filter(|(from, _)| since(*from))
                .map_or([0, 0], |(_, points)| points),
        };
        let weapons = self
            .weapons_from
            .as_ref()
            .filter(|(from, _)| since(*from))
            .map(|(_, weapons)| weapons.clone());
        let deaths = weapons.as_ref().map(|_| {
            let mut table = death_block::Table::NONE;
            let kills = self.kills_from.filter(|(from, _)| since(*from)).map_or(0, |(_, kills)| kills);
            let [killer, victim] = [0, 1].map(srp_validate::Place::new);
            for _ in 0..kills {
                table.count(victim.expect("a place"), Death { killer, ..Death::default() });
            }
            table.places()[..self.snapshot_players].to_vec()
        });
        let statistics = Statistics {
            players,
            victory_items: book
                .finders
                .iter()
                .map(|&first_finder| VictoryItemStatus { first_finder, ..VictoryItemStatus::default() })
                .collect(),
            tail: StatisticsTail {
                team_points: if tdm.is_some() && rule.state != state::IN_PROCESS {
                    // The rule writes them on its first event.
                    [0, 0]
                } else {
                    points
                },
                team_victory_items: [0, 0],
                winner_team: 2,
                active_players_mask: rule.mask,
            },
            weapons,
            deaths,
            departed: None,
        }
        .encode();
        // Modes 2 and 3: each team's points are batteries in its container
        // (team 0's is container 0 here); the others lie about.
        let gather = self.game_mode().has_batteries().then(|| {
            let batteries = self.batteries();
            let home = [usize::from(points[0]), usize::from(points[1])];
            let mut containers = vec![Container::default(); 2];
            let state = (0..batteries)
                .map(|battery| {
                    let container = if battery < home[0] {
                        0
                    } else if battery < home[0] + home[1] {
                        1
                    } else {
                        return Battery::Free {
                            spotted_mask: 0,
                            position: [battery as f32, 0.0, 0.0],
                        };
                    };
                    containers[container].items.push(battery as u8);
                    Battery::InContainer(container as u8)
                })
                .collect();
            Gather {
                seed: 1,
                team_points: [points[0] as u8, points[1] as u8],
                batteries: state,
                containers,
                timed: (self.game_mode() == RuleMode::TimedBatteries).then(|| Timed {
                    available: batteries as u32,
                    started: rule.state == state::IN_PROCESS,
                    ..Timed::default()
                }),
            }
        });
        // Mode 5: the points are Research's shown ones, whole; three units
        // of nobody's; its end 3 s after the points that reach the goal.
        let research = (self.game_mode() == RuleMode::Research).then(|| {
            let goal = maps::map_mode(self.map_id).map_or(0, |map| map.resources_count);
            let end = self
                .points_from
                .filter(|(from, points)| {
                    since(*from) && points.iter().any(|&team| u32::from(team) >= goal)
                })
                .map(|(from, _)| from + END_DELAY_MS);
            Research {
                points: points.map(|team| u32::from(team) * RESEARCH_POINT),
                scores: points,
                end,
                entered: rule.mask,
                units: vec![ResearchUnit::default(); 3],
            }
        });
        // Mode 13: Artifact Hunt's rule from the match's start, nothing
        // played (its scores 0, as `points` must be then).
        let hunt = maps::map_mode(self.map_id)
            .and_then(|map| map.artefact_hunt)
            .map(|params| {
                let idle = artefact_hunt_rule::Rule::new(1);
                match rule.match_started_at() {
                    Some(start) => {
                        let now = artefact_hunt_rule::Time::from_ms(start);
                        idle.step(params, artefact_hunt_rule::Event::Start { now }).0
                    }
                    None => idle,
                }
            });
        // A free-for-all (mode 8) has no rule of its own: none of `gather`,
        // `tdm` and `research` is written; exe patch 142's spawn history
        // (nobody spawned) follows the respawn rule, then the kd stats
        // (`kills_from`).
        let rules = Rules {
            timelimit: Timelimit {
                start: rule.start,
                current: time,
                players_mask: rule.mask,
                state: rule.state,
            },
            // As many respawn points as the map has.
            respawn: Some(Respawn {
                times: Vec::new(),
                seed: 2,
                points: vec![
                    [0, 0];
                    maps::map_mode(self.map_id).map_or(0, |map| map.respawn_points)
                ],
            }),
            gather,
            tdm,
            own: match self.kind {
                OptionsBeyond::Mission(_) => SrpState::Mission(engine.map_or_else(|| self.mission_at(time), |tick| tick.mission), Default::default()),
                OptionsBeyond::Plain | OptionsBeyond::Range => SrpState::None,
            },
            research,
            freeze_tag: None,
            free_for_all: (self.game_mode() == RuleMode::FreeForAll)
                .then_some(srp_validate::world::SpawnHistory::EMPTY),
            artefact_hunt: hunt.as_ref().map(snapshot::ArtefactHunt::of),
            // Catch the Battery's rule is not written by the scripted clients.
            catch_the_battery: None,
            arms_race: None,
            kills_deaths,
            team_respawn: self
                .team_respawn_from
                .filter(|(from, _)| since(*from))
                .map_or([true, true], |(_, teams)| teams),
        }
        .to_bytes();
        // Keep the large-world transport tests large with valid current
        // records: fixed-size bullets, not bytes in the empty physics
        // section. The salt changes a free header field. Place 0 shoots
        // them once it has entered (an initial world has none).
        let bullet_count = if rule.mask & 1 != 0 {
            self.ballast.div_ceil(69)
        } else {
            0
        };
        let mut bullets = vec![0; 16];
        bullets[12..16].copy_from_slice(&(bullet_count as u32).to_le_bytes());
        for number in 0..bullet_count {
            let mut record = [0u8; 69];
            record[..4].copy_from_slice(&(number as u32).to_le_bytes());
            record[65] = 7; // place 0, weapon slot 7, finite zero floats
            bullets.extend(record);
        }
        if let Some((_, salt)) = self.salt_from.filter(|(from, _)| since(*from)) {
            bullets[0] = salt;
        }
        let stray = self
            .stray_objects_from
            .filter(|(from, _)| since(*from))
            .map_or(0, |(_, bytes)| bytes);
        let mut objects = vec![0; stray];
        let map = maps::map_mode(self.map_id).map_or(&maps::NO_WORLD_OBJECTS, |map| map.world_objects);
        let own_traps = std::iter::repeat_n(Held::Trap, self.kind.world().own_traps());
        objects.extend(maps::untouched_objects(
            self.held.iter().rev().flatten().copied().chain(own_traps),
            map,
        ));
        let of_the_engine = engine.map(|tick| tick.players.iter().cloned().map(|player| (Some(player.head), Some(player.tail))).unzip());
        let (mut states, tails) = of_the_engine.unwrap_or_else(|| (self.player_states.clone(), self.player_tails.clone()));
        if bullet_count != 0 && states.first().is_some_and(Option::is_none) {
            states[0] = Some(PlayerState {
                current_index: 0,
                target_index: 0,
                pickup: weapon_pickup::Record::EMPTY,
                items: vec![0; self.profile_items.first().copied().unwrap_or(0)],
                alive: false,
                has_to_die: false,
                look_pitch: 0.0,
                rotation_y: 0.0,
                actions_mask: 0,
                effects: 0,
            });
        }
        let mut effects = vec![0; 12];
        effects.extend([0, 0, 0x80, 0x3f, 0, 0, 0, 0]);
        // The player blocks: a state, and an animation state after it, of
        // each place that has entered (a game's world has no other: its
        // initial one none).
        let mut mask = 0u32;
        let mut blocks = Vec::new();
        for (place, head) in states.iter().enumerate() {
            let entered = rule.mask & 1u32.checked_shl(place as u32).unwrap_or(0) != 0;
            if let Some(head) = head.as_ref().filter(|_| entered) {
                mask |= 1 << place;
                // The smallest tree a client decodes (`world_frame::
                // animation_validate`): no node, so its 11 header bits, at
                // least one time (the duration the native always pops), and
                // the first matrix's 12 floats.
                let animation =
                    players::animation_bytes(&[false; 11], &[time, time + 7], &[0.5; 12]);
                // A recorded client's whole state, as it wrote it (`player_raw`);
                // else one made from the head and the tail.
                let state = match self.player_raw.get(place).and_then(Option::as_ref) {
                    Some(raw) => raw.clone(),
                    None => {
                        // The gun in its hands: its kit's first, as a game has it
                        // from the spawn on.
                        let kits = self.kits.get(place);
                        let items = kits.and_then(|kits| kits.get(usize::from(head.current_index)));
                        let held = kits.and_then(|[a, b, c]| {
                            [WeaponSlot::First, WeaponSlot::Second].into_iter().find_map(|weapon| {
                                let id = own_gun_id(&[&a[..], &b[..], &c[..]], place as u8, head.current_index, weapon)?;
                                Some((weapon.slot(), id))
                            })
                        });
                        let mut inventory = valid_empty_inventory(held);
                        if let Some(items) = items {
                            inventory.extend(players::untouched_items(
                                place as u8,
                                head.current_index,
                                items,
                                held.map(|(slot, _)| match engine.and_then(|tick| tick.players.get(place)) {
                                    Some(&EnginePlayer { magazine, spare, .. }) => InHands { slot, magazine, spare },
                                    None => self.loaded_gun(place, head.current_index, slot),
                                }),
                                head.alive,
                            ));
                        }
                        // A state is whole: with no tail of its own, a player who
                        // stands where it entered.
                        let tail = tails.get(place).and_then(Option::as_ref).cloned().unwrap_or(
                            motion::Tail {
                                time_ms: time,
                                speed: 0.0,
                                health: 1.0,
                                inserted_time_ms: 0,
                                physics_position: head.alive.then_some([0.0; 3]),
                                crouching: false,
                                sprinting: false,
                                recent_hits: Vec::new(),
                                leg_damage_ends: [None; 2],
                                leg_last_hits: [0; 2],
                            },
                        );
                        motion::state_bytes(
                            head,
                            &inventory,
                            &motion::Tail {
                                time_ms: time,
                                ..tail
                            },
                        )
                    }
                };
                blocks.extend(players::block_bytes(&state, Some(&animation)));
            }
        }
        Sections {
            active_clients_mask: mask,
            players: &blocks,
            bullets: &bullets,
            statistics: &statistics,
            objects: &objects,
            physics: &[],
            rules: &rules,
            effects: &effects,
        }
        .to_body()
        .expect("a small world")
    }

    /// A snapshot was loaded: the world is the uploader's again. But for
    /// the statistics of a game whose first world is a Team Deathmatch in
    /// play, as in the 0.26g client: the timelimit rule's "match started"
    /// event of that load has the tdm rule write the tickets of the start
    /// there.
    fn load(&mut self, time: u32, body: &[u8]) {
        self.salt_from = None;
        self.events.retain(|(at, _, _)| *at > time);
        self.mission_values.retain(|(at, _, _)| *at > time);
        let decoded = snapshot::decode_as(
            time,
            body,
            self.snapshot_players,
            self.game_mode(),
            self.batteries(),
            self.kind.world(),
            snapshot::BatteryRecords::Patch92,
        );
        let first = std::mem::replace(&mut self.first_world, false);
        let in_play = decoded
            .as_ref()
            .and_then(|decoded| decoded.rules.as_ref())
            .is_some_and(|rules| rules.timelimit.state == state::IN_PROCESS);
        self.stale_tickets_from =
            (first && in_play && self.game_mode() == RuleMode::TeamDeathmatch).then_some(time);
        if let Some(statistics) = decoded.as_ref().and_then(|decoded| decoded.statistics.as_ref()) {
            self.battery_book.load(time, statistics);
        }
        if let Some(read) = decoded.and_then(|decoded| decoded.rules) {
            self.base.state = read.timelimit.state;
            self.base.start = read.timelimit.start;
            self.base.mask = read.timelimit.players_mask;
            self.base_time = time;
            self.mission = read.own.mission().unwrap_or(mission_rule::State::EMPTY);
        }
    }
}

/// A profile's kits as its game cooks them (an item of no object: none).
fn kits_of(profile: &MatchProfile) -> [Vec<Item<'static>>; 3] {
    let kit = |kit| profile.inventory(kit, Dictionary::shared()).unwrap_or_default();
    [kit(0), kit(1), kit(2)]
}

/// A profile's guns by kit, each loaded from its ammunition as at a spawn. The game loads what fits of what its owner has.
fn loaded_of(profile: &MatchProfile) -> [Vec<InHands>; 3] {
    let in_slot = |kit: &MatchKit, slot: u8| kit.slots.get(usize::from(slot)).copied().flatten();
    let loaded = |kit: &MatchKit, slot: u8| {
        let (gun, _) = in_slot(kit, slot)?;
        let capacity = weapon(profile.items.get(usize::from(gun))?.dict_id)?.magazine_capacity;
        let carried = in_slot(kit, slot + 1).map_or(0, |(_, rounds)| rounds);
        let magazine = u32::from(carried).min(capacity) as u8;
        Some(InHands { slot, magazine, spare: carried - u16::from(magazine) })
    };
    std::array::from_fn(|kit| {
        let slots = [WeaponSlot::First, WeaponSlot::Second].into_iter().map(WeaponSlot::slot);
        profile.kits.get(kit).map_or_else(Vec::new, |kit| slots.filter_map(|slot| loaded(kit, slot)).collect())
    })
}

/// Native state through its inventory header, before the items and the
/// motion tail: `held` the weapon slot and the registry id of the gun in the
/// player's hands (its kit's first), none for a kit with no gun.
fn valid_empty_inventory(held: Option<(u8, u8)>) -> Vec<u8> {
    let mut bytes = vec![0; 4]; // no hit effects
    let id = held.map_or(0xff, |(_, id)| id);
    bytes.extend([id, id]); // the current and the next active object
    // The stamina: a full bar (`m_value` 100), the rest zero (no spending, the flag clear, no modifiers).
    bytes.extend(100.0f32.to_le_bytes());
    bytes.extend([0; 25]);
    bytes.extend([0; 5]); // weight and inventory bool
    // No carried item, no artefacts, the active slot the held gun's, no
    // grenade selected (23, as the inventory's constructor 0x2FC53D: a
    // grenade slot must hold a grenade set).
    bytes.extend([0xff, 0, held.map_or(0, |(slot, _)| slot), 23]);
    bytes
}

/// Says of a datagram from the server whether it is lost on the way.
pub type Lose = Box<dyn FnMut(&[u8]) -> bool + Send>;

struct Unacked {
    body: Vec<u8>,
    seqs: Vec<u8>,
    sent_ms: u64,
}

struct Assembly {
    id: u8,
    count: Option<u8>,
    parts: BTreeMap<u8, Vec<u8>>,
}

/// Test-client behavior at the new application receipt boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WorldReceiptMode {
    #[default]
    Legacy,
    Accept,
    RejectNext,
    RejectAll,
    /// Refuses the next two handshake messages (0xE4).
    RejectOptionsTwice,
    /// Cannot read the next world (its reader outside its buffer): refuses
    /// it without its generation (`Outcome::Unreadable`).
    UnreadableNext,
    RejectOptionsNext,
    RejectPortsNext,
}

pub struct Client {
    pub world_receipts: WorldReceiptMode,
    pub worlds_rejected: usize,
    /// Refusals that name no generation so far (handshake messages, worlds
    /// it could not read): the number such a refusal carries.
    pub numbered_refusals: u8,
    /// Each receipt goes twice, as a copy the transport resent when its ack
    /// was lost (0xE0 is plain: the server gets both).
    pub receipt_copies: bool,
    pub session: u32,
    pub model: ClientModel,
    pub sim: Sim,
    /// The initial world's time it uploads when it is ready.
    pub initial_ms: u32,
    /// The initial world it uploads instead of its simulation's: a recorded game's.
    pub initial_world: Option<Vec<u8>>,
    // The transport's client side.
    next_seq: u8,
    /// Whether it has sent anything: nothing goes before the connect.
    /// (Not `next_seq != 0`: the seq wraps every 256 datagrams.)
    sent_any: bool,
    received: Window,
    unique_in: Window,
    assemblies: BTreeMap<u8, Assembly>,
    /// Message bodies waiting to go, each alone in its datagram; whether it
    /// is resent until acked.
    queue: VecDeque<(Vec<u8>, bool)>,
    unacked: Vec<Unacked>,
    last_sent_ms: Option<u64>,
    ack_due: bool,
    now_ms: u64,
    /// Every message taken, in order.
    pub taken: Vec<ServerMessage>,
    pub skipped: Vec<(u8, Skip)>,
    /// What a correct server never causes.
    pub faults: Vec<String>,
    pub executable_replies: Vec<srp_validate::executable::Reply>,
    /// The resource checks' requests it was sent (`srp_validate::checks`).
    pub check_requests: Vec<Vec<u8>>,
    /// Leaves the game drops (tick, player): sent before it played the
    /// player's entry (`leave_match` 0x2D18A0 reads the entered mask of the
    /// newest tick it played at or before the leave's, 0x2D1B4B..0x2D1B9D).
    /// The simulation takes them all the same. A leave sent within the
    /// roster's lead of the entry can be one; a stand-in's is held until
    /// every game played the entry (`game/start.rs`).
    pub dropped_leaves: Vec<(u32, u8)>,
    /// Entries the game drops (tick, player): sent before it played the
    /// player's last leave (`enter_match` 0x2D1470 reads the same mask,
    /// 0x2D183A..0x2D186E). The simulation does not have them.
    pub dropped_entries: Vec<(u32, u8)>,
    /// Its clock when its world was last taken from it (0xE5): what it has
    /// played until it loads another.
    played_to: u32,
    /// The scripted resource loader can be held pending while transport ACKs
    /// and normal simulation continue, independently of resource readiness.
    pub auto_prepare: bool,
    pub prepares: Vec<Prepare>,
    /// Every prepare received, resends too.
    pub prepares_received: u32,
    /// The server disconnected it (FA or FD).
    pub disconnected: bool,
    last_words: Option<Vec<u8>>,
    /// It was told it left (0xEA with its own index): the match is closed.
    pub told_to_leave: bool,
    /// The match is closed on it (told to, or it left): no more reports.
    pub closed: bool,
    pub upload_requests: u32,
    pub uploads: u32,
    pub datagrams_received: u32,
    // Behaviour switches for the tests.
    /// Sends nothing at all (a dead client).
    pub silent: bool,
    /// Sends no hash reports.
    pub no_hashes: bool,
    /// Its world stands still since this time of its clock, with the link
    /// up and the clock running: a game whose simulation has stopped (its
    /// window is not active, `engine_world::logic_tick` 0x1A0E1; or it has
    /// died and is not closed yet). Its event-horizon world stays the one
    /// of then: nothing new to hash, and an upload is of that old tick.
    pub frozen_at: Option<u32>,
    /// It has a simulation ([`Sim`]). Without one ([`Client::idle`]) it
    /// takes the time and the world and answers the pings, and has nothing
    /// to hash or upload.
    pub simulates: bool,
    /// Asked for its world, it uploads the tick it last hashed, not its
    /// horizon tick of that moment. With the stock 100 ms interval the two
    /// are the same about every second time; this is that case every time.
    pub uploads_hashed_tick: bool,
    /// Does not answer 0xF6 (as if its pool guard skipped every request).
    pub no_uploads: bool,
    /// Patch 211: its 0xD8 says it answers 0xF6 for a tick, which it does
    /// with its world of that tick while the tick is among the last
    /// [`EXACT_RING_MS`] of the worlds it simulated (hashed), else with its
    /// horizon's.
    pub exact_worlds: bool,
    /// Its uploads (not the worlds it hashes) have this many stray bytes
    /// in front of their game objects ([`Sim::stray_objects_from`]): a
    /// forged or broken game whose worlds the check refuses.
    pub forged_uploads: Option<usize>,
    /// Its datagrams ack nothing (as a game's acks that name only its
    /// newest few seqs miss most of a burst).
    pub mute_acks: bool,
    /// Does not answer 0xE5 (as if the answer were lost).
    pub mute_time_replies: bool,
    /// Acks as the real game was seen to (live, 2026-10-13): a pure ack
    /// only after 100 ms without a send (0x3FC1B1), and every datagram
    /// names the 13 server seqs before the newest, not 34. The default
    /// here acks at once and deep, which a game does only while it sends
    /// its inputs.
    pub slow_acks: bool,
    /// Its datagrams ack only the newest this many server seqs (the game
    /// acks the newest 6 between its datagram and the server's last ack).
    pub ack_depth: Option<u32>,
    /// Datagrams from the server for which this is true are lost.
    pub lose: Option<Lose>,
    /// `-hash_check_interval_in_ms`: 50 with the full client patch (the
    /// default here), 100 in a stock client.
    pub hash_interval_ms: u32,
    /// When it last passed the hash gate, on its own clock's 50 ms grid
    /// (the client's +0x1F1C50): 0 after every 0xE5, so the first pass
    /// after one fires, and with 100 ms that pass sets its phase.
    pub hash_last_sent: u32,
    last_hashed: u32,
    next_keep_alive_ms: u64,
}

impl Client {
    pub fn new(session: u32, patched: bool, players: usize, map_id: maps::MapId) -> Self {
        Self {
            session,
            model: ClientModel::new(patched),
            sim: Sim::new(players, map_id),
            initial_ms: INITIAL_MS,
            initial_world: None,
            next_seq: 0,
            sent_any: false,
            received: Window::default(),
            unique_in: Window::default(),
            assemblies: BTreeMap::new(),
            queue: VecDeque::new(),
            unacked: Vec::new(),
            last_sent_ms: None,
            ack_due: false,
            now_ms: 0,
            taken: Vec::new(),
            world_receipts: WorldReceiptMode::Legacy,
            worlds_rejected: 0,
            numbered_refusals: 0,
            receipt_copies: false,
            skipped: Vec::new(),
            faults: Vec::new(),
            executable_replies: Vec::new(),
            check_requests: Vec::new(),
            dropped_leaves: Vec::new(),
            dropped_entries: Vec::new(),
            played_to: 0,
            auto_prepare: true,
            prepares: Vec::new(),
            prepares_received: 0,
            disconnected: false,
            last_words: None,
            told_to_leave: false,
            closed: false,
            upload_requests: 0,
            uploads: 0,
            datagrams_received: 0,
            silent: false,
            no_hashes: false,
            frozen_at: None,
            simulates: true,
            uploads_hashed_tick: false,
            no_uploads: false,
            exact_worlds: false,
            forged_uploads: None,
            mute_acks: false,
            mute_time_replies: false,
            slow_acks: false,
            ack_depth: None,
            lose: None,
            hash_interval_ms: 50,
            hash_last_sent: 0,
            last_hashed: 0,
            next_keep_alive_ms: 0,
        }
    }

    /// A client that cannot simulate the game (the test bot): a stock
    /// (unpatched) client as far as the wire goes, with no world of its
    /// own. It connects, loads, takes the time and the world, acks, answers
    /// the pings and sends its keep-alives; it sends no hash report (it
    /// would have to make one up) and no world.
    pub fn idle(session: u32) -> Self {
        Self {
            sim: Sim::none(),
            simulates: false,
            no_hashes: true,
            ..Self::new(session, false, 1, Sim::none().map_id)
        }
    }

    /// The test bot of a game that speaks the late join (patch revision 5
    /// on): `idle`, with the capability in its 0xD8 and worlds of twenty
    /// places, so a match of the growing queue takes it.
    pub fn idle_growing(session: u32) -> Self {
        let mut client = Self::idle(session);
        client.model.growing_roster = true;
        client.sim.snapshot_players = 20;
        client
    }

    pub fn growing(session: u32, players: usize, map_id: maps::MapId) -> Self {
        let mut client = Self::new(session, true, players, map_id);
        client.model.growing_roster = true;
        client.sim.snapshot_players = 20;
        client
    }

    pub fn prepared(&mut self, prepare: &Prepare, status: Status) {
        if status == Status::Installed {
            let options = self.model.options.as_mut().expect("static info first");
            assert_eq!(options.match_id, prepare.proposal.match_id);
            let place = usize::from(prepare.proposal.place);
            if place == options.players.len() {
                options.players.push(prepare.profile.clone());
                self.sim.profile_items.push(prepare.profile.items.len());
                self.sim.held.push(prepare.profile.held().collect());
                self.sim.kits.push(kits_of(&prepare.profile));
                self.sim.loaded.push(loaded_of(&prepare.profile));
                self.sim.players = options.players.len();
                self.sim.player_states.resize(self.sim.players, None);
                self.sim.player_tails.resize(self.sim.players, None);
            } else {
                assert_eq!(options.players.get(place), Some(&prepare.profile));
            }
        }
        let bytes = Prepared {
            proposal: prepare.proposal,
            status,
        }
        .encode()
        .unwrap();
        self.send(id::LEAVE, &bytes, true);
    }

    pub fn clock(&self) -> u32 {
        self.model.clock.unwrap_or(0)
    }

    /// Whether `player` was in its match after the newest tick it has
    /// played up to `at` (the entered mask): a world that stands still
    /// (`frozen_at`), or was taken from it (0xE5), plays nothing.
    fn was_in(&self, player: u8, at: u32) -> bool {
        let clock = if self.model.world_loaded { self.clock() } else { self.played_to };
        let played = at.min(clock).min(self.frozen_at.unwrap_or(u32::MAX));
        let mask = self.sim.rule_at(played).mask;
        mask & 1u32.checked_shl(u32::from(player)).unwrap_or(0) != 0
    }

    /// The time of its event-horizon world, if it has one it may upload or
    /// hash: none loaded from a snapshot, none younger than the horizon.
    /// The time of the tick `tick` (its byte) among the worlds it simulated
    /// in the last [`EXACT_RING_MS`] since its last resync: what patch 211
    /// holds of the worlds it hashed.
    fn held_tick(&self, tick: u8) -> Option<u32> {
        let resync = self.model.last_resync?;
        let newest = self.clock() / TICK_MS * TICK_MS;
        (0..EXACT_RING_MS / TICK_MS)
            .filter_map(|back| newest.checked_sub(back * TICK_MS))
            .find(|time| *time > resync && WireTime::tick(*time).tick == tick)
    }

    pub fn horizon(&self) -> Option<u32> {
        let resync = self.model.last_resync?;
        let time = self.clock().checked_sub(HORIZON_MS)? / TICK_MS * TICK_MS;
        let time = self
            .frozen_at
            .map_or(time, |at| time.min(at / TICK_MS * TICK_MS));
        (time > resync).then_some(time)
    }

    // ------------------------------------------------------------ sending

    pub fn send(&mut self, id: u8, payload: &[u8], reliable: bool) {
        let mut body = vec![id];
        body.extend_from_slice(payload);
        self.queue.push_back((body, reliable));
    }

    /// Its mission panel says `line`, its line of that number.
    pub fn say_on_panel(&mut self, number: u16, line: &str) {
        let said = Line::new(line).and_then(|line| Said::new(number, line)).expect("a line a panel can say");
        let match_id = self.model.options.as_ref().expect("the static info").match_id;
        let (report, len) = Report::Panel(said).part(match_id, 0).expect("one part");
        self.send(id::LEAVE, &report[..len], true);
    }

    /// A load receipt (0xE0), reliable; twice with `receipt_copies`.
    fn send_receipt(&mut self, receipt: &[u8]) {
        for _ in 0..if self.receipt_copies { 2 } else { 1 } {
            self.send(id::LEAVE, receipt, true);
        }
    }

    /// 0xD8: the first message.
    pub fn connect(&mut self) {
        let mut payload = self.session.to_le_bytes().to_vec();
        let dialect = if self.world_receipts != WorldReceiptMode::Legacy {
            srp_validate::recovery::CONNECT_CAPABILITY
        } else if self.model.growing_roster {
            CONNECT_CAPABILITY
        } else {
            0
        };
        // Patch 211's bit goes with the dialect's byte only, as the exe's.
        payload.push(if self.exact_worlds && dialect != 0 {
            dialect | srp_validate::messages::EXACT_WORLDS
        } else {
            dialect
        });
        self.send(id::CONNECT, &payload, true);
    }

    /// The level is loaded: a patched client uploads its initial world,
    /// then every client sends 0xDA.
    pub fn ready(&mut self) {
        if self.model.patched {
            let body = self.initial_world.take().unwrap_or_else(|| self.sim.world(self.initial_ms));
            self.upload(self.initial_ms, &body);
        }
        assert!(self.model.send_ready(), "ready without static info");
        self.send(id::READY, &[], true);
    }

    /// Its world as 0xE0 chunks.
    pub fn upload(&mut self, item_time: u32, body: &[u8]) {
        self.uploads += 1;
        for chunk in upload::split(item_time, body).expect("a world that fits") {
            self.send(id::LEAVE, &chunk, true);
        }
    }

    /// An input at its own clock's tick (or `ahead_ms` from it).
    pub fn input(&mut self, ahead_ms: i32, actions: u32) -> PlayerInput {
        let time = self.clock().saturating_add_signed(ahead_ms);
        let input = PlayerInput {
            time: WireTime::tick(time),
            rotation: [0x00, 0x3C, 0x00, 0xC0],
            actions,
        };
        self.send_input(input);
        input
    }

    pub fn send_input(&mut self, input: PlayerInput) {
        let mut payload = vec![input.time.tick];
        payload.extend(input.time.ms);
        payload.extend(input.rotation);
        payload.extend(input.actions.to_le_bytes());
        let id = if input.time.ms.is_some() {
            id::INPUT_PRECISE
        } else {
            id::INPUT
        };
        // The client resends an input for 500 ms.
        self.send(id, &payload, true);
    }

    pub fn profile_input(&mut self, value: u8) -> u8 {
        let tick = tick_byte(self.clock());
        self.send(id::PROFILE_INPUT, &[tick, value], true);
        tick
    }

    pub fn report(&mut self, time: u32, crc: u32) {
        let mut payload = vec![tick_byte(time)];
        payload.extend(crc.to_le_bytes());
        self.send(id::HASH, &payload, false);
    }

    /// 0xE0, empty: the match is closed on it, and it reports no more.
    /// The player left by its own will ("disconnected_by_initiator"), and
    /// has given its place up.
    pub fn leave(&mut self) {
        self.send(id::LEAVE, &[], true);
        self.closed = true;
    }

    /// Its link is closed with no 0xE0: the server sees the player go at
    /// once, as with `leave`, and keeps its place for it, as for a game
    /// whose link broke or that died (which the server sees by a timeout).
    pub fn drop_link(&mut self) {
        self.last_words = Some(self.datagram(&[low_level::INSTANT_DISCONNECT]));
        self.disconnected = true;
        self.closed = true;
    }

    fn datagram(&mut self, body: &[u8]) -> Vec<u8> {
        let (rseq, bits, tail) = match self.received.newest().filter(|_| !self.mute_acks) {
            Some(newest) => match self.ack_depth {
                Some(depth) => (
                    newest,
                    self.received.bits() & (u128::MAX << (128 - depth.clamp(1, 7))),
                    0,
                ),
                None => (
                    newest,
                    self.received.bits(),
                    if self.slow_acks { 1 } else { 4 },
                ),
            },
            None => (0xFF, 0, 0),
        };
        let (ack0, tail_bytes) = ack::encode(bits, tail, false);
        let mut datagram = vec![self.next_seq, rseq, ack0];
        self.next_seq = self.next_seq.wrapping_add(1);
        self.sent_any = true;
        datagram.extend_from_slice(body);
        datagram.extend(tail_bytes);
        datagram
    }

    /// Time passes to `now_ms`: the simulation's reports, then the
    /// datagrams to send.
    pub fn poll(&mut self, now_ms: u64) -> Vec<Vec<u8>> {
        let passed = now_ms.saturating_sub(self.now_ms);
        self.now_ms = now_ms;
        self.model.advance(passed as u32);
        if self.silent {
            return Vec::new();
        }
        if self.disconnected {
            return self.last_words.take().into_iter().collect();
        }
        if self.model.is_synced() && !self.closed {
            // The client's gate (0x27CD52, match.md section 14): on the
            // 50 ms grid of its own clock, `last_sent + interval <= now`,
            // and the timer is armed again even with nothing to report.
            // With 100 ms it reports every second tick, on its own phase.
            let grid = self.clock() / TICK_MS * TICK_MS;
            if self.hash_last_sent + self.hash_interval_ms <= grid {
                self.hash_last_sent = grid;
                if let Some(time) = self.horizon().filter(|time| *time > self.last_hashed)
                    && !self.no_hashes
                    && self.simulates
                {
                    self.last_hashed = time;
                    let crc = snapshot::crc(&self.sim.world(time));
                    self.report(time, crc);
                }
            }
            if now_ms >= self.next_keep_alive_ms {
                self.next_keep_alive_ms = now_ms + 1000;
                self.send(id::KEEP_ALIVE, &[], false);
            }
        }
        let mut datagrams = Vec::new();
        // Resends first, every 50 ms.
        for index in 0..self.unacked.len() {
            if now_ms.saturating_sub(self.unacked[index].sent_ms) >= 50 && datagrams.len() < 40 {
                let body = self.unacked[index].body.clone();
                let seq = self.next_seq;
                datagrams.push(self.datagram(&body));
                let unacked = &mut self.unacked[index];
                unacked.seqs.push(seq);
                unacked.sent_ms = now_ms;
            }
        }
        while datagrams.len() < 40 {
            let Some((body, reliable)) = self.queue.pop_front() else {
                break;
            };
            let seq = self.next_seq;
            datagrams.push(self.datagram(&body));
            if reliable {
                self.unacked.push(Unacked {
                    body,
                    seqs: vec![seq],
                    sent_ms: now_ms,
                });
            }
        }
        let quiet = self
            .last_sent_ms
            .is_none_or(|sent| now_ms.saturating_sub(sent) >= 100);
        let ack_now = self.ack_due && !self.slow_acks;
        if datagrams.is_empty() && self.sent_any && (ack_now || quiet) {
            datagrams.push(self.datagram(&[low_level::CONTINUOUS_FLOW]));
        }
        if !datagrams.is_empty() {
            self.last_sent_ms = Some(now_ms);
            self.ack_due = false;
        }
        datagrams
    }

    // ---------------------------------------------------------- receiving

    pub fn receive(&mut self, datagram: &[u8]) {
        if self.silent || self.disconnected {
            return;
        }
        if let Some(lose) = &mut self.lose
            && lose(datagram)
        {
            return;
        }
        self.datagrams_received += 1;
        let mask_bytes = udp_transport::table::mask_bytes(if self.model.growing_roster {
            20
        } else {
            self.model.roster()
        });
        let parsed = match wire::parse(Table::Match, Direction::ToClient, datagram, mask_bytes) {
            Ok(parsed) => parsed,
            Err(error) => {
                self.faults
                    .push(format!("a datagram did not parse: {error:?}"));
                return;
            }
        };
        // The server's acks.
        let acked = |seq: u8| {
            let back = u32::from(parsed.rseq.wrapping_sub(seq));
            back < parsed.acks.count && parsed.acks.bits >> (127 - back) & 1 != 0
        };
        self.unacked
            .retain(|unacked| !unacked.seqs.iter().any(|seq| acked(*seq)));
        self.ack_due = true;
        if self.received.record(parsed.seq) != Recorded::New {
            return;
        }
        let mut delivered = Vec::new();
        for message in &parsed.messages {
            if message.low_level {
                match message.id {
                    low_level::INITIATE_DISCONNECTION => {
                        // The confirm still goes, then nothing more.
                        self.disconnected = true;
                        let confirm = self.datagram(&[low_level::CONFIRM_DISCONNECTION]);
                        self.last_words = Some(confirm);
                    }
                    low_level::INSTANT_DISCONNECT => self.disconnected = true,
                    _ => {}
                }
                continue;
            }
            match (message.class, message.x, message.part) {
                (Class::Unique, Some(x), None) => {
                    if self.unique_in.record(x) != Recorded::Duplicate {
                        delivered.push((message.id, message.payload.to_vec()));
                    }
                }
                (Class::Unique, Some(x), Some(part)) => {
                    if self.unique_in.contains(x) {
                        continue;
                    }
                    let assembly = self.assemblies.entry(x).or_insert_with(|| Assembly {
                        id: message.id,
                        count: None,
                        parts: BTreeMap::new(),
                    });
                    if assembly.id != message.id {
                        self.faults
                            .push(format!("unique id {x} names two messages"));
                        continue;
                    }
                    if part.index == 0 {
                        assembly.count = part.count;
                    }
                    assembly
                        .parts
                        .entry(part.index)
                        .or_insert_with(|| message.payload.to_vec());
                    if assembly
                        .count
                        .is_some_and(|count| assembly.parts.len() >= usize::from(count))
                    {
                        let whole = assembly.parts.values().flatten().copied().collect();
                        self.assemblies.remove(&x);
                        self.unique_in.record(x);
                        delivered.push((message.id, whole));
                    }
                }
                _ => delivered.push((message.id, message.payload.to_vec())),
            }
        }
        for (id, payload) in delivered {
            self.deliver(id, &payload);
        }
    }

    fn deliver(&mut self, id: u8, payload: &[u8]) {
        if id == id::STATIC_INFO && payload.starts_with(&srp_validate::checks::REQUEST_MAGIC) {
            if srp_validate::checks::Request::parse(payload).is_some() { self.check_requests.push(payload.to_vec()); }
            else { self.faults.push("invalid resource check request".into()); }
            return;
        }
        if id == id::STATIC_INFO && payload.starts_with(&srp_validate::executable::REPLY_MAGIC) {
            if let Some(reply) = srp_validate::executable::Reply::parse(payload) { self.executable_replies.push(reply); }
            else { self.faults.push("invalid executable reply".into()); }
            return;
        }
        if (id == id::STATIC_INFO
            && matches!(self.world_receipts, WorldReceiptMode::RejectOptionsNext | WorldReceiptMode::RejectOptionsTwice))
            || (id == id::PORTS && self.world_receipts == WorldReceiptMode::RejectPortsNext)
        {
            self.world_receipts = match self.world_receipts {
                WorldReceiptMode::RejectOptionsTwice => WorldReceiptMode::RejectOptionsNext,
                _ => WorldReceiptMode::Accept,
            };
            // Numbered on the connection, as the game does
            // (`packet_recovery.rs`): the server tells a copy by it.
            self.numbered_refusals = self.numbered_refusals.wrapping_add(1);
            let receipt = srp_validate::recovery::Receipt {
                match_id: 0, generation: self.numbered_refusals,
                outcome: srp_validate::recovery::Outcome::OptionsRejected,
            };
            self.send_receipt(&receipt.encode());
            return;
        }
        if id == id::SNAPSHOT && self.world_receipts == WorldReceiptMode::UnreadableNext {
            self.world_receipts = WorldReceiptMode::Accept;
            self.worlds_rejected += 1;
            self.numbered_refusals = self.numbered_refusals.wrapping_add(1);
            let receipt = srp_validate::recovery::Receipt {
                match_id: self.model.options.as_ref().unwrap().match_id,
                generation: self.numbered_refusals, outcome: srp_validate::recovery::Outcome::Unreadable,
            };
            self.send_receipt(&receipt.encode());
            return;
        }
        if id == id::SNAPSHOT && !payload.is_empty()
            && self.model.generation.takes_snapshot(payload[0])
            && matches!(self.world_receipts, WorldReceiptMode::RejectNext | WorldReceiptMode::RejectAll)
        {
            let mode = self.world_receipts;
            if mode != WorldReceiptMode::RejectAll { self.world_receipts = WorldReceiptMode::Accept; }
            self.worlds_rejected += 1;
            // Native E8 stores its generation before validation/deserialization.
            self.model.generation = survarium::v026g::match_msgs::Generation(payload[0]);
            let receipt = srp_validate::recovery::Receipt {
                match_id: self.model.options.as_ref().unwrap().match_id,
                generation: payload[0], outcome: srp_validate::recovery::Outcome::Rejected,
            };
            self.send_receipt(&receipt.encode());
            return;
        }
        if self.model.growing_roster && id == id::STATIC_INFO && payload.first() == Some(&0xff) {
            match Prepare::decode(payload, Dictionary::shared()) {
                Ok(prepare) => {
                    self.prepares_received += 1;
                    if self.auto_prepare {
                        self.prepared(&prepare, Status::Installed);
                    }
                    if !self.prepares.iter().any(|p| p.proposal == prepare.proposal) {
                        self.prepares.push(prepare);
                    }
                }
                Err(error) => self.faults.push(format!("prepare: {error:?}")),
            }
            return;
        }
        if self.model.world_loaded {
            self.played_to = self.clock();
        }
        let taken = match self.model.receive(id, payload, Dictionary::shared()) {
            Ok(Taken::Applied(applied)) => applied,
            Ok(Taken::Skipped(skip)) => {
                self.skipped.push((id, skip));
                // 0xEA with the local index closes the match whatever
                // `leave_match` made of its tick (0x27C720..0x27C76F: the
                // result goes to the statistics, then the index is
                // compared and `close_current_match(3)` called). PROVEN.
                if id == id::PLAYER_LEFT
                    && skip != Skip::NoCore
                    && payload.get(1).copied() == self.model.local_index
                {
                    self.told_to_leave = true;
                    self.closed = true;
                }
                return;
            }
            Err(error) => {
                self.faults.push(format!("message {id:#04x}: {error}"));
                return;
            }
        };
        if let Some(options) = &self.model.options {
            self.sim.take_start(options.start);
            self.sim.kind = options.kind.clone();
            self.sim.profile_items = options
                .players
                .iter()
                .map(|profile| profile.items.len())
                .collect();
            self.sim.held = options
                .players
                .iter()
                .map(|profile| profile.held().collect())
                .collect();
            self.sim.kits = options.players.iter().map(kits_of).collect();
            self.sim.loaded = options.players.iter().map(loaded_of).collect();
        }
        match &taken.message {
            ServerMessage::Ports { min, max } => {
                // One probe for each port of the range.
                for _ in *min..=*max {
                    self.send(id::PORT_PROBE, &self.session.to_le_bytes(), true);
                }
            }
            ServerMessage::SetTime { .. } | ServerMessage::Ping { .. } => {
                if matches!(taken.message, ServerMessage::SetTime { .. }) {
                    // The 0xE5 handler clears the hash timer (0x27B74F).
                    self.hash_last_sent = 0;
                }
                let muted = self.mute_time_replies
                    && matches!(taken.message, ServerMessage::SetTime { .. });
                if let Some(reply) = taken.reply.filter(|_| !muted) {
                    let mut payload = reply.first.to_le_bytes().to_vec();
                    payload.extend(reply.stamp.to_le_bytes());
                    payload.extend(reply.client_ms.to_le_bytes());
                    self.send(id::TIME_REPLY, &payload, false);
                }
            }
            ServerMessage::Snapshot { generation, time, body, .. } => {
                if self.world_receipts != WorldReceiptMode::Legacy {
                    let receipt = srp_validate::recovery::Receipt {
                        match_id: self.model.options.as_ref().unwrap().match_id,
                        generation: *generation, outcome: srp_validate::recovery::Outcome::Loaded,
                    };
                    self.send_receipt(&receipt.encode());
                }
                if self.simulates {
                    self.sim.load(*time, body);
                }
                self.last_hashed = *time;
            }
            ServerMessage::PlayerEntered { player, .. } => {
                if let Some(at) = taken.time
                    && self.simulates
                {
                    // The game takes an entry only of a player who is not
                    // in that mask: one whose leave it has not played yet
                    // is, and the entry is lost (`dropped_entries`). A copy
                    // of one taken is nothing.
                    let event = (at, *player, true);
                    if !self.sim.events.contains(&event) {
                        if self.was_in(*player, at) {
                            self.dropped_entries.push((at, *player));
                        } else {
                            self.sim.events.push(event);
                        }
                    }
                }
            }
            ServerMessage::PlayerLeft { player, .. } => {
                if Some(*player) == self.model.local_index {
                    self.told_to_leave = true;
                    self.closed = true;
                } else if let Some(at) = taken.time
                    && self.simulates
                {
                    // The game takes a leave only of a player in the
                    // entered mask of the newest tick it played at or
                    // before the leave's (`leave_match` 0x2D18A0,
                    // 0x2D1B4B..0x2D1B9D): an entry it has not played yet
                    // is not there, and the leave is dropped
                    // (`dropped_leaves`). A copy of one taken is nothing.
                    let event = (at, *player, false);
                    if !self.sim.events.contains(&event) && !self.was_in(*player, at) {
                        self.dropped_leaves.push((at, *player));
                    }
                    // Taken all the same: the tests of other rules count on
                    // it; a test of the leaves asserts `dropped_leaves`.
                    self.sim.events.push(event);
                }
            }
            ServerMessage::ProfileInputRelay { player, value, .. } => {
                let (lane, value) = (Place::new(*player), Value::parse(*value));
                if let (Some(at), Some(lane), Some(value)) = (taken.time, lane, value) {
                    // A relay not yet acked comes again.
                    if !self.sim.mission_values.contains(&(at, lane, value)) {
                        self.sim.mission_values.push((at, lane, value));
                    }
                }
            }
            ServerMessage::UploadRequest(wanted) => {
                self.upload_requests += 1;
                // Silently not answered without an event-horizon world.
                if let Some(horizon) = self.horizon().filter(|_| !self.no_uploads) {
                    let held = match wanted {
                        UploadWanted::Tick(tick) if self.exact_worlds => self.held_tick(*tick),
                        _ => None,
                    };
                    let time = if let Some(time) = held {
                        time
                    } else if self.uploads_hashed_tick {
                        self.last_hashed
                    } else {
                        horizon
                    };
                    let body = match self.forged_uploads {
                        None => self.sim.world(time),
                        Some(bytes) => {
                            let mut forged = self.sim.clone();
                            forged.stray_objects_from = Some((0, bytes));
                            forged.world(time)
                        }
                    };
                    self.upload(time, &body);
                }
            }
            _ => {}
        }
        self.taken.push(taken.message);
    }

    // ------------------------------------------------------------ looking

    /// The messages taken that `pick` names.
    pub fn got<T>(&self, pick: impl Fn(&ServerMessage) -> Option<T>) -> Vec<T> {
        self.taken.iter().filter_map(pick).collect()
    }

    /// The lines its mission panel was told, in order.
    pub fn panel_lines(&self) -> Vec<String> {
        let lines = self.got(|message| match message {
            ServerMessage::PanelLines(lines) => Some(lines.lines()),
            _ => None,
        });
        lines.concat()
    }

    /// The distinct inputs of `player` relayed to it, in order (a relay
    /// not yet acked comes again: the client's world takes the copy as the
    /// same input).
    pub fn relays_of(&self, player: u8) -> Vec<PlayerInput> {
        let mut relays = Vec::new();
        for message in &self.taken {
            if let ServerMessage::InputRelay {
                player: from,
                input,
            } = message
                && *from == player
                && !relays.contains(input)
            {
                relays.push(*input);
            }
        }
        relays
    }

    pub fn snapshots(&self) -> Vec<(u8, u32)> {
        self.got(|message| match message {
            ServerMessage::Snapshot {
                generation, time, ..
            } => Some((*generation, *time)),
            _ => None,
        })
    }

    pub fn entered(&self) -> Vec<u8> {
        let mut players = self.got(|message| match message {
            ServerMessage::PlayerEntered { player, .. } => Some(*player),
            _ => None,
        });
        players.dedup();
        players
    }

    pub fn left(&self) -> Vec<u8> {
        let mut players = self.got(|message| match message {
            ServerMessage::PlayerLeft { player, .. } => Some(*player),
            _ => None,
        });
        players.dedup();
        players
    }
}
