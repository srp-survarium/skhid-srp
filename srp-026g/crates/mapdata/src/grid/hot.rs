//! [CPU hot paths] The route search's lookups made at load time, for the bots' searches: a runtime-only copy of the search
//! step ([`SlicedSearch::step_hot`]) that asks a [`HotIndex`] where [`SlicedSearch::step`] binary-searches the grid's
//! sorted lists.
//!
//! Why: on the bots' bench (2026-11-24, c8c012d62, perf on batt m2 s1, tdm m6 s1 and batt m6 s1) the binary searches of
//! [`WalkGrid::riser`], [`WalkGrid::walk_marked`] and the off-mesh links' `partition_point`s were 36-49 % of the route
//! searches' CPU: one search of each list at every Walk link relaxed, on floors nearly all of which have no entry.
//!
//! What stays the same: every answer. A floor whose bit is clear has no entry in that list, so the binary search it skips
//! would have found none; a floor whose bit is set runs the same search as before; an off-mesh range is the same slice of
//! the same list, found by rank instead of by bisection. The copied functions keep the originals' expressions token for
//! token (tested link by link against them, `tests::the_hot_copy_prices_every_link_as_the_original`), so the floats and the
//! open list's order are the originals'.
//!
//! Why a copy and not an edit: the originals are inside the grid builder's source digest (`mapdata-srchash`, `SRC_GRID`),
//! and an edit there names every built grid anew. New items with new names are reached by no root, so the grids' and the
//! sight trees' keys stay as they are.

use super::*;

/// Per floor, whether it is in a set, and for each floor in it a range of one of the grid's sorted lists: one bit a floor,
/// a running count a 64 floors, and a range a floor of the set.
#[derive(Clone, Debug, Default)]
struct Ranked {
    words: Vec<u64>,
    /// Floors of the set before each word.
    before: Vec<u32>,
    /// Per floor of the set, in floor order: the range's first index and its length.
    ranges: Vec<(u32, u32)>,
}

impl Ranked {
    /// Index consecutive rows with the same floor. The grid's tables are already sorted by floor.
    fn from_sorted_rows<T>(floors: usize, rows: &[T], floor_of: impl Fn(&T) -> NodeId) -> Self {
        let mut words = vec![0u64; floors.div_ceil(64)];
        let mut ranges = Vec::new();
        let mut first = 0;
        while first < rows.len() {
            let floor = floor_of(&rows[first]) as usize;
            let mut end = first + 1;
            while end < rows.len() && floor_of(&rows[end]) as usize == floor {
                end += 1;
            }
            words[floor / 64] |= 1u64 << (floor % 64);
            ranges.push((first as u32, (end - first) as u32));
            first = end;
        }

        let mut rank = 0;
        let before = words.iter().map(|word| {
            let count = rank;
            rank += word.count_ones();
            count
        }).collect();
        Self { words, before, ranges }
    }

    /// `node`'s range (empty for a floor not in the set or past the grid's).
    #[inline]
    fn ranked_range(&self, node: NodeId) -> std::ops::Range<usize> {
        let (w, bit) = (node as usize >> 6, node & 63);
        let Some(&word) = self.words.get(w) else {
            return 0..0;
        };
        if word >> bit & 1 == 0 {
            return 0..0;
        }
        let rank = self.before[w] as usize + (word & ((1u64 << bit) - 1)).count_ones() as usize;
        let (first, len) = self.ranges[rank];
        first as usize..first as usize + len as usize
    }

    /// Whether `node` is in the set.
    #[inline]
    fn ranked_has(&self, node: NodeId) -> bool {
        self.words.get(node as usize >> 6).is_some_and(|word| word >> (node & 63) & 1 == 1)
    }

    fn ranked_bytes(&self) -> usize {
        self.words.len() * 8 + self.before.len() * 4 + self.ranges.len() * 8
    }
}

/// A grid's route-search lookups, made once a map ([`Self::for_grid`]) and read by [`SlicedSearch::step_hot`]. It answers
/// for the grid it was built from only: [`Self::hot_fits`] checks the floor count.
#[derive(Clone, Debug, Default)]
pub struct HotIndex {
    floors: usize,
    /// The floors some riser leaves ([`WalkGrid::riser`]): ranges into `riser`.
    riser: Ranked,
    /// The floors some marked walk leaves ([`WalkGrid::walk_marked`]): ranges into `walk_marked`.
    marked: Ranked,
    /// [`WalkGrid::off_out`]'s ranges, into `off`.
    off_out: Ranked,
    /// [`WalkGrid::off_into`]'s ranges, into `off_in`.
    off_into: Ranked,
}

impl HotIndex {
    /// Build the four search tables from the grid's sorted rows.
    pub fn for_grid(grid: &WalkGrid) -> Self {
        let floors = grid.len();
        Self {
            floors,
            riser: Ranked::from_sorted_rows(floors, &grid.riser, |&(from, _, _)| from),
            marked: Ranked::from_sorted_rows(floors, &grid.walk_marked, |&(from, _)| from),
            off_out: Ranked::from_sorted_rows(floors, &grid.off, |link| link.from),
            off_into: Ranked::from_sorted_rows(floors, &grid.off_in, |&i| grid.off[i as usize].to),
        }
    }

    /// Whether it was built for a grid of `grid`'s size.
    pub fn hot_fits(&self, grid: &WalkGrid) -> bool {
        self.floors == grid.len()
    }

    /// The bytes it holds.
    pub fn hot_bytes(&self) -> usize {
        self.riser.ranked_bytes() + self.marked.ranked_bytes() + self.off_out.ranked_bytes() + self.off_into.ranked_bytes()
    }

    /// Every floor's lookups by this index against the grid's own: `links_back`, the off-mesh slices out of and onto it,
    /// and for each of its links the riser, the marked walk and the off-mesh link. The floors and links checked, or the
    /// first difference. For the drift tests on the real maps (match-server `hot_paths.rs`).
    #[doc(hidden)]
    pub fn hot_check_grid(&self, grid: &WalkGrid) -> Result<(usize, usize), String> {
        if !self.hot_fits(grid) {
            return Err(format!("an index of {} floors for a grid of {}", self.floors, grid.len()));
        }
        let mut links = 0;
        for u in 0..grid.len() as NodeId {
            let plain: Vec<_> = grid.links_back(u).collect();
            if plain != grid.links_back_hot(self, u).collect::<Vec<_>>() {
                return Err(format!("links back of {u}"));
            }
            if grid.links(u).collect::<Vec<_>>() != self.hot_links(grid, u).collect::<Vec<_>>() {
                return Err(format!("links of {u}"));
            }
            if grid.off_out(u) != self.hot_off_out(grid, u) || grid.off_into(u) != self.hot_off_into(grid, u) {
                return Err(format!("off-mesh slices of {u}"));
            }
            for (v, _, _) in plain {
                if grid.riser(u, v) != self.hot_riser(grid, u, v)
                    || grid.walk_marked(u, v) != self.hot_walk_marked(grid, u, v)
                    || grid.off_link(u, v) != self.hot_off_link(grid, u, v)
                {
                    return Err(format!("the lookups of {u} -> {v}"));
                }
                links += 1;
            }
        }
        Ok((grid.len(), links))
    }

