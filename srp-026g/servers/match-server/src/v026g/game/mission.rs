//! A mission's people in its match: who comes in now, and what the games are commanded for it
//! ([`mission_rule::Command`]).

use std::sync::Arc;
use std::time::Instant;

use ::mission::map::Position;
use ::mission::{Arrival, Drawn, Name, Seconds};
use mapdata::{Vec3, World, motion};
use mission_rule::{Command, Life, Place, State, Value};
use session::v026g::pvb;
use survarium::v026g::match_msgs::snapshot::Rules;

use super::{Game, RELAY_TAKEN_MS, Settings, TICK_MS};
use crate::v026g::bots::maps::{MapState, Maps};
use crate::v026g::bots::view::still_eye;
use crate::v026g::missions::{Bodies, Entry, Field, Presence, Ways, bots, comes_to, life_at};
use crate::v026g::range_targets::{Body, Shown};
use crate::v026g::registry::Formed;

/// The people of a mission, each told by his place in its list ([`::mission::cast::Cast::men`]).
pub(super) struct People {
    mission: Arc<Drawn>,
    bodies: Bodies,
    /// They come in with the match's first round.
    at_once: Vec<Entry>,
    /// The match's places that are bodies: the first is the first man's.
    places: Vec<usize>,
    came: Vec<Came>,
    /// Whether the story cannot do without him: the cast says so, or the story has brought him.
    needed: Vec<bool>,
    commanded: Commanded,
    /// The waves that the story has sent and that do not come yet.
    sent: Vec<Sent>,
    /// The newest world, until it has been looked at.
    news: Option<News>,
    sight: Sight,
}

/// Whether a man is in the match. The times are the match's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Came {
    No,
    /// His games were told to let him in at this time. No world has shown yet that they did.
    Told(u32),
    /// He came in at this time.
    In(u32),
    /// The story has asked for him, or what his games were sent for his entry got lost. He comes by an entry that no
    /// player sees, and looks for one until this time: a man of a wave among those of his wave at first.
    Looks { until: u32 },
}

/// In milliseconds. A man who looks for an entry unseen for so long and finds none does not come; one whom the story
/// needs takes any point of the map that no player sees, however long that lasts.
const LOOKS_FOR_AN_ENTRY: u32 = 60_000;

/// A wave that comes at a time of the match.
struct Sent {
    at: u32,
    men: Vec<usize>,
    /// The entries that the story names for it, the first of them first.
    from: Vec<Name>,
    /// So long, in milliseconds, only those will do.
    entry_wait: u32,
}

/// Whether no game can change any more what it played at the time `at`, in a world of the time `now`.
fn is_settled(at: u32, now: u32) -> bool {
    now >= at + RELAY_TAKEN_MS
}

/// What the games were commanded and no world has shown yet, each with the time after its last value. A line that
/// carries nothing for a while loses a command, and in a match of one game no other game shows that it is missing.
#[derive(Debug, Default)]
struct Commanded(Vec<(u32, Command)>);

impl Commanded {
    fn add(&mut self, at: u32, command: Command) {
        self.0.retain(|&(_, earlier)| !command.replaces(earlier));
        self.0.push((at, command));
    }

    /// What was commanded for this place does not matter any more.
    fn forget(&mut self, place: usize) {
        self.0.retain(|(_, command)| command.place() != Some(named(place)));
    }

    /// What has to be commanded again, by the rule of a world of this time that the match trusts.
    fn missing(&mut self, time: u32, rule: &State) -> Vec<Command> {
        let settled = self.0.extract_if(.., |(at, _)| is_settled(*at, time));
        let commands = settled.map(|(_, command)| command);
        commands.filter(|&command| !rule.has(command)).collect()
    }
}

/// A world that the match trusts.
struct News {
    time: u32,
    /// By the match's places.
    shown: Vec<Shown>,
    /// The places that are in the match, as a mask. At any other the world shows nobody, whatever it has there: he may
    /// have been let in and have got lost on the way.
    in_match: u32,
    /// The mission's rule. None: it did not read.
    rule: Option<State>,
}

