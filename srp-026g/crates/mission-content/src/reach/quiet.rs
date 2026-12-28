//! The quiet way: the guide goes from one stop to the next when no calm man would notice the players on the way. A stretch that a man
//! sees whichever way he looks and wherever on his round he is has no such moment, and there the guide would wait for ever.

use std::collections::{BTreeMap, BTreeSet};

use mission::Name;
use mission::hand::EYES_M;
use mission::map::Position;
use mission::words::{How, PostKind, Relation};
use mission_rule::calm_eyes::{AHEAD_M, CONE_DEG, CROUCH_WALK_MPS, CROUCHED, EDGE_M, SURE_FAR_S, SURE_NEAR_S};

use super::legs::{Leg, legs, place};
use super::{Floors, Gait, Unreached, lines, metres_of, points, stands_for};
use crate::files::{FileFault, Sources};
use crate::read::Given;
use crate::shared::profiles;
use crate::walks::walks;

/// A stretch is looked at every so many metres, and a round from every so many.
const STRETCH_M: f64 = 0.5;
const ROUND_M: f64 = 2.0;
/// Over the feet of a man who crouches: his chest and his head, metres.
const CROUCHING_M: [f64; 2] = [0.8, 1.15];
/// Over the feet of a man who sits or squats, his eyes, metres.
const SITTING_EYES_M: f64 = 1.0;
/// At so much of the time to be sure a man already turns his head.
const NOTICED: f64 = 0.5;

/// One way in which a man stands on his duty: his eyes, and a place that he looks at.
struct Look {
    eyes: Position,
    at: Position,
}

/// A man who is there in every match, and every way in which he stands on his duty.
struct Watcher {
    /// His post, or his group's name.
    name: Name,
    sight_m: f64,
    looks: Vec<Look>,
}

pub(super) fn faults(sources: &Sources, floors: &dyn Floors) -> Vec<FileFault> {
    let quiet: Vec<Name> = walks(sources).into_iter().filter(|walk| walk.how == Some(How::Quiet)).map(|walk| walk.route).collect();
    if quiet.is_empty() {
        return Vec::new();
    }
    let watchers = watchers(sources, floors);
    let mut faults = Vec::new();
    // A stretch that is walked there and back is told once: it is seen or not from either end.
    let mut looked_at = BTreeSet::new();
    for Leg { file, line, route, from, to } in legs(sources) {
        let mut stretch = [from.clone(), to.clone()];
        stretch.sort();
        if !quiet.contains(&route) || !looked_at.insert(stretch) {
            continue;
        }
        let [starts, ends] = [&from, &to].map(|point| place(sources, point));
        let Some(stretch) = floors.way(starts, ends, Gait::Foot, &[]) else {
            continue;
        };
        let stretch = every(&stretch, STRETCH_M);
        let always_sees = |watcher: &&Watcher| {
            !watcher.looks.is_empty() && watcher.looks.iter().all(|look| notices(look, watcher.sight_m, &stretch, floors))
        };
        if let Some(watcher) = watchers.iter().find(always_sees) {
            faults.push(file.fault(line, Unreached::NoQuietGap { from, to, watcher: watcher.name.clone() }));
        }
    }
    faults
}

