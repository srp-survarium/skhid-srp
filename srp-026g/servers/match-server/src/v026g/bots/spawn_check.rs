//! The build check of an own-sides map's spawn points (Free for All's projects: every player for himself): whether a bot
//! that spawns at a point has a floor under it and a way off it. A check of a built map, for its log and for reading; no
//! decision, no file and no key hangs on it.
//!
//! The way is the bots' own: the grid's links as a route search plans them (`WalkGrid::plans`: walks, drops, jumps, running
//! jumps over gaps), off the floors that zones on all match shut, from the point's floor onto the main part: of the floors
//! the points lead to, the most that all reach each other. A point nothing leads back to is fine (one drops off a roof and does
//! not come back); a point with no way out strands every bot that spawns there.
//!
//! The main part need not be the map's largest. A map file that kept the team points its project was copied with can have more
//! ground there than where its solo points stand (Training Camp's team points are outside the arena's fence). The grid's own main
//! area (`WalkGrid::returns`) is that ground then, and the whole arena is marked a pocket: the check fails such a map
//! ([`SpawnCheck::failure`]).
//!
//! The pre-build runs it on each own-sides map whose tactics it builds (`maps::build_map`). On built sets, with nothing built:
//!
//! ```text
//! SRP_GAME_DATA=<server game data> SRP_MAPDATA_DIR=<maps> SRP_MAPDATA_BUILT=<built>[:<built>...] [SRP_SPAWN_CHECK=<project>,...] \
//!     cargo test -p match-server --release --lib real_spawn_points -- --ignored --nocapture
//! ```
//!
//! Unset, `SRP_SPAWN_CHECK` is every own-sides map of the folder. A team map can be named too: all its points are looked at.

use std::collections::VecDeque;
use std::sync::Arc;

use mapdata::grid::held_floors::{HARMLESS_HEIGHT_M, landing_hurts};
use mapdata::{LinkKind, MapData, NodeId, Spawn, Vec3, WalkGrid};
use survarium::v026g::maps::{SOLO_TEAM, Sides, sides_of_project};

use super::anomalies::Anomalies;
use super::nav_log::at;
use super::tactics::{Tactics, TacticsBase};

/// A point's floor is found within this across, metres (as the grid's build and the bots' tactics find a spawn's).
const FLOOR_M: f32 = 1.5;
/// A floor further than this over or under its point is said to be off it, metres.
const OFF_M: f32 = 0.5;
/// How near a solo point a lone bot lays no trap, metres across (GUESS: the ground a sprint covers in the 0.5 s of spawn
/// protection and a trap's notice time); beside it [`AREA_M`]. The share of the floors within each is printed: they are the
/// floors a rule by that radius shuts.
const CLEAR_M: f32 = 5.0;
/// The radius of a team's spawn area, metres (`tactics::SPAWN_AREA_M`).
const AREA_M: f32 = super::tactics::SPAWN_AREA_M;
/// With no way out: how far across from the floors reached the main part's are looked for, metres (a sprint jump's reach).
const GAP_LOOK_M: f32 = 4.0;
/// At most this many of the floors reached are looked from.
const GAP_FLOORS: usize = 5_000;
/// How many of a way's steps are said (a run of plain walks is one).
const STEPS_SAID: usize = 8;

/// The check of an own-sides map just built, to the log; the pre-build has no logger, so there to its standard error (as the
/// build's own lines). `Err`: a map the bots cannot play on ([`SpawnCheck::failure`]), which fails its build. Another map's base
/// passes through. It takes the base and gives it back, uncopied: the zones and the regions are read through a match's
/// [`Tactics`], which shares its base by an `Arc`, and the build has none yet.
pub(super) fn check_built(base: TacticsBase) -> Result<TacticsBase, String> {
    if !own_sides(&base.world.map.project) {
        return Ok(base);
    }
    let base = Arc::new(base);
    let mut tactics = Tactics::of(base.clone());
    tactics.hazards.attach(Anomalies::new(&base.world.map, 0));
    let check = SpawnCheck::of(&tactics);
    for line in check.lines(&base.world.grid) {
        if log::log_enabled!(log::Level::Info) {
            log::info!("Bot map {line}");
        } else {
            eprintln!("Bot map {line}");
        }
    }
    drop(tactics);
    let base = Arc::into_inner(base).expect("the check keeps nothing of the map");
    check.failure().map_or(Ok(base), Err)
}