    /// [`WalkGrid::riser`]: the grid's own search, for a floor some riser leaves only.
    #[inline]
    fn hot_riser(&self, grid: &WalkGrid, a: NodeId, b: NodeId) -> Option<Riser> {
        if !self.riser.ranked_has(a) {
            return None;
        }
        grid.riser(a, b)
    }

    /// [`WalkGrid::walk_marked`]: the grid's own search, for a floor some marked walk leaves only.
    #[inline]
    fn hot_walk_marked(&self, grid: &WalkGrid, a: NodeId, b: NodeId) -> bool {
        if !self.marked.ranked_has(a) {
            return false;
        }
        grid.walk_marked(a, b)
    }

    /// [`WalkGrid::off_out`].
    #[inline]
    fn hot_off_out<'g>(&self, grid: &'g WalkGrid, node: NodeId) -> &'g [OffLink] {
        &grid.off[self.off_out.ranked_range(node)]
    }

    /// [`WalkGrid::off_into`].
    #[inline]
    fn hot_off_into<'g>(&self, grid: &'g WalkGrid, node: NodeId) -> &'g [u32] {
        &grid.off_in[self.off_into.ranked_range(node)]
    }

    /// [`WalkGrid::off_link`]. copy-of: `WalkGrid::off_link` (the copy guard: match-server `hot_paths.rs`).
    #[inline]
    fn hot_off_link(&self, grid: &WalkGrid, from: NodeId, to: NodeId) -> Option<OffLink> {
        self.hot_off_out(grid, from).iter().find(|l| l.to == to).copied()
    }
}

impl HotIndex {
    /// [`WalkGrid::links`] by these lookups: the same links in the same order, the floor's column and row read from `ik`
    /// (as [`WalkGrid::position`] reads them) and its off-mesh links by rank. `grid` must be this index's
    /// ([`Self::hot_fits`]). copy-of: `WalkGrid::links` (the copy guard: match-server `hot_paths.rs`).
    #[inline]
    pub fn hot_links<'g>(&'g self, grid: &'g WalkGrid, node: NodeId) -> impl Iterator<Item = (NodeId, LinkKind)> + 'g {
        let a = node as usize;
        let (i, k) = match grid.ik.get(a) {
            Some(&[i, k]) => (i32::from(i), i32::from(k)),
            None => grid.cell_xz(grid.cell_of[a] as usize),
        };
        (0..8)
            .filter_map(move |d| grid.link_of(a, d, i, k))
            .chain(self.hot_off_out(grid, node).iter().map(|l| (l.to, l.kind)))
    }
}

impl WalkGrid {
    /// [`Self::links_back`] by `hot`'s lookups, the floor's column and row read from `ik` (as [`Self::position`] reads them)
    /// instead of worked out from its cell. copy-of: `WalkGrid::links_back` (the copy guard: match-server `hot_paths.rs`).
    #[inline]
    fn links_back_hot<'a>(&'a self, hot: &'a HotIndex, node: NodeId) -> impl Iterator<Item = (NodeId, LinkKind, u16)> + 'a {
        let a = node as usize;
        let cell = self.cell_of[a] as usize;
        let (i, k) = match self.ik.get(a) {
            Some(&[i, k]) => (i32::from(i), i32::from(k)),
            None => self.cell_xz(cell),
        };
        let index = node - self.start[cell];
        debug_assert!(index < u32::from(WAY_OFF), "a cell of 2047 floors or more");
        (0..8)
            .filter_map(move |d| {
                let (v, kind) = self.link_of(a, d, i, k)?;
                let reach = (self.how[a] >> (4 * d + 2)) & 3;
                Some((v, kind, (index | (d as u32) << 11 | reach << 14) as u16))
            })
            .chain(hot.hot_off_out(self, node).iter().map(move |l| {
                // Its place among the links onto its landing.
                let slot = hot
                    .hot_off_into(self, l.to)
                    .iter()
                    .position(|&j| self.off[j as usize].from == node)
                    .unwrap_or(0) as u16;
                (l.to, l.kind, WAY_OFF | slot << 11)
            }))
    }

