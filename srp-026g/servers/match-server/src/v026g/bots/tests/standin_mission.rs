//! A mission as the stand-in plays it: the rule's own crate, `mission_rule`, stepped as the match server steps its copy. Nothing of the
//! rule is written here; here are the commands on their way, and who is in the match.
//!
//! Every place that is no player's is a body, out of the match until the server lets it enter. A body enters where its last spawn command
//! says and as whom it says, once for each such command, and not at all while none waits for it; it stays dead after a death, until it has
//! left and enters again. A player spawns by the game's own rule.
//!
//! A tick, in its order:
//! 0. the squad's step: who of the players falls, is helped up or dies;
//! 1. who enters and who leaves;
//! 2. the values that stand for it, lane by lane; who goes calmly;
//! 3. everybody's move, shot and death, as in any match;
//! 4. the deaths told to the rule.
//!
//! What a mission is to have and its rule has not yet: a checkpoint, where the players come back. Here they come back where they began
//! ([`MissionRule::players_begin_at`]) or, if nobody said where that is, where their team does.

use std::collections::VecDeque;

use mapdata::Vec3;
use mission_rule::tables::{Character, Point};
use mission_rule::{Act, Alive, Blow, CalmPace, Command, Entry, Fault, Member, PLACES, Place as RulePlace, Stance, State, Stepped, Tables, Value, looks_past};
use survarium::v026g::match_msgs::TICK_MS;

use super::super::view::Place;
use super::standin::{Game, Kill};
use crate::v026g::drive::key;

/// What a player who was helped up has of his health. The game gives a part of it back; which, is a choice here.
const RISEN_HEALTH: f32 = 0.5;

/// What a place is to the match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Presence {
    /// It has not entered: nobody is there.
    Out,
    In,
    /// Whoever lived there lies dead, and the rule knows it.
    Dead,
}

/// What the server tells of a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    Enters,
    Leaves,
}

/// What becomes of a place whose entry or leave is played.
#[derive(Clone, Copy, Debug)]
enum Moved {
    /// A player: his spawn is the game's own.
    Player,
    Body(Point, Character),
    Left,
}

/// The rule of a mission match, and what the server has sent it.
#[derive(Clone, Debug)]
pub(crate) struct MissionRule {
    tables: Tables,
    state: State,
    /// By lane, the values that no tick has played yet, each with its own.
    lanes: Vec<VecDeque<(u32, Value)>>,
    /// The entries and leaves no tick has played yet, in the order of their ticks.
    changes: VecDeque<(u32, Place, Change)>,
    /// By place.
    presence: Vec<Presence>,
    /// Where the players begin, one after another.
    starts: Vec<Point>,
    /// The values that the server never sends, each with its tick and its lane: a fault of whoever sent it.
    faults: Vec<(u32, Place, Fault)>,
}

fn rule_place(place: Place) -> RulePlace {
    RulePlace::of_index(place).expect("a place of the match")
}

impl MissionRule {
    /// The rule of a match of `places` places, of which `players` are in it from its start.
    fn new(tables: Tables, places: usize, players: &[Place]) -> Self {
        Self {
            tables,
            state: State::EMPTY,
            lanes: vec![VecDeque::new(); usize::from(PLACES)],
            changes: VecDeque::new(),
            starts: Vec::new(),
            presence: (0..places).map(|place| if players.contains(&place) { Presence::In } else { Presence::Out }).collect(),
            faults: Vec::new(),
        }
    }

    pub(crate) fn players_begin_at(&mut self, starts: Vec<Point>) {
        self.starts = starts;
    }

    /// Where the player at `place` begins; none for a body.
    pub(super) fn start_of(&self, place: Place) -> Option<Point> {
        let is_player = self.state.life(rule_place(place)).is_none();
        is_player.then(|| self.starts.iter().cycle().nth(place).copied()).flatten()
    }

    /// `command` goes out on `lane`, its first value for the tick `first` and one a tick from there. The tick of its last value.
    pub(crate) fn send(&mut self, lane: Place, first: u32, command: Command) -> u32 {
        for (tick, value) in (first..).step_by(TICK_MS as usize).zip(command.values()) {
            self.send_value(lane, tick, value);
        }
        self.lanes[lane].back().map_or(first, |&(tick, _)| tick)
    }

    /// One value on `lane` for `tick`. A game keeps one value a lane and tick, so it comes after all that are on their way there.
    pub(crate) fn send_value(&mut self, lane: Place, tick: u32, value: Value) {
        let values = &mut self.lanes[lane];
        assert!(values.back().is_none_or(|&(last, _)| last < tick), "lane {lane} has a value for {tick} ms or later already");
        values.push_back((tick, value));
    }

    /// The server lets `place` enter the match at `tick`.
    pub(crate) fn enter(&mut self, place: Place, tick: u32) {
        self.change(place, tick, Change::Enters);
    }

