//! What a test player is told to do that lasts: to keep near a friend, to defend an area, or nothing at all.

use mission::map::{Ground as Area, Position};
use mission::{Mission, Name};

use super::super::encode::Decision;
use super::acted::{Acted, vector};
use super::eyes::{level, turn_to};
use super::fight::Shooting;
use super::player::Now;
use super::walk::{Chase, Way, floor_at};
use super::*;

/// An area is defended until no foe has lived for so long, ms.
const QUIET_MS: u32 = 20_000;

pub(super) struct Keep {
    friend: Name,
    within_m: f32,
    /// His next hint is to skip a scene, so he stays only until one runs.
    until_a_scene: bool,
    chase: Chase,
    shooting: Shooting,
}

impl Keep {
    pub(super) fn near(friend: Name, within_m: f32, until_a_scene: bool) -> Self {
        Self { friend, within_m, until_a_scene, chase: Chase::default(), shooting: Shooting::default() }
    }

    pub(super) fn goes_on(&mut self, tick: u32, place: Place, mission: &Mission, sees: &Acted) -> Now {
        if self.until_a_scene && sees.scene_to_skip(place).is_some() {
            return Now::Done;
        }
        let body = &sees.game.bodies[place];
        let friend = &sees.game.bodies[sees.place_of(mission, &self.friend)];
        if friend.spawned > 0 && !friend.alive {
            return Now::Fails("he is dead".into());
        }
        if let Some(shoots) = self.shooting.at_a_foe(tick, place, sees) {
            return Now::Goes(shoots);
        }
        if friend.spawned == 0 || friend.feet.distance_xz(body.feet) <= self.within_m {
            return Now::Goes(Decision::default());
        }
        let goes = self.chase.goes_on(tick, &sees.game.world.grid, body, friend.feet);
        goes.map_or_else(|| Now::Fails(format!("no way leads to him from {:?}", body.feet)), Now::Goes)
    }
}

pub(super) struct Defend {
    area: Name,
    /// To the middle of it, while he is outside.
    way: Option<Way>,
    shooting: Shooting,
    /// Since when no foe has lived, ms.
    quiet: Option<u32>,
}

impl Defend {
    pub(super) fn of(area: Name) -> Self {
        Self { area, way: None, shooting: Shooting::default(), quiet: None }
    }

    pub(super) fn goes_on(&mut self, tick: u32, place: Place, mission: &Mission, sees: &Acted) -> Now {
        let (grid, body) = (&sees.game.world.grid, &sees.game.bodies[place]);
        if let Some(shoots) = self.shooting.at_a_foe(tick, place, sees) {
            self.quiet = None;
            return Now::Goes(shoots);
        }
        let Vec3 { x, y, z } = body.feet;
        let is_inside = mission.map.is_inside(&self.area, Position { x: x.into(), y: y.into(), z: z.into() });
        if !is_inside {
            let middle = middle_of(mission, &self.area, body.feet.y);
            if self.way.is_none() {
                let to = grid.locate(middle, 3.0);
                self.way = to.and_then(|to| Way::over(tick, grid, floor_at(grid, body.feet), to, |_| true));
            }
            let goes = self.way.as_mut().and_then(|way| way.goes_on(tick, grid, body));
            return goes.map_or_else(|| Now::Fails(format!("no way leads into the area from {:?}", body.feet)), Now::Goes);
        }
        self.way = None;
        let foes = sees.enemies_of(place);
        let living = foes.iter().map(|foe| &sees.game.bodies[foe.place]).filter(|foe| foe.alive);
        let nearest = living.min_by(|one, other| one.feet.distance_xz(body.feet).total_cmp(&other.feet.distance_xz(body.feet)));
        match nearest {
            // He looks where they are.
            Some(foe) => {
                self.quiet = None;
                Now::Goes(Decision { keys: 0, turn: (turn_to(body, foe.feet), level(body)) })
            }
            None if tick >= *self.quiet.get_or_insert(tick) + QUIET_MS => Now::Done,
            None => Now::Goes(Decision::default()),
        }
    }
}

/// The middle of the area, at this height where the area names none.
fn middle_of(mission: &Mission, area: &Name, height: f32) -> Vec3 {
    match &mission.map.areas[area].ground {
        Area::Circle { at, r: _ } => vector(mission.map.points[at].position),
        Area::Polygon(corners) => {
            let count = corners.len() as f64;
            let [x, z] = corners.iter().fold([0.0, 0.0], |[x, z], corner| [x + corner[0] / count, z + corner[1] / count]);
            Vec3::new(x as f32, height, z as f32)
        }
    }
}

/// He stands and does nothing until then, ms.
pub(super) struct Idle {
    pub(super) until: u32,
}

impl Idle {
    pub(super) fn goes_on(&self, tick: u32) -> Now {
        if tick < self.until { Now::Goes(Decision::default()) } else { Now::Done }
    }
}
