//! The files of a map: its points, areas, routes and sites.

#[cfg(test)]
pub(crate) mod tests;

use std::collections::BTreeMap;

use mission::Name;
use mission::map::{
    Area, Camera, Entry, Gathering, Ground, Leaf, Leg, Map, NoiseAnswer, OutsideNoise, Point, Position, Post, PostPlace, Relief,
    Round, Route, Seat, Site, Stop, WhenWary,
};
use mission::words::PostKind;

use crate::definitions::Definitions;
use crate::forms::{NoiseAnswerWord, Shape};
use crate::read::Given;
use crate::{Fault, Unfit};

pub(crate) fn read(definitions: &mut Definitions) -> Map {
    let mut points = definitions.sound("points", "point", point);
    points.extend(definitions.all("seats", "seat", seat));
    let project = definitions.files("points", |_, lines| lines.once("project").one("p"));
    let leaves = definitions.files("points", |_, lines| lines.all("leaf").map(leaf).collect::<Vec<_>>());
    Map {
        project: project.into_iter().next().unwrap_or_else(|| {
            panic!("a checked mission starts at a point of its map, so the map has a file of them")
        }),
        points,
        respawn_groups: definitions.all("points", "respawn-group", Given::names),
        crates: definitions.all("points", "crate", |line| line.one("at")),
        cameras: definitions.all("cameras", "camera", camera),
        areas: definitions.sound("areas", "area", area),
        routes: definitions.sound("routes", "route", route),
        sites: definitions.sound("sites", "site", site),
        leaves: leaves.into_iter().flatten().collect(),
    }
}

fn leaf(line: Given) -> Leaf {
    Leaf {
        hinge: position(line),
        shut: line.one("shut"),
        open: line.one("open"),
        width: line.one("width"),
        height: line.one("height"),
        model: line.one("model"),
    }
}

pub(crate) fn position(line: Given) -> Position {
    Position {
        x: line.one("x"),
        y: line.one("y"),
        z: line.one("z"),
    }
}

fn point(line: Given) -> Result<Point, Fault> {
    let min_distance = line.at_most_one("min-distance");
    let entry = match (line.flag("entry"), min_distance) {
        (true, min_distance) => Some(Entry { min_distance }),
        (false, None) => None,
        (false, Some(_)) => return Err(Fault::new(line.node.line, Unfit::DistanceOfNoEntry)),
    };
    Ok(Point {
        position: position(line),
        yaw: line.at_most_one("yaw"),
        entry,
        seat: None,
        on_ground: line.flag("on-ground"),
    })
}

/// A seat is a place like a point.
fn seat(line: Given) -> Point {
    Point {
        position: position(line),
        yaw: Some(line.one("facing")),
        entry: None,
        seat: Some(Seat {
            height: line.one("height"),
            kind: line.one("kind"),
        }),
        on_ground: false,
    }
}

fn camera(line: Given) -> Camera {
    Camera {
        position: position(line),
        field_of_view: line.at_most_one("fov"),
    }
}

pub(crate) fn area(line: Given) -> Result<Area, Fault> {
    let corner = |line: Given| [line.one("x"), line.one("z")];
    let corners: Vec<[f64; 2]> = line.block().all("v").map(corner).collect();
    let round = (line.at_most_one("at"), line.at_most_one("r"));
    let ground = match (line.one("shape"), round, corners.len()) {
        (Shape::Circle, (Some(at), Some(r)), 0) => Ground::Circle { at, r },
        (Shape::Polygon, (None, None), 3..) => Ground::Polygon(corners),
        _ => return Err(Fault::new(line.node.line, Unfit::Ground)),
    };
    let (low, high) = (line.at_most_one("low"), line.at_most_one("high"));
    if let (Some(low), Some(high)) = (low, high)
        && low >= high
    {
        return Err(Fault::new(line.node.line, Unfit::Heights { low, high }));
    }
    Ok(Area { ground, low, high })
}

fn route(line: Given) -> Result<Route, Fault> {
    let round = match (line.at_most_one("loop"), line.flag("either-way")) {
        (Some(false), false) => Round::ThereAndBack,
        (Some(false), true) => return Err(Fault::new(line.node.line, Unfit::EitherWayBack)),
        (Some(true) | None, true) => Round::EitherWay,
        (Some(true) | None, false) => Round::OneWay,
    };
    let leg = |line: Given| match line.word() {
        "stop" => Ok(Leg::Stop(stop(line))),
        _ => fork(line).map(Leg::Fork),
    };
    let way = line.block().in_order(&["stop", "fork"]).map(leg);
    let way = way.collect::<Result<Vec<_>, _>>()?;
    if fewest_stops(&way) < 2 {
        return Err(Fault::new(line.node.line, Unfit::FewStops));
    }
    Ok(Route {
        round,
        when_wary: line.at_most_one("when-wary"),
        way,
    })
}

