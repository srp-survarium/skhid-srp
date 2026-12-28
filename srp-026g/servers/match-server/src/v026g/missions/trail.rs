//! The way to the mission's thing in the steps of the player who was at it first: what the server keeps of the players' steps
//! into the areas that the story's orders name, and the way a man takes who is to come in them.
//!
//! He walks round the area to where that player came into it, and from there on in his steps. Where the walk data of the map
//! does not let a man on foot do that, he takes the order's `fallback=` route instead.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ::mission::hand::REACH_M;
use ::mission::map::Map;
use ::mission::story::{Deed, Order, Step, Trail};
use ::mission::{Drawn, Mission, Name};
use mapdata::{NodeId, Vec3, World};
use on_foot::{links_off_foot, way_on_foot};

use super::bots::way_points;
use super::unseen::position;
use crate::v026g::bots::CarryWay;

/// A step of a player is kept when he is this far from the last one kept, metres: less than the width of a way.
const STEP_M: f32 = 1.5;
/// Where he comes this near to an earlier step of his own, what he walked in between is dropped, metres.
const LOOP_M: f32 = 1.0;
/// So many steps of one way are kept, which bounds what a player costs: some 380 m without a loop.
const MOST_STEPS: usize = 256;
/// A player is at the thing where his hand reaches it, and on its floor: no higher or lower than this, metres.
const AT_HEIGHT_M: f32 = 2.0;
/// The floor of a step is no further aside than this, metres.
const FLOOR_M: f32 = 1.0;
/// On foot from one step to the next is no longer than so many times the straight line, and this much more, metres: a longer
/// way goes round what the player got over.
const DETOUR: f32 = 1.5;
const DETOUR_SLACK_M: f32 = 1.0;
/// A man is given a point of his way every so often, metres.
const POINT_EVERY_M: f32 = 2.5;

/// What a player has walked, as one area sees him.
#[derive(Clone, Debug, PartialEq)]
enum Walk {
    /// Where he was seen last, outside the area.
    Outside(Vec3),
    /// Inside it: from the last place outside on.
    Inside(Vec<Vec3>),
    /// Inside it, and there is no way of his to keep: nobody saw him outside, or he went further than is kept.
    NotKept,
}

/// The player who was at the thing first.
#[derive(Clone, Debug)]
struct First {
    by: usize,
    /// He has not left the area since, nor died: his way can still be lost.
    is_on_it: bool,
    steps: Result<Vec<Vec3>, NoSteps>,
}

/// Why a man cannot come in a player's steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum NoSteps {
    /// No player has been at the thing.
    Nobody,
    /// Nobody saw the first player at it come into the area, or he walked further than is kept.
    NotKept,
    /// He died on that way.
    Lost,
    /// Nobody walks to this step of his from the one before.
    Gap(Vec3),
    /// Nobody walks round the area to where he came in.
    NoWayRound,
    /// The server has no walk data of the map.
    NoMap,
}

impl fmt::Display for NoSteps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoSteps::Nobody => f.write_str("no player has been at the thing"),
            NoSteps::NotKept => f.write_str("there is no way kept of the first player at the thing"),
            NoSteps::Lost => f.write_str("the first player at the thing died on his way"),
            NoSteps::Gap(at) => write!(f, "nobody walks to his step at {:.1} {:.1} {:.1}", at.x, at.y, at.z),
            NoSteps::NoWayRound => f.write_str("nobody walks round the area to where he came in"),
            NoSteps::NoMap => f.write_str("the server has no walk data of the map"),
        }
    }
}

/// The players' steps into one area.
#[derive(Clone, Debug, Default)]
struct IntoArea {
    walks: BTreeMap<usize, Walk>,
    first: Option<First>,
}

impl IntoArea {
    /// Takes where the player at `place` is. `at`: None, he is dead or gone. `thing`: where it lies, if it does.
    fn sees(&mut self, place: usize, at: Option<Vec3>, is_inside: bool, thing: Option<Vec3>) {
        if let Some(first) = &mut self.first {
            // One way is kept: the first one's.
            if first.by == place && first.is_on_it {
                match at {
                    None => (first.is_on_it, first.steps) = (false, Err(NoSteps::Lost)),
                    Some(_) => first.is_on_it = is_inside,
                }
            }
            return;
        }
        let Some(at) = at else {
            self.walks.remove(&place);
            return;
        };
        if !is_inside {
            self.walks.insert(place, Walk::Outside(at));
            return;
        }
        let walk = self.walks.entry(place).or_insert(Walk::NotKept);
        if let Walk::Outside(from) = *walk {
            *walk = Walk::Inside(vec![from]);
        }
        if let Walk::Inside(steps) = walk
            && !takes_step(steps, at)
        {
            *walk = Walk::NotKept;
        }
        if thing.is_some_and(|thing| is_at(at, thing)) {
            let steps = match walk {
                Walk::Inside(steps) => {
                    let mut steps = std::mem::take(steps);
                    if steps.last() != Some(&at) {
                        steps.push(at);
                    }
                    Ok(steps)
                }
                Walk::Outside(_) | Walk::NotKept => Err(NoSteps::NotKept),
            };
            self.first = Some(First { by: place, is_on_it: true, steps });
            self.walks.clear();
        }
    }
}

