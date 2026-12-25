//! The legs of the map's routes. Whoever walks one while nothing is wrong goes on foot: he leaps over nothing and drops off nothing.

use std::collections::BTreeSet;

use mission::Name;
use mission::map::Position;

use super::{Floors, Unreached, lines, points};
use crate::files::{File, FileFault, Sources};
use crate::map::position;
use crate::read::Given;

/// A way on foot that is so many times as long as it looks is worth a remark: its author may not know of what it goes round.
const LONG: f64 = 2.0;

/// A stop of a route, with its line.
type Stop = (u32, Name);

/// From one stop to the next, in a direction in which it is walked.
struct Leg<'a> {
    file: &'a File,
    /// Of the stop at its end, as the file orders them.
    line: u32,
    from: Name,
    to: Name,
}

/// What is told of the legs.
#[derive(Default)]
pub(super) struct Told {
    /// Nobody walks them.
    pub shut: Vec<FileFault>,
    /// They go a long way round.
    pub long: Vec<FileFault>,
}

pub(super) fn told(sources: &Sources, floors: &dyn Floors) -> Told {
    let mut told = Told::default();
    for Leg { file, line, from, to } in legs(sources) {
        let [starts, ends] = [&from, &to].map(|point| place(sources, point));
        let straight = starts.distance(ends);
        match floors.on_foot(starts, ends) {
            None => told.shut.push(file.fault(line, Unreached::NoWayOnFoot { from, to })),
            Some(metres) if metres > straight * LONG => {
                told.long.push(file.fault(line, Unreached::LongWay { from, to, metres, straight }));
            }
            Some(_) => {}
        }
    }
    told
}

fn legs(sources: &Sources) -> Vec<Leg<'_>> {
    let routes = lines(sources, "routes", "route");
    routes.flat_map(|(file, route)| of_route(route).into_iter().map(move |(line, from, to)| Leg { file, line, from, to })).collect()
}

/// Each with the line that it is told at. A route with a loop goes on from its last stop to its first.
fn of_route(route: Given) -> Vec<(u32, Name, Name)> {
    let parts: Vec<Vec<Vec<Stop>>> = route.block().in_order(&["stop", "fork"]).map(ways).collect();
    let is_loop = route.at_most_one("loop") != Some(false);
    let next = parts.iter().skip(1).chain(parts.first().filter(|_| is_loop));
    let between = parts.iter().zip(next).flat_map(|(part, next)| {
        let ends = part.iter().filter_map(|way| way.last());
        ends.flat_map(move |end| next.iter().filter_map(move |way| Some((end, way.first()?))))
    });
    let inside = parts.iter().flatten().flat_map(|way| way.iter().zip(way.iter().skip(1)));
    let forward: Vec<(&Stop, &Stop)> = between.chain(inside).collect();
    let is_walked_back = !is_loop || route.flag("either-way");
    let back = forward.iter().filter(|_| is_walked_back).map(|&(from, to)| (to.0, to.1.clone(), from.1.clone()));
    let forward = forward.iter().map(|&(from, to)| (to.0, from.1.clone(), to.1.clone()));
    // A loop of two stops has the same legs both ways round.
    let mut told = BTreeSet::new();
    forward.chain(back).filter(|(_, from, to)| told.insert([from.clone(), to.clone()])).collect()
}

/// The ways that a part of a route can take: a stop is one, and a fork has several.
fn ways(part: Given) -> Vec<Vec<Stop>> {
    let stop = |line: Given| (line.node.line, line.one("at"));
    match part.word() {
        "stop" => vec![vec![stop(part)]],
        _ => part.block().all("leg").map(|leg| leg.block().all("stop").map(stop).collect()).collect(),
    }
}

fn place(sources: &Sources, point: &Name) -> Position {
    let line = points(sources).find(|(_, line)| line.one::<Name>("id") == *point);
    let (_, line) = line.unwrap_or_else(|| panic!("a checked route stops at points of its map, and not at '{point}'"));
    position(line)
}
