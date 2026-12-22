//! The shooting range's stations: where its targets stand, crouch or walk.
//!
//! A range map's project authors them as patrol graphs (`client_project`,
//! table `server_objects/patrol_graphs`, the 0.69d range's shape): each graph
//! has `vertices[i].position` and `edges[i] = {p0, p1, body_state,
//! min_aim_time_in_ms}`. Read here once, at the boundary:
//!
//! - an edge from a vertex to itself with a wait (`min_aim_time_in_ms` over
//!   0; the donor's is endless) is a **post** at that vertex: `body_state` 0
//!   stands, 1 crouches;
//! - edges between two vertices, with no wait and standing, form **loops**:
//!   each vertex of a loop has one edge out and one in, and a loop's corners
//!   are its vertices in walking order, from the first of its edges in the
//!   table's order; a loop has three corners or more;
//! - every graph of the table must give the same stations (the donor's eight
//!   are the same graph, one a target).
//!
//! Anything else is an error ([`StationsError`]), never a panic.

#![forbid(unsafe_code)]

use binary_config_parser::tree::ConfigValue;

use super::bot_skills;
use super::dictionary::Dictionary;
use super::loadouts::{self, BotEquipment, BotRole, BotTier, RusherKits};
use super::match_msgs::static_info::MatchProfile;

/// A position in the map's frame, metres.
pub type Point = [f32; 3];

/// How a post's target holds itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Standing,
    Crouched,
}

/// A place a target holds: it stays there, standing or crouched.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Post {
    pub position: Point,
    pub stance: Stance,
}

/// A closed path a target walks, corner to corner, back to the first.
#[derive(Clone, Debug, PartialEq)]
pub struct Loop {
    corners: Vec<Point>,
}

impl Loop {
    /// The fewest corners a loop has.
    pub const MIN_CORNERS: usize = 3;

    /// A loop of `corners` in walking order: three or more, finite, no two
    /// in a row at the same place (the last and the first are in a row too).
    pub fn new(corners: Vec<Point>) -> Result<Self, StationsError> {
        if corners.len() < Self::MIN_CORNERS {
            return Err(StationsError::TooFewCorners(corners.len()));
        }
        if !corners.iter().flatten().all(|c| c.is_finite()) {
            return Err(StationsError::NotFinite);
        }
        for (at, corner) in corners.iter().enumerate() {
            let next = corners[(at + 1) % corners.len()];
            if (corner[0] - next[0]).hypot(corner[2] - next[2]) < 0.1 {
                return Err(StationsError::SameCorner(at));
            }
        }
        Ok(Self { corners })
    }

    /// Its corners in walking order.
    pub fn corners(&self) -> &[Point] {
        &self.corners
    }
}

/// A range's stations: its posts and its loops. At least one.
#[derive(Clone, Debug, PartialEq)]
pub struct Stations {
    posts: Vec<Post>,
    loops: Vec<Loop>,
}

impl Stations {
    pub fn new(posts: Vec<Post>, loops: Vec<Loop>) -> Result<Self, StationsError> {
        if posts.is_empty() && loops.is_empty() {
            return Err(StationsError::Empty);
        }
        if !posts.iter().flat_map(|post| post.position).all(f32::is_finite) {
            return Err(StationsError::NotFinite);
        }
        Ok(Self { posts, loops })
    }

    pub fn posts(&self) -> &[Post] {
        &self.posts
    }

    pub fn loops(&self) -> &[Loop] {
        &self.loops
    }

    /// The stations of a project's `server_objects/patrol_graphs` table
    /// (the module's rules); `None` for a table with no graph.
    pub fn from_patrol_graphs(graphs: &ConfigValue) -> Result<Option<Self>, StationsError> {
        let mut read: Option<Self> = None;
        for (at, graph) in graphs.children().into_iter().enumerate() {
            let stations = Self::of_graph(graph)?;
            match &read {
                None => read = Some(stations),
                Some(first) if *first == stations => {}
                Some(_) => return Err(StationsError::GraphsDiffer(at)),
            }
        }
        Ok(read)
    }