    /// [`Self::link_cost_reaching`] by `hot`'s lookups: the same expressions in the same order. copy-of:
    /// `WalkGrid::link_cost_reaching` (the copy guard: match-server `hot_paths.rs`).
    pub fn link_cost_hot(&self, hot: &HotIndex, from: NodeId, to: NodeId, kind: LinkKind, reach: Reach) -> f32 {
        if !self.plans(from, to) {
            return f32::INFINITY;
        }
        let down = matches!(kind, LinkKind::Drop | LinkKind::GapDrop);
        if down && reach.fall != FallRoom::Any {
            let height = self.height[from as usize] - self.height[to as usize];
            let start = match (kind, hot.hot_off_link(self, from, to).map(|l| l.press)) {
                (LinkKind::GapDrop, Some(gap::Takeoff::Press(_) | gap::Takeoff::Slow { .. })) => FallStart::Short,
                (LinkKind::GapDrop, Some(gap::Takeoff::Sprint(_))) if reach.sprints() => FallStart::Sprint,
                (LinkKind::GapDrop, Some(gap::Takeoff::Sprint(_))) => FallStart::Short,
                _ => self.drop_landings(from, to).map_or(FallStart::WalkOff, FallStart::Landed),
            };
            if let Some((pain, pool, start)) = reach.lethal_fall(height, start) {
                note_fall_closed(FallClosed { from, to, height, start, pain, pool });
                return f32::INFINITY;
            }
        }
        let lip = if !down && self.is_lip(to) {
            LIP_PENALTY
        } else {
            0.0
        };
        let hurt = if down {
            held_floors::fall_cost_m(self.height[from as usize] - self.height[to as usize])
        } else {
            0.0
        };
        let fall = if down {
            hurt
        } else if self.near_fall(to) {
            FALL_EDGE_PENALTY
        } else if self.near_lip(to) {
            LIP_PENALTY
        } else {
            0.0
        };
        let (p, q) = (self.position(from), self.position(to));
        if kind.is_off_mesh() {
            let press = match hot.hot_off_link(self, from, to) {
                None => None,
                Some(l) => match (reach.sprint, l.press, l.walk) {
                    (SprintReach::Cannot { .. }, gap::Takeoff::Climb, Some((lead, share))) if l.aim == Aim::STRAIGHT => {
                        Some((gap::Takeoff::Press(lead), share))
                    }
                    (SprintReach::Cannot { .. }, gap::Takeoff::Climb, _) => return f32::INFINITY,
                    (SprintReach::Cannot { .. }, gap::Takeoff::Sprint(_) | gap::Takeoff::SprintHeld(_), Some((lead, share))) => {
                        Some((gap::Takeoff::Press(lead), share))
                    }
                    (SprintReach::Cannot { .. }, gap::Takeoff::Sprint(_) | gap::Takeoff::SprintHeld(_), None) => return f32::INFINITY,
                    _ => Some((l.press, l.share)),
                },
            };
            let cost = gap_cost(kind, (q - p).length(), p.distance_xz(q), p.y - q.y);
            if let Some((press, share)) = press.filter(|(_, share)| share.flown().is_some()) {
                return cost + share.failed_tries() * (cost + press.run_up_m()) + lip + fall;
            }
            let takeoff = press.map_or(0.0, |(press, _)| press.penalty());
            return cost + takeoff + lip + fall;
        }
        let descent = if kind == LinkKind::Drop {
            DROP_DESCENT_PENALTY * (self.height[from as usize] - self.height[to as usize]).max(0.0)
        } else {
            0.0
        };
        let sprint = if kind == LinkKind::Jump && q.y - p.y > self.body.max_jump { SPRINT_JUMP_PENALTY } else { 0.0 };
        let riser = match (kind, hot.hot_riser(self, from, to)) {
            (LinkKind::Walk, Some(r)) => r.share().failed_tries() * ((q - p).length() + r.run_up_m()),
            _ => 0.0,
        };
        let marked = if kind == LinkKind::Walk && hot.hot_walk_marked(self, from, to) {
            gap::Share::landed(0).failed_tries() * (q - p).length()
        } else {
            0.0
        };
        if marked > riser {
            MARKED_WALK_PRICED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        (q - p).length() + kind.penalty() + lip + fall + descent + sprint + riser.max(marked)
    }
}

/// What a jump or a drop to a landing that failed once in the match costs a live route more, m ([`LinkBias`]).
const FAILED_ONCE_M: f32 = 20.0;

/// What a walk no body makes ([`WalkGrid::walk_marked`]) costs a live route more, m ([`LinkBias`]). A landing that failed once may hold
/// the next time; at this step the client's own body was tried and did not get up. So it is dearer than a failed jump of the dearest
/// kind: [`FAILED_ONCE_M`], the 12 m of a sprint jump and that jump's own few metres. The step stays open to a body whose way round is
/// longer still.
const NO_BODY_WALKS_M: f32 = 40.0;

/// Runtime-only additive link-cost penalties (equivalent walk metres) for [`SlicedSearch::step_hot`]:
/// keeps live bot routing on clean flat walk detours instead of jumps, crouched corridors, steep step-ups,
/// walks no body makes or once-failed landings when an easy detour exists. Outside the grid key (`mapdata-srchash`; no
/// `Default` impl).
#[derive(Clone, Copy, Debug)]
pub struct LinkBias<'a> {
    /// Landings of once-failed (`LinkState::Failing`) match dead-links: `(x, y, z)`.
    failing: &'a [(f32, f32, f32)],
}

impl<'a> LinkBias<'a> {
    /// Live routing bias with no once-failed landings.
    pub const fn link_bias_live() -> Self {
        Self { failing: &[] }
    }

    /// Live routing bias with once-failed landings (`(x, y, z)`) soft-penalised by [`FAILED_ONCE_M`].
    pub const fn link_bias_with_failing(failing: &'a [(f32, f32, f32)]) -> Self {
        Self { failing }
    }

    /// Additive cost in equivalent walk metres for taking `u -> v` of `kind`.
    #[inline]
    pub fn link_bias_extra(&self, grid: &WalkGrid, hot: &HotIndex, u: NodeId, v: NodeId, kind: LinkKind) -> f32 {
        let mut extra = 0.0f32;
        let low = !grid.can_stand(v);
        if low {
            extra += 2.5 * (grid.position(v) - grid.position(u)).length();
        }
        let dy_up = grid.height[v as usize] - grid.height[u as usize];
        let mut non_flat = low;
        match kind {
            LinkKind::Walk => {
                // Ordinary walkable stair steps (`dy_up = 0.40..0.55 m`) are the easy walk detour
                // bots should take instead of jumping ledges; only actual sprint/lift risers carry
                // a small bias so multi-step staircases never become pricier than a single ledge jump.
                if hot.hot_riser(grid, u, v).is_some() {
                    extra += 1.5;
                    non_flat = true;
                }
                // Its own price is a few metres on a short step: less than the jump's extra a crack beside it pays, which the
                // body walks over.
                if hot.hot_walk_marked(grid, u, v) {
                    extra += NO_BODY_WALKS_M;
                }
            }
            LinkKind::Jump => {
                extra += if dy_up > grid.body.max_jump { 12.0 } else { 6.0 };
                non_flat = true;
            }
            LinkKind::GapJump => {
                let sprint_like = hot.hot_off_link(grid, u, v).is_some_and(|l| {
                    matches!(
                        l.press,
                        gap::Takeoff::Sprint(_) | gap::Takeoff::SprintHeld(_) | gap::Takeoff::Climb
                    )
                });
                extra += if dy_up > grid.body.max_jump || sprint_like { 12.0 } else { 6.0 };
                non_flat = true;
            }
            LinkKind::Drop => {
                if -dy_up >= 1.0 {
                    extra += 3.0;
                }
                non_flat = true;
            }
            LinkKind::GapDrop => {
                if -dy_up >= 1.0 {
                    extra += 5.0;
                }
                non_flat = true;
            }
        }
        if non_flat && !self.failing.is_empty() {
            let q = grid.position(v);
            let r2 = 1.5 * 1.5;
            if self.failing.iter().any(|&(fx, fy, fz)| {
                let dx = q.x - fx;
                let dz = q.z - fz;
                dx * dx + dz * dz <= r2 && (q.y - fy).abs() <= 0.5
            }) {
                extra += FAILED_ONCE_M;
            }
        }
        extra
    }
}

