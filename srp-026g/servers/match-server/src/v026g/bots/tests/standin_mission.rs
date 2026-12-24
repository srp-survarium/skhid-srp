//! A mission as the stand-in plays it: the rule's own crate, `mission_rule`, stepped as the match server steps its copy. Nothing of the
//! rule is written here; here are the commands on their way, and who is in the match.
//!
//! Every place that is no player's is a body, out of the match until the server lets it enter. A body enters where its last spawn command
//! says and as whom it says, stays dead after a death, and enters again. A player spawns by the game's own rule.
//!
//! A tick, in its order:
//! 1. the values that stand for it, lane by lane;
//! 2. the bodies that enter, and who goes calmly;
//! 3. everybody's move, shot and death, as in any match;
//! 4. the deaths told to the rule.
//!
//! What a mission is to have and its rule has not yet: a body that leaves the match while it lives or lies dead (here its place enters again
//! all the same), and a checkpoint, where the players come back (here they come back where their team does).

use std::collections::VecDeque;

use mapdata::Vec3;
use mission_rule::{Command, Fault, Life, PLACES, Place as RulePlace, State, Stepped, Tables, Value};
use survarium::v026g::match_msgs::TICK_MS;

use super::super::view::Place;
use super::standin::Game;

/// What a place is to the match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Presence {
    /// It has not entered: nobody is there.
    Out,
    In,
    /// Whoever lived there lies dead, and the rule knows it.
    Dead,
}

/// The rule of a mission match, and what the server has sent it.
#[derive(Clone, Debug)]
pub(crate) struct MissionRule {
    tables: Tables,
    state: State,
    /// By lane, the values that no tick has played yet, each with its own.
    lanes: Vec<VecDeque<(u32, Value)>>,
    /// The entries no tick has played yet, in the order of their ticks.
    entries: VecDeque<(u32, Place)>,
    /// The places that are players'.
    players: Vec<Place>,
    /// By place.
    presence: Vec<Presence>,
    /// The values that the server never sends, each with its tick and its lane: a fault of whoever sent it.
    faults: Vec<(u32, Place, Fault)>,
}

fn rule_place(place: Place) -> RulePlace {
    u8::try_from(place).ok().and_then(RulePlace::new).expect("a place of the match")
}

impl MissionRule {
    /// The rule of a match of `places` places, of which `players` are in it from its start.
    fn new(tables: Tables, places: usize, players: &[Place]) -> Self {
        Self {
            tables,
            state: State::EMPTY,
            lanes: vec![VecDeque::new(); usize::from(PLACES)],
            entries: VecDeque::new(),
            players: players.to_vec(),
            presence: (0..places).map(|place| if players.contains(&place) { Presence::In } else { Presence::Out }).collect(),
            faults: Vec::new(),
        }
    }

    /// `command` goes out on `lane`, its first value for the tick `first` and one a tick from there. The tick of its last value.
    pub(crate) fn send(&mut self, lane: Place, first: u32, command: Command) -> u32 {
        for (tick, value) in (first..).step_by(TICK_MS as usize).zip(command.values()) {
            self.send_value(lane, tick, value);
        }
        self.lanes[lane].back().map_or(first, |&(tick, _)| tick)
    }

    /// One value on `lane` for `tick`. A game keeps one value a lane and tick, so it comes after all that are on their way there.
    fn send_value(&mut self, lane: Place, tick: u32, value: Value) {
        let values = &mut self.lanes[lane];
        assert!(values.back().is_none_or(|&(last, _)| last < tick), "lane {lane} has a value for {tick} ms or later already");
        values.push_back((tick, value));
    }

    /// `place` enters the match at `tick`.
    pub(crate) fn enter(&mut self, place: Place, tick: u32) {
        assert!(self.entries.back().is_none_or(|&(last, _)| last <= tick), "an entry at {tick} ms after a later one");
        self.entries.push_back((tick, place));
    }

    /// What the world holds of the rule.
    pub(crate) fn state(&self) -> &State {
        &self.state
    }

    /// Whether `place` is in the match: a body until it first enters is not.
    pub(crate) fn in_match(&self, place: Place) -> bool {
        self.presence[place] != Presence::Out
    }

    /// Whether the game's own rule brings `place` back after a death: a player, never a body.
    pub(super) fn comes_back(&self, place: Place) -> bool {
        self.in_match(place) && self.state.life(rule_place(place)).is_none()
    }

    pub(crate) fn faults(&self) -> &[(u32, Place, Fault)] {
        &self.faults
    }