    /// One graph's stations.
    fn of_graph(graph: &ConfigValue) -> Result<Self, StationsError> {
        let vertices: Vec<Point> = graph
            .get("vertices")
            .map(ConfigValue::children)
            .unwrap_or_default()
            .into_iter()
            .map(|vertex| vertex.float3_at("position").map_err(|cause| StationsError::Format(cause.0)))
            .collect::<Result<_, _>>()?;
        let mut posts: Vec<(usize, Post)> = Vec::new();
        // A loop edge's ends, by edge, in the table's order.
        let mut walked: Vec<(usize, usize)> = Vec::new();
        let edges = graph.get("edges").map(ConfigValue::children).unwrap_or_default();
        for (at, edge) in edges.into_iter().enumerate() {
            let field = |key: &str| edge.i32_at(key).map_err(|cause| StationsError::Format(cause.0));
            let vertex = |key: &str| -> Result<usize, StationsError> {
                let index = field(key)?;
                usize::try_from(index)
                    .ok()
                    .filter(|&index| index < vertices.len())
                    .ok_or(StationsError::MissingVertex { edge: at, vertex: index })
            };
            let (from, to) = (vertex("p0")?, vertex("p1")?);
            let stance = match field("body_state")? {
                0 => Stance::Standing,
                1 => Stance::Crouched,
                other => return Err(StationsError::BodyState { edge: at, value: other }),
            };
            let wait = field("min_aim_time_in_ms")?;
            if wait < 0 {
                return Err(StationsError::Wait { edge: at, wait });
            }
            if from == to {
                if wait == 0 {
                    return Err(StationsError::Wait { edge: at, wait });
                }
                if posts.iter().any(|(vertex, _)| *vertex == from) {
                    return Err(StationsError::TwoPosts(from));
                }
                posts.push((from, Post { position: vertices[from], stance }));
            } else {
                if wait != 0 || stance != Stance::Standing {
                    return Err(StationsError::Wait { edge: at, wait });
                }
                walked.push((from, to));
            }
        }
        // Each vertex of a loop: one edge out, one edge in, and no post.
        for &(from, to) in &walked {
            if walked.iter().filter(|(other, _)| *other == from).count() != 1
                || walked.iter().filter(|(_, other)| *other == to).count() != 1
            {
                return Err(StationsError::Branches(from));
            }
            if let Some(&(vertex, _)) = posts.iter().find(|(vertex, _)| *vertex == from || *vertex == to) {
                return Err(StationsError::PostOnLoop(vertex));
            }
        }
        let mut loops = Vec::new();
        let mut done = vec![false; walked.len()];
        for start in 0..walked.len() {
            if done[start] {
                continue;
            }
            let first = walked[start].0;
            let mut corners = Vec::new();
            let mut at = start;
            loop {
                done[at] = true;
                let (from, to) = walked[at];
                corners.push(vertices[from]);
                if to == first {
                    break;
                }
                at = walked
                    .iter()
                    .position(|(next, _)| *next == to)
                    .ok_or(StationsError::OpenPath(to))?;
                if done[at] {
                    return Err(StationsError::OpenPath(to));
                }
            }
            loops.push(Loop::new(corners)?);
        }
        Self::new(posts.into_iter().map(|(_, post)| post).collect(), loops)
    }
}

/// Why a project's patrol graphs are no stations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StationsError {
    /// A key missing or of the wrong type.
    Format(String),
    /// An edge names a vertex the graph does not have.
    MissingVertex { edge: usize, vertex: i32 },
    /// An edge's `body_state` is neither 0 (standing) nor 1 (crouched).
    BodyState { edge: usize, value: i32 },
    /// A post's edge has no wait, or a loop's edge has a wait or crouches.
    Wait { edge: usize, wait: i32 },
    /// A vertex has two posts.
    TwoPosts(usize),
    /// A loop's vertex has more than one edge out or in.
    Branches(usize),
    /// A vertex is both a post and a loop's corner.
    PostOnLoop(usize),
    /// A path's edges do not close into a loop at this vertex.
    OpenPath(usize),
    /// A loop of fewer than [`Loop::MIN_CORNERS`].
    TooFewCorners(usize),
    /// A loop's corner at this place in its order is where the next one is.
    SameCorner(usize),
    /// A position is not a finite number.
    NotFinite,
    /// No post and no loop.
    Empty,
    /// The graph at this place gives other stations than the first.
    GraphsDiffer(usize),
}

impl std::fmt::Display for StationsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Format(cause) => write!(f, "a patrol graph: {cause}"),
            Self::MissingVertex { edge, vertex } => write!(f, "edge {edge} names vertex {vertex}, which the graph lacks"),
            Self::BodyState { edge, value } => write!(f, "edge {edge} has body state {value}: 0 or 1"),
            Self::Wait { edge, wait } => write!(
                f,
                "edge {edge} waits {wait} ms: a post's edge waits, a loop's edge neither waits nor crouches"
            ),
            Self::TwoPosts(vertex) => write!(f, "vertex {vertex} has two posts"),
            Self::Branches(vertex) => write!(f, "a loop branches at vertex {vertex}"),
            Self::PostOnLoop(vertex) => write!(f, "vertex {vertex} is a post and a loop's corner"),
            Self::OpenPath(vertex) => write!(f, "a path does not close at vertex {vertex}"),
            Self::TooFewCorners(corners) => {
                write!(f, "a loop of {corners} corners: {} at least", Loop::MIN_CORNERS)
            }
            Self::SameCorner(at) => write!(f, "a loop's corner {at} is where the next one is"),
            Self::NotFinite => f.write_str("a position is not a finite number"),
            Self::Empty => f.write_str("no post and no loop"),
            Self::GraphsDiffer(at) => write!(f, "patrol graph {at} differs from the first"),
        }
    }
}

impl std::error::Error for StationsError {}