impl SlicedSearch {
    /// [`Self::step`] by `hot`'s lookups ([`WalkGrid::links_back_hot`], [`WalkGrid::link_cost_hot`]), its open list in
    /// `queue` ([`HotOpen`]): the same floors in the same order, the same costs, the same answer. `hot` must be `grid`'s
    /// ([`HotIndex::hot_fits`]); `queue` is this search's for its life (a fresh search's start entry is moved into it at its
    /// first step, and what it held before is dropped). copy-of: `SlicedSearch::step` (the copy guard: match-server
    /// `hot_paths.rs`), but for `shut` ([`crate::regions::ShutWalks`]) and `bias` ([`LinkBias`]): with both `None`, the same
    /// search, step for step.
    #[allow(clippy::too_many_arguments)]
    pub fn step_hot(
        &mut self,
        grid: &WalkGrid,
        hot: &HotIndex,
        queue: &mut HotOpen,
        allowed: impl Fn(NodeId) -> bool,
        weight: impl Fn(NodeId) -> f32,
        shut: Option<&crate::regions::ShutWalks>,
        bias: Option<&LinkBias<'_>>,
        iters: &mut usize,
    ) -> Option<Search> {
        assert!(hot.hot_fits(grid), "a hot index of another grid");
        let Self {
            scratch:
                Scratch {
                    mark,
                    cost,
                    back,
                    open,
                    ..
                },
            from,
            to,
            goal,
            seen,
            closed,
            expanded,
            budget,
            reach,
            best,
            best_h,
        } = self;
        let reach = *reach;
        let max_rise = reach.max_rise();
        let (from, to, goal, seen, closed) = (*from, *to, *goal, *seen, *closed);
        // A fresh search has its start entry in the scratch's list ([`WalkGrid::start_search_reaching`]); this step never
        // pushes there, so a list with an entry is a new search's.
        if !open.keys.is_empty() {
            queue.hot_clear();
            while let Some(entry) = open.pop() {
                queue.hot_push(entry);
            }
        }
        let open = queue;
        loop {
            if *iters == 0 {
                return None;
            }
            let Some(Entry(f, u)) = open.hot_pop() else {
                return Some(Search::NoWay);
            };
            if mark[u as usize] == closed {
                continue;
            }
            mark[u as usize] = closed;
            if u == to {
                let (nodes, kinds) = way(grid, back, from, to);
                return Some(Search::Found(Path {
                    nodes,
                    kinds,
                    cost: cost[to as usize],
                }));
            }
            *expanded += 1;
            if *expanded > *budget {
                return Some(Search::TooFar);
            }
            *iters -= 1;
            let cu = cost[u as usize];
            if f - cu < *best_h {
                (*best, *best_h) = (u, f - cu);
            }
            for (v, kind, way_back) in grid.links_back_hot(hot, u) {
                let m = mark[v as usize];
                if m == closed || (v != to && !allowed(v)) {
                    continue;
                }
                if shut.is_some_and(|shut| shut.shut_walk_is(u, v)) {
                    continue;
                }
                if kind == LinkKind::Jump
                    && max_rise.is_some_and(|top| grid.height[v as usize] - grid.height[u as usize] > top)
                {
                    continue;
                }
                let mut c = cu + grid.link_cost_hot(hot, u, v, kind, reach) * weight(v);
                if !c.is_finite() {
                    continue;
                }
                if let Some(b) = bias {
                    c += b.link_bias_extra(grid, hot, u, v, kind);
                }
                if m != seen || c < cost[v as usize] {
                    mark[v as usize] = seen;
                    cost[v as usize] = c;
                    back[v as usize] = way_back;
                    open.hot_push(Entry(c + grid.position(v).distance_xz(goal), v));
                }
            }
        }
    }
}

/// A search's open list for [`SlicedSearch::step_hot`]: a radix heap of [`Open`]'s keys (the cost's `total_cmp` order in the
/// high half, the floor in the low), with a small binary heap beside it for a key below the last one taken out.
///
/// The keys are unique (a floor is pushed again only at a lower cost), so every correct priority queue pops the same
/// sequence, [`Open`]'s with it. A radix heap needs each key pushed at or above the last one popped (Ahuja, Mehlhorn,
/// Orlin and Tarjan 1990); A* keys can fall below it (the float sums' rounding, the floor's tie-break), so those go to the
/// side heap, which pops first: its keys are below the last popped, and so below every key in the buckets.
#[derive(Debug)]
pub struct HotOpen {
    /// The last key taken out of the buckets.
    last: u64,
    /// Bucket `b` holds the keys whose highest bit differing from `last` is bit `b - 1` (bucket 0: `last` itself).
    buckets: [Vec<u64>; 65],
    /// The keys pushed below `last`, a min-heap.
    side: std::collections::BinaryHeap<std::cmp::Reverse<u64>>,
}

impl HotOpen {
    /// Empty. (No `Default` impl: a trait impl's methods are reached by their names, and `default` is called in the grid
    /// builder's source, so an impl here would name every built grid anew, `mapdata-srchash`.)
    pub fn hot_open_empty() -> Self {
        Self { last: 0, buckets: std::array::from_fn(|_| Vec::new()), side: std::collections::BinaryHeap::new() }
    }

    #[inline]
    fn hot_bucket(&self, key: u64) -> usize {
        64 - (key ^ self.last).leading_zeros() as usize
    }

    /// Empty, the buckets' memory kept.
    pub fn hot_clear(&mut self) {
        self.last = 0;
        self.buckets.iter_mut().for_each(Vec::clear);
        self.side.clear();
    }

    #[inline]
    fn hot_push(&mut self, Entry(cost, node): Entry) {
        let key = u64::from(Open::order_bits(cost)) << 32 | u64::from(node);
        if key < self.last {
            self.side.push(std::cmp::Reverse(key));
        } else {
            let b = self.hot_bucket(key);
            self.buckets[b].push(key);
        }
    }

    #[inline]
    fn hot_pop(&mut self) -> Option<Entry> {
        if let Some(std::cmp::Reverse(key)) = self.side.pop() {
            // The side heap's keys are below `last`, and every bucket's at or above it: this pop is the least key.
            debug_assert!(key < self.last, "a side key {key:#x} at or above the last {:#x}", self.last);
            return Some(Open::entry_of(key));
        }
        if self.buckets[0].is_empty() {
            let b = (1..65).find(|&b| !self.buckets[b].is_empty())?;
            let mut keys = std::mem::take(&mut self.buckets[b]);
            self.last = *keys.iter().min().expect("a bucket with keys");
            for &key in &keys {
                let to = self.hot_bucket(key);
                self.buckets[to].push(key);
            }
            // Its memory back for the next keys of that bucket.
            keys.clear();
            self.buckets[b] = keys;
        }
        self.buckets[0].pop().map(Open::entry_of)
    }

