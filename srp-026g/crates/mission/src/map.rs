//! The places of a map that its missions can name.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::names::{Asks, NameKind, all};
use crate::words::{Gun, LeafModel, PostKind, Rest};
use crate::{Degrees, Metres, Name, Span};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Map {
    /// The game's map project in which its points were measured and its missions are played.
    pub project: String,
    pub points: BTreeMap<Name, Point>,
    /// The points at which players come back.
    pub respawn_groups: BTreeMap<Name, Vec<Name>>,
    /// The points of the ammo crates.
    pub crates: BTreeMap<Name, Name>,
    pub cameras: BTreeMap<Name, Camera>,
    pub areas: BTreeMap<Name, Area>,
    pub routes: BTreeMap<Name, Route>,
    pub sites: BTreeMap<Name, Site>,
    /// The leaves of its doors, in the order the files give them.
    pub leaves: Vec<Leaf>,
}

/// A door's leaf, as the map's project holds it: in its shut pose and in its open one. It turns about its hinge.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Leaf {
    /// The foot of the hinge.
    pub hinge: Position,
    /// Where the shut leaf leads from its hinge, as a compass: 0 north, 90 east.
    pub shut: Degrees,
    /// The same of the open leaf.
    pub open: Degrees,
    pub width: Metres,
    pub height: Metres,
    pub model: LeafModel,
}

/// So near to each other the free edges of the two shut leaves of a double door are, metres.
const MEET_M: f64 = 0.1;

/// The leaves that one doorway has, by their numbers on the map: one, or the two of a double door, whose free edges meet
/// when they are shut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Doorway {
    pub first: usize,
    pub second: Option<usize>,
}

impl Doorway {
    pub fn leaves(self) -> impl Iterator<Item = usize> {
        std::iter::once(self.first).chain(self.second)
    }
}

impl Map {
    /// Its doorways, in the order of their first leaves.
    pub fn doorways(&self) -> Vec<Doorway> {
        let meets = |one: &Leaf, other: &Leaf| {
            let (one, other) = (one.edge(false), other.edge(false));
            (one.x - other.x).hypot(one.z - other.z).hypot(one.y - other.y) <= MEET_M
        };
        let mut taken = vec![false; self.leaves.len()];
        let mut doorways = Vec::new();
        for (first, leaf) in self.leaves.iter().enumerate() {
            if std::mem::replace(&mut taken[first], true) {
                continue;
            }
            let second = (first + 1..self.leaves.len()).find(|&other| !taken[other] && meets(leaf, &self.leaves[other]));
            if let Some(second) = second {
                taken[second] = true;
            }
            doorways.push(Doorway { first, second });
        }
        doorways
    }
}

impl Leaf {
    /// The middle of the foot of the leaf in a pose.
    pub fn middle(&self, open: bool) -> Position {
        let (sin, cos) = if open { self.open } else { self.shut }.0.to_radians().sin_cos();
        let half = 0.5 * self.width.0;
        let Position { x, y, z } = self.hinge;
        Position { x: x + half * sin, y, z: z + half * cos }
    }

    /// The free edge of the foot of the leaf in a pose.
    pub fn edge(&self, open: bool) -> Position {
        let middle = self.middle(open);
        let Position { x, z, .. } = self.hinge;
        Position { x: 2.0 * middle.x - x, z: 2.0 * middle.z - z, ..middle }
    }

    /// How far `place` is, over the ground, from the leaf in a pose.
    pub fn distance(&self, place: Position, open: bool) -> f64 {
        let middle = self.middle(open);
        let (along_x, along_z) = (2.0 * (middle.x - self.hinge.x), 2.0 * (middle.z - self.hinge.z));
        let (from_x, from_z) = (place.x - self.hinge.x, place.z - self.hinge.z);
        let square = along_x * along_x + along_z * along_z;
        let part = if square > 0.0 { ((from_x * along_x + from_z * along_z) / square).clamp(0.0, 1.0) } else { 0.0 };
        (from_x - part * along_x).hypot(from_z - part * along_z)
    }
}

