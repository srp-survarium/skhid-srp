//! A mission's people in its match: who comes in now, and what the games are commanded for it
//! ([`mission_rule::Command`]).

use std::sync::Arc;
use std::time::Instant;

use ::mission::map::Position;
use ::mission::{Drawn, Name};
use mapdata::{Vec3, World};
use mission_rule::{Command, Life, Place, Value};
use session::v026g::pvb;

use super::{Game, RELAY_TAKEN_MS, Settings};
use crate::v026g::bots::maps::{MapState, Maps};
use crate::v026g::bots::view::still_eye;
use crate::v026g::missions::{Bodies, Entry, Field, life_at};
use crate::v026g::range_targets::Shown;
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
    /// The newest world, until it has been looked at.
    news: Option<News>,
    sight: Sight,
}

/// Whether a man is in the match. The times are the match's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Came {
    /// He has not come yet, or what his games were sent for it got lost.
    No,
    /// His games were told to let him in at this time. No world has shown yet that they did.
    Told(u32),
    /// He came in at this time.
    In(u32),
}

/// A world that the match trusts.
struct News {
    time: u32,
    /// By the match's places.
    shown: Vec<Shown>,
    /// The places that are in the match, as a mask. None: the world does not say it.
    in_match: Option<u32>,
}

impl News {
    fn of(&self, place: usize) -> Shown {
        self.shown.get(place).copied().unwrap_or(Shown::Unseen)
    }

    /// Where whoever has this place stands. None: he is dead, or the world does not say it.
    fn feet(&self, place: usize) -> Option<Position> {
        let Shown::Alive(body) = self.of(place) else {
            return None;
        };
        let [x, y, z] = body.feet.map(f64::from);
        Some(Position { x, y, z })
    }

    /// Whether this place is in the match. None: the world does not say it.
    fn has(&self, place: usize) -> Option<bool> {
        Some(self.in_match? >> place & 1 == 1)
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
        };
        if sight.maps.is_none() {
            sight.has_none("the server has no map data");
        }
        Some(People {
            came: vec![Came::No; mission.cast.men().len()],
            mission,
            bodies,
            at_once,
            places: places.map(|(index, _)| index).collect(),
            news: None,
            sight,
        })
    }

    /// A world that the match trusts, of this time: each place as it shows it, and which of them are in the match.
    pub(super) fn world(&mut self, time: u32, shown: Vec<Shown>, in_match: Option<u32>) {
        self.news = Some(News { time, shown, in_match });
    }

    /// Whether somebody comes in as soon as a world shows that he can, or one has to show whether he did.
    pub(super) fn need_world(&self) -> bool {
        let is_told = self.came.iter().any(|came| matches!(came, Came::Told(_)));
        is_told || self.bodies.is_anybody_waiting() && self.sight.maps.is_some()
    }

    /// Who comes in now; `present` says by the match's places whose player is in the match.
    fn round(&mut self, present: &[bool]) -> Vec<Entry> {
        let mut entries = std::mem::take(&mut self.at_once);
        if let Some(news) = self.news.take() {
            self.see_who_came(&news);
            self.see_the_dead(&news);
            entries.extend(self.come_unseen(&news, present));
        }
        entries
    }

    /// Whoever was told to come in and is still not there when no game can put it right any more, comes again.
    fn see_who_came(&mut self, news: &News) {
        for (man, came) in self.came.iter_mut().enumerate() {
            let Came::Told(at) = *came else { continue };
            match news.has(self.places[man]) {
                Some(true) => *came = Came::In(at),
                Some(false) if news.time >= at + RELAY_TAKEN_MS => {
                    log::warn!(
                        "The mission's man {man} was to enter at {at} ms and is not in the match: he comes again"
                    );
                    *came = Came::No;
                    self.bodies.lost(man);
                }
                Some(false) | None => {}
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
    fn come_unseen(&mut self, news: &News, present: &[bool]) -> Vec<Entry> {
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
        let men = self.places.iter().take(self.came.len());
        self.bodies.round(&Field {
            map: &self.mission.map,
            players: players.into_iter().filter_map(|player| news.feet(player)).collect(),
            sees: &|player, man| sees(&map, player, man),
            men: men.map(|&place| news.feet(place)).collect(),
        })
    }
}

/// What players could see on the match's map: the sight data that the server's bots have of it.
struct Sight {
    /// None: the server has none of the map.
    maps: Option<Arc<Maps>>,
    project: &'static str,
    map: Option<Arc<World>>,
}

impl Sight {
    /// None until the map is read.
    fn map(&mut self) -> Option<Arc<World>> {
        if self.map.is_none() {
            match self.maps.as_ref()?.get(self.project) {
                MapState::Ready(base) => self.map = Some(base.world.clone()),
                MapState::Loading | MapState::Waiting(_) => {}
                MapState::Absent(why) => self.has_none(&why),
                MapState::NotPrebuilt(why) => self.has_none(&why.to_string()),
            }
        }
        self.map.clone()
    }

    /// Nobody can tell what a player sees, so nobody comes in while players are about.
    fn has_none(&mut self, why: &str) {
        log::error!(
            "{}: {why}: nobody of its mission comes in after the start",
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
        for Entry { man, at } in people.round(&self.present()) {
            let place = people.places[man];
            let Some(life) = life_of(&self.formed, place, &at) else {
                people.bodies.gone(man);
                continue;
            };
            let has_life = self.command_life(place, life, now);
            let enters = self.roster_change(None, place, true, has_life, now);
            people.came[man] = Came::Told(enters);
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