/// What a map's project gives a shooting range ([`super::maps::MapMode::shooting_range`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MapStations {
    /// The project has no patrol graph: no range can be played on it.
    None,
    /// Its patrol graphs, read as stations.
    Read(&'static Stations),
    /// Its patrol graphs are no stations, and why: no range can be played on
    /// it. Nothing else of the map depends on them.
    Refused(&'static StationsError),
}

impl MapStations {
    /// Of a project's `server_objects` table. The values are leaked: the
    /// rows live as long as the process.
    pub fn of_server_objects(objects: Option<&ConfigValue>) -> Self {
        let Some(graphs) = objects.and_then(|objects| objects.get("patrol_graphs")) else {
            return Self::None;
        };
        match Stations::from_patrol_graphs(graphs) {
            Ok(None) => Self::None,
            Ok(Some(stations)) => Self::Read(Box::leak(Box::new(stations))),
            Err(why) => Self::Refused(Box::leak(Box::new(why))),
        }
    }
}

/// The 0.69d range's patrol graph (`projects/shooting_range/test`, every one of
/// its eight graphs), for tests here and in the match server.
/// How many targets a range match has: one a station (six posts, two loops).
pub const TARGETS: usize = 8;

/// The name target `n` (1 to [`TARGETS`]) plays under.
pub fn target_name(n: usize) -> String {
    format!("Target {n}")
}

/// Weapon 1's kit slot: where the range's profile holds the tested gun.
const WEAPON_1: usize = 7;

/// The tested gun (its dict id) of the profile a player enters the range with: weapon 1 of its first kit. The setup
/// says so (`session::v026g::range_setup`: the profile's first kit is the only one loaded, and holds the tested gun as
/// weapon 1 and no weapon 2; the lobby's `range_profile` makes it so, owned gun and sandbox build alike). `None` for a
/// profile without one.
pub fn tested_gun(player: &MatchProfile) -> Option<u16> {
    let (index, _) = player.kits.first()?.slots[WEAPON_1]?;
    Some(player.items.get(usize::from(index))?.dict_id)
}

/// The tested gun's gear level, the gun alone: the client's rule for a kit's level (`bot_skills::held_gear_level`)
/// over that one item in weapon 1's slot, its `match_making_level` times the slot's weight, rounded. The armour, the
/// pockets and the round do not count, nor the gun's modules and parts (they hold no slot).
pub fn tested_gun_level(gun: u16) -> u8 {
    bot_skills::held_gear_level([(WEAPON_1, gun)])
}

/// What the targets wear against the tested gun `gun`: the equipment Player vs Bots gives its bots against a player of
/// that gun's gear level ([`BotTier::of_gear`] of [`tested_gun_level`]), whatever else the player wears. Its rusher's
/// kit and mask are the lobby's defaults ([`RusherKits::owners`]): the local host has no lobby settings, so the
/// offline lobby and the local host give the same outfit.
pub fn target_equipment(gun: u16) -> BotEquipment {
    BotEquipment::of(BotTier::of_gear(tested_gun_level(gun)), RusherKits::owners())
}

/// Target `n`'s role (1 to [`TARGETS`]): Player vs Bots' rule for the `n`-th bot of a team (`loadouts::bot_roles`,
/// [`BotRole::nth`]): targets 1 to 8 are a flanker, a rusher, a support, a camper, a flanker, a rusher, a support and a
/// flanker. Every role is among them, so every role's armour of the tier stands at the range.
pub fn target_role(n: usize) -> BotRole {
    BotRole::nth(n.saturating_sub(1))
}

/// Target `n`'s profile (1 to [`TARGETS`]) on team 1 with `equipment` ([`target_equipment`]): what a Player vs Bots
/// bot of its role ([`target_role`]) wears in its first kit (`loadouts::bot_kits`: the tier's armour of the role, with
/// its upgrades and mask, and the role's weapon 1 with its round) and the skills that bot carries
/// (`bot_skills::bot_modifiers`, which change the damage it takes), as one usable kit. Its pockets are left out: no
/// medicine, grenade, smoke, trap or radio, nothing a target could use and nothing that could hurt the player. Named
/// `Target n`, with no clan tag: it is no fighting bot. Its gun never fires (the targets' driver sends no fire,
/// `range_targets`).
pub fn target_profile(n: usize, equipment: BotEquipment) -> MatchProfile {
    let role = target_role(n);
    let kits = loadouts::bot_kits(equipment, role);
    let skills = bot_skills::bot_modifiers(&kits);
    let mut worn = kits[0].clone();
    worn.items.retain(|item| !loadouts::POCKET_SLOTS.contains(&item.slot));
    MatchProfile::from_loadout(&target_name(n), 1, &worn, skills, Dictionary::shared(), 1)
}

// ---- A range build: the lobby's ask and the weapon desk take it by one rule ----------------------

/// Why a build is refused (`shooting-range.md` code 2; the desk's server log), said as a reason.
pub type Unfit = &'static str;

/// Weapon 1's ammunition slot: where a build's round goes.
const WEAPON_1_AMMO: u8 = 8;

/// A gun of weapon 1's slot: an item that is no stack, fits slot 7 and has a gun's parameters.
pub fn is_gun(weapon: u16) -> bool {
    Dictionary::shared().item(weapon).is_some_and(|item| !item.is_stack)
        && Dictionary::shared().fits(weapon, WEAPON_1 as u8)
        && super::item_params::item_params(weapon).is_some_and(|params| params.gun.is_some())
}

/// Whether the shop offers `weapon` (its price list, whoever sells it).
pub fn offered(weapon: u16) -> bool {
    super::shop_offers::price_list().iter().any(|price| price.dict_id == weapon)
}

/// Whether `ammo` is a round `weapon` fires from weapon 1's ammo slot.
pub fn takes_round(weapon: u16, ammo: u16) -> bool {
    let dictionary = Dictionary::shared();
    dictionary.item(ammo).is_some_and(super::rounds::is_round)
        && dictionary.compatible(weapon, ammo)
        && dictionary.fits(ammo, WEAPON_1_AMMO)
        && super::item_params::item_params(ammo).is_some_and(|params| params.clip_size > 0 && params.required_bags > 0)
}

/// A gun's usual round: the lowest-level round it fires (the lowest dict id of two alike).
pub fn usual_round(weapon: u16) -> Option<u16> {
    Dictionary::shared()
        .items
        .iter()
        .filter(|item| super::rounds::is_round(item))
        .map(|item| item.dict_id)
        .filter(|&ammo| takes_round(weapon, ammo))
        .min_by_key(|&ammo| (super::item_params::item_params(ammo).map_or(u8::MAX, |params| params.match_making_level), ammo))
}

/// A module or a part of a build as the gun's logical record holds it: its dict id, its slot byte
/// (`weapon_modules::slot_of`, a part's own slot) and its value (a second sight's side).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record {
    pub dict: u16,
    pub value: u64,
    pub slot: u8,
}

