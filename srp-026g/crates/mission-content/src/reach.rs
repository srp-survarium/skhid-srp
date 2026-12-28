//! Whether people can come to every place on its map where a mission needs them.
//!
//! The map is asked about a point when a line of the mission, or of its map's files, has somebody stand there or
//! use what is there. A point that is only looked at, heard or marked is not asked about. A seat always is: it is
//! given for a man to be there. An area is for who is in it, so somebody has to be able to get inside.
//!
//! Where a man stays, nothing may hurt him: not a fire. And the ground has to go on round him: he stands on no roof's rim, and not on a bank.
//! And what a player lays a hand on he has to look at: nobody looks for it on the bare ground beside it. A stash without
//! a model of its own is such a thing: something of the map has to be there.
//! What is carried has to be at somebody's hand from a floor, where it lies and where it is put, and to have something under it.
//!
//! A route is walked on foot from each of its stops to the next.
//!
//! And the ways of those who have to go unnoticed, calmly or round a trap are asked for as they would go them.

mod calm;
mod haven;
mod legs;
mod quiet;
#[cfg(test)]
mod tests;
mod traps;

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use mission::hand::{EYES_M, NEAR_M, clear_to, is_at_hand, is_in_reach};
use mission::map::Position;
use mission::words::ThingKind;
use mission::{Head, Name};

use crate::files::{File, FileFault, Sources};
use crate::framing;
use crate::lists::Thing;
use crate::map::{area, position};
use crate::names::{Found, words};
use crate::read::{Given, Held};

pub(crate) use legs::ends;

/// How somebody goes from one place to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gait {
    /// Without a jump, a climb or a drop.
    Foot,
    /// As a man on his round: on foot, and over no stairs and no steep ground.
    Calm,
}

/// The floors of a map.
pub trait Floors {
    /// The one nearest to a place.
    fn nearest(&self, place: Position) -> Position;
    /// The nearest that a way leads to from where the players begin.
    fn nearest_with_a_way(&self, place: Position) -> Position;
    /// Whether any floor that a way leads to is one that `holds`.
    fn is_any_with_a_way(&self, holds: &dyn Fn(Position) -> bool) -> bool;
    /// Whether whoever stands here loses health by it.
    fn hurts(&self, place: Position) -> bool;
    /// The first solid thing on the straight line from one place to the other.
    fn meets(&self, from: Position, to: Position) -> Option<Position>;
    /// How long the shortest way on foot is, in metres: without a jump, a climb or a drop. None: there is none.
    fn on_foot(&self, from: Position, to: Position) -> Option<f64>;
    /// The places of the shortest such way, which goes near none of the places that are `shut`. None: there is none.
    fn way(&self, from: Position, to: Position, gait: Gait, shut: &[Position]) -> Option<Vec<Position>>;
}

/// How long a way over these places is, in metres.
fn metres_of(way: &[Position]) -> f64 {
    way.windows(2).map(|step| step[0].distance(step[1])).sum()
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
    /// The people of a site come in there, and nobody can stand there or get away: the site names no entry, and this is its centre.
    NoWayIn(Name),
    /// No floor with a way to it lies inside the area.
    EmptyArea(Name),
    /// A group falls back there, and nowhere in it is a man out of sight.
    OpenHaven(Name),
    /// A man stays there, in a fire or whatever else hurts.
    Hurts(Name),
    /// A man stays there, and a step from him the ground falls away.
    FallsAway(Name),
    /// A man sits or kneels there, and the slope or height spread under his hip and feet is too steep.
    UnevenPose(Name),
    /// A player lays a hand on it, and whoever stands before it sees nothing there but the ground.
    NothingThere(Name),
    /// A thing is taken or put there, and no floor has it at hand.
    OutOfHand(Name),
    /// A thing lies or is put there, and nothing solid is under it.
    NothingUnder(Name),
    /// A route goes from one to the other, and nobody can on foot.
    NoWayOnFoot { from: Name, to: Name },
    /// A route goes from one to the other, and the way on foot is much longer than the straight line, both in metres.
    LongWay { from: Name, to: Name, metres: f64, straight: f64 },
    /// A leg of a calm man's route, and no way along it that he walks calmly.
    NoCalmWay { from: Name, to: Name },
    /// A calm man waits at both ends of a leg, and it is too short for a calm walk.
    ShortCalmLeg { from: Name, to: Name, metres: f64, least: f64 },
    /// A stretch of a quiet way that this post or group sees at every moment.
    NoQuietGap { from: Name, to: Name, watcher: Name },
    /// The story has this one walk the leg, and with the traps that he knows laid no way is left.
    TrapShutsWay { who: String, from: Name, to: Name },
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
    /// He stands there for a while.
    Stay,
    /// He sits there in a scene (`sit*` pose).
    Sit,
    /// He kneels there in a scene (`kneel*` pose).
    Kneel,
    /// The people of a site that names no entry come in there.
    ComesIn,
    /// He comes there and goes on, or something lies there.
    Stand,
    Use,
    /// A thing that is carried lies there or is put there.
    Hands,
    /// A player looks at it and presses the use key.
    Touch,
}