impl News {
    fn has(&self, place: usize) -> bool {
        self.in_match >> place & 1 == 1
    }

    fn of(&self, place: usize) -> Shown {
        let shown = self.shown.get(place).filter(|_| self.has(place));
        shown.copied().unwrap_or(Shown::Unseen)
    }

    /// The living body of this place. None: he is dead, or the world does not say it.
    fn body(&self, place: usize) -> Option<Body> {
        match self.of(place) {
            Shown::Alive(body) => Some(body),
            Shown::Dead | Shown::Unseen => None,
        }
    }
}

impl People {
    /// None: the match is no mission's.
    pub(super) fn of(formed: &Formed, settings: &Settings) -> Option<People> {
        let mission = formed.mission.clone()?;
        let (bodies, at_once) = Bodies::begin(&mission);
        for (man, why) in bodies.out() {
            log::info!("Match {:#x}: the mission's man {man} is not in yet: {why}", formed.match_id);
        }
        let places = formed.places.iter().enumerate();
        let places = places.filter(|(_, place)| place.driven);
        let mut sight = Sight {
            maps: settings.maps.clone(),
            project: pvb::bot_project(formed.played.map()),
            map: None,
            match_id: formed.match_id,
            is_wait_told: false,
        };
        if sight.maps.is_none() {
            sight.has_none("the server has no map data");
        }
        let men = mission.cast.men().into_iter();
        let needed = men.map(|man| man.character.is_some_and(|character| character.needed.is_some()));
        let needed: Vec<bool> = needed.collect();
        Some(People {
            came: vec![Came::No; needed.len()],
            needed,
            commanded: Commanded::default(),
            sent: Vec::new(),
            mission,
            bodies,
            at_once,
            places: places.map(|(index, _)| index).collect(),
            news: None,
            sight,
        })
    }

    /// A world that the match trusts, of this time: each place as it shows it, and its rules.
    pub(super) fn world(&mut self, time: u32, shown: Vec<Shown>, rules: &Rules) {
        self.news = Some(News {
            time,
            shown,
            in_match: rules.timelimit.players_mask,
            rule: rules.mission,
        });
    }

    /// The story wants these men in the match from this time on, at this place or where each of them belongs. Nothing
    /// changes for one who has a body already, waits for one or is dead.
    pub(super) fn bring(&mut self, men: &[usize], at: Option<&Arrival>, time: u32) {
        let all = self.mission.cast.men();
        for &man in men {
            let points = comes_to(&self.mission, &all[man], at);
            let until = time + LOOKS_FOR_AN_ENTRY;
            self.looks_for_an_entry(man, points.to_vec(), Ways::Entries, until, time);
        }
    }

    /// The story sends the wave of this number at the time `time`. Its men are on their way from now on, and each comes in
    /// at the first of these entries that lets him in; after `entry_wait` at any other too. A wave comes once.
    pub(super) fn send(&mut self, wave: u16, from: &[Name], after: Option<Seconds>, entry_wait: Seconds, time: u32) {
        let men = self.mission.cast.men().into_iter().enumerate();
        let men = men.filter(|(_, man)| man.wave == Some(wave)).map(|(man, _)| man);
        let men: Vec<usize> = men.filter(|&man| self.bodies.presence(man) == Presence::Awaited).collect();
        if men.is_empty() {
            log::error!("The story sends the mission's wave {wave} at {time} ms, and nobody of it is left to come");
            return;
        }
        for &man in &men {
            self.bodies.call(man);
        }
        let at = time.saturating_add(after.map_or(0, millis));
        self.sent.push(Sent { at, men, from: from.to_vec(), entry_wait: millis(entry_wait) });
    }

    /// Each man of the waves whose time has come, by `now`, looks for one of his wave's entries.
    fn waves_come(&mut self, now: u32) {
        let due: Vec<Sent> = self.sent.extract_if(.., |wave| wave.at <= now).collect();
        for Sent { at, men, from, entry_wait } in due {
            for man in men {
                self.looks_for_an_entry(man, from.clone(), Ways::AsNamed, at.saturating_add(entry_wait), at);
            }
        }
    }