/// Whether every player is his own side on `project` (a project that tells no mode is checked as a team map: every point).
fn own_sides(project: &str) -> bool {
    sides_of_project(project) == Ok(Sides::Own)
}

/// A link of a way: from a floor to a floor.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Step {
    from: NodeId,
    to: NodeId,
    kind: LinkKind,
}

/// How a bot leaves a point.
#[derive(Clone, Debug, PartialEq)]
enum WayOut {
    /// No floor of the grid at the point.
    NoFloor,
    /// The point's floor is of the main part.
    Stands,
    /// The way onto the first floor of the main part.
    Way(Vec<Step>),
    /// The same, but only over floors that a zone on all match shuts to routes (a crossing's).
    ThroughZones(Vec<Step>),
    /// None: the floors it gets to, and the nearest miss.
    NoWay { reached: usize, miss: Option<Miss> },
}

/// The least fall from a floor a stranded bot gets to, to a floor of the main part within [`GAP_LOOK_M`] across.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Miss {
    from: Vec3,
    to: Vec3,
}

/// A point's answer.
#[derive(Clone, Debug)]
struct Point {
    /// Its number in the map file's list (`srp-grid-query`'s `spawn:<index>`), and the game's own.
    index: usize,
    point_id: i32,
    team: i32,
    position: Vec3,
    floor: Option<NodeId>,
    way: WayOut,
}

/// What the check found on a map.
struct SpawnCheck {
    project: String,
    floors: usize,
    /// The floors of the map's largest part, of the main part, and of the main part those the grid marks a pocket.
    largest: usize,
    main: usize,
    pocket: usize,
    regions: usize,
    region_bytes: usize,
    /// The shares of the main part's floors within [`CLEAR_M`] and [`AREA_M`] across of a point looked at.
    near: [f32; 2],
    points: Vec<Point>,
}

/// The floors by what the check asks of them.
struct Ground<'a> {
    grid: &'a WalkGrid,
    /// The floors no zone on all match shuts.
    open: Vec<bool>,
    /// The floors of the main part.
    main: Vec<bool>,
}

impl SpawnCheck {
    /// Checks the points of `tactics`' map: the solo points of an own-sides project, every point of another.
    fn of(tactics: &Tactics) -> Self {
        let (map, grid) = (&tactics.world.map, &*tactics.world.grid);
        let spawns: Vec<(usize, &Spawn)> = points(map).collect();
        let open: Vec<bool> = (0..grid.len() as NodeId).map(|node| !tactics.hazards.fixed_at(node)).collect();
        let largest = largest_part(grid, &open).into_iter().filter(|&of| of).count();
        let ground = Ground::of(grid, open, spawns.iter().filter_map(|(_, spawn)| grid.locate(spawn.position, FLOOR_M)));
        let main: Vec<NodeId> = (0..grid.len() as NodeId).filter(|&node| ground.main[node as usize]).collect();
        let near = [CLEAR_M, AREA_M].map(|radius| {
            let within = |node: &&NodeId| spawns.iter().any(|(_, spawn)| grid.position(**node).distance_xz(spawn.position) < radius);
            main.iter().filter(within).count() as f32 / main.len().max(1) as f32
        });
        Self {
            project: map.project.clone(),
            floors: grid.len(),
            largest,
            main: main.len(),
            pocket: main.iter().filter(|&&node| grid.in_pocket(node)).count(),
            regions: tactics.regions().len(),
            region_bytes: tactics.regions().memory_bytes(),
            near,
            points: spawns.into_iter().map(|(index, spawn)| ground.point(index, spawn)).collect(),
        }
    }