const POINT: Thing = Thing("point");

struct Place {
    at: Position,
    /// Its author says that it lies on the bare ground.
    on_ground: bool,
}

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

/// The project of the mission's map, by which the game's data name it.
pub fn project(sources: &Sources) -> String {
    let (_, line) = lines(sources, "points", "project").next().unwrap_or_else(|| panic!("a checked map names its project"));
    line.one("p")
}

/// What the map answers to a mission.
#[derive(Default)]
pub struct Answer {
    /// Where people have to come and cannot, each told where it is given, and the legs of routes that nobody walks.
    pub unreached: Vec<FileFault>,
    /// What a mission can mean, and its author may not know.
    pub remarks: Vec<FileFault>,
}

/// Asks the map whether people come to every place where the mission needs them, and walk its routes.
pub fn answer(sources: &Sources, floors: &dyn Floors) -> Answer {
    let needs = needs(sources);
    let faults = points(sources).filter_map(|(file, line)| {
        let point: Name = line.one("id");
        let seat = [Need::Stay].into();
        let is_seat = line.word() == "seat";
        let needs = if is_seat { &seat } else { needs.get(&point)? };
        let place = Place {
            at: position(line),
            on_ground: !is_seat && line.flag("on-ground"),
        };
        let unreached = Unreached::of(point, needs, place, floors)?;
        Some(file.fault(line.node.line, unreached))
    });
    let legs = legs::answer(sources, floors);
    let framing = framing::answer(sources, floors);
    let unreached = faults.chain(empty_areas(sources, floors)).chain(legs.unreached).chain(framing.faults);
    let unreached = unreached.chain(calm::faults(sources, floors));
    let unreached = unreached.chain(quiet::faults(sources, floors)).chain(traps::faults(sources, floors));
    let unreached = unreached.chain(haven::faults(sources, floors));
    Answer {
        unreached: unreached.collect(),
        remarks: legs.remarks.into_iter().chain(framing.cuts).chain(framing.film).collect(),
    }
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
        let is_inside = |floor| area.holds(floor, |point| places[point]);
        let name = line.one("id");
        let is_empty = !floors.is_any_with_a_way(&is_inside);
        is_empty.then(|| file.fault(line.node.line, Unreached::EmptyArea(name)))
    })
}

/// Every line that gives a point, with its file.
pub(crate) fn points(sources: &Sources) -> impl Iterator<Item = (&File, Given<'_>)> {
    lines(sources, "points", "point").chain(lines(sources, "seats", "seat"))
}