/// The modules and parts of a sandbox build as the gun's records: each that exists, is of its kind
/// for the gun, and fits beside the others by the game's own rules (`Modules::check`, with the parts
/// `Modules::check_selection`).
pub fn build_records(weapon: u16, build: &super::lobby::range::AskBuild, modules: &super::weapon_modules::Modules)
                     -> Result<Vec<Record>, Unfit> {
    use super::lobby::range::AskSide;
    use super::weapon_modules::{Fitted, Kind, Side, side_value, slot_of};
    let dictionary = Dictionary::shared();
    let asked = [
        (Kind::Scope, build.scope),
        (Kind::Muzzle, build.muzzle),
        (Kind::Grip, build.grip),
        (Kind::SecondSight, build.second_sight.map(|(module, _)| module)),
    ];
    let mut fitted = Fitted::default();
    let mut records = Vec::new();
    for (kind, module) in asked {
        let Some(module) = module else { continue };
        if dictionary.item(module).is_none() {
            return Err("no such module");
        }
        if !modules.takes(weapon, module, kind) {
            return Err("a module the gun does not take as its kind");
        }
        // One item a gun holds once (`weapon_kit::Malformed::DictTwice`).
        if asked.iter().filter(|(_, other)| *other == Some(module)).count() > 1 {
            return Err("one module in two places");
        }
        fitted = fitted.with(kind, Some(module));
        let value = match (kind, build.second_sight) {
            (Kind::SecondSight, Some((_, side))) => {
                let side = match side {
                    AskSide::Left => Side::Left,
                    AskSide::Right => Side::Right,
                };
                fitted = fitted.on_side(side);
                side_value(side)
            }
            _ => 0,
        };
        records.push(Record { dict: module, value, slot: slot_of(kind) });
    }
    let checked = match dictionary.part_set(weapon) {
        Some(set) => {
            for &part in &build.parts {
                let fit = set.fits.get(&part).ok_or("a part the gun does not take")?;
                if dictionary.item(part).is_none() {
                    return Err("no such part");
                }
                records.push(Record { dict: part, value: 0, slot: fit.slot as u8 });
            }
            modules.check_selection(set, &build.parts, fitted)
        }
        None if build.parts.is_empty() => modules.check(weapon, fitted),
        None => return Err("parts on a gun that takes none"),
    };
    checked.map_err(|_| "modules or parts that do not fit together")?;
    Ok(records)
}

/// The parts `mask` names on `weapon`: bit i the i-th part of its set by dict id (exe patch 418's
/// mask, the lobby movie's PartMods order). None: a bit past them.
pub fn parts_of(weapon: u16, mask: u32) -> Option<Vec<u16>> {
    let parts: Vec<u16> = Dictionary::shared().part_set(weapon).map_or(Vec::new(), |set| set.fits.keys().copied().collect());
    if parts.len() < 32 && mask >> parts.len() != 0 {
        return None;
    }
    Some(parts.into_iter().enumerate().filter(|(bit, _)| mask >> bit & 1 != 0).map(|(_, part)| part).collect())
}