/// Whether a calm man who stands so turns his head at somebody who goes this way crouched.
fn notices(look: &Look, sight_m: f64, stretch: &[Position], floors: &dyn Floors) -> bool {
    let bearing = |to: Position| (to.x - look.eyes.x).atan2(to.z - look.eyes.z);
    let ahead = bearing(look.at);
    let half = f64::from(CONE_DEG).to_radians() / 2.0;
    let mut gauge = 0.0;
    stretch.iter().any(|&feet| {
        let off = (bearing(feet) - ahead + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        let reach = sight_m + (f64::from(EDGE_M) - sight_m) * (off.abs() / half);
        let away = (feet.x - look.eyes.x).hypot(feet.z - look.eyes.z);
        let shows = |up: f64| floors.meets(look.eyes, Position { y: feet.y + up, ..feet }).is_none();
        if off.abs() <= half && away <= reach && CROUCHING_M.into_iter().any(shows) {
            let sure_s = (f64::from(SURE_NEAR_S) + f64::from(SURE_FAR_S) * away / reach) * f64::from(CROUCHED);
            gauge += STRETCH_M / f64::from(CROUCH_WALK_MPS) / sure_s;
        } else {
            gauge = 0.0;
        }
        gauge >= NOTICED
    })
}

/// The men of the sides that are hostile to the players', at the posts that are always manned and on their patrols.
fn watchers(sources: &Sources, floors: &dyn Floors) -> Vec<Watcher> {
    let mut watchers = Vec::new();
    let sights = profiles(&mut sources.definitions());
    for (_, group) in sources.groups() {
        if !is_hostile(sources, &group.one("side")) {
            continue;
        }
        let Some(life) = group.block().at_most_once("life") else {
            continue;
        };
        let men = group.block().any("character").chain(group.block().any("characters"));
        // The shortest sight among them: no way is refused that one of them might not see.
        let sight_m = men
            .map(|man| sights.get(&man.one::<Name>("profile")).and_then(|kind| kind.sight).map_or(f64::from(AHEAD_M), |sight| sight.0))
            .fold(f64::from(AHEAD_M) * 2.0, f64::min);
        if let Some(patrol) = life.block().at_most_once("patrol") {
            let looks = round(sources, floors, &patrol.one::<Vec<Name>>("route"));
            watchers.push(Watcher { name: group.one("id"), sight_m, looks });
        }
        if let Some(site) = life.block().at_most_once("site") {
            let at = stands_for(sources.head(), site.one("id"));
            let sites = lines(sources, "sites", "site").filter(|(_, line)| at.contains(&line.one("id")));
            let posts = sites.flat_map(|(_, site)| site.block().all("post")).filter(|post| post.flag("always"));
            watchers.extend(posts.map(|post| {
                let looks = match post.at_most_one::<Vec<Name>>("route") {
                    Some(routes) => round(sources, floors, &routes),
                    None => stands(sources, post),
                };
                Watcher { name: post.one("id"), sight_m, looks }
            }));
        }
    }
    watchers
}

fn is_hostile(sources: &Sources, side: &Name) -> bool {
    sources.lines_of("cast", "relation").any(|(_, relation)| {
        let sides = [relation.one::<Name>("a"), relation.one::<Name>("b")];
        let other = sides.iter().position(|one| one == side).map(|at| &sides[1 - at]);
        relation.one::<Relation>("kind") == Relation::Hostile && other.is_some_and(|other| sources.is_players_side(other))
    })
}

/// How a man stands at his post: turned to each of the things that he looks at in turn.
fn stands(sources: &Sources, post: Given) -> Vec<Look> {
    let Some(at) = post.at_most_one::<Name>("at") else {
        return Vec::new();
    };
    let up = match post.one::<PostKind>("kind") {
        PostKind::Sit | PostKind::Squat => SITTING_EYES_M,
        PostKind::Guard | PostKind::Lookout | PostKind::Stand | PostKind::Walk | PostKind::Inside | PostKind::Work => EYES_M,
    };
    let feet = place(sources, &at);
    let eyes = Position { y: feet.y + up, ..feet };
    let looked_at = post.at_most_one::<Vec<Name>>("look").or_else(|| post.at_most_one::<Name>("face").map(|face| vec![face]));
    let looked_at = looked_at.unwrap_or_default().into_iter();
    looked_at.map(|point| Look { eyes, at: place(sources, &point) }).collect()
}

/// How a man stands on these rounds: on his way, turned ahead, and at each stop turned to what he looks at there.
fn round(sources: &Sources, floors: &dyn Floors, routes: &[Name]) -> Vec<Look> {
    let eyes = |feet: Position| Position { y: feet.y + EYES_M, ..feet };
    let mut looks = Vec::new();
    for Leg { from, to, .. } in legs(sources).into_iter().filter(|leg| routes.contains(&leg.route)) {
        let [starts, ends] = [&from, &to].map(|point| place(sources, point));
        let way = floors.way(starts, ends, Gait::Foot, &[]).unwrap_or_default();
        let way = every(&way, ROUND_M);
        looks.extend(way.windows(2).map(|step| Look { eyes: eyes(step[0]), at: step[1] }));
    }
    let stops = lines(sources, "routes", "route").filter(|(_, route)| routes.contains(&route.one("id")));
    let places: BTreeMap<Name, Position> = points(sources).map(|(_, line)| (line.one("id"), crate::map::position(line))).collect();
    for stop in stops.flat_map(|(_, route)| route.block().deep()).filter(|line| line.word() == "stop") {
        let at = places[&stop.one::<Name>("at")];
        let looked_at = stop.at_most_one::<Vec<Name>>("look").unwrap_or_default().into_iter();
        looks.extend(looked_at.map(|point| Look { eyes: eyes(at), at: places[&point] }));
    }
    looks
}

/// The way as places no further apart than this.
fn every(way: &[Position], metres: f64) -> Vec<Position> {
    let Some((&first, rest)) = way.split_first() else {
        return Vec::new();
    };
    let count = (metres_of(way) / metres).ceil() as usize;
    let mut places = vec![first];
    let (mut from, mut gone) = (first, 0.0);
    let mut rest = rest.iter();
    let mut to = rest.next();
    for n in 1..=count {
        let wanted = n as f64 * metres;
        while let Some(&next) = to {
            let step = from.distance(next);
            if gone + step >= wanted {
                let part = (wanted - gone) / step;
                let along = |from: f64, to: f64| from + (to - from) * part;
                places.push(Position { x: along(from.x, next.x), y: along(from.y, next.y), z: along(from.z, next.z) });
                break;
            }
            (from, gone, to) = (next, gone + step, rest.next());
        }
    }
    places
}