/// The lines `word` in the map's files that hold this `block`.
pub(crate) fn lines<'a>(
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
fn needs(sources: &Sources) -> BTreeMap<Name, BTreeSet<Need>> {
    let mut needs = BTreeMap::<Name, BTreeSet<Need>>::new();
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
                needs.entry(point).or_default().insert(need);
            }
        }
    }
    for point in bare_stashes(sources) {
        needs.entry(point).or_default().insert(Need::Touch);
    }
    let without_entry = lines(sources, "sites", "site").filter(|(_, site)| site.block().all("entry").next().is_none());
    let centers = without_entry.flat_map(|(_, site)| stands_for(sources.head(), site.one("center")));
    for center in centers {
        needs.entry(center).or_default().insert(Need::ComesIn);
    }
    // Tag teleport points in cutscenes where the same actor takes a sit/kneel pose so is_firm_pose checks them.
    for file in sources.files() {
        let names = sources.seen_from(file);
        let mut teleports: BTreeMap<String, Vec<Name>> = BTreeMap::new();
        let mut poses: BTreeMap<String, Need> = BTreeMap::new();
        for held in &file.checked.values {
            if held.word == "pose" && held.key.is_none() {
                let crate::kdl::Value::Word(word) = &held.value else { continue };
                let kind = if word.starts_with("sit") {
                    Some(Need::Sit)
                } else if word.starts_with("kneel") {
                    Some(Need::Kneel)
                } else {
                    None
                };
                if let Some(kind) = kind
                    && let Some(who) = file.checked.values.iter().find(|h| h.word == "pose" && h.key == Some("who") && h.line == held.line)
                {
                    poses.entry(who.value.to_string()).or_insert(kind);
                }
            }
        }
        for held in &file.checked.values {
            if held.word == "teleport"
                && held.key == Some("at")
                && let Some(who) = file.checked.values.iter().find(|h| h.word == "teleport" && h.key == Some("who") && h.line == held.line)
            {
                for (kind, word) in words(held.kind, &held.value) {
                    if let Ok(Found::Named(POINT, name)) = names.find(kind, &word) {
                        teleports.entry(who.value.to_string()).or_default().extend(stands_for(sources.head(), name));
                    }
                }
            }
        }
        for (who, kind) in poses {
            if let Some(points) = teleports.get(&who) {
                for point in points {
                    needs.entry(point.clone()).or_default().insert(kind);
                }
            }
        }
    }
    needs
}

/// The points of the stashes that nothing of their own is shown by.
fn bare_stashes(sources: &Sources) -> impl Iterator<Item = Name> {
    let stashes = sources.things_of(ThingKind::Stash).into_iter();
    let bare = stashes.filter(|(_, stash)| !stash.has("model"));
    let points = bare.flat_map(|(_, stash)| stash.one::<Vec<Name>>("at"));
    points.flat_map(|point| stands_for(sources.head(), point))
}

/// What the name of a point stands for: itself or, if it is an alias, a point for each option.
pub(crate) fn stands_for(head: &Head, name: Name) -> Vec<Name> {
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
        (
            "stop" | "post" | "radio" | "alarm" | "roll-call" | "starts" | "bring" | "stay",
            "at",
        ) => Some(Need::Stay),
        ("respawn-group", "")
        | (
            "entry" | "trap" | "door" | "call-help" | "mark" | "on" | "remark" | "teleport",
            "at",
        )
        | ("wave" | "pressure" | "returns", "from")
        | ("go" | "lead" | "flee" | "then" | "walk" | "sneak", "to") => Some(Need::Stand),
        ("thing", "at" | "deliver") | ("carry", "to" | "put-down") => Some(Need::Hands),
        ("crate" | "target" | "use", "at") => Some(Need::Use),
        ("on" | "remark", "use") => Some(Need::Touch),
        (
            "area" | "effect" | "text" | "marker" | "unmark" | "sound" | "sound-off" | "blast" | "gesture"
            | "face" | "say" | "lens",
            "at",
        )
        | ("stop" | "post" | "on" | "remark", "look")
        | ("post" | "remark", "face")
        | ("remark", "point-at")
        | ("site", "center")
        | ("goal", "marker")
        | ("shot", "look-at" | "focus" | "focus-to")
        | ("lamp", "at" | "to")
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
            Need::Stay | Need::Sit | Need::Kneel | Need::ComesIn | Need::Stand => 0.5,
            // The reach of the use key.
            Need::Use | Need::Touch => 2.0,
            // About as far as hands get, across and up at once: [`is_at_hand`] has the last word.
            Need::Hands => 2.2,
        }
    }
}