/// In metres: `x` is east, `y` is up, `z` is north.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub position: Position,
    /// As a compass: 0 looks north and 90 east. None: north.
    pub yaw: Option<Degrees>,
    /// A body may appear here.
    pub entry: Option<Entry>,
    /// A man can sit here, or stand at a table.
    pub seat: Option<Seat>,
    /// It lies on the bare ground on purpose, as a hatch does: a pin has to show it, since nobody looks for a thing there.
    pub on_ground: bool,
}

/// Where a body may appear while no player sees it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// No player may be nearer; None: as for every entry.
    pub min_distance: Option<Metres>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seat {
    /// Of the seat, or of the table's top.
    pub height: Metres,
    pub kind: Rest,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    pub position: Position,
    pub field_of_view: Option<Degrees>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Area {
    pub ground: Ground,
    /// The heights between which somebody is inside; None: without an end.
    pub low: Option<f64>,
    pub high: Option<f64>,
}

/// An area from above.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Ground {
    Circle {
        at: Name,
        r: Metres,
    },
    /// Three corners or more, as `x` and `z`.
    Polygon(Vec<[f64; 2]>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Route {
    pub round: Round,
    /// The route that a wary group walks instead.
    pub when_wary: Option<Name>,
    pub way: Vec<Leg>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Round {
    /// Always the same way round.
    OneWay,
    /// Each round is drawn the one way or the other.
    EitherWay,
    ThereAndBack,
}

/// A part of a route.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Leg {
    Stop(Stop),
    /// One of these ways is drawn at each pass, never the same twice in a row.
    Fork(BTreeMap<Name, Vec<Stop>>),
}

/// What a man does on his way at a point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stop {
    pub at: Name,
    /// In seconds; None: he walks on.
    pub wait: Option<Span>,
    pub look: Vec<Name>,
    pub pose: Option<Name>,
    pub gun: Option<Gun>,
    pub act: Option<Name>,
    /// He and men of his side who are near come together for a few words.
    pub meet: bool,
}

/// A camp, or another place where people have posts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Site {
    pub center: Name,
    /// As the file orders them.
    pub posts: Vec<Post>,
    pub gatherings: BTreeMap<Name, Gathering>,
    pub reliefs: Vec<Relief>,
    pub radio: Option<Name>,
    pub alarm: Option<Name>,
    /// Where its people may get a body.
    pub entries: Vec<Name>,
    pub when_wary: Option<WhenWary>,
    pub outside_noise: Option<OutsideNoise>,
}

/// What the men of a site do about a noise whose source is outside their ground, while none of them has seen a foe or
/// been hit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OutsideNoise {
    pub area: Name,
    pub answer: NoiseAnswer,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoiseAnswer {
    /// As to any noise.
    #[default]
    Walk,
    /// They turn to it and are on their guard, and nobody goes there.
    Wary,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Post {
    pub name: Name,
    pub kind: PostKind,
    /// The free post with the highest is taken first.
    pub priority: i64,
    /// Manned in every run, before those that are drawn.
    pub always: bool,
    /// How likely it is among those that are drawn, against the others; 1 unless said.
    pub weight: i64,
    pub place: PostPlace,
    pub look: Vec<Name>,
    pub face: Option<Name>,
    /// The free room behind the man.
    pub behind: Option<Metres>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PostPlace {
    Point(Name),
    /// The routes that its holder walks, of which one is drawn for a run; never none.
    Route(Vec<Name>),
    /// Its holder has no body.
    Inside,
}

/// The men at these posts do one of these pastimes together, then another.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gathering {
    pub posts: Vec<Name>,
    pub pastimes: Vec<Name>,
}

/// So often another man takes over the post.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Relief {
    pub post: Name,
    /// In seconds.
    pub every: Span,
}

/// What changes at a site after an alarm.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WhenWary {
    /// Posts that stay manned.
    pub keep: Vec<Name>,
    /// Posts that are manned only then.
    pub man: Vec<Name>,
    pub leave: Vec<Name>,
    pub pairs: bool,
    /// The holder of the post [`WhenWary::BOSS`] goes into the house: to the entry of the site nearest to that post.
    pub boss_inside: bool,
}