fn fork(line: Given) -> Result<BTreeMap<Name, Vec<Stop>>, Fault> {
    let ways = line.block().all("leg");
    let stops = |way: Given| way.block().all("stop").map(stop).collect();
    let ways: BTreeMap<_, _> = ways.map(|way| (way.one("id"), stops(way))).collect();
    match ways.len() {
        2..=3 => Ok(ways),
        ways => Err(Fault::new(line.node.line, Unfit::Fork { ways })),
    }
}

/// How many stops a walker makes at the least, whichever ways its forks draw.
fn fewest_stops(way: &[Leg]) -> usize {
    let stops = way.iter().map(|leg| match leg {
        Leg::Stop(_) => 1,
        Leg::Fork(ways) => ways.values().map(Vec::len).min().unwrap_or(0),
    });
    stops.sum()
}

fn stop(line: Given) -> Stop {
    Stop {
        at: line.one("at"),
        wait: line.at_most_one("wait"),
        look: line.at_most_one("look").unwrap_or_default(),
        pose: line.at_most_one("pose"),
        gun: line.at_most_one("gun"),
        act: line.at_most_one("do"),
        meet: line.flag("meet"),
    }
}

fn outside_noise(line: Given) -> OutsideNoise {
    let answer = match line.at_most_one::<NoiseAnswerWord>("answer") {
        Some(NoiseAnswerWord::Wary) => NoiseAnswer::Wary,
        Some(NoiseAnswerWord::Walk) | None => NoiseAnswer::Walk,
    };
    OutsideNoise { area: line.one("area"), answer }
}

fn site(line: Given) -> Result<Site, Fault> {
    let block = line.block();
    let gathering = |line: Given| Gathering {
        posts: line.one("posts"),
        pastimes: line.one("kinds"),
    };
    let relief = |line: Given| Relief {
        post: line.one("post"),
        every: line.one("every"),
    };
    let posts: Vec<Post> = block.all("post").map(post).collect::<Result<_, _>>()?;
    for line in block.in_order(&["gather", "relief", "when-wary"]) {
        let mut named = posts_named_by(line).into_iter();
        if let Some(other) = named.find(|name| posts.iter().all(|post| post.name != *name)) {
            return Err(Fault::new(line.node.line, Unfit::PostOfAnotherSite(other)));
        }
    }
    Ok(Site {
        center: line.one("center"),
        posts,
        gatherings: block
            .all("gather")
            .map(|line| (line.one("id"), gathering(line)))
            .collect(),
        reliefs: block.all("relief").map(relief).collect(),
        radio: block.at_most_once("radio").map(|line| line.one("at")),
        alarm: block.at_most_once("alarm").map(|line| line.one("at")),
        entries: block.all("entry").map(|line| line.one("at")).collect(),
        outside_noise: block.at_most_once("outside-noise").map(outside_noise),
        when_wary: block.at_most_once("when-wary").map(|line| WhenWary {
            keep: line.one("keep"),
            man: line.at_most_one("man").unwrap_or_default(),
            leave: line.at_most_one("leave").unwrap_or_default(),
            pairs: line.flag("pairs"),
            boss_inside: line.flag("boss-inside"),
        }),
    })
}

/// The posts that this line of a site's block speaks of.
pub(crate) fn posts_named_by(line: Given) -> Vec<Name> {
    match line.word() {
        "gather" => line.one("posts"),
        "relief" => vec![line.one("post")],
        _ => {
            let keep = Some(line.one::<Vec<Name>>("keep"));
            let posts = [keep, line.at_most_one("man"), line.at_most_one("leave")];
            posts.into_iter().flatten().flatten().collect()
        }
    }
}

fn post(line: Given) -> Result<Post, Fault> {
    let kind = line.one("kind");
    let routes: Option<Vec<Name>> = line.at_most_one("route");
    let place = match (kind, line.at_most_one("at"), routes) {
        (PostKind::Inside, None, None) => PostPlace::Inside,
        (PostKind::Walk, None, Some(routes)) => PostPlace::Route(routes),
        (PostKind::Inside | PostKind::Walk, _, _) | (_, None, _) | (_, _, Some(_)) => {
            return Err(Fault::new(line.node.line, Unfit::PostPlace(kind)));
        }
        (_, Some(at), None) => PostPlace::Point(at),
    };
    Ok(Post {
        name: line.one("id"),
        kind,
        priority: line.one("prio"),
        always: line.at_most_one("always").unwrap_or(false),
        weight: line.at_most_one("weight").unwrap_or(1),
        place,
        look: line.at_most_one("look").unwrap_or_default(),
        face: line.at_most_one("face"),
        behind: line.at_most_one("behind"),
    })
}
