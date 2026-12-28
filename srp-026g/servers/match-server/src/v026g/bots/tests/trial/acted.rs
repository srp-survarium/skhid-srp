//! A mission's match in which everybody moves. The match server is the real one, with its bots, its story and its use key. The stand-in
//! game ([`Game`]) is the players' engine: the keys that the server relays move the bodies of its bots, the test players' own keys move
//! theirs, and what comes of it goes back to the server as the world of the players' games.
//!
//! The stand-in stays two ticks behind the match's clock, so a player's key reaches the server as late as a real one's does.
//!
//! What a real match has and this one has not: the worlds count no kills and show no gun at its reload, and the guards have the kits
//! that the tests' bots have, not those of their looks.

use std::sync::Arc;
use std::time::{Duration, Instant};

use mission::map::{Point, Position};
use mission::condition::Condition;
use mission::trial::Trial;
use mission_rule::{Place as RulePlace, Stance};
use mission::{Mission, Name};
use mission_rule::tables::Point as Start;
use mission_rule::{Tables, Value, Verdict};
use survarium::v026g::maps::{self, MapId};
use survarium::v026g::match_msgs::motion::{Body as Capsule, Tail};
use survarium::v026g::match_msgs::players::PlayerState;
use survarium::v026g::match_msgs::static_info::OptionsBeyond;
use survarium::v026g::match_msgs::{PlayerInput, ServerMessage, WireTime};

use super::super::alert::Gap;
use super::super::foresight::Ground;
use super::super::foresight::men::Ways;
use super::super::foresight::passage::Watcher;
use super::super::guns::Load;
use super::super::standin_heal;
use super::super::maps::{MapState, Maps};
use super::super::view::{MatchView, PlaceView};
use super::*;
use crate::v026g::Settings;
use crate::v026g::game::Watched;
use crate::v026g::missions::MenInPlaces;
use crate::v026g::scripted::{EnginePlayer, EngineTick};
use crate::v026g::tests::{Bench, mission as match_of};

/// From one look at the match to the next, in milliseconds.
const STEP_MS: u64 = 25;
/// So many ticks the stand-in is behind.
const BEHIND: u32 = 2;

pub(super) struct Acted {
    bench: Bench,
    pub(super) game: Game,
    men: MenInPlaces,
    humans: usize,
    /// By player: so many of the messages to his game are heard.
    heard: Vec<usize>,
    /// By player: the lines that his panel was told.
    panels: Vec<Vec<String>>,
    /// By place: the last tick of which an input is heard, and a value of its lane. A copy says the same again.
    inputs_until: Vec<u32>,
    values_until: Vec<u32>,
    /// Who entered or left, and when.
    entered: Vec<(u32, Place, bool)>,
    /// By player: where his game is while it is away.
    away: Vec<Option<Away>>,
    /// The second of play that is counted, the server's thread time at its start, and the most that a second took.
    second: (u32, Duration),
    pub(super) worst_second: Duration,
}

/// A player's game that is not in the match.
#[derive(Clone, Copy)]
enum Away {
    /// It comes back at this time, by the match's clock.
    Until(u32),
    /// It has connected and waits for what the match tells a newcomer.
    Joining,
}

/// The panel's word for what the use key does, and for how long it has to be held.
pub(super) struct Offer<'a> {
    pub(super) word: &'a str,
    pub(super) hold_ms: u32,
}

