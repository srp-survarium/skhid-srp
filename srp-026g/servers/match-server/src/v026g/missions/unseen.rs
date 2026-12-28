//! What a player can see of a place of the map, and where he can be soon: whoever comes into the match comes unseen.

use std::sync::Arc;

use mapdata::{Vec3, World, motion};
use mission::map::Position;

use crate::v026g::bots::maps::{MapState, Maps};
use crate::v026g::bots::view::still_eye;

/// A place of the map as a mission tells it.
pub(crate) fn position(at: Vec3) -> Position {
    let [x, y, z] = [at.x, at.y, at.z].map(f64::from);
    Position { x, y, z }
}

pub(crate) fn on_map(at: Position) -> Vec3 {
    Vec3::new(at.x as f32, at.y as f32, at.z as f32)
}

/// Whether nothing of the map stands between two places.
pub(crate) fn is_clear(map: &World, from: Position, to: Position) -> bool {
    map.sight.visible(on_map(from), on_map(to))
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
pub(crate) fn can_be_at(map: &World, from: Vec3, seconds: f32) -> Vec<Vec3> {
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

/// Where a man is who has gone so many metres this way: a direction on the ground, one metre long. None: he cannot go so far.
pub(super) fn walks(map: &World, from: Vec3, way: Vec3, metres: f32) -> Option<Vec3> {
    let steps = (metres / STEP).round() as usize;
    (0..steps).try_fold(from, |at, _| goes_on(map, at, way * STEP))
}

/// Where a step takes whoever stands `at`. None: a wall is in the way, or there is no floor.
pub(crate) fn goes_on(map: &World, at: Vec3, step: Vec3) -> Option<Vec3> {
    let next = at + step;
    let floor = map.grid.locate(next, STEP / 2.0)?;
    let next = Vec3::new(next.x, map.grid.position(floor).y, next.z);
    let is_free = map.sight.visible(still_eye(at, false), still_eye(next, false));
    is_free.then_some(next)
}

/// What players could see on the match's map: the sight data that the server's bots have of it.
pub(crate) struct Sight {
    /// None: the server has none of the map.
    maps: Option<Arc<Maps>>,
    project: &'static str,
    map: Option<Arc<World>>,
    match_id: u32,
    is_wait_told: bool,
}

impl Sight {
    /// `maps`: the server's; None: it has none.
    pub(crate) fn of(maps: Option<Arc<Maps>>, project: &'static str, match_id: u32) -> Sight {
        let mut sight = Sight {
            maps,
            project,
            map: None,
            match_id,
            is_wait_told: false,
        };
        if sight.maps.is_none() {
            sight.has_none("the server has no map data");
        }
        sight
    }

    /// Whether the map is there or may still come.
    pub(crate) fn has_map_data(&self) -> bool {
        self.maps.is_some()
    }

    /// None until the map is read.
    pub(crate) fn map(&mut self) -> Option<Arc<World>> {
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

/// In metres above a man's feet: his shins, his chest and the top of his head. These are his ends, for whoever sees any bit
/// of him sees him come. What a player points at with his use key ([`mission_run::watch`]) is asked closer together and not so
/// far out.
const PARTS: [f32; 3] = [0.3, 1.2, 1.75];
/// In metres: his shoulders to the left and to the right of his middle.
const SHOULDERS: [f32; 3] = [-0.3, 0.0, 0.3];

/// Whether a player who stands at the first place has a clear line to any part of a man at the second.
pub(crate) fn sees(map: &World, player: Position, man: Position) -> bool {
    let [player, man] = [player, man].map(on_map);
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