impl WhenWary {
    /// The post that `boss-inside` is about.
    pub const BOSS: &str = "boss";
}

impl Site {
    /// Its posts that are not manned only after an alarm, as the file orders them.
    pub fn manned_while_calm(&self) -> impl Iterator<Item = &Post> {
        let is_only_when_wary = |name: &Name| self.when_wary.as_ref().is_some_and(|wary| wary.man.contains(name));
        self.posts.iter().filter(move |post| !is_only_when_wary(&post.name))
    }
}

impl Position {
    /// In metres, with the height counted.
    pub fn distance(self, to: Position) -> f64 {
        let level = (to.x - self.x).hypot(to.z - self.z);
        level.hypot(to.y - self.y)
    }
}

impl Area {
    /// Whether somebody can stand in this area and in `other` at once.
    pub fn meets(&self, other: &Area, point: impl Fn(&Name) -> Position) -> bool {
        let is_above = |one: &Area, two: &Area| one.low.zip(two.high).is_some_and(|(low, high)| low > high);
        if is_above(self, other) || is_above(other, self) {
            return false;
        }
        match (&self.ground, &other.ground) {
            (Ground::Circle { at, r }, Ground::Circle { at: centre, r: reach }) => {
                let [one, two] = [point(at), point(centre)];
                (one.x - two.x).hypot(one.z - two.z) <= r.0 + reach.0
            }
            (Ground::Circle { at, r }, Ground::Polygon(corners))
            | (Ground::Polygon(corners), Ground::Circle { at, r }) => {
                let centre = point(at);
                is_among(corners, centre) || sides(corners).any(|side| from_side(centre, side) <= r.0)
            }
            (Ground::Polygon(one), Ground::Polygon(two)) => {
                let holds_a_corner = |of: &[[f64; 2]], others: &[[f64; 2]]| {
                    others.iter().any(|&[x, z]| is_among(of, Position { x, y: 0.0, z }))
                };
                holds_a_corner(one, two)
                    || holds_a_corner(two, one)
                    || sides(one).any(|side| sides(two).any(|other| is_cut(side, other)))
            }
        }
    }
}

/// The sides of the polygon with these corners.
fn sides(corners: &[[f64; 2]]) -> impl Iterator<Item = [[f64; 2]; 2]> + '_ {
    let next = corners.iter().cycle().skip(1);
    corners.iter().zip(next).map(|(&from, &to)| [from, to])
}

/// The metres over the ground from there to the nearest place of the side.
fn from_side(Position { x, z, .. }: Position, [[ax, az], [bx, bz]]: [[f64; 2]; 2]) -> f64 {
    let (dx, dz) = (bx - ax, bz - az);
    let length = dx * dx + dz * dz;
    let along = if length > 0.0 { (((x - ax) * dx + (z - az) * dz) / length).clamp(0.0, 1.0) } else { 0.0 };
    (x - ax - along * dx).hypot(z - az - along * dz)
}

/// Whether the two sides cross.
fn is_cut([a, b]: [[f64; 2]; 2], [c, d]: [[f64; 2]; 2]) -> bool {
    let turn = |[ox, oz]: [f64; 2], [px, pz]: [f64; 2], [qx, qz]: [f64; 2]| (px - ox) * (qz - oz) - (pz - oz) * (qx - ox);
    turn(a, b, c) * turn(a, b, d) < 0.0 && turn(c, d, a) * turn(c, d, b) < 0.0
}

impl Map {
    /// Whether somebody whose feet are here is inside the area.
    pub fn is_inside(&self, area: &Name, feet: Position) -> bool {
        self.areas[area].holds(feet, |point| self.points[point].position)
    }
}