    /// The values of `tick` played.
    fn play_values(&mut self, tick: u32) {
        for (lane, values) in self.lanes.iter_mut().enumerate() {
            while let Some((at, value)) = values.pop_front_if(|&mut (at, _)| at <= tick) {
                assert_eq!(at, tick, "a value on lane {lane} for a tick already played");
                if let Stepped::Fault(fault) = self.state.step(rule_place(lane), value) {
                    self.faults.push((tick, lane, fault));
                }
            }
        }
    }

    /// Who enters at `tick`, and as what: none for a player, whose spawn is the game's own. A body has its life by then: the
    /// game would take one without it for a player, and it would stand where its team does.
    fn entering(&mut self, tick: u32) -> Vec<(Place, Option<Life>)> {
        let mut entered = Vec::new();
        while let Some((_, place)) = self.entries.pop_front_if(|&mut (at, _)| at <= tick) {
            assert_ne!(self.presence[place], Presence::In, "place {place} enters at {tick} ms and lives in the match");
            self.presence[place] = Presence::In;
            self.state.entered(rule_place(place));
            let life = self.state.life(rule_place(place));
            assert!(
                life.is_some() || self.players.contains(&place),
                "the body at place {place} enters at {tick} ms, before its spawn command is whole"
            );
            entered.push((place, life));
        }
        entered
    }

    /// The rule is told who died since it was last asked, by whether `place` is `alive`; a player who is alive again is a new life.
    fn told_of(&mut self, place: Place, alive: bool) {
        match (self.presence[place], alive) {
            (Presence::In, false) => {
                self.state.died(rule_place(place));
                self.presence[place] = Presence::Dead;
            }
            (Presence::Dead, true) => self.presence[place] = Presence::In,
            (Presence::In, true) | (Presence::Dead, false) | (Presence::Out, _) => {}
        }
    }
}

/// The mission in the stand-in's step; nothing in a match of another mode.
impl Game {
    /// The match is a mission from its first tick on: `players` are in it, every other place is a body that waits for its entry.
    pub(crate) fn begin_mission(&mut self, tables: Tables, players: &[Place]) {
        assert_eq!(self.tick, 0, "a match is a mission from its start");
        let mission = MissionRule::new(tables, self.bodies.len(), players);
        for (place, body) in self.bodies.iter_mut().enumerate() {
            body.alive = mission.in_match(place);
        }
        self.mission = Some(mission);
    }

    /// Before the players' step: the commands of the tick, and who enters.
    pub(super) fn mission_tick(&mut self) {
        // Those a zone killed after the step before.
        self.mission_deaths();
        let Some(mission) = self.mission.as_mut() else { return };
        mission.play_values(self.tick);
        for (place, life) in mission.entering(self.tick) {
            match life {
                Some(life) => self.arrive(place, life),
                None => self.spawn(place),
            }
        }
        self.mission_calm();
    }

    /// Whom the rule calls calm goes so from this tick's move on.
    fn mission_calm(&mut self) {
        let Some(mission) = &self.mission else { return };
        for (place, body) in self.bodies.iter_mut().enumerate() {
            body.calm.tell(mission.state.calm(rule_place(place)));
        }
    }

    /// The rule is told of the bodies that died since it was last asked.
    pub(super) fn mission_deaths(&mut self) {
        let Some(mission) = self.mission.as_mut() else { return };
        for (place, body) in self.bodies.iter().enumerate() {
            mission.told_of(place, body.alive);
        }
    }

    /// A body's life begins at the point its command named, as the character it named. Whose side it is on is the place's own.
    fn arrive(&mut self, place: Place, life: Life) {
        let tables = &self.mission.as_ref().expect("a mission").tables;
        let (point, character) = tables.rows(life).expect("the server commands lives that have their rows");
        self.bodies[place].heal.kit_next = usize::from(character.kit.get());
        let at = Vec3::from_array(point.position());
        let floor = self.floor_of_spawn(at, at);
        self.revive(place, floor, point.yaw());
    }
}

#[cfg(test)]
mod tests {
    use mission_rule::runs::{self, Event, Tick};
    use mission_rule::tables::{Character, Kit, Point};
    use mission_rule::{CharacterRow, PointRow, Verdict};

    use super::super::super::body::{BodyTrack, Fix};
    use super::super::super::guns::Arms;
    use super::super::super::kin::Kinematics;
    use super::super::super::tactics::tests::field_with_solids;
    use super::super::standin::Kill;
    use super::*;
    use crate::v026g::drive::key;

    /// The field's points: two in the open, one behind the wall.
    fn points() -> [Point; 3] {
        [([20.0, 0.0, 30.0], 0.5), ([60.0, 0.0, 10.0], -2.0), ([30.0, 0.0, 12.0], 3.0)]
            .map(|(at, yaw)| Point::at(at, yaw).expect("a point of the field"))
    }