    /// Its invariants, for the tests (the unit tests after every push and pop, the real-map searches after every slice):
    /// every side key is below `last`, and so below every key in the buckets, which are at or above it; each bucket holds
    /// only the keys of its bit; bucket 0 holds `last` alone. The first broken one, if any.
    #[doc(hidden)]
    pub fn hot_open_check(&self) -> Result<(), String> {
        if let Some(&std::cmp::Reverse(top)) = self.side.iter().max()
            && top >= self.last
        {
            return Err(format!("a side key {top:#x} at or above the last {:#x}", self.last));
        }
        let least = self.buckets.iter().flatten().min().copied();
        if let (Some(least), Some(&std::cmp::Reverse(top))) = (least, self.side.iter().max())
            && top >= least
        {
            return Err(format!("a side key {top:#x} at or above the bucket minimum {least:#x}"));
        }
        for (b, keys) in self.buckets.iter().enumerate() {
            if let Some(&key) = keys.iter().find(|&&key| key < self.last || self.hot_bucket(key) != b) {
                return Err(format!("key {key:#x} in bucket {b}, last {:#x}", self.last));
            }
        }
        if self.buckets[0].len() > 1 {
            return Err(format!("{} keys equal to the last", self.buckets[0].len()));
        }
        Ok(())
    }

    /// The bytes it holds.
    pub fn hot_open_bytes(&self) -> usize {
        self.buckets.iter().map(|b| b.capacity() * 8).sum::<usize>() + self.side.capacity() * 8
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::tests::{ledge_yard, two_rooms};

    /// The reaches the bots search with.
    fn reaches() -> Vec<Reach> {
        let mut all = vec![Reach::FULL, Reach::no_sprint(Some(STANDING_JUMP_M)), Reach::no_sprint(None)];
        let jumps = JumpEnds { short: JumpEnd { rise: 0.4, descent: 3.0 }, sprint: JumpEnd { rise: 0.6, descent: 4.0 } };
        for r in all.clone() {
            for (pain, second) in [(0.05, SecondLanding::Adds), (0.5, SecondLanding::Adds), (5.0, SecondLanding::Adds)] {
                all.push(Reach { fall: FallRoom::Survives(FallBody { pain, fall_scale: 1.0, jumps, second }), ..r });
            }
        }
        all
    }

    /// Every link of a grid (grid links and off-mesh ones), priced by both, for every reach: equal to the bit.
    fn same_prices(grid: &WalkGrid) -> usize {
        let hot = HotIndex::for_grid(grid);
        let mut links = 0;
        for u in 0..grid.len() as NodeId {
            let plain: Vec<_> = grid.links_back(u).collect();
            let fast: Vec<_> = grid.links_back_hot(&hot, u).collect();
            assert_eq!(plain, fast, "links back of {u}");
            assert_eq!(grid.links(u).collect::<Vec<_>>(), hot.hot_links(grid, u).collect::<Vec<_>>(), "links of {u}");
            assert_eq!(grid.off_out(u), hot.hot_off_out(grid, u), "off out of {u}");
            assert_eq!(grid.off_into(u), hot.hot_off_into(grid, u), "off into of {u}");
            for (v, kind, _) in plain {
                assert_eq!(grid.riser(u, v), hot.hot_riser(grid, u, v));
                assert_eq!(grid.walk_marked(u, v), hot.hot_walk_marked(grid, u, v));
                assert_eq!(grid.off_link(u, v), hot.hot_off_link(grid, u, v));
                for reach in reaches() {
                    let (a, b) = (grid.link_cost_reaching(u, v, kind, reach), grid.link_cost_hot(&hot, u, v, kind, reach));
                    assert_eq!(a.to_bits(), b.to_bits(), "{u} -> {v} {kind:?} {reach:?}");
                }
                links += 1;
            }
        }
        links
    }

    #[test]
    fn the_hot_copy_prices_every_link_as_the_original() {
        assert!(same_prices(&two_rooms()) > 1000);
        for (rise, ramp) in [(1.0, None), (0.9, None), (1.0, Some(7.0)), (2.5, None)] {
            assert!(same_prices(&ledge_yard(rise, ramp)) > 100);
        }
    }

    /// A ranked set gives each member's range and nothing for the others, at word edges too.
    #[test]
    fn a_ranked_set_gives_each_floor_its_range() {
        let mut rng = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };
        for floors in [0usize, 1, 63, 64, 65, 1000, 4097] {
            let mut rows = Vec::new();
            let want: Vec<_> = (0..floors).map(|floor| {
                let first = rows.len();
                let len = if next() % 3 == 0 { (next() % 5 + 1) as usize } else { 0 };
                rows.extend(std::iter::repeat_n(floor as NodeId, len));
                (first, len)
            }).collect();
            let ranked = Ranked::from_sorted_rows(floors, &rows, |&node| node);
            for (n, &(first, len)) in want.iter().enumerate() {
                let got = ranked.ranked_range(n as NodeId);
                assert_eq!((got.start, got.len()), if len > 0 { (first, len) } else { (0, 0) }, "floor {n} of {floors}");
                assert_eq!(ranked.ranked_has(n as NodeId), len > 0);
            }
            assert_eq!(ranked.ranked_range(floors as NodeId), 0..0);
        }
    }