    /// The server takes `place` out of the match at `tick`.
    pub(crate) fn leave(&mut self, place: Place, tick: u32) {
        self.change(place, tick, Change::Leaves);
    }

    fn change(&mut self, place: Place, tick: u32, change: Change) {
        assert!(self.changes.back().is_none_or(|&(last, ..)| last <= tick), "{change:?} at {tick} ms after a later one");
        self.changes.push_back((tick, place, change));
    }

    /// What the world holds of the rule.
    pub(crate) fn state(&self) -> &State {
        &self.state
    }

    /// Whether `place` is in the match: a body before its entry and after its leave is not.
    pub(crate) fn in_match(&self, place: Place) -> bool {
        self.presence[place] != Presence::Out
    }

    fn is_player(&self, place: Place) -> bool {
        self.state.life(rule_place(place)).is_none() && self.in_match(place)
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
                if let Stepped::Fault(fault) = self.state.step(&self.tables, tick, rule_place(lane), value) {
                    self.faults.push((tick, lane, fault));
                }
            }
        }
    }

    /// The entries and leaves of `tick` played: whom they moved. Whoever is in the match does not enter it, and the rule says who comes.
    fn play_changes(&mut self, tick: u32) -> Vec<(Place, Moved)> {
        let mut moved = Vec::new();
        while let Some((_, place, change)) = self.changes.pop_front_if(|&mut (at, ..)| at <= tick) {
            let how = match change {
                Change::Enters if self.in_match(place) => continue,
                Change::Enters => match self.state.entry(rule_place(place), &self.tables) {
                    Entry::Nobody => continue,
                    Entry::Player(_) => Moved::Player,
                    Entry::Body { point, character, .. } => Moved::Body(point, character),
                },
                Change::Leaves => Moved::Left,
            };
            if change == Change::Enters {
                self.presence[place] = Presence::In;
                self.state.entered(rule_place(place));
            } else {
                self.presence[place] = Presence::Out;
                self.state.left(rule_place(place), None);
            }
            moved.push((place, how));
        }
        moved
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

    /// Whether a mission's rule takes this death over: a player who is hit dead while a mate is in the match lives until the
    /// squad's next step says what he does.
    pub(super) fn squad_puts_off(&mut self, target: Place, killer: Place) -> bool {
        let Some(mission) = self.mission.as_mut() else { return false };
        let players = (0..self.bodies.len()).filter(|&place| mission.is_player(place)).count();
        if players < 2 || !mission.is_player(target) {
            return false;
        }
        if !self.bodies[target].hit_dead {
            self.bodies[target].hit_dead = true;
            let by = (killer != target).then(|| rule_place(killer));
            mission.state.hit_dead(rule_place(target), Blow { by, ..Blow::default() });
        }
        true
    }

    /// Whether the squad's rule holds the body at `place`: it neither acts nor is hit.
    pub(crate) fn is_held(&self, place: Place) -> bool {
        self.mission.as_ref().is_some_and(|mission| {
            mission.state.holds(&mission.tables, rule_place(place), self.bodies[place].hit_dead)
        })
    }

    /// The squad's step of the tick, from the world as the tick finds it: who falls, gets up or dies.
    fn mission_squad(&mut self) {
        let Some(mission) = &self.mission else { return };
        let members: [Member; PLACES as usize] = std::array::from_fn(|place| self.member(mission, place));
        let tick = self.tick;
        let Some(mission) = self.mission.as_mut() else { return };
        let actions = mission.state.step_squad(&mission.tables, tick, &members);
        for place in 0..self.bodies.len() {
            match actions.act(rule_place(place)) {
                // As the game does (patch 609): he is made whole as the help is done, and a hit reaches him as he gets up.
                Some(Act::Rise) => {
                    let body = &mut self.bodies[place];
                    (body.hit_dead, body.health) = (false, RISEN_HEALTH);
                }
                Some(Act::Die) => {
                    self.bodies[place].hit_dead = false;
                    let blow = actions.blow(rule_place(place));
                    let killer = blow.and_then(|blow| blow.by).map_or(place, |by| usize::from(by.get()));
                    let kind = if killer == place { Kill::Own } else { Kill::Enemy };
                    self.dies(place, killer, kind, tick);
                }
                Some(Act::Fall | Act::Stand) | None => {}
            }
        }
    }

    /// The place as the squad's rule is told of it.
    fn member(&self, mission: &MissionRule, place: Place) -> Member {
        let Some(body) = self.bodies.get(place).filter(|_| mission.in_match(place)) else {
            return Member::Absent;
        };
        if !body.alive {
            return Member::Dead;
        }
        let (eye, look) = (Game::eye(body), Game::use_dir(body));
        let is_looked_at = |other: &Place| {
            let lies = matches!(mission.state.stance(rule_place(*other)), Stance::Down { .. });
            let feet = self.bodies[*other].feet;
            lies && looks_past(eye.to_array(), look.to_array(), feet.to_array()).is_some()
                && self.world.sight.visible(eye, feet + Vec3::new(0.0, 0.5, 0.0))
        };
        let uses = (body.keys & key::USE != 0).then(|| (0..self.bodies.len()).find(is_looked_at)).flatten();
        let (medkits, military) = body.heal.medkits();
        Member::Alive(Alive {
            hit_dead: body.hit_dead,
            feet: body.feet.to_array(),
            ahead: super::super::kin::forward(body.yaw),
            uses: uses.map(rule_place),
            // Its world has no walls to speak of between the two who help and are helped.
            room: true,
            medkit: medkits + military > 0,
        })
    }

    /// Before the players' step: who enters and who leaves, and the commands of the tick.
    pub(super) fn mission_tick(&mut self) {
        self.mission_squad();
        // Those a zone killed after the step before.
        self.mission_deaths();
        let Some(mission) = self.mission.as_mut() else { return };
        let moved = mission.play_changes(self.tick);
        mission.play_values(self.tick);
        for (place, how) in moved {
            match how {
                Moved::Player => self.spawn(place),
                Moved::Body(point, character) => self.arrive(place, point, character),
                Moved::Left => self.bodies[place].alive = false,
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
    fn arrive(&mut self, place: Place, point: Point, character: Character) {
        self.bodies[place].heal.kit_next = usize::from(character.kit.get());
        self.begin_life_at(place, point);
    }

    pub(super) fn begin_life_at(&mut self, place: Place, point: Point) {
        let at = Vec3::from_array(point.position());
        let floor = self.floor_of_spawn(at, at);
        self.revive(place, floor, point.yaw());
    }
}

#[cfg(test)]
mod tests {
    use mission_rule::runs::{self, Event, Tick};
    use mission_rule::tables::Kit;
    use mission_rule::{CharacterRow, Comes, Life, PointRow, Verdict};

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
        let tables = Tables::of(runs::bodies(), &points(), &characters, &[]);
        tables.and_then(|tables| tables.with_motions(&runs::motions())).expect("rows that a life can name")
    }

    fn spawn(place: Place, point: u16, character: u8) -> Command {
        let life = Life { point: PointRow::new(point).expect("a row"), character: CharacterRow::new(character).expect("a row") };
        Command::Spawn { place: rule_place(place), life, comes: Comes::New }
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

    /// The entry of a tick is played before its values, so the tick of the last one is still too early.
    #[test]
    fn nobody_enters_before_his_command_is_whole() {
        let mut game = mission(3);
        let done = rule(&mut game).send(0, 300, spawn(2, 1, HEAVY));
        for tick in [350, done] {
            rule(&mut game).enter(2, tick);
        }
        step_to(&mut game, done);
        assert!(!rule(&mut game).in_match(2) && !game.bodies[2].alive);
        rule(&mut game).enter(2, done + TICK_MS);
        step_to(&mut game, done + TICK_MS);
        assert_arrived(&game, 2, 1, HEAVY);
    }

    /// The game's own rule brings a player back; a body stays where it fell until the server takes it out and lets it enter, as whom it is
    /// by then.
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
        assert!(!game.bodies[1].alive, "he lies there yet");
        rule(&mut game).leave(1, 60_100);
        rule(&mut game).enter(1, 60_150);
        step_to(&mut game, 60_150);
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
                    Event::Leaves(place) => rule(&mut game).leave(place.get().into(), tick.ms),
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
        let calm = Command::Calm { place: rule_place(1), calm: Some(CalmPace::Walk) };
        let last = rule(&mut game).send(1, CALLED_AT, calm);
        track.tell_calm(last, Some(CalmPace::Walk));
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
        // Place 1 is a player's: neither calm nor a motion is for him. Place 2 is told a motion before he is calm, and one that
        // the match has not.
        let (calm, motion) = (Fault::NoLife, Fault::NoLife);
        let first = [Fault::Dropped, Fault::DataWithoutCode, done, Fault::NoCommand];
        assert_eq!(faults, [&first[..], &[calm, Fault::NotCalm, Fault::NoMotion, motion]].concat());
    }

    #[test]
    fn a_run_of_lives_leaves_the_worlds_it_says() {
        let mut game = play(&runs::lives());
        assert_eq!(rule(&mut game).faults(), []);
        assert_arrived(&game, 1, 0, HEAVY);
        assert_arrived(&game, 2, 2, SCOUT);
    }

    #[test]
    fn a_run_of_entries_leaves_the_worlds_it_says() {
        let mut game = play(&runs::entries());
        assert_eq!(rule(&mut game).faults(), []);
        assert_arrived(&game, 1, 1, SCOUT);
        assert!(game.bodies[0].alive, "the player has come back");
    }
}