/// Whether a player finds a thing at this place: from some floor within reach of it his look meets something there, and not the ground.
fn is_looked_at(place: Position, floors: &dyn Floors) -> bool {
    /// Whatever is no higher over the ground than this, in metres, is stepped on in passing.
    const STEP: f64 = 0.35;
    let ground = ground_beside(place, floors);
    floors.is_any_with_a_way(&|floor| {
        let eyes = Position {
            y: floor.y + EYES_M,
            ..floor
        };
        if !is_in_reach(eyes, place) || floors.meets(eyes, clear_to(place)).is_some() {
            return false;
        }
        let met = floors.meets(eyes, past(eyes, place));
        met.is_some_and(|met| met.distance(place) <= NEAR_M && met.y - ground > STEP)
    })
}

/// Whether a thing at this place can be had from some floor.
fn is_handy(place: Position, floors: &dyn Floors) -> bool {
    floors.is_any_with_a_way(&|floor| is_at_hand(floor, place, |from, to| floors.meets(from, to).is_none()))
}

/// Whether a thing that is put here stays: something solid is under it, no farther down than it may lie from its point.
fn is_borne(place: Position, floors: &dyn Floors) -> bool {
    /// In metres: the game puts a thing that has fallen farther than this back on its point.
    const UNDER_M: f64 = 0.5;
    let under = Position { y: place.y - UNDER_M, ..place };
    floors.meets(clear_to(place), under).is_some()
}

/// The height of the ground beside a place: of the lowest floor there. Whoever looks from a kerb or a crate stands higher.
fn ground_beside(place: Position, floors: &dyn Floors) -> f64 {
    /// On the plane, and down, in metres: a table's width, and less than a storey.
    const BESIDE: f64 = 1.0;
    const DOWN: f64 = 2.0;
    let lowest = Cell::new(place.y);
    floors.is_any_with_a_way(&|floor| {
        let is_beside = (floor.x - place.x).hypot(floor.z - place.z) <= BESIDE;
        if is_beside && (place.y - DOWN..lowest.get()).contains(&floor.y) {
            lowest.set(floor.y);
        }
        false
    });
    lowest.get()
}

/// As far behind the place as something may lie that is still looked at with it.
fn past(eyes: Position, place: Position) -> Position {
    let longer = 1.0 + NEAR_M / eyes.distance(place);
    let along = |from: f64, to: f64| from + (to - from) * longer;
    Position {
        x: along(eyes.x, place.x),
        y: along(eyes.y, place.y),
        z: along(eyes.z, place.z),
    }
}

/// So far round a man the ground has to go on, in metres: he moves his feet.
const STANCE_M: f64 = 0.45;
/// By so much it may fall there, in metres. A bank that falls more is steeper than stairs.
const FALL_M: f64 = 0.3;
/// Over his feet, in metres: what is lower beside him he can step on or over.
const KNEE_M: f64 = 0.5;

/// Whether the ground goes on round whoever stands here. Where a wall or a crate rises beside him he steps nowhere, whatever
/// lies behind it.
fn is_firm(place: Position, floors: &dyn Floors) -> bool {
    let at = |[east, north]: [f64; 2], up: f64| Position {
        x: place.x + east * STANCE_M,
        y: place.y + up,
        z: place.z + north * STANCE_M,
    };
    let ground = |way: [f64; 2], from: f64, to: f64| floors.meets(at(way, from), at(way, to));
    // The point can lie a little over the ground, or in it.
    let Some(under_him) = ground([0.0; 2], 0.5, -0.5) else {
        return false;
    };
    let under_him = under_him.y - place.y;
    let mut ways = (0..8).map(|eighth| (f64::from(eighth) * std::f64::consts::FRAC_PI_4).sin_cos());
    ways.all(|(east, north)| {
        let way = [east, north];
        let knee = under_him + KNEE_M;
        let is_shut = floors.meets(at([0.0; 2], knee), at(way, knee)).is_some();
        is_shut || ground(way, under_him + FALL_M, under_him - FALL_M).is_some()
    })
}