impl Acted {
    /// The match of this trial of the mission, on this map, with its players in. The bots have the map too. Its chances, the server's and
    /// the stand-in's, come from the trial's seed.
    pub(super) fn begins(map: MapId, mission: Mission, trial: &Trial, maps: Arc<Maps>) -> Self {
        let mission = Mission { trials: [(mission.head.name.clone(), trial.clone())].into(), ..mission };
        let humans = trial.humans as usize;
        let drawn = mission.clone().for_match(&trial.level, humans as u8).expect("a level of the mission").draw_for(trial);
        let world = world_of(&maps, maps::map_mode(map).expect("a map of the game").project);
        let men = MenInPlaces::behind(humans, &drawn.cast);
        let setup = match_of::roster_on(map, &drawn, humans);
        let teams: Vec<u8> = setup.players.iter().map(|player| player.profile.team).collect();
        let profiles: Vec<_> = setup.players.iter().map(|player| player.profile.clone()).collect();
        let comes_back_s = drawn.shared.difficulties[drawn.level()].respawn.0.round() as u32;
        let starts = starts(&drawn);

        // A match's number begins its chances, and is no 0.
        let registry = match_of::registry_on(map, mission).with_trial(trial.clone()).with_last_id(trial.seed as u32 | 1 << 31);
        let mut bench = match_of::bench_on(registry, setup, Settings { maps: Some(maps), ..Settings::default() });
        for player in 0..humans {
            bench.join(player);
        }
        let OptionsBeyond::Mission(tables) = &bench.clients[0].model.options.as_ref().expect("the static info").kind else {
            panic!("the match is no mission")
        };
        let mut game = Game::new(world, &teams, trial.seed, None, None);
        game.respawn_rule = Some((comes_back_s, 0.0));
        game.set_heal_kits(&profiles);
        // The tests' profiles have nothing in their pockets, and a player comes with medkits: without one nobody falls.
        for body in &mut game.bodies[..humans] {
            body.heal = standin_heal::Heal::new();
        }
        game.set_zone_armours(&profiles);
        let players: Vec<Place> = (0..humans).collect();
        game.begin_mission(Tables::clone(tables), &players);
        game.mission.as_mut().expect("a mission").players_begin_at(starts);
        for &player in &players {
            game.spawn(player);
        }
        let places = teams.len();
        let mut acted = Self {
            bench,
            game,
            men,
            humans,
            heard: vec![0; humans],
            panels: vec![Vec::new(); humans],
            inputs_until: vec![0; places],
            values_until: vec![0; places],
            entered: Vec::new(),
            away: vec![None; humans],
            second: (0, Duration::ZERO),
            worst_second: Duration::ZERO,
        };
        let started = Instant::now();
        while !acted.bench.game().bots_have_map() {
            assert!(started.elapsed().as_secs() < 300, "the bots get no map");
            std::thread::sleep(Duration::from_millis(5));
            acted.step(|_, _, _| None);
        }
        acted
    }

    pub(super) fn clock(&self) -> u32 {
        self.bench.clock()
    }

    /// The mission as this match has it, and the stage it is in while it is played.
    pub(super) fn story(&self) -> (&Mission, Option<&Name>) {
        self.bench.game().story_now()
    }

    /// The trial, with the names that its draws gave to what it names.
    pub(super) fn trial(&self) -> &Trial {
        self.story().0.trials.values().next().expect("the trial that it began with")
    }

    /// Keeps from now on whether each of these holds.
    pub(super) fn watches_for(&mut self, conditions: Vec<Condition>) {
        self.bench.game_mut().story_watches_for(conditions);
    }

    /// The games take up the mission's thing whenever they are told to: the bench's own run no rule.
    pub(super) fn takes_the_thing(&mut self) {
        self.bench.game_mut().games_take_the_thing();
    }

    /// What the story has shown, how many of its men never came, and how many commands were lost.
    pub(super) fn watched(&self) -> (&Watched, usize, usize) {
        let game = self.bench.game();
        (game.story_watched(), game.men_who_never_came(), game.commands_lost())
    }

    pub(super) fn longest_poll(&self) -> Duration {
        self.bench.longest_poll
    }

    pub(super) fn verdict(&self) -> Option<Verdict> {
        self.game.mission.as_ref().expect("a mission").state().verdict()
    }

    /// The lines that the panel of this player was told.
    pub(super) fn panel(&self, player: Place) -> &[String] {
        &self.panels[player]
    }