impl Area {
    /// The same for an area by itself; `point` says where a point of its map is.
    pub fn holds(&self, feet: Position, point: impl Fn(&Name) -> Position) -> bool {
        let Area { ground, low, high } = self;
        let is_low_enough = high.is_none_or(|high| feet.y <= high);
        let is_high_enough = low.is_none_or(|low| feet.y >= low);
        let is_on_ground = match ground {
            Ground::Circle { at, r } => {
                let center = point(at);
                (feet.x - center.x).hypot(feet.z - center.z) <= r.0
            }
            Ground::Polygon(corners) => is_among(corners, feet),
        };
        is_low_enough && is_high_enough && is_on_ground
    }
}

/// Somebody is inside a polygon if a line from him to the east crosses its edges an odd number of times.
fn is_among(corners: &[[f64; 2]], Position { x, z, .. }: Position) -> bool {
    let edges = corners.iter().zip(corners.iter().cycle().skip(1));
    let crossed = edges.filter(|([from_x, from_z], [to_x, to_z])| {
        let reaches = (*from_z > z) != (*to_z > z);
        reaches && x < from_x + (z - from_z) / (to_z - from_z) * (to_x - from_x)
    });
    crossed.count() % 2 == 1
}

impl Asks for Map {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Map {
            // The game's own.
            project: _,
            points: _,
            respawn_groups,
            crates,
            cameras: _,
            areas,
            routes,
            sites,
            leaves: _,
        } = self;
        all(NameKind::Point, respawn_groups.values_mut().flatten(), each);
        all(NameKind::Point, crates.values_mut(), each);
        areas.asks(each);
        routes.asks(each);
        sites.asks(each);
    }
}

impl Asks for Area {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Area {
            ground,
            low: _,
            high: _,
        } = self;
        match ground {
            Ground::Circle { at, r: _ } => each(NameKind::Point, at),
            Ground::Polygon(_) => {}
        }
    }
}

impl Asks for Route {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Route {
            round: _,
            when_wary,
            way,
        } = self;
        all(NameKind::Route, when_wary, each);
        way.asks(each);
    }
}

impl Asks for Leg {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Leg::Stop(stop) => stop.asks(each),
            Leg::Fork(ways) => ways.asks(each),
        }
    }
}

impl Asks for Stop {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Stop {
            at,
            wait: _,
            look,
            pose,
            gun: _,
            act,
            meet: _,
        } = self;
        each(NameKind::Point, at);
        all(NameKind::Point, look, each);
        all(NameKind::Pose, pose, each);
        all(NameKind::Act, act, each);
    }
}

impl Asks for Site {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Site {
            center,
            posts,
            gatherings,
            reliefs,
            radio,
            alarm,
            entries,
            when_wary,
            outside_noise,
        } = self;
        each(NameKind::Point, center);
        if let Some(OutsideNoise { area, answer: _ }) = outside_noise {
            each(NameKind::Area, area);
        }
        posts.asks(each);
        gatherings.asks(each);
        reliefs.asks(each);
        all(NameKind::Point, radio, each);
        all(NameKind::Point, alarm, each);
        all(NameKind::Point, entries, each);
        when_wary.asks(each);
    }
}

impl Asks for Post {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Post {
            name: _,
            kind: _,
            priority: _,
            always: _,
            weight: _,
            place,
            look,
            face,
            behind: _,
        } = self;
        match place {
            PostPlace::Point(point) => each(NameKind::Point, point),
            PostPlace::Route(routes) => all(NameKind::Route, routes, each),
            PostPlace::Inside => {}
        }
        all(NameKind::Point, look, each);
        all(NameKind::Point, face, each);
    }
}

impl Asks for Gathering {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Gathering { posts, pastimes } = self;
        all(NameKind::Post, posts, each);
        all(NameKind::Pastime, pastimes, each);
    }
}

impl Asks for Relief {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Relief { post, every: _ } = self;
        each(NameKind::Post, post);
    }
}

impl Asks for WhenWary {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let WhenWary {
            keep,
            man,
            leave,
            pairs: _,
            boss_inside: _,
        } = self;
        all(NameKind::Post, keep, each);
        all(NameKind::Post, man, each);
        all(NameKind::Post, leave, each);
    }
}