    /// The check's lines for a log: the map, the points without a way, then every point with its way's first links.
    fn lines(&self, grid: &WalkGrid) -> Vec<String> {
        let count = |is: fn(&WayOut) -> bool| self.points.iter().filter(|point| is(&point.way)).count();
        let mut lines = vec![
            format!(
                "{}: {} spawn points: {} on the main part, {} with a way onto it, {} only through a zone on all match, {} with \
                 NO WAY, {} with NO FLOOR",
                self.project,
                self.points.len(),
                count(|way| *way == WayOut::Stands),
                count(|way| matches!(way, WayOut::Way(_))),
                count(|way| matches!(way, WayOut::ThroughZones(_))),
                count(|way| matches!(way, WayOut::NoWay { .. })),
                count(|way| *way == WayOut::NoFloor),
            ),
            format!(
                "{}: {} floors, {} of them the main part{}; {} regions, {:.2} MB; of the main part's floors {:.1} % lie within \
                 {CLEAR_M} m across of a point, {:.1} % within {AREA_M} m",
                self.project,
                self.floors,
                self.main,
                if self.main < self.largest { format!(" (NOT the map's largest, {})", self.largest) } else { String::new() },
                self.regions,
                self.region_bytes as f32 / 1e6,
                self.near[0] * 100.0,
                self.near[1] * 100.0,
            ),
        ];
        lines.extend(self.failure());
        lines.extend(self.points.iter().flat_map(|point| point.lines(grid)));
        lines
    }
}

impl SpawnCheck {
    /// Why the bots cannot play on the map, if so: the grid marks the main part a pocket. A pocket is what the bots get out of:
    /// they take no spot on its floors, drop the humans' routes over them and leave it for any goal elsewhere.
    fn failure(&self) -> Option<String> {
        (self.pocket > 0).then(|| {
            format!(
                "{}: FAIL: the grid marks {} of the main part's {} floors a pocket: its main area is another part, where points of the \
                 map stand that no player spawns at",
                self.project, self.pocket, self.main
            )
        })
    }
}

/// The points looked at, each with its number in the map's list.
fn points(map: &MapData) -> impl Iterator<Item = (usize, &Spawn)> {
    let solo = own_sides(&map.project);
    map.spawns.iter().enumerate().filter(move |(_, spawn)| !solo || spawn.team == SOLO_TEAM)
}

impl<'a> Ground<'a> {
    /// The ground of a map whose bots spawn on the floors `from`, with the floors `open` says are not shut all match.
    fn of(grid: &'a WalkGrid, open: Vec<bool>, from: impl Iterator<Item = NodeId>) -> Self {
        let mut led_to = vec![false; grid.len()];
        let mut queue: Vec<NodeId> = from.collect();
        queue.iter().for_each(|&node| led_to[node as usize] = true);
        while let Some(a) = queue.pop() {
            for (b, _) in grid.links(a) {
                if !led_to[b as usize] && grid.plans(a, b) {
                    led_to[b as usize] = true;
                    queue.push(b);
                }
            }
        }
        let main = largest_part(grid, &open.iter().zip(led_to).map(|(&open, led_to)| open && led_to).collect::<Vec<_>>());
        Self { grid, open, main }
    }

    fn point(&self, index: usize, spawn: &Spawn) -> Point {
        let floor = self.grid.locate(spawn.position, FLOOR_M);
        let way = floor.map_or(WayOut::NoFloor, |floor| self.way_out(floor));
        Point { index, point_id: spawn.point_id, team: spawn.team, position: spawn.position, floor, way }
    }

    /// How a bot on `from` gets onto the main part.
    fn way_out(&self, from: NodeId) -> WayOut {
        if self.main[from as usize] {
            return WayOut::Stands;
        }
        if let Ok(way) = self.first_way(from, |node| self.open[node as usize]) {
            return WayOut::Way(way);
        }
        match self.first_way(from, |_| true) {
            Ok(way) => WayOut::ThroughZones(way),
            Err(reached) => WayOut::NoWay { reached: reached.len(), miss: self.miss(&reached) },
        }
    }

    /// The way from `from` over the floors `open` lets through onto the main part, up to its first floor there: the nearest by
    /// the count of links, then the bots' own search's way to it. `Err`: the floors it gets to, with none of the part.
    fn first_way(&self, from: NodeId, open: impl Fn(NodeId) -> bool) -> Result<Vec<Step>, Vec<NodeId>> {
        let mut seen = vec![false; self.grid.len()];
        seen[from as usize] = true;
        let mut reached = vec![from];
        let mut queue = VecDeque::from([from]);
        while let Some(a) = queue.pop_front() {
            for (b, _) in self.grid.links(a) {
                if seen[b as usize] || !open(b) || !self.grid.plans(a, b) {
                    continue;
                }
                if self.main[b as usize] {
                    // Its search takes the links the flood does (a cost for each that is planned), so there is a way.
                    let path = self.grid.path_where(from, b, &open).ok_or(reached)?;
                    let onto = path.nodes.iter().position(|&node| self.main[node as usize]).unwrap_or(path.nodes.len() - 1);
                    let step = |i: usize| Step { from: path.nodes[i - 1], to: path.nodes[i], kind: path.kinds[i] };
                    return Ok((1..=onto).map(step).collect());
                }
                seen[b as usize] = true;
                reached.push(b);
                queue.push_back(b);
            }
        }
        Err(reached)
    }