/// A weapon desk's build (`shooting-range-desk.md`), the lobby's rule for a shop gun's sandbox
/// build (code 2): a gun of weapon 1's slot the shop offers, its modules and parts fitting, a round
/// it fires.
pub fn desk_fits(build: &range_desk::Build, modules: &super::weapon_modules::Modules) -> Result<(), Unfit> {
    use super::lobby::range::{AskBuild, AskSide};
    let gun = build.gun.get();
    if !is_gun(gun) {
        return Err("no gun of weapon 1's slot");
    }
    if !offered(gun) {
        return Err("a gun the shop does not offer");
    }
    if !takes_round(gun, build.round.get()) {
        return Err("a round the gun does not take");
    }
    let ask = AskBuild {
        scope: build.scope.map(range_desk::Item::get),
        muzzle: build.muzzle.map(range_desk::Item::get),
        grip: build.grip.map(range_desk::Item::get),
        second_sight: build.second_sight.map(|(sight, side)| {
            (sight.get(), match side {
                range_desk::Side::Left => AskSide::Left,
                range_desk::Side::Right => AskSide::Right,
            })
        }),
        ammo: Some(build.round.get()),
        parts: parts_of(gun, build.parts.0).ok_or("a part past the gun's set")?,
    };
    build_records(gun, &ask, modules).map(drop)
}

/// The listed desk builds' guns as the world check walks a slot-7 gun
/// (`srp_validate::world::Inventory::desk`): what a desk pick (`weapon_pickup::Recipe::Desk`)
/// puts in its holder's slot 7, build `k`'s at index `k`; its ammo list the picker's game's own,
/// as any pick's.
pub fn desk_items(builds: &[range_desk::Build]) -> Result<Vec<srp_validate::world::Item<'static>>, String> {
    use srp_validate::world::{Ammo, Body, Gun as Shape, Item, Measure};
    builds
        .iter()
        .map(|build| {
            let gun = super::item_params::item_params(build.gun.get())
                .and_then(|params| params.gun)
                .ok_or_else(|| format!("the desk's gun {} has no states", build.gun.get()))?;
            Ok(Item {
                slot: WEAPON_1 as u8,
                measure: Measure::Condition,
                body: Body::Weapon(Shape {
                    states: gun.states,
                    chamber: gun.chamber,
                    mechanism: gun.mechanism,
                    ammo: Ammo::Picked,
                }),
            })
        })
        .collect()
}

#[cfg(any(test, feature = "fixtures"))]
pub mod fixtures {
    use binary_config_parser::tree::ConfigValue;

    use super::Point;

    /// The donor's fourteen vertices.
    pub const VERTICES: [Point; 14] = [
        [-53.735, 1.073, -15.554],
        [-68.283, 1.485, -16.904],
        [-88.456, 1.740, 20.873],
        [-62.647, 1.073, 24.076],
        [-64.261, 1.266, 12.685],
        [-90.014, 2.749, -18.497],
        [-67.276, 1.073, -8.637],
        [-62.549, 1.073, -15.777],
        [-60.618, 1.073, -13.887],
        [-55.701, 1.073, -21.731],
        [-77.934, 1.088, 7.928],
        [-77.527, 1.073, 15.345],
        [-78.172, 1.073, 25.899],
        [-80.068, 1.073, 13.885],
    ];

    /// The donor's edges: `(p0, p1, body_state, min_aim_time_in_ms)`.
    pub const EDGES: [(i32, i32, i32, i32); 14] = [
        (0, 0, 0, 1_000_000_000),
        (1, 1, 0, 1_000_000_000),
        (2, 2, 1, 1_000_000_000),
        (3, 3, 1, 1_000_000_000),
        (4, 4, 0, 1_000_000_000),
        (5, 5, 0, 1_000_000_000),
        (6, 8, 0, 0),
        (8, 9, 0, 0),
        (9, 7, 0, 0),
        (7, 6, 0, 0),
        (10, 11, 0, 0),
        (11, 12, 0, 0),
        (12, 13, 0, 0),
        (13, 10, 0, 0),
    ];

    /// The donor's team-1 respawn points, in its order, and the station each
    /// one is: `Post(vertex)` or `Loop(first corner's vertex)`.
    pub const SPAWNS: [(Point, Station); 8] = [
        ([-64.150, 1.073, 12.814], Station::Post(4)),
        ([-77.703, 1.073, 7.751], Station::Loop(10)),
        ([-53.831, 1.073, -15.628], Station::Post(0)),
        ([-62.401, 1.073, 23.996], Station::Post(3)),
        ([-89.949, 2.729, -18.750], Station::Post(5)),
        ([-68.092, 1.566, -16.752], Station::Post(1)),
        ([-67.436, 1.073, -8.307], Station::Loop(6)),
        ([-88.421, 1.864, 20.906], Station::Post(2)),
    ];