    fn looks_for_an_entry(&mut self, man: usize, at: Vec<Name>, ways: Ways, until: u32, time: u32) {
        if self.bodies.bring(man, at, ways) {
            log::info!("The story brings the mission's man {man} at {time} ms: he waits for an entry");
            self.needed[man] = true;
            self.came[man] = Came::Looks { until };
        }
    }

    /// Whether somebody comes in as soon as a world shows that he can, or a world has to show what the games have.
    pub(super) fn need_world(&self) -> bool {
        let is_asked_in = self.came.iter().any(|came| matches!(came, Came::Told(_)));
        let is_waiting = self.bodies.is_anybody_waiting() && self.sight.maps.is_some();
        is_asked_in || !self.commanded.0.is_empty() || is_waiting
    }

    /// What is commanded again now, and who comes in, to stand there at the time `enters`. `present`: by the match's
    /// places, whether somebody has entered there and not left.
    fn round(&mut self, present: &[bool], enters: u32) -> (Vec<Command>, Vec<Entry>) {
        let mut again = Vec::new();
        let mut entries = std::mem::take(&mut self.at_once);
        self.waves_come(enters);
        if let Some(news) = self.news.take() {
            self.see_who_came(&news);
            self.see_the_dead(&news);
            if let Some(rule) = &news.rule {
                again = self.commanded.missing(news.time, rule);
            }
            entries.extend(self.come_unseen(&news, present, enters));
        }
        (again, entries)
    }

    /// Whoever was asked in and is not there at a time that no game can change any more, comes again. He is given a new
    /// life then, and his old one would only hold it up.
    fn see_who_came(&mut self, news: &News) {
        for (man, came) in self.came.iter_mut().enumerate() {
            match *came {
                Came::Told(at) if news.has(self.places[man]) => {
                    *came = Came::In(at);
                    self.bodies.came(man);
                }
                Came::Told(at) if is_settled(at, news.time) => {
                    log::warn!("The mission's man {man} was to enter at {at} ms and did not: he comes again");
                    *came = Came::Looks { until: news.time + LOOKS_FOR_AN_ENTRY };
                    self.bodies.lost(man);
                    self.commanded.forget(self.places[man]);
                }
                Came::Looks { until } if news.time > until => {
                    let has_named_entries = self.bodies.ways(man) == Some(Ways::AsNamed);
                    if has_named_entries {
                        log::info!("The mission's man {man} finds none of his wave's entries unseen: he comes by any");
                        self.bodies.open(man, Ways::Entries);
                        *came = Came::Looks { until: news.time + LOOKS_FOR_AN_ENTRY };
                    } else if self.needed[man] {
                        log::error!("The mission's man {man} finds no entry unseen: he comes at any point that is");
                        self.bodies.open(man, Ways::AnyPoint);
                        *came = Came::No;
                    } else {
                        log::error!("The mission's man {man} found no entry unseen: he does not come");
                        self.bodies.gone(man);
                        *came = Came::No;
                    }
                }
                Came::No | Came::Told(_) | Came::In(_) | Came::Looks { .. } => {}
            }
        }
    }

    fn see_the_dead(&mut self, news: &News) {
        for (man, came) in self.came.iter().enumerate() {
            let came = matches!(*came, Came::Told(at) | Came::In(at) if news.time > at);
            if came && news.of(self.places[man]) == Shown::Dead {
                self.bodies.gone(man);
            }
        }
    }

    /// Nobody comes while the world does not say where a player is, or the map is not there to say what he could see.
    fn come_unseen(&mut self, news: &News, present: &[bool], enters: u32) -> Vec<Entry> {
        if !self.bodies.is_anybody_waiting() {
            return Vec::new();
        }
        let is_player = |place: &usize| !self.places.contains(place);
        let players: Vec<usize> = (0..present.len()).filter(is_player).collect();
        let is_lost = |&player: &usize| present[player] && news.of(player) == Shown::Unseen;
        if players.iter().any(is_lost) {
            return Vec::new();
        }
        let Some(map) = self.sight.map() else {
            return Vec::new();
        };
        let by_then = enters.saturating_sub(news.time) as f32 / 1000.0;
        let players = players.into_iter().filter_map(|player| news.body(player));
        self.bodies.round(&Field {
            map: &self.mission.map,
            players: players.flat_map(|player| can_be_at(&map, feet(&player), by_then)).map(position).collect(),
            sees: &|player, man| sees(&map, player, man),
            men: self.places.iter().map(|&place| Some(position(feet(&news.body(place)?)))).collect(),
        })
    }
}

