//! Whether people can come to every place on its map where a mission needs them.
//!
//! The map is asked about a point when a line of the mission, or of its map's files, has somebody stand there or
//! use what is there. A point that is only looked at, heard or marked is not asked about. A seat always is: it is
//! given for a man to be there. An area is for who is in it, so somebody has to be able to get inside.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fmt;

use mission::map::{Area, Ground, Position};
use mission::{Head, Name};

use crate::files::{File, FileFault, Sources};
use crate::lists::Thing;
use crate::map::{area, position};
use crate::names::{Found, words};
use crate::read::{Given, Held};

/// The floors of a map.
pub trait Floors {
    /// The one nearest to a place.
    fn nearest(&self, place: Position) -> Position;
    /// The nearest that a way leads to from where the players begin.
    fn nearest_with_a_way(&self, place: Position) -> Position;
}

/// Something about the map that keeps people from where they are needed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Unreached {
    /// The respawn group where the players begin has no point.
    EmptyStart(Name),
    /// This is the nearest floor of all.
    OffFloor { point: Name, floor: Floor },
    /// There is a floor, and this is the nearest that a way leads to.
    ShutOff { point: Name, floor: Floor },
    /// No floor with a way to it lies inside the area.
    EmptyArea(Name),
}

/// A floor that is too far from a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Floor {
    at: Position,
    metres: f64,
}

/// What somebody does at a point. The one that takes him nearest comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Need {
    Stand,
    Use,
}

const POINT: Thing = Thing("point");

/// Where the first of the players begins.
pub fn players_start(sources: &Sources) -> Result<Position, Vec<FileFault>> {
    let start = &sources.head().start;
    let mut groups = lines(sources, "points", "respawn-group");
    let group = groups.find(|(_, line)| line.one::<Name>("id") == *start);
    let (file, group) = group.unwrap_or_else(|| panic!("a checked mission starts at '{start}'"));
    let empty = || {
        let empty = Unreached::EmptyStart(start.clone());
        vec![file.fault(group.node.line, empty)]
    };
    let first = group.names().into_iter().next().ok_or_else(empty)?;
    let first = points(sources).find(|(_, line)| line.one::<Name>("id") == first);
    let (_, first) = first.unwrap_or_else(|| panic!("a checked respawn group has its points"));
    Ok(position(first))
}

/// The points that people have to come to and cannot, each told where it is given.
pub fn unreached(sources: &Sources, floors: &dyn Floors) -> Vec<FileFault> {
    let needs = needs(sources);
    let faults = points(sources).filter_map(|(file, line)| {
        let point: Name = line.one("id");
        let need = match line.word() {
            "seat" => Need::Stand,
            _ => *needs.get(&point)?,
        };
        let unreached = Unreached::of(point, need, position(line), floors)?;
        Some(file.fault(line.node.line, unreached))
    });
    faults.chain(empty_areas(sources, floors)).collect()
}

/// The areas inside which nobody can ever be: a wrong height or a wrong corner, and whatever waits for somebody there
/// never comes.
fn empty_areas<'a>(
    sources: &'a Sources,
    floors: &'a dyn Floors,
) -> impl Iterator<Item = FileFault> + 'a {
    let places: BTreeMap<Name, Position> = points(sources)
        .map(|(_, line)| (line.one("id"), position(line)))
        .collect();
    lines(sources, "areas", "area").filter_map(move |(file, line)| {
        let area = area(line).unwrap_or_else(|_| panic!("a checked area has its ground"));
        let at = |point: &Name| places[point];
        let inside = places_inside(&area, at, places.values());
        let mut inside = inside.into_iter();
        let is_reached = inside.any(|place| area.holds(floors.nearest_with_a_way(place), at));
        let name = line.one("id");
        (!is_reached).then(|| file.fault(line.node.line, Unreached::EmptyArea(name)))
    })
}

/// Places spread over the area from which to look for a floor: at each, at the heights of the map's points, which
/// are where its floors are.
fn places_inside<'a>(
    area: &Area,
    point: impl Fn(&Name) -> Position,
    points: impl Iterator<Item = &'a Position>,
) -> Vec<Position> {
    let [west, south, east, north] = match &area.ground {
        Ground::Circle { at, r } => {
            let center = point(at);
            [
                center.x - r.0,
                center.z - r.0,
                center.x + r.0,
                center.z + r.0,
            ]
        }
        Ground::Polygon(corners) => corners.iter().fold(
            [f64::MAX, f64::MAX, f64::MIN, f64::MIN],
            |[west, south, east, north], &[x, z]| {
                [west.min(x), south.min(z), east.max(x), north.max(z)]
            },
        ),
    };
    let bounds = [area.low, area.high].into_iter().flatten();
    let heights = points.map(|point| point.y).chain(bounds);
    let mut heights: Vec<f64> = heights
        .map(|y| y.max(area.low.unwrap_or(y)).min(area.high.unwrap_or(y)))
        .collect();
    heights.sort_by(f64::total_cmp);
    heights.dedup_by(|one, next| (*one - *next).abs() < APART);
    let along = |from: f64, to: f64| {
        let steps = ((to - from) / APART).ceil().clamp(1.0, MOST_STEPS);
        (0..=steps as u32).map(move |step| from + (to - from) * f64::from(step) / steps)
    };
    let mut places = Vec::new();
    for x in along(west, east) {
        for z in along(south, north) {
            places.extend(heights.iter().map(|&y| Position { x, y, z }));
        }
    }
    places.retain(|place| area.holds(*place, &point));
    places
}