/// Client third-person `observer_turn::ON_AXIS` push (metres forward along facing yaw).
const ON_AXIS_M: f64 = 0.22;
/// Seated/kneeling hip offset behind feet (metres) and side spread across shoulders/knees.
const POSE_HIP_BACK_M: f64 = 0.50;
const POSE_SIDE_M: f64 = 0.35;
/// Maximum height spread across the seated/kneeling footprint (metres).
const POSE_MAX_SPREAD_M: f64 = 0.06;
/// Maximum ground slope across the seated/kneeling footprint (degrees); rejects 7.1 deg slopes like medicine_choice.
const POSE_MAX_SLOPE_DEG: f64 = 6.0;

/// Whether the ground under a seated or kneeling actor is level enough across hip (`-0.50 m`), feet, and `±0.35 m`
/// sides (shifted forward by `+0.22 m` `ON_AXIS`).
fn is_firm_pose(place: Position, yaw_rad: f64, floors: &dyn Floors) -> bool {
    let (sin_y, cos_y) = yaw_rad.sin_cos();
    let fwd = [-sin_y, cos_y];
    let right = [cos_y, sin_y];
    let base = Position { x: place.x + fwd[0] * ON_AXIS_M, y: place.y, z: place.z + fwd[1] * ON_AXIS_M };
    let offsets = [
        [0.0, 0.0],
        [-fwd[0] * POSE_HIP_BACK_M, -fwd[1] * POSE_HIP_BACK_M],
        [right[0] * POSE_SIDE_M, right[1] * POSE_SIDE_M],
        [-right[0] * POSE_SIDE_M, -right[1] * POSE_SIDE_M],
    ];
    let mut ys = [0.0; 4];
    for (idx, [dx, dz]) in offsets.into_iter().enumerate() {
        let from = Position { x: base.x + dx, y: base.y + 1.0, z: base.z + dz };
        let to = Position { x: base.x + dx, y: base.y - 1.0, z: base.z + dz };
        let Some(hit) = floors.meets(from, to) else {
            return false;
        };
        ys[idx] = hit.y;
    }
    let min_y = ys.into_iter().fold(f64::INFINITY, f64::min);
    let max_y = ys.into_iter().fold(f64::NEG_INFINITY, f64::max);
    if max_y - min_y > POSE_MAX_SPREAD_M {
        return false;
    }
    let hip_slope_deg = ((ys[1] - ys[0]).abs() / POSE_HIP_BACK_M).atan().to_degrees();
    let side_slope_deg = ((ys[2] - ys[3]).abs() / (2.0 * POSE_SIDE_M)).atan().to_degrees();
    hip_slope_deg <= POSE_MAX_SLOPE_DEG && side_slope_deg <= POSE_MAX_SLOPE_DEG
}