    /// What the panel of this player offers him for the use key now.
    pub(super) fn offered(&self, player: Place) -> Option<Offer<'_>> {
        let prompt = self.panels[player].iter().rev().find_map(|line| line.strip_prefix("U "))?;
        let (word, rest) = prompt.split_once(' ')?;
        let hold = rest.split('|').next().and_then(|seconds| seconds.parse::<u32>().ok());
        (word != "-").then(|| Offer { word, hold_ms: hold.unwrap_or(0) * 1_000 })
    }

    /// So many of the worlds of this player's game the server refused.
    pub(super) fn worlds_refused(&self, player: Place) -> u32 {
        self.bench.game().uploads_refused(player)
    }

    /// No game of a player was sent anything that it would drop or choke on.
    pub(super) fn assert_no_faults(&self) {
        self.bench.assert_no_faults();
    }

    /// The panel of this player says the line of this number.
    pub(super) fn says(&mut self, player: Place, number: u16, line: &str) {
        self.bench.clients[player].say_on_panel(number, line);
    }

    /// Every player dies, once all have bodies: whether they have.
    pub(super) fn kills_players(&mut self) -> bool {
        let all_live = (0..self.humans).all(|player| self.game.bodies[player].alive);
        if all_live {
            for player in 0..self.humans {
                self.game.dies(player, player, Kill::Own, self.game.tick);
            }
        }
        all_live
    }

    /// A lethal hit of nobody's on this player, which the squad's rule makes a fall where a mate stands.
    pub(super) fn downs(&mut self, player: Place) {
        self.game.kill(player, player, Kill::Own, self.game.tick);
    }

    /// This character's health is so much of a whole, if he has a body yet: whether he has.
    pub(super) fn hurts(&mut self, name: &Name, to: f64) -> bool {
        let place = self.place_of(self.story().0, name);
        let body = &mut self.game.bodies[place];
        if body.alive {
            body.health = (to / 100.0) as f32;
        }
        body.alive
    }

    /// The game of this player goes away for so long, and comes back.
    pub(super) fn goes_away(&mut self, player: Place, away_ms: u32) {
        self.bench.restart(player);
        (self.heard[player], self.panels[player]) = (0, Vec::new());
        self.away[player] = Some(Away::Until(self.clock() + away_ms));
    }

    pub(super) fn is_away(&self, player: Place) -> bool {
        self.away[player].is_some()
    }

    /// A game that was away long enough connects, and is in once it has what the match tells a newcomer.
    fn comes_back(&mut self) {
        let clock = self.clock();
        for (client, away) in self.bench.clients.iter_mut().zip(&mut self.away) {
            match *away {
                Some(Away::Until(until)) if clock >= until => {
                    client.connect();
                    *away = Some(Away::Joining);
                }
                Some(Away::Joining) if client.model.options.is_some() => {
                    client.ready();
                    *away = None;
                }
                _ => {}
            }
        }
    }

    /// How a player of the squad is.
    pub(super) fn stance(&self, player: Place) -> Stance {
        let place = RulePlace::of_index(player).expect("a place of the match");
        self.game.mission.as_ref().expect("a mission").state().stance(place)
    }

    /// Whether a short scene runs that this player's panel could skip: Some(true) once his wish to is counted.
    pub(super) fn scene_to_skip(&self, player: Place) -> Option<bool> {
        let line = self.panels[player].iter().rev().find_map(|line| line.strip_prefix("X "))?;
        let mut words = line.trim_end_matches('|').split(' ');
        match (words.next(), words.next(), words.next()) {
            (Some("-"), ..) => None,
            (_, _, mine) => Some(mine == Some("1")),
        }
    }

    /// This character dies, if he has a body yet: whether he has.
    pub(super) fn kills(&mut self, name: &Name) -> bool {
        let place = self.place_of(self.story().0, name);
        let is_there = self.game.bodies[place].alive;
        if is_there {
            self.game.kill(place, place, Kill::Own, self.game.tick);
        }
        is_there
    }

    /// The place of this character in the match.
    pub(super) fn place_of(&self, mission: &Mission, character: &Name) -> Place {
        self.men.place_of(mission.cast.man(character)).expect("a place in the match")
    }

    /// The places of this group's men, whether they have come or not.
    pub(super) fn places_of(&self, mission: &Mission, group: &Name) -> Vec<Place> {
        let men = mission.cast.men().into_iter().enumerate().filter(|(_, man)| man.group == group);
        men.filter_map(|(man, _)| self.men.place_of(man)).collect()
    }

    /// The server's own bots.
    pub(super) fn bots(&self) -> Option<&Bots> {
        self.bench.game().driven_bots()
    }

    /// The living enemies of this player, as the server reckons them now.
    pub(super) fn enemies_of(&self, player: Place) -> Vec<PlaceView> {
        let Some((_, view)) = self.view() else { return Vec::new() };
        let Some(him) = view.place(player) else { return Vec::new() };
        view.enemies_of(him.side).cloned().collect()
    }

    /// Whether this player could go there now without being noticed, by the reckoning of the friends who guide. None: the bots have no map.
    pub(super) fn gap_for(&self, player: Place, to: Vec3, ground: &mut Ground) -> Option<Gap> {
        let (bots, view) = self.view()?;
        let him = view.place(player)?;
        bots.gaps_to(&view, player, &[him], &[to], ground).into_iter().next()
    }

    /// This player, as the server reckons him now.
    pub(super) fn reckoned(&self, player: Place) -> Option<PlaceView> {
        self.view()?.1.place(player).cloned()
    }

    /// Whether the server has seen everybody who lives in a world.
    pub(super) fn shows_everybody(&self) -> bool {
        let Some((_, view)) = self.view() else { return false };
        let mut bodies = self.game.bodies.iter().enumerate();
        bodies.all(|(place, body)| !body.alive || view.place(place).is_some_and(|shown| shown.present))
    }

    /// Each enemy of this player who neither searches nor fights, with what he will do in the next `steps`.
    pub(super) fn with_watchers(&self, player: Place, steps: usize, mut each: impl FnMut(&Watcher)) {
        let Some((bots, view)) = self.view() else { return };
        let foes = self.enemies_of(player);
        let foes: Vec<&PlaceView> = foes.iter().filter_map(|foe| view.place(foe.place)).collect();
        bots.watchers(&view, &foes, steps, &mut Ways::default()).iter().for_each(&mut each);
    }

    fn view(&self) -> Option<(&Bots, MatchView)> {
        let game = self.bench.game();
        let bots = game.driven_bots()?;
        Some((bots, bots.view(&game.bots_clock(self.bench.clock()))))
    }

    /// The match goes on. For each of its ticks and each player `plays` says what his hands do, by where his body is.
    pub(super) fn step(&mut self, mut plays: impl FnMut(&Self, Place, u32) -> Option<PlayerInput>) {
        self.bench.step(STEP_MS);
        self.counts_seconds();
        self.comes_back();
        self.hear();
        while self.game.tick + BEHIND * TICK_MS <= self.bench.clock() {
            let tick = self.game.tick + TICK_MS;
            for player in 0..self.humans {
                if let Some(input) = plays(self, player, tick).filter(|_| !self.is_away(player)) {
                    self.bench.clients[player].send_input(input);
                    self.game.take_input_of(None, player, tick, &input);
                }
            }
            if let Some(bots) = self.bench.game().driven_bots() {
                for bot in bots.bots.iter().flatten() {
                    self.game.kits[bot.place] = bot.reflex.arms();
                }
            }
            self.game.step();
            self.show();
        }
    }

    /// The server's thread time of each second of play that is over.
    fn counts_seconds(&mut self) {
        let second = self.clock() / 1000;
        let (counted, at_its_start) = self.second;
        if second != counted {
            self.worst_second = self.worst_second.max(self.bench.server_cpu.saturating_sub(at_its_start));
            self.second = (second, self.bench.server_cpu);
        }
    }

    /// What the server has told the players' games since the last time goes to the stand-in.
    fn hear(&mut self) {
        let Self { bench, game, humans, heard, panels, inputs_until, values_until, entered, .. } = self;
        for ((client, panel), heard) in bench.clients.iter().zip(panels.iter_mut()).zip(heard.iter()) {
            for message in &client.taken[*heard..] {
                if let ServerMessage::PanelLines(lines) = message {
                    panel.extend(lines.lines());
                }
            }
        }
        // What moves the bodies every game is told, but its own player's inputs; whatever two games tell is taken once.
        let clock = bench.clock();
        let at = |time: WireTime| time.resolve(clock).expect("a time of this match");
        let tick_of = |tick: u8| at(WireTime { tick, ms: None });
        let bots = bench.game().driven_bots();
        let mut moves = |game: &mut Game, place: u8, input: PlayerInput| {
            let (place, time) = (usize::from(place), at(input.time));
            if place >= *humans && time > inputs_until[place] {
                inputs_until[place] = time;
                game.take_input_of(bots, place, time, &input);
            }
        };
        // One game after another is heard, and the world takes entries and leaves in the order of their times only.
        let mut changes = Vec::new();
        let mut goes = |place: u8, time: u32, enters: bool| {
            let change = (time, usize::from(place), enters);
            if !entered.contains(&change) {
                entered.push(change);
                changes.push(change);
            }
        };
        for message in bench.clients.iter().zip(heard.iter()).flat_map(|(client, &heard)| &client.taken[heard..]) {
            match message {
                ServerMessage::InputRelay { player, input } => moves(game, *player, *input),
                ServerMessage::InputsRelay { time, inputs, .. } => {
                    for input in inputs {
                        moves(game, input.player, PlayerInput { time: *time, rotation: input.rotation, actions: input.actions });
                    }
                }
                ServerMessage::PlayerEntered { tick, player } => goes(*player, tick_of(*tick), true),
                ServerMessage::PlayerLeft { tick, player } => goes(*player, tick_of(*tick), false),
                ServerMessage::ProfileInputRelay { tick, player, value } => {
                    let (lane, time) = (usize::from(*player), tick_of(*tick));
                    if let Some(value) = Value::parse(*value).filter(|_| time > values_until[lane]) {
                        values_until[lane] = time;
                        game.mission.as_mut().expect("a mission").send_value(lane, time, value);
                    }
                }
                _ => {}
            }
        }
        changes.sort_by_key(|&(time, ..)| time);
        for (time, place, enters) in changes {
            let mission = game.mission.as_mut().expect("a mission");
            if enters { mission.enter(place, time) } else { mission.leave(place, time) }
        }
        for (client, heard) in bench.clients.iter().zip(heard) {
            *heard = client.taken.len();
        }
    }

    /// The tick just played is the players' games' world of it.
    fn show(&mut self) {
        let bodies = self.game.bodies.iter().enumerate();
        let players = bodies.map(|(place, body)| shown(body, self.bench.untouched_items(place))).collect();
        let mission = *self.game.mission.as_ref().expect("a mission").state();
        let tick = EngineTick { players, mission };
        for (client, away) in self.bench.clients.iter_mut().zip(&self.away) {
            if away.is_none() {
                client.sim.shows(self.game.tick, tick.clone());
            }
        }
    }
}