/// As the match counts time. What is too long for that never comes.
fn millis(time: Seconds) -> u32 {
    u32::try_from(time.duration().as_millis()).unwrap_or(u32::MAX)
}

fn feet(body: &Body) -> Vec3 {
    let [x, y, z] = body.feet;
    Vec3::new(x, y, z)
}

fn position(at: Vec3) -> Position {
    let [x, y, z] = [at.x, at.y, at.z].map(f64::from);
    Position { x, y, z }
}

/// In metres: a player's way is followed so far at a time.
const STEP: f32 = 1.0;
/// What a player sees on his way is asked at its end and at every so many steps before.
const STEPS_APART: usize = 3;
/// So many ways lie evenly round a player.
const WAYS: u8 = 8;
/// In metres a second: no player is faster, with all at once that makes him faster: a skill, a booster, a light weapon, an
/// artefact, a drug and what he wears.
const FASTEST: f32 = 1.5 * motion::SPRINT_MS;

/// Where a player can be within so many seconds: where he stands, and along every way round him, as far as a wall or an
/// edge. What he does now says nothing of it: he can start, stop and turn at any time.
fn can_be_at(map: &World, from: Vec3, seconds: f32) -> Vec<Vec3> {
    let steps = (FASTEST * seconds / STEP).ceil() as usize;
    let mut places = vec![from];
    for way in 0..WAYS {
        let (z, x) = (std::f32::consts::TAU * f32::from(way) / f32::from(WAYS)).sin_cos();
        let step = |at: &Vec3| goes_on(map, *at, Vec3::new(x, 0.0, z) * STEP);
        let way: Vec<Vec3> = std::iter::successors(step(&from), step).take(steps).collect();
        places.extend(way.iter().rev().step_by(STEPS_APART));
    }
    places
}

/// Where a step takes whoever stands `at`. None: a wall is in the way, or there is no floor.
fn goes_on(map: &World, at: Vec3, step: Vec3) -> Option<Vec3> {
    let next = at + step;
    let floor = map.grid.locate(next, STEP / 2.0)?;
    let next = Vec3::new(next.x, map.grid.position(floor).y, next.z);
    let is_free = map.sight.visible(still_eye(at, false), still_eye(next, false));
    is_free.then_some(next)
}

/// What players could see on the match's map: the sight data that the server's bots have of it.
struct Sight {
    /// None: the server has none of the map.
    maps: Option<Arc<Maps>>,
    project: &'static str,
    map: Option<Arc<World>>,
    match_id: u32,
    is_wait_told: bool,
}

impl Sight {
    /// None until the map is read.
    fn map(&mut self) -> Option<Arc<World>> {
        if self.map.is_none() {
            match self.maps.as_ref()?.get(self.project) {
                MapState::Ready(base) => self.map = Some(base.world.clone()),
                MapState::Loading => {}
                MapState::Waiting(why) if !self.is_wait_told => {
                    log::warn!(
                        "Match {:#x}: its map {} waits ({why}): nobody of its mission comes in until it is read",
                        self.match_id,
                        self.project
                    );
                    self.is_wait_told = true;
                }
                MapState::Waiting(_) => {}
                MapState::Absent(why) => self.has_none(&why),
                MapState::NotPrebuilt(why) => self.has_none(&why.to_string()),
            }
        }
        self.map.clone()
    }

    /// Nobody can tell what a player sees, so nobody comes in while players are about.
    fn has_none(&mut self, why: &str) {
        log::error!(
            "Match {:#x}: {}: {why}: nobody of its mission comes in after the start",
            self.match_id,
            self.project
        );
        self.maps = None;
    }
}