impl Unreached {
    fn of(point: Name, needs: &BTreeSet<Need>, place: Place, floors: &dyn Floors) -> Option<Unreached> {
        let Place { at: place, on_ground } = place;
        let nearest = needs.first()?;
        let too_far = |at: Position| {
            let metres = place.distance(at);
            (metres > nearest.within()).then_some(Floor { at, metres })
        };
        if *nearest == Need::ComesIn && too_far(floors.nearest_with_a_way(place)).is_some() {
            return Some(Unreached::NoWayIn(point));
        }
        if let Some(floor) = too_far(floors.nearest(place)) {
            return Some(Unreached::OffFloor { point, floor });
        }
        if let Some(floor) = too_far(floors.nearest_with_a_way(place)) {
            return Some(Unreached::ShutOff { point, floor });
        }
        let [stays, carries, touches] = [Need::Stay, Need::Hands, Need::Touch].map(|need| needs.contains(&need));
        let poses = needs.contains(&Need::Sit) || needs.contains(&Need::Kneel);
        if stays && floors.hurts(place) {
            Some(Unreached::Hurts(point))
        } else if stays && !is_firm(place, floors) {
            Some(Unreached::FallsAway(point))
        } else if poses && !is_firm_pose(place, 0.0, floors) {
            Some(Unreached::UnevenPose(point))
        } else if carries && !is_borne(place, floors) {
            Some(Unreached::NothingUnder(point))
        } else if carries && !is_handy(place, floors) {
            Some(Unreached::OutOfHand(point))
        } else if touches && !on_ground && !is_looked_at(place, floors) {
            Some(Unreached::NothingThere(point))
        } else {
            None
        }
    }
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
            Unreached::NoWayIn(center) => write!(
                f,
                "the people of a site come in at its centre '{center}' if it names no entry, and no way leads from the players' start \
                 to there: give the site an 'entry at=' where a man can stand and walk out"
            ),
            Unreached::EmptyArea(area) => write!(
                f,
                "nobody can get into the area '{area}': no floor with a way from the players' start lies inside it"
            ),
            Unreached::OpenHaven(haven) => write!(
                f,
                "'{haven}' is no safe ground to fall back to: nowhere in it is a man out of sight from 3 of 8 sides at 40 m; take a place among walls"
            ),
            Unreached::Hurts(point) => write!(f, "a man stays at '{point}', and what is there hurts him"),
            Unreached::FallsAway(point) => write!(
                f,
                "a man stays at '{point}', and the ground falls away beside him: his place is at least half a metre from a rim, and on no steep bank"
            ),
            Unreached::UnevenPose(point) => write!(
                f,
                "'{point}' is on uneven or sloped ground where a seated or kneeling actor floats or clips (max spread {POSE_MAX_SPREAD_M} m, slope {POSE_MAX_SLOPE_DEG} deg)"
            ),
            Unreached::NothingThere(point) => write!(
                f,
                "a player lays a hand on '{point}', and whoever stands before it sees nothing there but the ground: put the point on the thing itself, or say on-ground=#true if it lies there on purpose"
            ),
            Unreached::OutOfHand(point) => write!(
                f,
                "a thing is taken or put at '{point}', and from no floor with a way from the players' start is it at a man's hand: \
                 within 1.2 m across, no more than 1.8 m over his feet or 0.5 m under them, with nothing between"
            ),
            Unreached::NothingUnder(point) => write!(
                f,
                "a thing lies or is put at '{point}', and nothing is within 0.5 m under it: put the point on the floor, the desk or \
                 the shelf that bears the thing"
            ),
            Unreached::NoWayOnFoot { from, to } => write!(
                f,
                "nobody can walk from '{from}' to '{to}': without a jump, a climb or a drop no way leads there, and a man on his \
                 round takes none"
            ),
            Unreached::LongWay { from, to, metres, straight } => write!(
                f,
                "on foot it is {metres:.0} m from '{from}' to '{to}', and {straight:.0} m in a straight line"
            ),
            Unreached::NoCalmWay { from, to } => write!(
                f,
                "a calm man walks from '{from}' to '{to}', and every way there takes stairs or ground steeper than 25 degrees: give \
                 the route a stop that leads round, or move one of the two"
            ),
            Unreached::ShortCalmLeg { from, to, metres, least } => write!(
                f,
                "a calm man waits at '{from}' and at '{to}', {metres:.1} m apart, and walks calmly no less than {least} m: move the \
                 stops apart, or take the wait out of one"
            ),
            Unreached::NoQuietGap { from, to, watcher } => write!(
                f,
                "the quiet way from '{from}' to '{to}' is seen by '{watcher}' whichever way he looks, so the guide would wait for \
                 ever: put a stop behind cover, or turn his look away"
            ),
            Unreached::TrapShutsWay { who, from, to } => write!(
                f,
                "'{who}' walks from '{from}' to '{to}' and is told of the traps there, which leave him no way: move a trap or the stops"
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