    /// The [`Miss`] of a bot that gets to `reached` alone.
    fn miss(&self, reached: &[NodeId]) -> Option<Miss> {
        let fall = |miss: &Miss| miss.from.y - miss.to.y;
        let from = |&node: &NodeId| {
            let from = self.grid.position(node);
            let area = [from.x - GAP_LOOK_M, from.z - GAP_LOOK_M, from.x + GAP_LOOK_M, from.z + GAP_LOOK_M];
            let of_part = self.grid.floors_in(area).filter(|&to| self.main[to as usize]);
            of_part.map(move |to| Miss { from, to: self.grid.position(to) })
        };
        let misses = reached.iter().step_by(reached.len().div_ceil(GAP_FLOORS).max(1)).flat_map(from);
        misses
            .filter(|miss| fall(miss) >= 0.0 && miss.from.distance_xz(miss.to) <= GAP_LOOK_M)
            .min_by(|a, b| fall(a).total_cmp(&fall(b)))
    }
}

/// The most floors of `open` that all reach each other by planned links: the largest strongly connected part (Tarjan's, with its
/// own stack of calls).
fn largest_part(grid: &WalkGrid, open: &[bool]) -> Vec<bool> {
    const UNSEEN: u32 = u32::MAX;
    /// The order number of a floor whose part is known.
    const DONE: u32 = u32::MAX - 1;
    let ways = |a: NodeId| -> Vec<NodeId> { grid.links(a).map(|(b, _)| b).filter(|&b| open[b as usize] && grid.plans(a, b)).collect() };
    let mut order = vec![UNSEEN; grid.len()];
    let mut low = vec![UNSEEN; grid.len()];
    let (mut seen, mut stack, mut best) = (0, Vec::new(), Vec::new());
    for root in (0..grid.len() as NodeId).filter(|&root| open[root as usize]) {
        if order[root as usize] != UNSEEN {
            continue;
        }
        let mut calls: Vec<(NodeId, Vec<NodeId>)> = Vec::new();
        let mut enter = Some(root);
        loop {
            if let Some(a) = enter.take() {
                (order[a as usize], low[a as usize]) = (seen, seen);
                seen += 1;
                stack.push(a);
                calls.push((a, ways(a)));
            }
            let Some((a, left)) = calls.last_mut() else { break };
            let a = *a;
            if let Some(b) = left.pop() {
                match order[b as usize] {
                    UNSEEN => enter = Some(b),
                    DONE => {}
                    at => low[a as usize] = low[a as usize].min(at),
                }
                continue;
            }
            calls.pop();
            if let Some(&(caller, _)) = calls.last() {
                low[caller as usize] = low[caller as usize].min(low[a as usize]);
            }
            if low[a as usize] == order[a as usize] {
                let start = stack.iter().rposition(|&node| node == a).expect("a floor is on the stack until its part is known");
                let part = stack.split_off(start);
                part.iter().for_each(|&node| order[node as usize] = DONE);
                if part.len() > best.len() {
                    best = part;
                }
            }
        }
    }
    let mut largest = vec![false; grid.len()];
    best.iter().for_each(|&node| largest[node as usize] = true);
    largest
}