/// In metres above a man's feet: his shins, his chest and the top of his head.
const PARTS: [f32; 3] = [0.3, 1.2, 1.75];
/// In metres: his shoulders to the left and to the right of his middle.
const SHOULDERS: [f32; 3] = [-0.3, 0.0, 0.3];

/// Whether a player who stands at the first place has a clear line to any part of a man at the second.
fn sees(map: &World, player: Position, man: Position) -> bool {
    let [player, man] = [player, man].map(|at| Vec3::new(at.x as f32, at.y as f32, at.z as f32));
    let eyes = still_eye(player, false);
    let line = man - player;
    let length = line.x.hypot(line.z).max(f32::EPSILON);
    let aside = Vec3::new(-line.z / length, 0.0, line.x / length);
    let mut of_him = PARTS.iter().flat_map(|&up| {
        let middle = man + Vec3::new(0.0, up, 0.0);
        SHOULDERS.map(|shoulder| middle + aside * shoulder)
    });
    of_him.any(|part| map.sight.visible(eyes, part))
}

/// The life with which the body at `index` comes in at this point of its mission's map. None: its games could not begin
/// it, and a body that is in a match without a life ends every game of it, so this one stays out.
fn life_of(formed: &Formed, index: usize, at: &Name) -> Option<Life> {
    let mission = formed.mission.as_ref()?;
    let life = life_at(&mission.map, at, &formed.profiles[index]);
    let life = life.inspect_err(|why| {
        log::error!("Match {:#x}: player {index}, a body of the mission, stays out: {why}", formed.match_id);
    });
    life.ok()
}

impl Game {
    /// Lets in whoever of a mission's people comes now.
    pub(super) fn let_people_in(&mut self, now: Instant) {
        let Some(mut people) = self.people.take() else {
            return;
        };
        let is_in = |index: usize| self.came_in(index) && !self.has_left(index);
        let present: Vec<bool> = (0..self.players()).map(is_in).collect();
        let enters = self.own_values_from(0, now) + Command::SPAWN_TICKS * TICK_MS;
        let (again, entries) = people.round(&present, enters);
        for command in again {
            log::warn!("Match {:#x}: the games did not get {command:?}: it is sent again", self.id);
            self.command(&mut people, command, now);
        }
        for Entry { man, at } in entries {
            let place = people.places[man];
            let Some(life) = life_of(&self.formed, place, &at) else {
                people.bodies.gone(man);
                continue;
            };
            let command = Command::Spawn { place: named(place), life };
            let has_life = self.command(&mut people, command, now);
            let enters = self.roster_change(None, place, true, has_life, now);
            people.came[man] = Came::Told(enters);
            if let Some(walkers) = self.walkers.as_mut() {
                walkers.bots.give_post(place, Some(bots::post(&people.mission, man, &at)));
            }
            log::info!(
                "Match {:#x}: the mission's man {man} enters at '{at}' at {enters} ms, as player {place}",
                self.id
            );
        }
        self.people = Some(people);
    }

    /// Commands the games. Gives the time after the last value of the command: a body whose life it is may enter then.
    fn command(&mut self, people: &mut People, command: Command, now: Instant) -> u32 {
        let lane = lane_of(command, &people.places);
        let after = self.relay_own(lane, command.values().map(Value::byte), 0, now);
        people.commanded.add(after, command);
        after
    }
}

/// The place on whose lane the games are told of a command: the one that it is about, or else a body's. A player's game
/// that comes back is not told what lies on its own player's lane.
fn lane_of(command: Command, bodies: &[usize]) -> usize {
    let own = command.place().map(|place| usize::from(place.get()));
    own.or(bodies.first().copied()).unwrap_or(0)
}

/// The match's place at `index`, as a command names it.
fn named(index: usize) -> Place {
    let place = u8::try_from(index).ok().and_then(Place::new);
    place.expect("a match has no more places than a command can name")
}

#[cfg(test)]
mod tests {
    use mission_rule::{CharacterRow, PointRow, Verdict};

    use super::*;