    /// The characters' rows, and the kit of each.
    const REGULAR: u8 = 0;
    const HEAVY: u8 = 1;
    const SCOUT: u8 = 2;
    const KITS: [u8; 3] = [0, 2, 1];

    fn tables() -> Tables {
        let characters = KITS.map(|kit| Character { kit: Kit::new(kit).expect("a kit"), ..Default::default() });
        Tables::of(&points(), &characters, &[]).expect("rows that a life can name")
    }

    fn spawn(place: Place, point: u16, character: u8) -> Command {
        let life = Life { point: PointRow::new(point).expect("a row"), character: CharacterRow::new(character).expect("a row") };
        Command::Spawn { place: rule_place(place), life }
    }

    /// A mission with one player, at place 0, and `bodies` bodies after him.
    fn mission(bodies: usize) -> Game {
        let teams: Vec<u8> = std::iter::once(0).chain(std::iter::repeat_n(1, bodies)).collect();
        let mut game = Game::new(field_with_solids(&[], |_| {}), &teams, 1, None, None);
        game.begin_mission(tables(), &[0]);
        game
    }

    fn rule(game: &mut Game) -> &mut MissionRule {
        game.mission.as_mut().expect("a mission")
    }

    /// Plays on until the match is `tick` old.
    fn step_to(game: &mut Game, tick: u32) {
        while game.tick < tick {
            game.step();
        }
    }

    /// Asserts that `place` lives where and as whom the rows `point` and `character` say.
    fn assert_arrived(game: &Game, place: Place, point: usize, character: u8) {
        let (body, point) = (&game.bodies[place], points()[point]);
        assert!(body.alive, "nobody lives at place {place}");
        let at = Vec3::from_array(point.position());
        assert!((body.feet - at).length() < 0.3, "place {place} stands at {:?}, its point is {at:?}", body.feet);
        assert_eq!((body.yaw, body.heal.kit()), (point.yaw(), KITS[usize::from(character)].into()));
    }

    #[test]
    fn a_body_is_nowhere_until_it_enters_and_enters_as_it_was_commanded() {
        let mut game = mission(3);
        let done = rule(&mut game).send(0, 300, spawn(2, 1, HEAVY));
        assert_eq!(done, 450);
        rule(&mut game).enter(2, 600);
        step_to(&mut game, 550);
        assert!(game.bodies[0].alive && (1..=3).all(|place| !game.bodies[place].alive && !rule(&mut game).in_match(place)));
        step_to(&mut game, 600);
        assert_arrived(&game, 2, 1, HEAVY);
        assert!(rule(&mut game).in_match(2) && !rule(&mut game).in_match(1) && !rule(&mut game).in_match(3));
        // Nobody else comes by himself, however long one waits.
        step_to(&mut game, 30_000);
        assert!(!game.bodies[1].alive && !game.bodies[3].alive);
        assert_eq!(rule(&mut game).faults(), []);
    }

    /// The server's own mistake is told where it is made, and not played as a player's entry.
    #[test]
    #[should_panic(expected = "the body at place 2 enters at 350 ms, before its spawn command is whole")]
    fn a_body_does_not_enter_before_its_command_is_whole() {
        let mut game = mission(3);
        let done = rule(&mut game).send(0, 300, spawn(2, 1, HEAVY));
        assert!(done > 350);
        rule(&mut game).enter(2, 350);
        step_to(&mut game, 350);
    }

    /// The game's own rule brings a player back; a body stays where it fell until the server lets it enter, as whom it is by then.
    #[test]
    fn a_dead_body_stays_dead_until_it_enters_again_and_a_player_comes_back() {
        let mut game = mission(1);
        rule(&mut game).send(0, 50, spawn(1, 0, REGULAR));
        rule(&mut game).enter(1, 300);
        step_to(&mut game, 1_000);
        for place in [0, 1] {
            game.kill(place, place, Kill::Own, 1_000);
        }
        step_to(&mut game, 1_050);
        assert!(rule(&mut game).state().held(rule_place(1)) && !rule(&mut game).state().held(rule_place(0)));
        // His next life is commanded while he lies there, as somebody else and from another point.
        rule(&mut game).send(0, 2_000, spawn(1, 2, SCOUT));
        step_to(&mut game, 60_000);
        assert!(game.bodies[0].alive && !game.bodies[1].alive);
        rule(&mut game).enter(1, 60_050);
        step_to(&mut game, 60_050);
        assert_arrived(&game, 1, 2, SCOUT);
        assert!(!rule(&mut game).state().held(rule_place(1)));
    }