    /// The hot step and the plain one, slice for slice: the same answers, the same floors expanded, the same partial way,
    /// from random starts and goals, with a floor test and a weight.
    #[test]
    fn the_hot_step_searches_as_the_plain_one() {
        for grid in [two_rooms(), ledge_yard(1.0, Some(7.0)), ledge_yard(0.9, None)] {
            let hot = HotIndex::for_grid(&grid);
            let n = grid.len() as u64;
            let mut rng = 0x2545_f491_4f6c_dd1du64;
            let mut next = || {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                rng
            };
            for round in 0..200 {
                let (a, b) = ((next() % n) as NodeId, (next() % n) as NodeId);
                let shut = (next() % 7) as NodeId;
                let allowed = |v: NodeId| v % 7 != shut || round % 2 == 0;
                let weight = |v: NodeId| 1.0 + (v % 3) as f32 * 0.25;
                let reach = reaches()[round % reaches().len()];
                let (Ok(mut plain), Ok(mut fast)) =
                    (grid.start_search_reaching(a, b, 5000, reach), grid.start_search_reaching(a, b, 5000, reach))
                else {
                    continue;
                };
                let slice = 1 + (next() % 40) as usize;
                let mut queue = HotOpen::hot_open_empty();
                loop {
                    let (mut i1, mut i2) = (slice, slice);
                    let (r1, r2) = if round % 3 == 0 {
                        (plain.step(&grid, allowed, |_| 1.0, &mut i1), fast.step_hot(&grid, &hot, &mut queue, allowed, |_| 1.0, None, None, &mut i2))
                    } else {
                        (plain.step(&grid, allowed, weight, &mut i1), fast.step_hot(&grid, &hot, &mut queue, allowed, weight, None, None, &mut i2))
                    };
                    assert_eq!(r1, r2, "round {round}: {a} -> {b}");
                    queue.hot_open_check().unwrap();
                    assert_eq!((i1, plain.expanded()), (i2, fast.expanded()));
                    assert_eq!(plain.partial(&grid), fast.partial(&grid));
                    if r1.is_some() {
                        break;
                    }
                }
            }
        }
    }

    /// The regions' route search by the hot step and by the plain one, slice for slice, through its stages (corridor,
    /// widened, whole): the same answers, stages, floors expanded and partial ways.
    #[test]
    fn the_hot_route_search_is_the_plain_one() {
        use crate::regions::Regions;
        for grid in [two_rooms(), ledge_yard(1.0, Some(7.0)), ledge_yard(2.5, None)] {
            let regions = Regions::build(&grid, None);
            let hot = HotIndex::for_grid(&grid);
            let n = grid.len() as u64;
            let mut rng = 0x1234_5678_9abc_def1u64;
            let mut next = || {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                rng
            };
            let mut ended = 0;
            for round in 0..300 {
                let (a, b) = ((next() % n) as NodeId, (next() % n) as NodeId);
                let shut = (next() % 5) as u32;
                let allowed = |v: NodeId| v % 5 != shut || round % 2 == 0;
                let region_ok = |r: u32| r % 5 != shut || round % 4 < 2;
                let reach = reaches()[round % reaches().len()];
                let start = || regions.start_route_search_reaching(&grid, a, b, allowed, region_ok, 4000, reach);
                let (Ok(mut plain), Ok(mut fast)) = (start(), start()) else {
                    continue;
                };
                let slice = 1 + (next() % 50) as usize;
                let mut queue = HotOpen::hot_open_empty();
                loop {
                    let (mut i1, mut i2) = (slice, slice);
                    let r1 = plain.step(&regions, &grid, allowed, region_ok, |_| 1.0, &mut i1);
                    let r2 = fast.step_hot(&regions, &grid, &hot, &mut queue, allowed, region_ok, |_| 1.0, None, None, &mut i2);
                    assert_eq!(r1, r2, "round {round}: {a} -> {b}");
                    queue.hot_open_check().unwrap();
                    assert_eq!((i1, plain.expanded()), (i2, fast.expanded()));
                    assert_eq!(plain.partial(&grid), fast.partial(&grid));
                    if r1.is_some() {
                        ended += 1;
                        break;
                    }
                }
            }
            assert!(ended > 50);
        }
    }

