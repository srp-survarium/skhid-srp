//! The floors a walk up from a point gets to, for the spots on another storey, and the floors over and under a point.

use std::sync::Arc;

use mapdata::NodeId;
use mapdata::Vec3;

use super::{LOCATE_M, SpotQuery, Tactics};
#[cfg(test)]
use super::UP_FLOORS;

/// Floors of one storey are this far apart at least, metres: a spot search
/// takes one floor a band of this height of a column.
const STOREY_BAND_M: f32 = 2.0;
/// How far round a ring's probe a storey above is looked for, metres.
const STOREY_RADIUS_M: f32 = 1.0;
pub(super) const WALK_UP_MAX_FLOORS: usize = 40_000;
/// How many of [`Tactics::walk_up_set`]'s sets are kept (each is a bit a floor of the
/// grid, a few hundred KB on the biggest map).
const WALK_UP_KEPT: usize = 128;
/// The point and radius a [`WalkUp`] was made for, as bits.
pub(super) type WalkUpKey = [u32; 4];

/// A bit a floor of the grid, in place of a hash set (the profile of the spot lists: 92 % of a build was the walk-up search,
/// 6 ms of 5.2-5.7).
struct FloorBits(Vec<u64>);

impl FloorBits {
    fn new(floors: usize) -> Self {
        Self(vec![0; floors.div_ceil(64)])
    }

    /// Adds `node`; whether it was not in.
    fn insert(&mut self, node: NodeId) -> bool {
        let (word, bit) = (node as usize >> 6, 1u64 << (node & 63));
        let was = self.0[word] & bit != 0;
        self.0[word] |= bit;
        !was
    }

    fn contains(&self, node: NodeId) -> bool {
        self.0
            .get(node as usize >> 6)
            .is_some_and(|word| word >> (node & 63) & 1 == 1)
    }
}

/// [bot CPU] M4: the parts of the grid that the Walk links join, links taken both ways (the weak components): a walk over Walk links
/// never leaves its part, so a floor of another part is in no walk-up set from this one ([`Tactics::walk_up_has`]).
#[derive(Default)]
pub(super) struct WalkParts {
    /// Per floor, its part's number (the least floor of the part).
    pub(super) part: Vec<u32>,
    /// The parts.
    pub(super) parts: usize,
    pub(super) built_ms: f64,
}

impl WalkParts {
    pub(super) fn build(grid: &mapdata::WalkGrid) -> Self {
        let started = std::time::Instant::now();
        let floors = grid.len();
        let mut up: Vec<u32> = (0..floors as u32).collect();
        fn root(up: &mut [u32], mut a: u32) -> u32 {
            while up[a as usize] != a {
                let next = up[up[a as usize] as usize];
                up[a as usize] = next;
                a = next;
            }
            a
        }
        for u in 0..floors as NodeId {
            for (v, kind) in grid.links(u) {
                if kind == mapdata::LinkKind::Walk {
                    let (a, b) = (root(&mut up, u), root(&mut up, v));
                    // The lesser floor leads: the numbers do not hang on the links' order.
                    match a.cmp(&b) {
                        std::cmp::Ordering::Less => up[b as usize] = a,
                        std::cmp::Ordering::Greater => up[a as usize] = b,
                        std::cmp::Ordering::Equal => {}
                    }
                }
            }
        }
        let mut parts = 0;
        for i in 0..floors as u32 {
            let r = root(&mut up, i);
            up[i as usize] = r;
            parts += usize::from(r == i);
        }
        Self { part: up, parts, built_ms: started.elapsed().as_secs_f64() * 1000.0 }
    }

    /// The part of `node` (a floor off the grid: a part of its own).
    pub(super) fn of(&self, node: NodeId) -> u32 {
        self.part.get(node as usize).copied().unwrap_or(u32::MAX)
    }
}

/// The floors a walk up from a point gets to ([`Tactics::walk_up_has`]): the breadth-first search over the Walk links within the
/// radius ([`WALK_UP_MAX_FLOORS`] at most), run only as far as a question needs ([bot CPU] M4). A floor is in the set when the
/// search, in its order, comes to it; one in another part of the Walk links than the start's ([`WalkParts`]) never is, and is
/// answered with no search. The set is the whole search's, floor for floor, whenever and in whatever order it is asked.
pub(in crate::v026g::bots) struct WalkUp(std::sync::Mutex<WalkUpSearch>);