    /// The bots read from a world who comes back and when: a body is not among them, for only the server knows.
    #[test]
    fn a_world_names_a_return_for_a_dead_player_alone() {
        let mut game = mission(2);
        rule(&mut game).send(0, 50, spawn(1, 0, REGULAR));
        rule(&mut game).enter(1, 300);
        step_to(&mut game, 1_000);
        for place in [0, 1] {
            game.kill(place, place, Kill::Own, 1_000);
        }
        step_to(&mut game, 1_050);
        let (_, _, _, facts) = game.world_at(1_050).expect("the world after the deaths");
        let back: Vec<Place> = facts.respawns.expect("the stand-in knows them").into_iter().map(|(place, _)| place).collect();
        assert_eq!(back, [0]);
    }

    /// The kept runs are of the game's ticks.
    const _: () = assert!(runs::TICK_MS == TICK_MS);

    /// Plays a kept run in a mission of three bodies, and asserts that every tick of it leaves the world it says.
    fn play(run: &[Tick]) -> Game {
        let mut game = mission(3);
        for tick in run {
            for &event in &tick.events {
                match event {
                    Event::Value { lane, value } => rule(&mut game).send_value(lane.get().into(), tick.ms, value),
                    Event::Enters(place) => rule(&mut game).enter(place.get().into(), tick.ms),
                    Event::Dies(_) => {}
                }
            }
        }
        for tick in run {
            step_to(&mut game, tick.ms);
            for &event in &tick.events {
                if let Event::Dies(place) = event {
                    let place = place.get().into();
                    game.kill(place, place, Kill::Own, tick.ms);
                }
            }
            game.mission_deaths();
            assert_eq!(runs::hex(&rule(&mut game).state().encode()), runs::hex(&tick.world), "after {} ms", tick.ms);
        }
        game
    }

    /// He runs until he is called calm. The server's reckoning, told so for the tick of the command's last value, stays with him.
    #[test]
    fn a_man_called_calm_walks_calmly_from_the_commands_last_tick_on() {
        const RUNS_FROM: u32 = 1_000;
        const CALLED_AT: u32 = 2_000;
        let mut game = mission(1);
        rule(&mut game).send(1, 50, spawn(1, 0, REGULAR));
        rule(&mut game).enter(1, 250);
        step_to(&mut game, RUNS_FROM);
        let (kin, world) = (Kinematics::default(), game.world.clone());
        let stands = &game.bodies[1];
        let mut track = BodyTrack::default();
        let fix = Fix { fall: None, controller: None, gates: None, jump: None, carried: None, time: RUNS_FROM, alive: true, inserted: 1, feet: Some(stands.feet), yaw: stands.yaw, pitch: 0.0, keys: 0, speed: Some(0.0) };
        track.fixed(fix, &kin, Some(&world.grid));
        let calm = Command::Calm { place: rule_place(1), calm: true };
        let last = rule(&mut game).send(1, CALLED_AT, calm);
        track.tell_calm(last, true);
        let mut paces = Vec::new();
        for tick in (RUNS_FROM + TICK_MS..=4_000).step_by(TICK_MS as usize) {
            track.decided(tick, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&world.grid));
            let before = game.bodies[1].feet;
            let apart = track.estimate().expect("a body").feet.distance_xz(before);
            assert!(apart < 0.03, "{apart} m apart at {tick} ms");
            game.inputs[1].push_back((tick, key::FORWARD, (0.0, 0.0), None, Arms::fallback().primary.0));
            game.step();
            paces.push((tick, game.bodies[1].feet.distance_xz(before) / (TICK_MS as f32 / 1_000.0)));
        }
        let pace = |at: u32| paces.iter().find(|&&(tick, _)| tick == at).expect("a tick").1;
        assert!(pace(last - TICK_MS) > 3.0 && (pace(4_000) - 1.55).abs() < 0.05, "{} m/s, then {}", pace(last - TICK_MS), pace(4_000));
    }

    #[test]
    fn a_run_of_commands_leaves_the_worlds_it_says() {
        let mut game = play(&runs::commands());
        let faults: Vec<Fault> = rule(&mut game).faults().iter().map(|&(_, _, fault)| fault).collect();
        let done = Fault::Decided(Verdict::Won);
        assert_eq!(faults, [Fault::Dropped, Fault::DataWithoutCode, done, Fault::NoCommand, Fault::NoBody]);
    }

    #[test]
    fn a_run_of_lives_leaves_the_worlds_it_says() {
        let mut game = play(&runs::lives());
        assert_eq!(rule(&mut game).faults(), []);
        assert_arrived(&game, 1, 0, HEAVY);
        assert_arrived(&game, 2, 2, SCOUT);
    }
}
