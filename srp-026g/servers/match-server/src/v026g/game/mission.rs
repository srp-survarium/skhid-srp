//! A mission's people in its match: who comes in now, and what the games are commanded for it
//! ([`mission_rule::Command`]).

use std::sync::Arc;
use std::time::Instant;

use ::mission::map::Position;
use ::mission::{Drawn, Name};
use mapdata::{Vec3, World, motion};
use mission_rule::{Command, Life, Place, Value};
use session::v026g::pvb;

use super::{Game, Settings, TICK_MS};
use crate::v026g::bots::maps::{MapState, Maps};
use crate::v026g::bots::view::still_eye;
use crate::v026g::missions::{Bodies, Entry, Field, life_at};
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
    /// When each man came in, on the match's clock. None: he has not.
    since: Vec<Option<u32>>,
    /// The newest world, until it has been looked at.
    news: Option<News>,
    sight: Sight,
}

/// A world that the match trusts.
struct News {
    time: u32,
    /// By the match's places.
    shown: Vec<Shown>,
    /// The places that are in the match, as a mask. At any other the world shows nobody, whatever it has there: he may
    /// have been let in and have got lost on the way.
    in_match: u32,
}

impl News {
    fn of(&self, place: usize) -> Shown {
        let shown = self.shown.get(place).filter(|_| self.in_match >> place & 1 == 1);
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
        Some(People {
            since: vec![None; mission.cast.men().len()],
            mission,
            bodies,
            at_once,
            places: places.map(|(index, _)| index).collect(),
            news: None,
            sight,
        })
    }

    /// A world that the match trusts, of this time: each place as it shows it, and a mask of those in the match.
    pub(super) fn world(&mut self, time: u32, shown: Vec<Shown>, in_match: u32) {
        self.news = Some(News { time, shown, in_match });
    }

    /// Whether somebody comes in as soon as a world shows that he can.
    pub(super) fn need_world(&self) -> bool {
        self.bodies.is_anybody_waiting() && self.sight.maps.is_some()
    }

    /// Who comes in now, to stand there at the time `enters`. `present`: by the match's places, whether somebody has
    /// entered there and not left.
    fn round(&mut self, present: &[bool], enters: u32) -> Vec<Entry> {
        let mut entries = std::mem::take(&mut self.at_once);
        if let Some(news) = self.news.take() {
            self.see_the_dead(&news);
            entries.extend(self.come_unseen(&news, present, enters));
        }
        entries
    }

    fn see_the_dead(&mut self, news: &News) {
        for (man, since) in self.since.iter().enumerate() {
            let came = since.is_some_and(|since| news.time > since);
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
        let men = self.places.iter().take(self.since.len());
        self.bodies.round(&Field {
            map: &self.mission.map,
            players: players.flat_map(|player| can_be_at(&map, &player, by_then)).map(position).collect(),
            sees: &|player, man| sees(&map, player, man),
            men: men.map(|&place| Some(position(feet(&news.body(place)?)))).collect(),
        })
    }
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
/// In radians: so far aside from his way of now a player may go on.
const ASIDE: [f32; 3] = [-0.4, 0.0, 0.4];

/// Where a player can be within so many seconds: where he stands, and along the way that his keys take him, straight on
/// and a little to both sides, as far as a wall or an edge.
fn can_be_at(map: &World, player: &Body, seconds: f32) -> Vec<Vec3> {
    let from = feet(player);
    let mut places = vec![from];
    let local = motion::target_local(player.keys, 1.0);
    let by_keys = local[0].hypot(local[1]);
    if by_keys == 0.0 {
        return places;
    }
    let speed = player.speed.unwrap_or(0.0).max(by_keys);
    let steps = (speed * seconds / STEP).ceil() as usize;
    for aside in ASIDE {
        let [x, z] = motion::to_world(local, player.yaw + aside).map(|metres| metres / by_keys * STEP);
        let step = |at: &Vec3| goes_on(map, *at, Vec3::new(x, 0.0, z));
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
        for Entry { man, at } in people.round(&present, enters) {
            let place = people.places[man];
            let Some(life) = life_of(&self.formed, place, &at) else {
                people.bodies.gone(man);
                continue;
            };
            let has_life = self.command_life(place, life, now);
            let enters = self.roster_change(None, place, true, has_life, now);
            people.since[man] = Some(enters);
            log::info!(
                "Match {:#x}: the mission's man {man} enters at '{at}' at {enters} ms, as player {place}",
                self.id
            );
        }
        self.people = Some(people);
    }

    /// Commands the next life of the body at `index`, by its own place's values. Gives the first time at which it may
    /// enter the match: every game has the whole command by then.
    fn command_life(&mut self, index: usize, life: Life, now: Instant) -> u32 {
        let place = u8::try_from(index).ok().and_then(Place::new);
        let place = place.expect("a match has no more places than a command can name");
        let command = Command::Spawn { place, life };
        self.relay_own(index, command.values().map(Value::byte), 0, now)
    }
}