fn is_at(feet: Vec3, thing: Vec3) -> bool {
    feet.distance_xz(thing) <= REACH_M as f32 && (feet.y - thing.y).abs() <= AT_HEIGHT_M
}

/// Takes the player's place into his steps. The first of them, where he came from, is never dropped. False: his way is longer
/// than is kept.
fn takes_step(steps: &mut Vec<Vec3>, at: Vec3) -> bool {
    if let Some(back) = steps.iter().position(|step| (*step - at).length() < LOOP_M) {
        steps.truncate(back + 1);
    } else if steps.last().is_none_or(|last| (*last - at).length() >= STEP_M) {
        steps.push(at);
    }
    steps.len() <= MOST_STEPS
}

/// The way from `from` round the area to where a player came into it, and on in his `steps`, as a man on foot walks it on
/// the floors of the map: a point for him to make for every so often.
fn way_in_steps(world: &World, steps: &[Vec3], from: Vec3, is_inside: impl Fn(Vec3) -> bool) -> Result<Vec<Vec3>, NoSteps> {
    let grid = &world.grid;
    let off_foot = links_off_foot(grid);
    let floor = |at: Vec3| grid.locate(at, FLOOR_M);
    let mut nodes = Vec::with_capacity(steps.len());
    for &step in steps {
        nodes.push(floor(step).ok_or(NoSteps::Gap(step))?);
    }
    let &came_in = nodes.first().ok_or(NoSteps::NotKept)?;
    // His own steps first: they are cheap to look at, and the way round is not.
    let mut own: Vec<NodeId> = vec![came_in];
    for (pair, &step) in nodes.windows(2).zip(steps.iter().skip(1)) {
        let straight = (grid.position(pair[1]) - grid.position(pair[0])).length();
        let longest = straight * DETOUR + DETOUR_SLACK_M;
        let way = way_on_foot(grid, &off_foot, pair[0], pair[1], longest, |_| false).ok_or(NoSteps::Gap(step))?;
        own.extend(way.into_iter().skip(1));
    }
    let start = floor(from).ok_or(NoSteps::NoWayRound)?;
    // A man who is inside already cannot go round it.
    let was_inside = is_inside(grid.position(start));
    let kept_out = |node| !was_inside && is_inside(grid.position(node));
    let mut floors = way_on_foot(grid, &off_foot, start, came_in, f32::INFINITY, kept_out).ok_or(NoSteps::NoWayRound)?;
    floors.extend(own.into_iter().skip(1));
    Ok(points(floors.into_iter().map(|node| grid.position(node))))
}

/// Of a way of floors, the first, the last, and one every [`POINT_EVERY_M`] in between.
fn points(floors: impl Iterator<Item = Vec3>) -> Vec<Vec3> {
    let mut points: Vec<Vec3> = Vec::new();
    let mut walked = 0.0;
    let mut last = None;
    for floor in floors {
        walked += last.map_or(0.0, |last: Vec3| (floor - last).length());
        last = Some(floor);
        if points.is_empty() || walked >= POINT_EVERY_M {
            points.push(floor);
            walked = 0.0;
        }
    }
    if let Some(last) = last.filter(|&last| points.last() != Some(&last)) {
        points.push(last);
    }
    points
}

/// The order's `fallback=` route from the point of it that is nearest to `from`.
fn rest_of_route(map: &Map, fallback: &Name, from: Vec3) -> Vec<Vec3> {
    let mut route = way_points(map, &map.routes[fallback]);
    let away = |point: &Vec3| (*point - from).length();
    let nearest = route.iter().enumerate().min_by(|(_, one), (_, other)| away(one).total_cmp(&away(other)));
    let nearest = nearest.map_or(0, |(at, _)| at);
    route.drain(..nearest);
    route
}