fn world_of(maps: &Maps, project: &str) -> Arc<World> {
    let started = Instant::now();
    loop {
        match maps.get(project) {
            MapState::Ready(base) => return base.world.clone(),
            MapState::Loading | MapState::Waiting(_) if started.elapsed().as_secs() < 300 => std::thread::sleep(Duration::from_millis(20)),
            MapState::Loading | MapState::Waiting(_) => panic!("the map {project} is not read in 300 s"),
            MapState::Absent(why) => panic!("no map {project}: {why}"),
            MapState::NotPrebuilt(why) => panic!("no map {project}: {why}"),
        }
    }
}

pub(super) fn vector(Position { x, y, z }: Position) -> Vec3 {
    Vec3::new(x as f32, y as f32, z as f32)
}

/// Where the mission has its players begin.
fn starts(mission: &Mission) -> Vec<Start> {
    let points = mission.map.respawn_groups[&mission.head.start].iter().map(|name| &mission.map.points[name]);
    let start = |Point { position, yaw, .. }: &Point| {
        let at = [position.x, position.y, position.z].map(|metres| metres as f32);
        // A mission's yaw goes from north by east, the game's from north by west.
        let yaw = yaw.as_ref().map_or(0.0, |yaw| -yaw.0.to_radians());
        Start::at(at, yaw as f32).expect("a point near enough")
    };
    points.map(start).collect()
}

