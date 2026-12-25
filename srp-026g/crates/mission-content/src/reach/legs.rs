//! The legs of the map's routes. Whoever walks one while nothing is wrong goes on foot: he leaps over nothing and drops off nothing.
//!
//! A guide leaps at the last. His routes are asked the same all the same: any group can be given a route, and a player who is led over a
//! jump may not make it.

use std::collections::BTreeSet;

use mission::Name;
use mission::map::Position;

use super::{Answer, Floors, Unreached, lines, points};
use crate::files::{File, Sources};
use crate::map::position;
use crate::read::Given;

/// A way on foot that is so many times as long as it looks is worth a remark: its author may not know of what it goes round.
const LONG: f64 = 2.0;

/// A stop of a route, with its line.
type Stop = (u32, Name);

/// From one stop to the next, in a direction in which it is walked.
pub(super) struct Leg<'a> {
    pub file: &'a File,
    /// Of the stop at its end, as the file orders them.
    pub line: u32,
    pub route: Name,
    pub from: Name,
    pub to: Name,
}

/// Those that nobody walks are unreached, and those that go a long way round are worth a remark.
pub(super) fn answer(sources: &Sources, floors: &dyn Floors) -> Answer {
    let mut answer = Answer::default();
    for Leg { file, line, from, to, .. } in legs(sources) {
        let [starts, ends] = [&from, &to].map(|point| place(sources, point));
        let straight = starts.distance(ends);
        match floors.on_foot(starts, ends) {
            None => answer.unreached.push(file.fault(line, Unreached::NoWayOnFoot { from, to })),
            Some(metres) if metres > straight * LONG => {
                answer.remarks.push(file.fault(line, Unreached::LongWay { from, to, metres, straight }));
            }
            Some(_) => {}
        }
    }
    answer
}

pub(super) fn legs(sources: &Sources) -> Vec<Leg<'_>> {
    let routes = lines(sources, "routes", "route");
    let legs = routes.flat_map(|(file, line)| {
        let route: Name = line.one("id");
        of_route(line).into_iter().map(move |(line, from, to)| Leg { file, line, route: route.clone(), from, to })
    });
    legs.collect()
}

/// The points at which a walker of the route can begin, and those at which he can end, a loop not gone round.
pub(crate) fn ends(route: Given) -> [Vec<Name>; 2] {
    let parts: Vec<Vec<Vec<Stop>>> = route.block().in_order(&["stop", "fork"]).map(ways).collect();
    let first = outermost(parts.iter(), |way| way.first());
    let last = outermost(parts.iter().rev(), |way| way.last());
    [first, last]
}

/// The stops that are `of` the ways of the first part, and of those behind it while a way of one has no stop.
fn outermost<'a>(
    parts: impl Iterator<Item = &'a Vec<Vec<Stop>>>,
    of: impl Fn(&'a Vec<Stop>) -> Option<&'a Stop>,
) -> Vec<Name> {
    let mut points = Vec::new();
    for ways in parts {
        points.extend(ways.iter().filter_map(&of).map(|(_, point)| point.clone()));
        if ways.iter().all(|way| !way.is_empty()) {
            break;
        }
    }
    points
}

/// Each with the line that it is told at. A route with a loop goes on from its last stop to its first.
fn of_route(route: Given) -> Vec<(u32, Name, Name)> {
    let is_loop = route.at_most_one("loop") != Some(false);
    let parts = &Parts { ways: route.block().in_order(&["stop", "fork"]).map(ways).collect(), is_loop };
    let between = parts.ways.iter().enumerate().flat_map(move |(part, ways)| {
        let ends = ways.iter().filter_map(|way| way.last());
        ends.flat_map(move |end| parts.firsts_after(part).into_iter().map(move |first| (end, first)))
    });
    let inside = parts.ways.iter().flatten().flat_map(|way| way.iter().zip(way.iter().skip(1)));
    let forward: Vec<(&Stop, &Stop)> = between.chain(inside).collect();
    let is_walked_back = !is_loop || route.flag("either-way");
    let back = forward.iter().filter(|_| is_walked_back).map(|&(from, to)| (to.0, to.1.clone(), from.1.clone()));
    let forward = forward.iter().map(|&(from, to)| (to.0, from.1.clone(), to.1.clone()));
    // A loop of two stops has the same legs both ways round.
    let mut told = BTreeSet::new();
    forward.chain(back).filter(|(_, from, to)| told.insert([from.clone(), to.clone()])).collect()
}

/// The parts of a route in their order, each with the ways that it can take. A way of a fork can have no stop.
struct Parts {
    ways: Vec<Vec<Vec<Stop>>>,
    is_loop: bool,
}

impl Parts {
    /// The stops at which a walker can come next after this part, round the end of a loop as well, to this part again if there is no
    /// other. A way without a stop leads on to the part behind it.
    fn firsts_after(&self, part: usize) -> Vec<&Stop> {
        let behind = self.ways.iter().skip(part + 1);
        let round = self.ways.iter().take(part + 1).filter(|_| self.is_loop);
        let mut firsts = Vec::new();
        for ways in behind.chain(round) {
            firsts.extend(ways.iter().filter_map(|way| way.first()));
            if ways.iter().all(|way| !way.is_empty()) {
                break;
            }
        }
        firsts
    }
}

/// The ways that a part of a route can take: a stop is one, and a fork has several.
fn ways(part: Given) -> Vec<Vec<Stop>> {
    let stop = |line: Given| (line.node.line, line.one("at"));
    match part.word() {
        "stop" => vec![vec![stop(part)]],
        _ => part.block().all("leg").map(|leg| leg.block().all("stop").map(stop).collect()).collect(),
    }
}

pub(super) fn place(sources: &Sources, point: &Name) -> Position {
    let line = points(sources).find(|(_, line)| line.one::<Name>("id") == *point);
    let (_, line) = line.unwrap_or_else(|| panic!("a checked route stops at points of its map, and not at '{point}'"));
    position(line)
}