/// [`WalkUp`]'s search, as far as it has gone.
enum WalkUpSearch {
    /// No floor at the start point: the set is empty.
    NoStart,
    /// From the start floor: the floors seen so far, and the queue (its first `head` taken).
    From { around: Vec3, radius: f32, part: u32, seen: FloorBits, queue: Vec<NodeId>, head: usize },
}

impl WalkUpSearch {
    /// Whether the search has more floors to take: not at the cap, and the queue not done (the whole search's own end).
    fn open(queue: &[NodeId], head: usize) -> bool {
        head < queue.len() && queue.len() < WALK_UP_MAX_FLOORS
    }
}

impl Tactics {
    /// The floors within `radius` (on the ground plane) of `around` that a
    /// body gets to from the floor at `around` by walking links only (no
    /// jump, no drop): stairs and ramps count, a ledge only a jump gets up
    /// does not.
    ///
    /// Root cause (`push-record.md` V-S2a smoke): the bots' jumps are wrong
    /// 89 % of the time and fail 40 % (the bench's wrong-jump detector, tip
    /// 9ae23278, 1,416 presses in 64 matches); a spot reached only by a jump
    /// chain sent bots to climbs the motor does badly (stuck +21 %, jump
    /// stand-turn +31 % in the smoke of the search without this rule). The
    /// jumps are the grid's and the motor's to mend; until they are, the
    /// storeys over the ring are the ones a walk reaches.
    ///
    /// The search is a breadth-first one in the order of the links, and its cap
    /// ([`WALK_UP_MAX_FLOORS`]) cuts it at the same floor whatever holds the
    /// set; the set is kept for the same point and radius (the grid does
    /// not change), so a list made again 15 s later does not search again.
    pub(super) fn walk_up_set(&self, around: Vec3, radius: f32) -> Arc<WalkUp> {
        let key = [around.x.to_bits(), around.y.to_bits(), around.z.to_bits(), radius.to_bits()];
        let mut kept = self.walk_ups.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, set)) = kept.iter().find(|(k, _)| *k == key) {
            #[cfg(test)]
            {
                self.map_tables_trace.lock().unwrap_or_else(|e| e.into_inner()).up_hits += 1;
            }
            return set.clone();
        }
        let set = Arc::new(self.walk_up_start(around, radius));
        #[cfg(test)]
        {
            let mut t = self.map_tables_trace.lock().unwrap_or_else(|e| e.into_inner());
            t.up_made += 1;
            if t.up_keys.contains(&key) {
                t.up_remade += 1;
            } else {
                t.up_keys.push(key);
            }
            if kept.len() >= WALK_UP_KEPT {
                t.up_evicted += 1;
            }
        }
        if kept.len() >= WALK_UP_KEPT {
            kept.remove(0);
        }
        kept.push((key, set.clone()));
        set
    }

    /// The search [`Self::walk_up_set`] keeps, begun: nothing searched past the start floor ([`Self::walk_up_has`] goes on).
    pub(super) fn walk_up_start(&self, around: Vec3, radius: f32) -> WalkUp {
        let grid = &self.world.grid;
        let search = match grid.locate(around, LOCATE_M) {
            None => WalkUpSearch::NoStart,
            Some(start) => {
                let mut seen = FloorBits::new(grid.len());
                seen.insert(start);
                WalkUpSearch::From { around, radius, part: self.base.walk_parts.of(start), seen, queue: vec![start], head: 0 }
            }
        };
        WalkUp(std::sync::Mutex::new(search))
    }

    /// Whether `node` is in the walk-up set `set` ([`WalkUp`]): seen already; else not when it lies in another part of the Walk
    /// links than the start; else the search goes on, a floor's links at a time in its own order, until it comes to `node` or
    /// ends.
    pub(in crate::v026g::bots) fn walk_up_has(&self, set: &WalkUp, node: NodeId) -> bool {
        let mut search = set.0.lock().unwrap_or_else(|e| e.into_inner());
        match &*search {
            WalkUpSearch::NoStart => return false,
            WalkUpSearch::From { seen, .. } if seen.contains(node) => return true,
            WalkUpSearch::From { part, .. } if self.base.walk_parts.of(node) != *part => {
                #[cfg(test)]
                walk_up_counts::count(walk_up_counts::OTHER_PART);
                return false;
            }
            WalkUpSearch::From { .. } => {}
        }
        #[cfg(test)]
        let queued = |s: &WalkUpSearch| match s {
            WalkUpSearch::From { queue, .. } => queue.len(),
            WalkUpSearch::NoStart => 0,
        };
        #[cfg(test)]
        let before = queued(&search);
        let found = self.walk_up_grow(&mut search, Some(node));
        // [map tables] The floors this grow added, on the thread (no lock: a lock a floor cost the bench's own time).
        #[cfg(test)]
        UP_FLOORS.with(|c| c.set(c.get() + (queued(&search) - before) as u64));
        #[cfg(test)]
        walk_up_counts::count(if found { walk_up_counts::FOUND } else { walk_up_counts::SEARCHED_OUT });
        found
    }

    /// Goes on with `search` until it comes to `until` (whether it did), or to its end (`until` none: to its end).
    fn walk_up_grow(&self, search: &mut WalkUpSearch, until: Option<NodeId>) -> bool {
        use mapdata::LinkKind;
        let grid = &self.world.grid;
        let WalkUpSearch::From { around, radius, seen, queue, head, .. } = search else {
            return false;
        };
        while WalkUpSearch::open(queue, *head) {
            let u = queue[*head];
            *head += 1;
            // [CPU hot paths] `grid.links` by the base's load-time lookups: the same links in the same order.
            for (v, kind) in self.base.hot.hot_links(grid, u) {
                if kind == LinkKind::Walk && !seen.contains(v) && grid.position(v).distance_xz(*around) <= *radius {
                    seen.insert(v);
                    queue.push(v);
                }
            }

            if until.is_some_and(|node| seen.contains(node)) {
                return true;
            }
        }
        false
    }

    /// The whole set, its search run to its end: a bit a floor, and its floors (the tests' and the measurement's view).
    #[cfg(test)]
    fn walk_up_from(&self, around: Vec3, radius: f32) -> (Vec<u64>, usize) {
        let mut search = self.walk_up_start(around, radius).0.into_inner().unwrap_or_else(|e| e.into_inner());
        self.walk_up_grow(&mut search, None);
        match search {
            WalkUpSearch::NoStart => (FloorBits::new(self.world.grid.len()).0, 0),
            WalkUpSearch::From { seen, queue, .. } => (seen.0, queue.len()),
        }
    }

    /// [CPU hot paths] [`Self::walk_up_from`] as it was before the base's lookups (`grid.links`), and the new one, uncached:
    /// for the tests and the measurement (`tests/hot_paths.rs`).
    #[cfg(test)]
    pub(in crate::v026g::bots) fn walk_up_both(&self, around: Vec3, radius: f32, hot: bool) -> (Vec<u64>, usize) {
        if hot {
            return self.walk_up_from(around, radius);
        }
        use mapdata::LinkKind;
        let grid = &self.world.grid;
        let mut seen = FloorBits::new(grid.len());
        let Some(start) = grid.locate(around, LOCATE_M) else {
            return (seen.0, 0);
        };
        let mut queue = vec![start];
        let mut count = 1usize;
        seen.insert(start);
        let mut head = 0;
        while head < queue.len() {
            let u = queue[head];
            head += 1;
            if count >= WALK_UP_MAX_FLOORS {
                break;
            }
            for (v, kind) in grid.links(u) {
                if kind == LinkKind::Walk && !seen.contains(v) && grid.position(v).distance_xz(around) <= radius {
                    seen.insert(v);
                    count += 1;
                    queue.push(v);
                }
            }
        }
        (seen.0, count)
    }

    /// The set [`Self::walk_up_from`] was before the bit set and the kept
    /// sets: the reference the test holds the new one to.
    #[cfg(test)]
    pub(in crate::v026g::bots) fn walk_up_reference(&self, around: Vec3, radius: f32) -> std::collections::HashSet<NodeId> {
        use mapdata::LinkKind;
        let grid = &self.world.grid;
        let mut seen = std::collections::HashSet::new();
        let Some(start) = grid.locate(around, LOCATE_M) else {
            return seen;
        };
        let mut queue = std::collections::VecDeque::from([start]);
        seen.insert(start);
        while let Some(u) = queue.pop_front() {
            if seen.len() >= WALK_UP_MAX_FLOORS {
                break;
            }
            for (v, kind) in grid.links(u) {
                if kind == LinkKind::Walk
                    && !seen.contains(&v)
                    && grid.position(v).distance_xz(around) <= radius
                {
                    seen.insert(v);
                    queue.push_back(v);
                }
            }
        }
        seen
    }

    /// Adds to `nodes` the floors over `probe` that the grid's `locate` does
    /// not reach (more than 2 m over `probe.y`, up to `up_m` over it): the
    /// nearest of each [`STOREY_BAND_M`] band within [`STOREY_RADIUS_M`] of
    /// the probe, one that a walk gets to and no pocket holds. Read from the
    /// grid's floors of the cells (no ray).
    /// [fix-team D5] Where a query's walk up to a storey over its anchor starts ([`Self::walk_up_set`]): the anchor, or with
    /// `column_m` the floor of its column nearest it (a flank's centre at the camper's height can lie in the air, where the
    /// walk search finds no start and refused every floor over it).
    pub(super) fn walk_up_anchor(&self, query: &SpotQuery) -> Vec3 {
        match self.column_floor(query.around, query.column_m) {
            Some(node) if self.world.grid.locate(Vec3::new(query.around.x, query.around.y, query.around.z), LOCATE_M).is_none() => {
                self.world.grid.position(node)
            }
            _ => query.around,
        }
    }

    /// [fix-team D5] The floor in the probe's column (within the grid's cell of it, 1 m) nearest the probe's height, at most
    /// `within_m` over or under it; none with `within_m` 0.
    pub(super) fn column_floor(&self, probe: Vec3, within_m: f32) -> Option<NodeId> {
        if within_m <= 0.0 {
            return None;
        }
        let grid = &self.world.grid;
        grid.floors_in([probe.x - 1.0, probe.z - 1.0, probe.x + 1.0, probe.z + 1.0])
            .filter(|&n| {
                let at = grid.position(n);
                at.distance_xz(probe) <= 1.0 && (at.y - probe.y).abs() <= within_m
            })
            .min_by(|&a, &b| {
                let key = |n: NodeId| {
                    let at = grid.position(n);
                    ((at.y - probe.y).abs(), at.distance_xz(probe))
                };
                key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal)
            })
    }

    pub(super) fn storeys_over(&self, probe: Vec3, up_m: f32, nodes: &mut Vec<NodeId>) {
        self.storeys_in(probe, probe.y + 2.0, probe.y + up_m, nodes);
    }

    /// The floors of the storeys under the probe's, down to `down_m` under it: as [`Self::storeys_over`] (the
    /// nearest fine floor a band), under the floor the grid's `locate` finds at the probe (2 m round it).
    pub(super) fn storeys_under(&self, probe: Vec3, down_m: f32, nodes: &mut Vec<NodeId>) {
        self.storeys_in(probe, probe.y - down_m, probe.y - 1.0, nodes);
    }

    /// The nearest fine floor (walkable, not in a pocket nor by a fall or a lip) of each storey band between `low`
    /// (out) and `high` (in) round the probe.
    fn storeys_in(&self, probe: Vec3, low: f32, high: f32, nodes: &mut Vec<NodeId>) {
        let grid = &self.world.grid;
        let r = STOREY_RADIUS_M;
        let mut best: Vec<(usize, NodeId, f32)> = Vec::new();
        for node in grid.floors_in([probe.x - r, probe.z - r, probe.x + r, probe.z + r]) {
            let at = grid.position(node);
            if at.y <= low || at.y > high || nodes.contains(&node) {
                continue;
            }
            let d = at.distance_xz(probe);
            // Not at an edge: a hold on a ledge strafes and turns in a fight and
            // steps off it (the smoke of the search over every storey: falls off
            // +16 % in all, +75 % on Cologne's decks).
            if d > r
                || !self.walkable(node)
                || grid.in_pocket(node)
                || grid.near_fall(node)
                || grid.near_lip(node)
            {
                continue;
            }
            let band = ((at.y - low) / STOREY_BAND_M) as usize;
            match best.iter_mut().find(|b| b.0 == band) {
                Some(b) if d < b.2 => *b = (band, node, d),
                Some(_) => {}
                None => best.push((band, node, d)),
            }
        }
        best.sort_by_key(|b| b.0);
        nodes.extend(best.into_iter().map(|b| b.1));
    }
}

/// [bot CPU] M4: how the walk-up questions were answered (test builds, the bench): seen already is not counted.
#[cfg(test)]
pub(crate) mod walk_up_counts {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    pub const OTHER_PART: usize = 0;
    pub const FOUND: usize = 1;
    pub const SEARCHED_OUT: usize = 2;
    static COUNTS: [AtomicU64; 3] = [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)];
    pub fn count(what: usize) {
        COUNTS[what].fetch_add(1, Relaxed);
    }
    /// The counts so far: another part, found by the search, searched to its end.
    pub fn counts() -> [u64; 3] {
        std::array::from_fn(|k| COUNTS[k].load(Relaxed))
    }
}