impl Point {
    /// The point's line, and a line for each of its way's first steps.
    fn lines(&self, grid: &WalkGrid) -> Vec<String> {
        let mut line = format!("spawn:{} (point_id {}, team {}) {}", self.index, self.point_id, self.team, at(self.position));
        if let Some(floor) = self.floor {
            let off = self.position.y - grid.position(floor).y;
            line += &format!(", its floor {off:.2} m under it");
            if off.abs() > OFF_M {
                line += " (OFF)";
            }
        }
        let mut lines = Vec::new();
        match &self.way {
            WayOut::NoFloor => line += ": NO FLOOR",
            WayOut::Stands => line += ": on the main part",
            WayOut::Way(way) => {
                line += &format!(": a way by the grid: {}", self.landing(grid, way));
                lines = steps(grid, way);
            }
            WayOut::ThroughZones(way) => {
                line += &format!(": a way ONLY THROUGH A ZONE on all match: {}", self.landing(grid, way));
                lines = steps(grid, way);
            }
            WayOut::NoWay { reached, miss } => {
                line += &format!(": NO WAY: {reached} floors reached; ");
                line += &miss.map_or(format!("no floor of the main part under them within {GAP_LOOK_M} m across"), |miss| {
                    format!(
                        "the least fall to the main part: {:.2} m down, {:.2} m across, {} -> {}",
                        miss.from.y - miss.to.y,
                        miss.from.distance_xz(miss.to),
                        at(miss.from),
                        at(miss.to)
                    )
                });
            }
        }
        lines.insert(0, line);
        lines
    }

    /// Where `way` comes onto the main part, how far under the point, and the way's deepest fall.
    fn landing(&self, grid: &WalkGrid, way: &[Step]) -> String {
        let Some(last) = way.last() else { return String::new() };
        let onto = grid.position(last.to);
        let metres: f32 = way.iter().map(|step| (grid.position(step.to) - grid.position(step.from)).length()).sum();
        let fall = way.iter().map(|step| step.fall(grid)).fold(0.0, f32::max);
        let hurts = way.iter().any(|step| step.hurts(grid));
        format!(
            "{} links, {metres:.1} m, onto the main part at {}, {:.2} m under the point; its deepest fall {fall:.2} m{}",
            way.len(),
            at(onto),
            self.position.y - onto.y,
            if hurts { ", which HURTS" } else { "" }
        )
    }
}

impl Step {
    /// How far it falls, metres: nothing for a walk or a jump up.
    fn fall(self, grid: &WalkGrid) -> f32 {
        match self.kind {
            LinkKind::Drop | LinkKind::GapDrop => grid.position(self.from).y - grid.position(self.to).y,
            LinkKind::Walk | LinkKind::Jump | LinkKind::GapJump => 0.0,
        }
    }

    /// Whether the client takes health for its fall: by the landing the build walked, else by its height.
    fn hurts(self, grid: &WalkGrid) -> bool {
        let landings = grid.drop_landings(self.from, self.to);
        landings.map_or(self.fall(grid) > HARMLESS_HEIGHT_M, |landings| landing_hurts(landings.most))
    }

    /// A walk the client's walk tick makes, with nothing to say of it.
    fn plain(self, grid: &WalkGrid) -> bool {
        self.kind == LinkKind::Walk && !grid.walk_marked(self.from, self.to) && grid.riser(self.from, self.to).is_none()
    }

    /// The link's words: its kind, how far down (or up) and across, its press and its share of presses that land.
    fn words(self, grid: &WalkGrid) -> String {
        let (from, to) = (grid.position(self.from), grid.position(self.to));
        let mut words = format!("{:?} {:+.2} m, {:.2} m across, to {}", self.kind, to.y - from.y, from.distance_xz(to), at(to));
        if let Some(link) = grid.off_link(self.from, self.to).filter(|link| link.kind == self.kind) {
            words += &format!(", {:?}", link.press);
            if let Some(landing) = link.share.flown() {
                words += &format!(", {landing} of {} presses land", mapdata::controller::jump::NEIGHBOURS);
            }
        }
        if grid.walk_marked(self.from, self.to) {
            words += ", MARKED: the client's walk does not make it";
        }
        if self.hurts(grid) {
            words += ", hurts";
        }
        words
    }
}

/// `way`'s first [`STEPS_SAID`] steps, a line each: a run of plain walks is one.
fn steps(grid: &WalkGrid, way: &[Step]) -> Vec<String> {
    let mut lines = Vec::new();
    for run in way.chunk_by(|a, b| a.plain(grid) && b.plain(grid)) {
        let last = run[run.len() - 1];
        lines.push(if last.plain(grid) { format!("    walk {} links to {}", run.len(), at(grid.position(last.to))) } else { format!("    {}", last.words(grid)) });
    }
    if lines.len() > STEPS_SAID {
        let more = lines.split_off(STEPS_SAID).len();
        lines.push(format!("    and {more} more"));
    }
    lines
}

#[cfg(test)]
mod tests;