    /// The radix open list pops what the 4-ary one pops, entry for entry, on random push and pop streams whose keys fall
    /// below the last popped too, with equal costs (the floor breaking the tie) and the special floats.
    #[test]
    fn the_radix_open_list_pops_as_the_heap() {
        let mut rng = 0x0123_4567_89ab_cdefu64;
        let mut next = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };
        let specials = [0.0f32, -0.0, f32::MIN_POSITIVE, 1e-40, f32::INFINITY, 1.0, 1.0 + f32::EPSILON];
        for round in 0..300u32 {
            let (mut heap, mut radix) = (Open::default(), HotOpen::hot_open_empty());
            let mut base = (next() % 1000) as f32;
            let mut used = std::collections::HashSet::new();
            for _ in 0..2000 {
                if next() % 3 != 0 {
                    // Mostly rising costs, now and then below the last popped (the A* keys' rounding).
                    let cost = match next() % 10 {
                        0 => specials[(next() % specials.len() as u64) as usize],
                        1 => base - (next() % 5) as f32 * 0.25,
                        _ => base + (next() % 400) as f32 * 0.0625,
                    };
                    let node = (next() % 64) as u32 + round;
                    if used.insert((cost.to_bits(), node)) {
                        heap.push(Entry(cost, node));
                        radix.hot_push(Entry(cost, node));
                    }
                    radix.hot_open_check().unwrap();
                } else {
                    let least = radix.buckets.iter().flatten().min().copied();
                    let side = radix.side.peek().map(|r| r.0);
                    let (a, b) = (heap.pop(), radix.hot_pop());
                    // A key the side heap gave is below every bucket's.
                    if let (Some(s), Some(least)) = (side, least) {
                        assert!(s < least, "side {s:#x} bucket minimum {least:#x}");
                    }
                    assert_eq!(a.map(|e| (e.0.to_bits(), e.1)), b.map(|e| (e.0.to_bits(), e.1)));
                    if let Some(Entry(c, _)) = a {
                        base = base.max(c);
                    }
                }
            }
            while let Some(a) = heap.pop() {
                let b = radix.hot_pop().unwrap();
                assert_eq!((a.0.to_bits(), a.1), (b.0.to_bits(), b.1));
            }
            assert!(radix.hot_pop().is_none());
        }
    }

    fn quad(x0: f32, z0: f32, x1: f32, z1: f32, y: f32) -> [crate::Triangle; 2] {
        let a = Vec3::new(x0, y, z0);
        let b = Vec3::new(x1, y, z0);
        let c = Vec3::new(x1, y, z1);
        let d = Vec3::new(x0, y, z1);
        [
            crate::Triangle { v: [a, c, b], walker: crate::WalkerBehaviour::BySlope },
            crate::Triangle { v: [a, d, c], walker: crate::WalkerBehaviour::BySlope },
        ]
    }

    fn run_hot_search(grid: &WalkGrid, from: NodeId, to: NodeId, bias: Option<&LinkBias<'_>>) -> Option<Path> {
        let hot = HotIndex::for_grid(grid);
        let mut search = grid.start_search_reaching(from, to, usize::MAX, Reach::FULL).ok()?;
        let mut queue = HotOpen::hot_open_empty();
        let mut iters = usize::MAX;
        match search.step_hot(grid, &hot, &mut queue, |_| true, |_| 1.0, None, bias, &mut iters)? {
            Search::Found(path) => Some(path),
            _ => None,
        }
    }

    /// `LinkBias` prefers a clean flat walk detour over crouched corridors, ledge jumps, sprint gap jumps,
    /// steep +0.5 m walk step-ups, and once-failed (`failing_landings`) jumps — while still taking the
    /// jump or crouch when no flat walk detour exists.
    #[test]
    fn link_bias_prefers_flat_detour_over_crouch_jump_steep_step_and_failing_landing() {
        let live = LinkBias::link_bias_live();

        // 1. Crouched corridor vs flat standing walk detour (<= 8 m longer):
        // Direct path along z = 1..3 has a 1.35 m low ceiling (crouch-only) across x = 4..8 (4 m -> +10 m bias);
        // standing detour loops via z = 4..6 (~4 m extra walk).
        let mut tris = Vec::new();
        tris.extend(quad(0.0, 0.0, 12.0, 7.0, 0.0));
        tris.extend(quad(4.0, 0.0, 8.0, 3.5, 1.35)); // low roof over z = 0..3.5 (crouch-only)
        let grid = WalkGrid::build(&tris, [0.0, 0.0, 12.0, 7.0], 0.25, Body::client());
        let from = grid.locate(Vec3::new(1.5, 0.0, 1.5), 0.5).unwrap();
        let to = grid.locate(Vec3::new(10.5, 0.0, 1.5), 0.5).unwrap();
        let plain = run_hot_search(&grid, from, to, None).unwrap();
        let biased = run_hot_search(&grid, from, to, Some(&live)).unwrap();
        assert!(plain.nodes.iter().any(|&n| !grid.can_stand(n)), "unbiased path takes direct crouch corridor");
        assert!(biased.nodes.iter().all(|&n| grid.can_stand(n)), "LinkBias must take standing detour around crouch corridor");

        // When NO standing detour exists (roof covers entire width), LinkBias still finds the crouch route.
        let mut crouch_only = Vec::new();
        crouch_only.extend(quad(0.0, 0.0, 12.0, 3.0, 0.0));
        crouch_only.extend(quad(4.0, 0.0, 8.0, 3.0, 1.35));
        let grid_crouch = WalkGrid::build(&crouch_only, [0.0, 0.0, 12.0, 3.0], 0.25, Body::client());
        let cf = grid_crouch.locate(Vec3::new(1.5, 0.0, 1.5), 0.5).unwrap();
        let ct = grid_crouch.locate(Vec3::new(10.5, 0.0, 1.5), 0.5).unwrap();
        let crouch_path = run_hot_search(&grid_crouch, cf, ct, Some(&live)).expect("must still traverse crouch when no detour exists");
        assert!(crouch_path.nodes.iter().any(|&n| !grid_crouch.can_stand(n)));

        // 2. Ledge jump vs short flat ramp detour (`ledge_yard` with ramp 2.5 m to the side):
        let grid_ledge = ledge_yard(0.9, Some(3.5));
        let lf = grid_ledge.locate(Vec3::new(8.5, 0.0, 1.0), 0.5).unwrap();
        let lt = grid_ledge.locate(Vec3::new(11.5, 0.9, 1.0), 0.5).unwrap();
        let biased_ledge = run_hot_search(&grid_ledge, lf, lt, Some(&live)).unwrap();
        assert!(
            !biased_ledge.kinds.iter().any(|&k| matches!(k, LinkKind::Jump | LinkKind::GapJump)),
            "LinkBias must take nearby ramp detour instead of ledge jump: {:?}",
            biased_ledge.kinds
        );
        // Without any ramp, LinkBias still takes the ledge jump.
        let grid_no_ramp = ledge_yard(0.9, None);
        let nf = grid_no_ramp.locate(Vec3::new(8.5, 0.0, 1.0), 0.5).unwrap();
        let nt = grid_no_ramp.locate(Vec3::new(11.5, 0.9, 1.0), 0.5).unwrap();
        let forced_jump = run_hot_search(&grid_no_ramp, nf, nt, Some(&live)).expect("must take jump when no detour exists");
        // A plain jump or the flown press the press rest and centre rules choose (S10c step 4).
        assert!(forced_jump.kinds.iter().any(|&k| matches!(k, LinkKind::Jump | LinkKind::GapJump)), "{:?}", forced_jump.kinds);

        // 3. Normal multi-step staircase (`Walk` steps with dy ~ 0.40 m) vs 1.15 m high-rise ledge jump:
        //    Ordinary stair steps pay 0 extra while a > max_jump ledge jump pays +12 m, so LinkBias
        //    takes the stairs instead of hopping up the 1.15 m ledge.
        let mut stair_tris = Vec::new();
        stair_tris.extend(quad(0.0, 0.0, 6.0, 8.0, 0.0));
        stair_tris.extend(quad(6.0, 0.0, 12.0, 4.0, 1.15)); // 1.15 m ledge on z=0..4
        stair_tris.extend(quad(6.0, 4.0, 7.5, 8.0, 0.40));  // stair step 1 (+0.40 m)
        stair_tris.extend(quad(7.5, 4.0, 9.0, 8.0, 0.80));  // stair step 2 (+0.40 m)
        stair_tris.extend(quad(9.0, 4.0, 12.0, 8.0, 1.15)); // top landing (+0.35 m)
        let grid_step = WalkGrid::build(&stair_tris, [0.0, 0.0, 12.0, 8.0], 0.25, Body::client());
        let sf = grid_step.locate(Vec3::new(4.5, 0.0, 1.5), 0.5).unwrap();
        let st = grid_step.locate(Vec3::new(10.5, 1.15, 1.5), 0.5).unwrap();
        let step_biased = run_hot_search(&grid_step, sf, st, Some(&live)).unwrap();
        assert!(
            !step_biased.kinds.contains(&LinkKind::Jump) && !step_biased.kinds.contains(&LinkKind::GapJump),
            "LinkBias must take nearby staircase instead of > max_jump ledge jump: {:?}",
            step_biased.kinds
        );

        // 4. GapJump (+6/+12 m) and 1-failure failing_landings (+20 m) penalty verification:
        // Two platforms separated by a 1.5 m gap (x = 8.0..9.5) with a flat bridge at z = 9.0..13.0.
        let mut gap_tris = Vec::new();
        gap_tris.extend(quad(0.0, 0.0, 8.0, 13.0, 0.0));
        gap_tris.extend(quad(9.5, 0.0, 17.5, 13.0, 0.0));
        gap_tris.extend(quad(8.0, 9.0, 9.5, 13.0, 0.0));
        let grid_gap = WalkGrid::build(&gap_tris, [0.0, 0.0, 17.5, 13.0], 0.25, Body::client());
        let hot_gap = HotIndex::for_grid(&grid_gap);
        let (ga, gb) = grid_gap
            .floors_in([5.0, 1.0, 8.0, 3.0])
            .flat_map(|u| grid_gap.links(u).map(move |(v, k)| (u, v, k)))
            .find(|&(_, _, k)| k == LinkKind::GapJump)
            .map(|(u, v, _)| (u, v))
            .expect("a GapJump across the 1.5 m gap");
        let base_extra = live.link_bias_extra(&grid_gap, &hot_gap, ga, gb, LinkKind::GapJump);
        assert!(base_extra == 6.0 || base_extra == 12.0, "expected 6.0 or 12.0 GapJump bias, got {base_extra}");
        let landing = grid_gap.position(gb);
        let failing = [(landing.x, landing.y, landing.z)];
        let fail_bias = LinkBias::link_bias_with_failing(&failing);
        let fail_extra = fail_bias.link_bias_extra(&grid_gap, &hot_gap, ga, gb, LinkKind::GapJump);
        assert!((fail_extra - (base_extra + 20.0)).abs() < 1e-4, "expected +20.0 failing penalty: {fail_extra} vs {base_extra}");

        // With gap landings along z = 0..9 marked as failing (+20 m), route detours over the flat bridge at z = 9..13.
        let gf = grid_gap.locate(Vec3::new(6.0, 0.0, 2.0), 0.5).unwrap();
        let gt = grid_gap.locate(Vec3::new(11.5, 0.0, 2.0), 0.5).unwrap();
        let fail_strip: Vec<(f32, f32, f32)> = (0..10).map(|i| (9.75, 0.0, i as f32)).collect();
        let strip_bias = LinkBias::link_bias_with_failing(&fail_strip);
        let detour_path = run_hot_search(&grid_gap, gf, gt, Some(&strip_bias)).unwrap();
        assert!(
            !detour_path.kinds.contains(&LinkKind::GapJump),
            "failing_landings +20 m penalty must detour over flat bridge instead of jumping: {:?}",
            detour_path.kinds
        );

        // Also verify sprint-takeoff GapJump (+12 m) beats a <= 8 m flat walk detour across a 2.5 m gap.
        let mut sprint_gap_tris = Vec::new();
        sprint_gap_tris.extend(quad(0.0, 0.0, 8.0, 8.0, 0.0));
        sprint_gap_tris.extend(quad(10.5, 0.0, 18.5, 8.0, 0.0));
        sprint_gap_tris.extend(quad(8.0, 5.0, 10.5, 8.0, 0.0)); // flat bridge ~6 m round-trip from z = 2.0
        let grid_sg = WalkGrid::build(&sprint_gap_tris, [0.0, 0.0, 18.5, 8.0], 0.25, Body::client());
        let hot_sg = HotIndex::for_grid(&grid_sg);
        if let Some((sa, sb)) = grid_sg
            .floors_in([5.0, 1.0, 8.0, 3.0])
            .flat_map(|u| grid_sg.links(u).map(move |(v, k)| (u, v, k)))
            .find(|&(u, v, k)| {
                k == LinkKind::GapJump
                    && hot_sg.hot_off_link(&grid_sg, u, v).is_some_and(|l| {
                        matches!(l.press, gap::Takeoff::Sprint(_) | gap::Takeoff::SprintHeld(_) | gap::Takeoff::Climb)
                    })
            })
            .map(|(u, v, _)| (u, v))
        {
            assert!((live.link_bias_extra(&grid_sg, &hot_sg, sa, sb, LinkKind::GapJump) - 12.0).abs() < 1e-4);
        }
        let sg_from = grid_sg.locate(Vec3::new(6.0, 0.0, 2.0), 0.5).unwrap();
        let sg_to = grid_sg.locate(Vec3::new(12.5, 0.0, 2.0), 0.5).unwrap();
        let sg_path = run_hot_search(&grid_sg, sg_from, sg_to, Some(&live)).unwrap();
        assert!(
            !sg_path.kinds.contains(&LinkKind::GapJump),
            "LinkBias must take <= 8 m bridge detour instead of sprint GapJump: {:?}",
            sg_path.kinds
        );
    }

    /// A step no body walks ([`WalkGrid::walk_marked`]) is no short cut past a crack the body walks over: a live route crosses the crack
    /// beside it, even where a body has failed at every landing along it. With no crack to cross, the step is still the way.
    #[test]
    fn a_live_route_crosses_a_crack_before_it_takes_a_step_no_body_walks() {
        // Two level floors a 0.6 m crack apart, `depth` m along it; over its first metre lies a slab 0.3 m up.
        let marked_steps_on_the_way = |depth: f32, failing: &[(f32, f32, f32)]| {
            let mut tris = quad(0.0, 0.0, 5.0, depth, 0.0).to_vec();
            tris.extend(quad(5.6, 0.0, 10.6, depth, 0.0));
            tris.extend(quad(4.5, 0.0, 6.1, 1.0, 0.3));
            let mut grid = WalkGrid::build(&tris, [0.0, 0.0, 10.6, depth], 0.25, Body::client());
            let on_slab = |n: NodeId| grid.position(n).y > 0.2;
            let mut steps_up: Vec<(NodeId, NodeId)> = (0..grid.len() as NodeId)
                .flat_map(|u| grid.links(u).map(move |(v, kind)| (u, v, kind)))
                .filter(|&(u, v, kind)| kind == LinkKind::Walk && !on_slab(u) && on_slab(v))
                .map(|(u, v, _)| (u, v))
                .collect();
            steps_up.sort_unstable();
            grid.walk_marked = steps_up;
            let at = |x: f32| grid.locate(Vec3::new(x, 0.0, 0.5), 0.5).unwrap();
            let bias = LinkBias::link_bias_with_failing(failing);
            let way = run_hot_search(&grid, at(3.5), at(7.5), Some(&bias)).expect("a way across");
            way.nodes.windows(2).filter(|w| grid.walk_marked(w[0], w[1])).count()
        };
        assert_eq!(marked_steps_on_the_way(8.0, &[]), 0, "the crack is open beside the slab");
        let all_along: Vec<(f32, f32, f32)> = (0..=8).map(|z| (5.9, 0.0, z as f32)).collect();
        assert_eq!(marked_steps_on_the_way(8.0, &all_along), 0, "every landing beyond the crack failed once");
        assert_eq!(marked_steps_on_the_way(1.0, &[]), 1, "the slab covers the whole crack");
    }
}