/// A body as a player's game saves it.
fn shown(body: &Body, items: Vec<u32>) -> EnginePlayer {
    let crouching = body.client.map_or(body.keys & key::CROUCH != 0, |client| client.save().capsule_crouch);
    let up = if crouching { Capsule::CROUCHED_CENTRE } else { Capsule::STANDING_CENTRE };
    let kit = body.heal.kit() as u8;
    let head = PlayerState {
        current_index: kit,
        target_index: kit,
        pickup: weapon_pickup::Record::EMPTY,
        items,
        alive: body.alive,
        has_to_die: false,
        look_pitch: body.pitch,
        rotation_y: body.yaw,
        actions_mask: body.keys,
        effects: 0,
    };
    let tail = Tail {
        time_ms: 0,
        speed: body.step_m / TICK_S,
        health: body.health,
        inserted_time_ms: body.spawned,
        // The physics' frame has its z the other way round.
        physics_position: body.alive.then_some([body.feet.x, body.feet.y + up, -body.feet.z]),
        crouching,
        sprinting: false,
        recent_hits: body.stagger.hits().to_vec(),
        leg_damage_ends: body.leg_wounds,
        leg_last_hits: body.leg_hit_at.map(|at| at.unwrap_or(0)),
    };
    let Load { rounds, spare, .. } = body.stock.load;
    EnginePlayer { head, tail, magazine: rounds.min(u8::MAX.into()) as u8, spare: spare.min(u16::MAX.into()) as u16 }
}
