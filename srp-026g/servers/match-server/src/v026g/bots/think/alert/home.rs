//! A group that stays home: the rule is the crate's (`camp_tactics::home`); here its men are told of the ground.

use std::sync::Arc;

use camp_tactics::Spot;
use camp_tactics::home::{Home, Out};
use mapdata::Vec3;

use super::super::super::alert::Ground;
use super::super::super::path::{self, Route};
use super::super::super::tactics::Tactics;
use super::giving_ground::spot;

/// So often is a way tried for where it leaves a ground, metres of it.
const STEP_M: f32 = 0.5;

/// The home of a group.
#[derive(Debug)]
pub(crate) struct Stays {
    home: Home,
    /// The ground that is home.
    core: Arc<Ground>,
    /// The ground out to which a sortie goes.
    sortie: Arc<Ground>,
}

impl Stays {
    /// `height`: of the camp's middle.
    pub(crate) fn new(home: Home, height: f32) -> Self {
        let middle = Vec3::new(home.middle.x, height, home.middle.z);
        let ground = |out| Arc::new(Ground::round(middle, home.out_to_m(out)));
        Self { home, core: ground(Out::Stays), sortie: ground(Out::Sortie) }
    }
}

/// A group's home as one of its men has it.
#[derive(Clone, Debug)]
pub(super) struct AtHome {
    pub(super) stays: Arc<Stays>,
    /// The group has a fight of its own.
    pub(super) is_fighting: bool,
    pub(super) stops_short: Option<StopsShort>,
}

/// Where a man stops on his way to a place beyond as far as a sortie goes.
#[derive(Clone, Copy, Debug)]
pub(super) struct StopsShort {
    of: Vec3,
    at: Vec3,
}

/// A man's way: whose map side he is of, and the time of it.
#[derive(Clone, Copy)]
pub(super) struct Walker<'a> {
    pub(super) tactics: &'a Tactics,
    pub(super) feet: Vec3,
    pub(super) map_side: Option<i32>,
    pub(super) now: u32,
}

impl AtHome {
    pub(super) fn core(&self) -> &Arc<Ground> {
        &self.stays.core
    }

    pub(super) fn ground(&self, out: Out) -> &Ground {
        match out {
            Out::Stays => &self.stays.core,
            Out::Sortie => &self.stays.sortie,
        }
    }

    pub(super) fn has(&self, at: Vec3, out: Out) -> bool {
        self.stays.home.has(spot(at), out)
    }

    /// Where he goes who would go to `to`: there, or where his way there stops short. None: he has not found that yet.
    pub(super) fn goes_toward(&self, to: Vec3) -> Option<Vec3> {
        if self.has(to, Out::Sortie) {
            return Some(to);
        }
        self.stops_short.filter(|stop| stop.of == to).map(|stop| stop.at)
    }

    /// Finds where to stop on the way to `to`, where that is beyond as far as a sortie goes. Once for a place.
    pub(super) fn finds_the_stop(&mut self, walker: Walker<'_>, to: Vec3) {
        if self.goes_toward(to).is_some() {
            return;
        }
        // With no way at all he looks from where he stands.
        let at = way(walker, to).and_then(|route| self.stays.home.stops_on(places(&route)));
        self.stops_short = Some(StopsShort { of: to, at: at.unwrap_or(walker.feet) });
    }
}

/// The way there, or as near there as there is a way.
fn way(walker: Walker<'_>, to: Vec3) -> Option<Route> {
    let Walker { tactics, feet, map_side, now } = walker;
    let grid = &tactics.world.grid;
    let (from, to) = (path::goal_floor(grid, feet)?, path::goal_floor(grid, to)?);
    path::plan_toward_where(grid, from, to, |node| tactics.allowed(node, now, map_side, false))
}

/// The places of the route, so far apart, as [`Home::stops_on`] takes them: none to stand on in the flight of a jump or a drop.
fn places(route: &Route) -> impl Iterator<Item = (Spot, Option<Vec3>)> {
    let steps = (route.length() / STEP_M).ceil() as u32;
    (0..=steps).map(|step| (step as f32 * STEP_M).min(route.length())).map(|along_m| {
        let at = route.floor_point(along_m);
        (spot(at), route.flight_leg(along_m).is_none().then_some(at))
    })
}