    /// A donor spawn's station, by the donor's vertex numbers.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Station {
        Post(usize),
        Loop(usize),
    }

    /// A graph of `vertices` and `edges`, as a project's table holds it.
    pub fn graph(vertices: &[Point], edges: &[(i32, i32, i32, i32)]) -> ConfigValue {
        let vertex = |position: &Point| ConfigValue::Named(vec![("position".into(), ConfigValue::Float3(*position))]);
        let edge = |&(p0, p1, body_state, wait): &(i32, i32, i32, i32)| {
            ConfigValue::Named(vec![
                ("p1".into(), ConfigValue::Integer(p1)),
                ("min_aim_time_in_ms".into(), ConfigValue::Integer(wait)),
                ("selection_weight".into(), ConfigValue::Integer(1)),
                ("max_aim_time_in_ms".into(), ConfigValue::Integer(wait)),
                ("movement_type".into(), ConfigValue::Integer(0)),
                ("max_distance".into(), ConfigValue::Integer(10_000)),
                ("p0".into(), ConfigValue::Integer(p0)),
                ("body_state".into(), ConfigValue::Integer(body_state)),
            ])
        };
        ConfigValue::Named(vec![
            ("team_id".into(), ConfigValue::Integer(1)),
            ("patrol_path_full_name".into(), ConfigValue::String("logic/bots/patrol_path".into())),
            ("edges".into(), ConfigValue::Indexed(edges.iter().map(edge).collect())),
            ("vertices".into(), ConfigValue::Indexed(vertices.iter().map(vertex).collect())),
        ])
    }

    /// The donor's `patrol_graphs` table: eight of the same graph.
    pub fn donor_graphs() -> ConfigValue {
        ConfigValue::Indexed((0..8).map(|_| graph(&VERTICES, &EDGES)).collect())
    }

    /// The donor's stations, read.
    pub fn donor_stations() -> super::Stations {
        super::Stations::from_patrol_graphs(&donor_graphs())
            .expect("the donor's graphs are stations")
            .expect("the donor has graphs")
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::{EDGES, VERTICES, donor_graphs, donor_stations, graph};
    use super::*;

    /// A player's profile of one usable kit holding `loadout`.
    fn player(loadout: &loadouts::Loadout) -> MatchProfile {
        MatchProfile::from_loadout("Shooter", 0, loadout, [0.0; super::super::skills::MODIFIERS], Dictionary::shared(), 1)
    }

    /// `loadout` with `dict_id` in `slot` in place of what it held there.
    fn with_item(loadout: &loadouts::Loadout, slot: u8, dict_id: u16) -> loadouts::Loadout {
        let mut changed = loadout.clone();
        changed.items.retain(|item| item.slot != slot);
        changed.items.push(loadouts::SlotItem { slot, dict_id, count: 1, stored: 1, mods: &[] });
        changed
    }

    /// The targets' tier is Player vs Bots' for the tested gun's gear level, the gun alone: every gun of the data gets
    /// the tier of its own `match_making_level`; the stock kit's pistol the lowest; a kit of the highest tier's armour
    /// and round with the lowest gun the lowest tier; the lowest tier's armour with the highest gun the highest tier.
    #[test]
    fn the_targets_tier_is_player_vs_bots_for_the_tested_guns_level_alone() {
        use super::super::item_params::item_params;
        let dictionary = Dictionary::shared();
        let mut guns: Vec<(u16, u8)> = dictionary
            .items
            .iter()
            .filter(|item| !item.is_stack && dictionary.fits(item.dict_id, WEAPON_1 as u8))
            .filter_map(|item| item_params(item.dict_id).filter(|p| p.gun.is_some()).map(|p| (item.dict_id, p.match_making_level)))
            .collect();
        guns.sort_by_key(|&(dict_id, level)| (level, dict_id));
        for &(gun, level) in &guns {
            // The data's slot weights are all 1: the gun's level is its own.
            assert_eq!(tested_gun_level(gun), level, "gun {gun}");
            assert_eq!(target_equipment(gun).tier, BotTier::of_gear(level), "gun {gun} of level {level}");
        }
        let (lowest, low_level) = guns[0];
        let (highest, high_level) = *guns.last().expect("a gun");
        assert!(low_level <= 5 && high_level > 10, "the data's guns span the tiers: {low_level} to {high_level}");
        // The stock kit: its pistol.
        let starter = player(loadouts::starter());
        let pistol = tested_gun(&starter).expect("the stock pistol");
        assert_eq!(Some(pistol), starter.kits[0].slots[WEAPON_1].map(|(index, _)| starter.items[usize::from(index)].dict_id));
        assert_eq!(target_equipment(pistol).tier, BotTier::Low);
        // The highest tier's armour and round with the lowest gun: the gun decides, the lowest tier.
        let high_kit = loadouts::bot_kits(BotEquipment::of(BotTier::High, RusherKits::owners()), BotRole::Flanker)[0];
        let armoured = player(&with_item(high_kit, WEAPON_1 as u8, lowest));
        assert_eq!(tested_gun(&armoured), Some(lowest));
        assert_eq!(target_equipment(lowest).tier, BotTier::Low, "high armour, low gun");
        // The lowest tier's armour with the highest gun: the highest tier.
        let low_kit = loadouts::bot_kits(BotEquipment::of(BotTier::Low, RusherKits::owners()), BotRole::Flanker)[0];
        let gunned = player(&with_item(low_kit, WEAPON_1 as u8, highest));
        assert_eq!(tested_gun(&gunned), Some(highest));
        assert_eq!(target_equipment(highest).tier, BotTier::High, "low armour, high gun");
        // A profile without a gun in weapon 1's slot names none.
        let bare = player(&loadouts::Loadout { items: high_kit.items.iter().filter(|item| usize::from(item.slot) != WEAPON_1).copied().collect() });
        assert_eq!(tested_gun(&bare), None);
    }

    /// Each target wears its role's Player vs Bots kit of the tier, its first, without its pockets, with that bot's
    /// skills; the roles in Player vs Bots' order, every role among them; named "Target n", team 1, no clan tag.
    #[test]
    fn each_target_wears_its_roles_bot_kit_without_pockets() {
        use super::super::loadouts::{BOT_AMMO_SLOTS, POCKET_SLOTS};
        use super::super::match_msgs::static_info::KIT_USABLE;
        let order: Vec<BotRole> = (1..=TARGETS).map(target_role).collect();
        use BotRole::{Camper, Flanker, Rusher, Support};
        assert_eq!(order, [Flanker, Rusher, Support, Camper, Flanker, Rusher, Support, Flanker]);
        assert_eq!(order, loadouts::bot_roles(&[1; TARGETS]), "Player vs Bots' roles of a team of eight bots");
        let dictionary = Dictionary::shared();
        for tier in BotTier::ALL {
            let equipment = BotEquipment::of(tier, RusherKits::owners());
            for n in 1..=TARGETS {
                let role = target_role(n);
                let profile = target_profile(n, equipment);
                assert_eq!((profile.name.as_str(), profile.team, profile.clan_tag.as_str()), (target_name(n).as_str(), 1, ""));
                assert_eq!(profile.kits.len(), 1, "one kit");
                let kit = &profile.kits[0];
                assert_eq!(kit.state, KIT_USABLE);
                let bot = loadouts::bot_kits(equipment, role);
                let mut wanted: Vec<(u8, u16)> = bot[0]
                    .items
                    .iter()
                    .filter(|item| !POCKET_SLOTS.contains(&item.slot))
                    .map(|item| (item.slot, item.dict_id))
                    .collect();
                wanted.sort_unstable();
                let held: Vec<(u8, u16)> = (0..kit.slots.len())
                    .filter_map(|slot| kit.slots[slot].map(|(index, _)| (slot as u8, profile.items[usize::from(index)].dict_id)))
                    .collect();
                assert_eq!(held, wanted, "{tier} target {n} ({role})");
                // The role's weapon 1 and round of the tier, armour; nothing in a pocket or anywhere else.
                let gear = tier.gear().of_kit(role, equipment.rusher);
                let name = |slot: u8| held.iter().find(|&&(at, _)| at == slot).and_then(|&(_, id)| dictionary.item(id)).map(|item| item.name.as_str());
                assert_eq!(name(7), Some(gear.weapon), "{tier} target {n}");
                assert_eq!(name(BOT_AMMO_SLOTS[0]), Some(gear.ammo), "{tier} target {n}");
                assert!(held.iter().any(|&(slot, _)| slot < 7), "{tier} target {n} wears armour: {held:?}");
                assert!(held.iter().all(|&(slot, _)| slot <= 8), "{tier} target {n}: {held:?}");
                // The armour's upgrades as the bot wears them.
                for item in &bot[0].items {
                    if let Some(&(index, _)) = kit.slots[usize::from(item.slot)].as_ref().filter(|_| !POCKET_SLOTS.contains(&item.slot)) {
                        let mods: Vec<u32> = profile.items[usize::from(index)].modifications.iter().map(|&(id, _)| id).collect();
                        assert_eq!(mods, item.mods, "{tier} target {n} slot {}", item.slot);
                    }
                }
                // That bot's skills, and the bonus of a set it wears whole.
                let worn = bot[0].items.iter().filter(|item| !POCKET_SLOTS.contains(&item.slot)).map(|item| item.dict_id);
                assert_eq!(kit.modifiers, loadouts::kit_block(&bot_skills::bot_modifiers(&bot), worn), "{tier} target {n}");
            }
            for role in BotRole::ALL {
                assert!(order.contains(&role), "{tier}: a {role} target");
            }
        }
    }


    #[test]
    fn the_donors_graph_gives_six_posts_two_crouched_and_two_loops_in_order() {
        let stations = donor_stations();
        let posts: Vec<(Point, Stance)> = stations.posts().iter().map(|post| (post.position, post.stance)).collect();
        use Stance::{Crouched, Standing};
        assert_eq!(
            posts,
            [
                (VERTICES[0], Standing),
                (VERTICES[1], Standing),
                (VERTICES[2], Crouched),
                (VERTICES[3], Crouched),
                (VERTICES[4], Standing),
                (VERTICES[5], Standing),
            ]
        );
        let loops: Vec<&[Point]> = stations.loops().iter().map(Loop::corners).collect();
        assert_eq!(
            loops,
            [
                &[VERTICES[6], VERTICES[8], VERTICES[9], VERTICES[7]][..],
                &[VERTICES[10], VERTICES[11], VERTICES[12], VERTICES[13]][..],
            ]
        );
    }

    #[test]
    fn a_project_without_graphs_has_no_stations() {
        assert_eq!(MapStations::of_server_objects(None), MapStations::None);
        let objects = ConfigValue::Named(vec![("respawn_points".into(), ConfigValue::Indexed(Vec::new()))]);
        assert_eq!(MapStations::of_server_objects(Some(&objects)), MapStations::None);
        let empty = ConfigValue::Named(vec![("patrol_graphs".into(), ConfigValue::Indexed(Vec::new()))]);
        assert_eq!(MapStations::of_server_objects(Some(&empty)), MapStations::None);
        let donor = ConfigValue::Named(vec![("patrol_graphs".into(), donor_graphs())]);
        assert!(matches!(MapStations::of_server_objects(Some(&donor)), MapStations::Read(stations) if *stations == donor_stations()));
    }

    #[test]
    fn bad_graphs_are_errors() {
        let one = |edges: &[(i32, i32, i32, i32)]| {
            Stations::from_patrol_graphs(&ConfigValue::Indexed(vec![graph(&VERTICES, edges)]))
        };
        // A loop of two corners.
        assert_eq!(one(&[(6, 8, 0, 0), (8, 6, 0, 0)]), Err(StationsError::TooFewCorners(2)));
        // An edge to a vertex the graph lacks.
        assert_eq!(
            one(&[(0, 0, 0, 1_000), (6, 14, 0, 0)]),
            Err(StationsError::MissingVertex { edge: 1, vertex: 14 })
        );
        assert_eq!(one(&[(-1, 0, 0, 0)]), Err(StationsError::MissingVertex { edge: 0, vertex: -1 }));
        // A path that does not close, one that branches, a post on a loop.
        assert_eq!(one(&[(6, 8, 0, 0), (8, 9, 0, 0)]), Err(StationsError::OpenPath(9)));
        assert_eq!(
            one(&[(6, 8, 0, 0), (8, 9, 0, 0), (9, 6, 0, 0), (6, 7, 0, 0)]),
            Err(StationsError::Branches(6))
        );
        assert_eq!(
            one(&[(6, 6, 0, 1_000), (6, 8, 0, 0), (8, 9, 0, 0), (9, 6, 0, 0)]),
            Err(StationsError::PostOnLoop(6))
        );
        // A post that does not wait, a walk that crouches, an unknown stance.
        assert_eq!(one(&[(0, 0, 0, 0)]), Err(StationsError::Wait { edge: 0, wait: 0 }));
        assert_eq!(
            one(&[(6, 8, 1, 0), (8, 9, 0, 0), (9, 6, 0, 0)]),
            Err(StationsError::Wait { edge: 0, wait: 0 })
        );
        assert_eq!(one(&[(0, 0, 2, 1_000)]), Err(StationsError::BodyState { edge: 0, value: 2 }));
        assert_eq!(one(&[]), Err(StationsError::Empty));
        // A graph that gives other stations than the first.
        let mut edges = EDGES.to_vec();
        edges[2].2 = 0;
        let differ = ConfigValue::Indexed(vec![graph(&VERTICES, &EDGES), graph(&VERTICES, &edges)]);
        assert_eq!(Stations::from_patrol_graphs(&differ), Err(StationsError::GraphsDiffer(1)));
        // A vertex with no position.
        let bare = ConfigValue::Indexed(vec![ConfigValue::Named(vec![(
            "vertices".into(),
            ConfigValue::Indexed(vec![ConfigValue::Named(Vec::new())]),
        )])]);
        assert!(matches!(Stations::from_patrol_graphs(&bare), Err(StationsError::Format(_))));
        // Refused data is kept as such, not a panic.
        let objects = ConfigValue::Named(vec![("patrol_graphs".into(), differ)]);
        assert!(matches!(
            MapStations::of_server_objects(Some(&objects)),
            MapStations::Refused(StationsError::GraphsDiffer(1))
        ));
    }

    #[test]
    fn a_loop_is_three_distinct_corners_or_more() {
        assert_eq!(Loop::new(vec![[0.0; 3]; 2]), Err(StationsError::TooFewCorners(2)));
        assert_eq!(
            Loop::new(vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 0.0]]),
            Err(StationsError::SameCorner(1))
        );
        assert_eq!(
            Loop::new(vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [f32::NAN, 0.0, 1.0]]),
            Err(StationsError::NotFinite)
        );
        assert!(Loop::new(vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0]]).is_ok());
        assert_eq!(Stations::new(Vec::new(), Vec::new()), Err(StationsError::Empty));
    }
}