/// How far apart the places are from which an area is looked at, in metres, and into how many steps one of its
/// sides is cut at the most.
const APART: f64 = 1.0;
const MOST_STEPS: f64 = 40.0;

/// Every line that gives a point, with its file.
fn points(sources: &Sources) -> impl Iterator<Item = (&File, Given<'_>)> {
    lines(sources, "points", "point").chain(lines(sources, "seats", "seat"))
}

/// The lines `word` in the map's files that hold this `block`.
fn lines<'a>(
    sources: &'a Sources,
    block: &str,
    word: &str,
) -> impl Iterator<Item = (&'a File, Given<'a>)> {
    let files = sources
        .map_files()
        .filter(move |file| file.checked.block() == block);
    files.flat_map(move |file| {
        let lines = file.checked.lines().any(word);
        lines.map(move |line| (file, line))
    })
}

/// What is done at each point where somebody is needed.
fn needs(sources: &Sources) -> BTreeMap<Name, Need> {
    let mut needs = BTreeMap::new();
    for file in sources.files() {
        let names = sources.seen_from(file);
        let of_points = |held: &&Held| held.kind.things().contains(&POINT);
        for held in file.checked.values.iter().filter(of_points) {
            let Some(need) = need(held.word, held.key) else {
                continue;
            };
            let named = words(held.kind, &held.value).into_iter();
            let named = named.filter_map(|(kind, word)| match names.find(kind, &word) {
                Ok(Found::Named(POINT, name)) => Some(name),
                Ok(_) => None,
                Err(why) => panic!("a name that was looked up: {why}"),
            });
            for point in named.flat_map(|name| stands_for(sources.head(), name)) {
                let nearest = needs.entry(point).or_insert(need);
                *nearest = need.min(*nearest);
            }
        }
    }
    needs
}

/// What the name of a point stands for: itself or, if it is an alias, a point for each option.
fn stands_for(head: &Head, name: Name) -> Vec<Name> {
    let options = head.variants.iter().flat_map(|variant| &variant.options);
    let aliases = options.flat_map(|option| &option.aliases);
    let of_name = aliases.filter(|alias| alias.name == name);
    let points: Vec<Name> = of_name.map(|alias| alias.names.clone()).collect();
    if points.is_empty() {
        vec![name]
    } else {
        points
    }
}

/// What somebody does at the point that the value `key` of a line `word` names; None: nobody goes there for it.
fn need(word: &str, key: Option<&str>) -> Option<Need> {
    match (word, key.unwrap_or_default()) {
        ("respawn-group", "")
        | (
            "stop" | "post" | "radio" | "alarm" | "entry" | "roll-call" | "starts" | "thing"
            | "trap" | "door" | "bring" | "stay" | "call-help" | "mark" | "on" | "remark",
            "at",
        )
        | ("thing", "deliver")
        | ("wave" | "pressure", "from")
        | ("go" | "lead" | "flee" | "carry" | "then" | "walk" | "sneak", "to") => Some(Need::Stand),
        ("crate" | "target" | "use", "at") | ("on" | "remark", "use") => Some(Need::Use),
        (
            "area" | "effect" | "text" | "marker" | "unmark" | "sound" | "blast" | "gesture"
            | "face" | "say" | "lens",
            "at",
        )
        | ("stop" | "post" | "on" | "remark", "look")
        | ("post", "face")
        | ("site", "center")
        | ("goal", "marker")
        | ("shot", "look-at")
        | ("say", "to")
        // The place of a thing, and an alias: both are asked about where they are used.
        | ("lies" | "let", "") => None,
        _ => panic!("nobody has said whether people go to a point named by '{word}', {key:?}"),
    }
}

impl Need {
    /// How far away the floor may be, in metres.
    fn within(self) -> f64 {
        match self {
            // A walk grid has one floor for a square of 0.25 m, with one height.
            Need::Stand => 0.5,
            // The reach of the use key.
            Need::Use => 2.0,
        }
    }
}

impl Unreached {
    fn of(point: Name, need: Need, place: Position, floors: &dyn Floors) -> Option<Unreached> {
        let too_far = |at: Position| {
            let metres = distance(place, at);
            (metres > need.within()).then_some(Floor { at, metres })
        };
        if let Some(floor) = too_far(floors.nearest(place)) {
            return Some(Unreached::OffFloor { point, floor });
        }
        let floor = too_far(floors.nearest_with_a_way(place))?;
        Some(Unreached::ShutOff { point, floor })
    }
}

fn distance(one: Position, other: Position) -> f64 {
    let apart = [one.x - other.x, one.y - other.y, one.z - other.z];
    apart.iter().map(|apart| apart * apart).sum::<f64>().sqrt()
}

impl fmt::Display for Unreached {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unreached::EmptyStart(group) => {
                write!(f, "the players begin at '{group}', and it has no point")
            }
            Unreached::OffFloor { point, floor } => {
                write!(f, "there is no floor at '{point}': the nearest is {floor}")
            }
            Unreached::EmptyArea(area) => write!(
                f,
                "nobody can get into the area '{area}': no floor with a way from the players' start lies inside it"
            ),
            Unreached::ShutOff { point, floor } => write!(
                f,
                "no way leads from the players' start to '{point}': the nearest floor with one is {floor}"
            ),
        }
    }
}

impl fmt::Display for Floor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Position { x, y, z } = self.at;
        write!(f, "{:.1} m away, x={x:.1} y={y:.1} z={z:.1}", self.metres)
    }
}