    fn spawn(place: usize, point: u16) -> Command {
        let point = PointRow::new(point).expect("a row");
        let character = CharacterRow::new(0).expect("a row");
        Command::Spawn { place: named(place), life: Life { point, character } }
    }

    /// The people of the kept mission in a match of one player, who has place 0.
    fn people() -> People {
        let mission = mission_content::kept_mission();
        let level = mission.head.difficulties[0].clone();
        let mission = mission.for_match(&level, 1).expect("its own level").draw(&mut |_| 0);
        let (bodies, at_once) = Bodies::begin(&mission);
        let men = mission.cast.men().len();
        People {
            mission: Arc::new(mission),
            bodies,
            at_once,
            places: (1..=men).collect(),
            came: vec![Came::No; men],
            needed: vec![false; men],
            commanded: Commanded::default(),
            sent: Vec::new(),
            news: None,
            sight: Sight { maps: None, project: "", map: None, match_id: 0, is_wait_told: false },
        }
    }

    /// A wave is sent for 5 s later and may wait 20 s at its own entries. Its men are awaited until then, and on their way
    /// from the moment at which it is sent.
    #[test]
    fn a_wave_comes_at_its_time_by_its_own_entries_and_later_by_any() {
        let mut people = people();
        let men = people.mission.cast.men().into_iter().enumerate();
        let men: Vec<usize> = men.filter(|(_, man)| man.wave == Some(0)).map(|(man, _)| man).collect();
        assert!(!men.is_empty());
        let all = |people: &People, presence, ways| {
            men.iter().all(|&man| (people.bodies.presence(man), people.bodies.ways(man)) == (presence, ways))
        };
        let nobody_is_in = |time| News { time, shown: Vec::new(), in_match: 0, rule: None };
        let bridge = [Name::new("bridge").expect("a name")];
        let mut send = |people: &mut People| people.send(0, &bridge, Some(Seconds(5.0)), Seconds(20.0), 10_000);
        assert!(all(&people, Presence::Awaited, None));
        send(&mut people);
        people.waves_come(14_999);
        assert!(all(&people, Presence::Coming, None));
        people.waves_come(15_000);
        assert!(all(&people, Presence::Coming, Some(Ways::AsNamed)));
        people.see_who_came(&nobody_is_in(35_000));
        assert!(all(&people, Presence::Coming, Some(Ways::AsNamed)));
        people.see_who_came(&nobody_is_in(35_001));
        assert!(all(&people, Presence::Coming, Some(Ways::Entries)));
        send(&mut people);
        assert!(people.sent.is_empty(), "nobody of it is left to come");
    }

    fn played(commands: &[Command]) -> State {
        let mut rule = State::EMPTY;
        for value in commands.iter().flat_map(|command| command.values()) {
            rule.step(named(0), value);
        }
        rule
    }

    #[test]
    fn a_command_goes_on_the_lane_of_its_place_and_the_verdict_on_a_bodys() {
        assert_eq!(lane_of(spawn(5, 7), &[2, 3, 4, 5]), 5);
        assert_eq!(lane_of(Command::End(Verdict::Won), &[2, 3, 4, 5]), 2);
    }

    #[test]
    fn a_command_that_the_settled_world_does_not_have_is_missing_once() {
        let (has, lacks) = (spawn(4, 7), Command::End(Verdict::Won));
        let rule = played(&[has]);
        let mut commanded = Commanded::default();
        commanded.add(5_000, has);
        commanded.add(5_100, lacks);
        assert_eq!(commanded.missing(5_100 + RELAY_TAKEN_MS - 1, &rule), [], "it may still come");
        assert_eq!(commanded.missing(5_100 + RELAY_TAKEN_MS, &rule), [lacks]);
        assert_eq!(commanded.missing(60_000, &rule), [], "whoever sends it again adds it again");
    }

    #[test]
    fn what_a_newer_command_replaced_is_not_missing() {
        let (first, second, other) = (spawn(4, 7), spawn(4, 8), spawn(5, 7));
        let mut commanded = Commanded::default();
        for command in [first, other, second] {
            commanded.add(5_000, command);
        }
        assert_eq!(commanded.missing(60_000, &played(&[other])), [second]);
    }
}