/// The way that a man has been given.
#[derive(Clone, Debug)]
struct SetOut {
    trail: Trail,
    way: CarryWay,
}

/// What the server keeps for the orders that have a man come in a player's steps.
#[derive(Clone, Debug, Default)]
pub(crate) struct InSteps {
    areas: BTreeMap<Name, IntoArea>,
    /// Where each place of the match has its feet, while somebody lives there.
    feet: BTreeMap<usize, Vec3>,
    /// The ways given, by the mission's man: he keeps his until his order changes.
    set_out: BTreeMap<usize, SetOut>,
}

impl InSteps {
    /// For the areas that the orders of this mission's story name.
    pub(crate) fn of(mission: &Drawn) -> InSteps {
        let areas = areas_of(mission).into_iter().map(|area| (area, IntoArea::default()));
        InSteps { areas: areas.collect(), ..InSteps::default() }
    }

    /// Takes where the place of the match has its feet. `at`: None, nobody lives there. `is_player`: a player has the place,
    /// whose steps are kept. `thing`: where the mission's thing lies, if it does.
    pub(crate) fn sees(&mut self, map: &Map, place: usize, at: Option<Vec3>, is_player: bool, thing: Option<Vec3>) {
        match at {
            Some(at) => self.feet.insert(place, at),
            None => self.feet.remove(&place),
        };
        if !is_player {
            return;
        }
        for (area, into) in &mut self.areas {
            let is_inside = at.is_some_and(|at| map.is_inside(area, position(at)));
            into.sees(place, at, is_inside, thing);
        }
    }

    pub(crate) fn feet(&self, place: usize) -> Option<Vec3> {
        self.feet.get(&place).copied()
    }

    /// The way of the mission's man to the thing by this order, from `from` if he has not set out yet. With it, why it is the
    /// fallback route, the one time that it is chosen.
    pub(crate) fn way_of(
        &mut self,
        man: usize,
        trail: &Trail,
        map: &Map,
        world: Option<&World>,
        from: Vec3,
    ) -> (CarryWay, Option<NoSteps>) {
        if let Some(set_out) = self.set_out.get(&man).filter(|set_out| set_out.trail == *trail) {
            return (set_out.way.clone(), None);
        }
        let steps = self.areas.get(&trail.area).and_then(|into| into.first.as_ref());
        let steps = steps.map_or(Err(NoSteps::Nobody), |first| first.steps.as_ref().map_err(|why| *why));
        let is_inside = |at| map.is_inside(&trail.area, position(at));
        let way = steps.and_then(|steps| way_in_steps(world.ok_or(NoSteps::NoMap)?, steps, from, is_inside));
        let (way, why) = match way {
            Ok(way) => (CarryWay::InSteps(way), None),
            Err(why) => (CarryWay::Route(way_points(map, &map.routes[&trail.fallback])), Some(why)),
        };
        self.set_out.insert(man, SetOut { trail: trail.clone(), way: way.clone() });
        (way, why)
    }

    /// The man could not walk a piece of the player's way: from where he stands, `from`, he takes the fallback route. False:
    /// he was not in a player's steps.
    pub(crate) fn falls_back(&mut self, man: usize, map: &Map, from: Vec3) -> bool {
        let Some(set_out) = self.set_out.get_mut(&man).filter(|set_out| matches!(set_out.way, CarryWay::InSteps(_))) else {
            return false;
        };
        set_out.way = CarryWay::Route(rest_of_route(map, &set_out.trail.fallback, from));
        true
    }

    /// The man has a new order: whatever way he had is over.
    pub(crate) fn forget(&mut self, man: usize) {
        self.set_out.remove(&man);
    }
}

/// The areas that the story's orders to carry name.
fn areas_of(mission: &Mission) -> BTreeSet<Name> {
    let mut areas = BTreeSet::new();
    let chapters = mission.chapters.values().flat_map(|chapter| &chapter.rules);
    let stages = mission.stages.values().flat_map(|stage| &stage.rules);
    let tracks = mission.tracks.values().flat_map(|track| &track.rules);
    for rule in chapters.chain(stages).chain(tracks) {
        Step::walk(&rule.steps, &mut |step| {
            let order = match step {
                Step::Deed(Deed::Order { order, .. }) => Some(order),
                Step::Deed(Deed::Wave { order, .. }) => order.as_ref(),
                _ => None,
            };
            if let Some(Order::Carry { trail: Some(trail), .. }) = order {
                areas.insert(trail.area.clone());
            }
        });
    }
    areas
}
