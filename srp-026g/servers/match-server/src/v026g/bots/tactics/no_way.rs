//! What says there is no way before a search is run: the regions and the parts a start reaches, the floors past the zones on all
//! match, and the kept answers about both.

use std::sync::Arc;

use mapdata::NodeId;
use mapdata::WalkGrid;

use super::super::hazards::Activity;
use super::super::route_filter::RouteFilter;
use super::{Access, BandEnd, BandLegs, Tactics};

/// The past-fixed-zones regions and the zones they were made for
/// ([`Tactics::past_fixed_zones`]).
pub(super) type PastFixed = (Vec<bool>, Arc<Vec<u64>>);

/// [bot traps] [`Tactics::regions_reached`]'s sets kept.
const REACHED_KEPT: usize = 32;

/// [goal check] [`Tactics::search_rules_out`]'s sets kept: a bot asks about many goals from one floor at one clock (a play's
/// spots, one think), and a match has 16 bots.
const OPEN_FROM_KEPT: usize = 64;

/// [goal check] The key of [`Tactics::dry_parts`]: side, objective.
pub(super) type DryPartsKey = (Option<i32>, bool);

/// [goal check] [`Tactics::dry_parts`]' labels: per region its part, none for a region no part holds.
pub(super) type DryParts = Arc<Vec<Option<u32>>>;

/// [commander cost] [`Tactics::dry_reach`]'s sets: by start region, side and objective, made for the zones' marks (their
/// address) and for which zones switch, in the zones' order. Others are dropped when either differs.
#[derive(Default)]
pub(super) struct DryReach {
    marks: usize,
    switches: Vec<bool>,
    sets: std::collections::HashMap<(u32, Option<i32>, bool), Arc<Vec<u64>>>,
}

/// [commander cost] [`Tactics::dry_reach`]'s sets kept at most.
const DRY_REACH_KEPT: usize = 4_096;

/// [goal check] [`Tactics::refusal_kept`]'s answers kept at most (all clocks).
const REFUSALS_KEPT: usize = 4_096;

/// [goal check] The key of [`Tactics::refusal_kept`]: start floor, goal floor, bot, clock, side, objective.
pub(super) type RefusalKey = (NodeId, NodeId, usize, u32, Option<i32>, bool);

/// [goal check] The key of a set of [`Tactics::search_rules_out`]: start floor, clock, side, objective.
pub(super) type OpenFromKey = (NodeId, u32, Option<i32>, bool);

/// [goal check] Which of the checks a plain route search makes before a floor is searched refuses its goal
/// ([`Tactics::search_rules_out`], `mapdata::regions::Regions::start_route_search_reaching`): it ends "the regions rule it out"
/// (`path::SearchEnd::Regions`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RuledOut {
    /// The two floors lie in different pieces of the grid's links.
    Pieces,
    /// No floor the search lets through links into the goal: a goal inside a zone, or its floors in round it.
    Entry,
    /// No chain of regions the search lets through joins the start's region to the goal's: an island, an allowed goal floor
    /// that refused regions enclose (inside a zone's ring).
    Corridor,
}

impl RuledOut {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Pieces => "pieces",
            Self::Entry => "entry",
            Self::Corridor => "corridor",
        }
    }
}

/// [bot traps] [`Tactics::reach`]'s sets kept (a match's bots stand in a few strongly joined parts of the regions a side).
const REACHES_KEPT: usize = 64;

/// [bot traps] How a goal is reached from a start for a side ([`ReachFrom::way`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WayTo {
    /// No chain of planned links from the start to the goal off the other sides' spawn areas, with every zone off: no route
    /// search and no crossing ever finds one (both keep to planned links and the spawn rule; time, filters and the body's reach
    /// only shut more).
    Never,
    /// A way only across floors zones on all match mark ([`Hazards::fixed_at`]): a crossing's.
    CrossingOnly,
    /// A way with the zones that switch counted off and those on all match shut.
    Plain,
}

/// [bot traps] The regions a start's region reaches for a side and objective, a bit a region ([`Tactics::reach`]): `open`
/// entering only regions off the other sides' spawn areas (`Tactics::spawn_ok` on the region's middle: a region's floors share
/// their label, the spawn areas and the zones), `dry` those that no zone on all match marks too; and the regions that reach
/// `root` back by each rule, so that a start of the same strongly joined part (by both rules) reads the same sets.
struct ReachSets {
    side: Option<i32>,
    objective: bool,
    root: u32,
    open: Vec<u64>,
    open_back: Vec<u64>,
    dry: Vec<u64>,
    dry_back: Vec<u64>,
}

impl ReachSets {
    /// Whether a start in region `r` reads these sets: the root's own, or one that the root reaches and that reaches the root
    /// back by both rules (each set from `r` is then the root's).
    fn holds(&self, r: u32, side: Option<i32>, objective: bool) -> bool {
        self.side == side
            && self.objective == objective
            && (r == self.root
                || (region_bit(&self.open, r)
                    && region_bit(&self.open_back, r)
                    && region_bit(&self.dry, r)
                    && region_bit(&self.dry_back, r)))
    }
}

/// [bot traps] [`Tactics::reach`]'s kept sets and the zones on all match they were made for.
#[derive(Default)]
pub(super) struct ReachKept {
    fixed: Vec<bool>,
    sets: Vec<Arc<ReachSets>>,
}

/// Whether region `r`'s bit is set in `bits`.
fn region_bit(bits: &[u64], r: u32) -> bool {
    bits.get(r as usize / 64).is_some_and(|word| word >> (r % 64) & 1 == 1)
}

/// [bot traps] A start's reach for a side ([`Tactics::reach`]): asks of its goals.
pub(crate) struct ReachFrom<'a> {
    tactics: &'a Tactics,
    sets: Arc<ReachSets>,
    /// The start's grid pocket (`WalkGrid::pocket_of`).
    pocket: Option<mapdata::grid::PocketId>,
}

impl ReachFrom<'_> {
    /// How `goal` is reached from the start. A goal in a shut pocket the start is not in is entered by no planned link
    /// (`WalkGrid::plans`). Else, by the regions: the goal is in a set when its region is, or a floor of the set links into it by a
    /// planned link (a search lets the goal in whatever its own floor), and for `dry` also when the band's walk in starts from
    /// one (`Tactics::band_way_from`: a route may walk a goal's band legs).
    pub(crate) fn way(&self, goal: NodeId) -> WayTo {
        let tactics = self.tactics;
        let (grid, regions) = (&tactics.world.grid, &tactics.base.regions);
        if grid.in_shut_pocket(goal) && grid.pocket_of(goal) != self.pocket {
            return WayTo::Never;
        }
        let inside = |set: &[u64]| {
            region_bit(set, regions.of(goal)) || grid.entered_from(goal, |b| grid.plans(b, goal) && region_bit(set, regions.of(b)))
        };
        if !inside(&self.sets.open) {
            return WayTo::Never;
        }
        let dry = &self.sets.dry;
        if inside(dry) || tactics.band_way_from(goal, |b| region_bit(dry, regions.of(b))) {
            WayTo::Plain
        } else {
            WayTo::CrossingOnly
        }
    }
}

/// [bot CPU] The floors no zone always on shuts, in their strongly connected parts by the links the search plans
/// (`WalkGrid::plans`): the floors of a part reach each other, and a part reaches another only along [`Self::next`]. A floor such
/// a zone shuts is in none ([`Tactics::never_open_no_way`]).
pub(crate) struct NeverOpenParts {
    /// Per floor, its part; none for a floor a zone always on shuts.
    part: Vec<Option<u32>>,
    /// The parts each part's floors link into (the condensation's steps, each once): `next[from[p]..from[p + 1]]` for part `p`.
    from: Vec<u32>,
    next: Vec<u32>,
}

impl NeverOpenParts {
    fn build(grid: &WalkGrid, never: impl Fn(NodeId) -> bool) -> Self {
        let floors = grid.len();
        let shut: Vec<bool> = (0..floors as NodeId).map(&never).collect();
        // The planned links between open floors, by floor: `to[row[a]..row[a + 1]]`.
        let mut row: Vec<u32> = Vec::with_capacity(floors + 1);
        let mut to: Vec<NodeId> = Vec::new();
        row.push(0);
        for a in 0..floors as NodeId {
            if !shut[a as usize] {
                to.extend(grid.links(a).map(|(b, _)| b).filter(|&b| !shut[b as usize] && grid.plans(a, b)));
            }
            row.push(to.len() as u32);
        }
        // Tarjan's strongly connected parts, with its own stack of calls (a floor and its next link).
        let mut index: Vec<Option<u32>> = vec![None; floors];
        let mut low = vec![0u32; floors];
        let mut on_stack = vec![false; floors];
        let mut stack: Vec<NodeId> = Vec::new();
        let mut part: Vec<Option<u32>> = vec![None; floors];
        let (mut parts, mut next_index) = (0u32, 0u32);
        let mut calls: Vec<(NodeId, u32)> = Vec::new();
        for root in 0..floors as NodeId {
            if shut[root as usize] || index[root as usize].is_some() {
                continue;
            }
            index[root as usize] = Some(next_index);
            low[root as usize] = next_index;
            next_index += 1;
            stack.push(root);
            on_stack[root as usize] = true;
            calls.push((root, row[root as usize]));
            while let Some(&(v, e)) = calls.last() {
                if e < row[v as usize + 1] {
                    let top = calls.len() - 1;
                    calls[top].1 += 1;
                    let w = to[e as usize];
                    match index[w as usize] {
                        None => {
                            index[w as usize] = Some(next_index);
                            low[w as usize] = next_index;
                            next_index += 1;
                            stack.push(w);
                            on_stack[w as usize] = true;
                            calls.push((w, row[w as usize]));
                        }
                        Some(at) if on_stack[w as usize] => low[v as usize] = low[v as usize].min(at),
                        Some(_) => {}
                    }
                    continue;
                }
                calls.pop();
                if let Some(&(u, _)) = calls.last() {
                    low[u as usize] = low[u as usize].min(low[v as usize]);
                }
                if index[v as usize] == Some(low[v as usize]) {
                    while let Some(w) = stack.pop() {
                        on_stack[w as usize] = false;
                        part[w as usize] = Some(parts);
                        if w == v {
                            break;
                        }
                    }
                    parts += 1;
                }
            }
        }
        // The condensation: each part's steps into other parts, once each.
        let mut steps: Vec<(u32, u32)> = Vec::new();
        for a in 0..floors {
            let Some(pa) = part[a] else { continue };
            for &b in &to[row[a] as usize..row[a + 1] as usize] {
                if let Some(pb) = part[b as usize]
                    && pb != pa
                {
                    steps.push((pa, pb));
                }
            }
        }
        steps.sort_unstable();
        steps.dedup();
        let mut from = vec![0u32; parts as usize + 1];
        for &(p, _) in &steps {
            from[p as usize + 1] += 1;
        }
        for p in 0..parts as usize {
            from[p + 1] += from[p];
        }
        let next = steps.into_iter().map(|(_, q)| q).collect();
        Self { part, from, next }
    }

    /// The part of `node`; none for a floor a zone always on shuts (or one off the grid).
    fn part(&self, node: NodeId) -> Option<u32> {
        self.part.get(node as usize).copied().flatten()
    }

    /// The parts `part`'s floors link into.
    fn next(&self, part: u32) -> &[u32] {
        &self.next[self.from[part as usize] as usize..self.from[part as usize + 1] as usize]
    }
}

/// [bot CPU] The bench's counts of [`Tactics::never_open_no_way`] (test builds; logging only): the unbounded route searches it
/// answered, the parts' builds and their µs, and the keys its proofs walked.
#[cfg(test)]
pub(crate) mod never_open_counts {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    pub(crate) const PROVEN: usize = 0;
    pub(super) const BUILDS: usize = 1;
    pub(super) const BUILD_US: usize = 2;
    /// The keys the proofs walked.
    pub(super) const WALKED: usize = 3;
    static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
    pub(crate) fn count(what: usize, n: u64) {
        COUNTS[what].fetch_add(n, Relaxed);
    }
    pub(crate) fn counts() -> [u64; 4] {
        std::array::from_fn(|k| COUNTS[k].load(Relaxed))
    }
}

/// [bot traps] The bench's counts of [`Tactics::reach`] (test builds; logging only): its sets made (four region floods) and
/// read again, and the goals [`Ctx::reachable`](super::super::plays::Ctx::reachable) refused as [`WayTo::Never`].
#[cfg(test)]
pub(crate) mod reach_counts {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    pub(crate) const FLOODS: usize = 0;
    pub(super) const HITS: usize = 1;
    pub(crate) const REFUSED_NEVER: usize = 2;
    static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
    pub(crate) fn count(what: usize) {
        COUNTS[what].fetch_add(1, Relaxed);
    }
    pub(crate) fn counts() -> [u64; 3] {
        std::array::from_fn(|k| COUNTS[k].load(Relaxed))
    }
}

/// [goal check] The plays' asks of [`Tactics::search_rules_out`] that it refused, by case ([`RuledOut`]), and those of them kept
/// for a crossing of zones (`Ctx::search_refuses`) (TEST ONLY: the bench's line).
#[cfg(test)]
pub(crate) mod goal_check_counts {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static COUNTS: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
    pub(crate) fn count(why: super::RuledOut) {
        COUNTS[why as usize].fetch_add(1, Relaxed);
    }
    pub(crate) fn crossing() {
        COUNTS[3].fetch_add(1, Relaxed);
    }
    /// A play left at its new goal by `think` for it.
    pub(crate) fn left() {
        COUNTS[4].fetch_add(1, Relaxed);
    }
    /// Pieces, entry, corridor, kept for a crossing, plays left at their new goal.
    pub(crate) fn counts() -> [u64; 5] {
        std::array::from_fn(|k| COUNTS[k].load(Relaxed))
    }
}

impl Tactics {
    /// Whether a walk from a spawn gets to `node` over floors no zone that
    /// is on all match marks ([`Hazards::fixed_at`]; the zones that switch
    /// count as off): no route to any other floor is ever found this
    /// match, whatever the clock (a battery in a pocket ringed by toxic
    /// ground: level_01's, level_03's). Walked on the regions (their
    /// labels hold the zones, so a region is shut whole or not at all, and
    /// a way between floors is one between their regions,
    /// `mapdata::regions`): a few thousand, well under a millisecond, made
    /// for the zones' controls and again only if they change.
    pub(crate) fn past_fixed_zones(&self, node: NodeId) -> bool {
        let region = self.base.regions.of(node) as usize;
        self.past_fixed_regions()
            .get(region / 64)
            .is_some_and(|bits| bits >> (region % 64) & 1 == 1)
    }

    pub(super) fn past_fixed_regions(&self) -> Arc<Vec<u64>> {
        let mut cache = self
            .past_fixed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((made_for, bits)) = cache.as_ref()
            && made_for.len() == self.hazards.zones.len()
            && made_for
                .iter()
                .zip(&self.hazards.zones)
                .all(|(&fixed, zone)| fixed != zone.switches())
        {
            return bits.clone();
        }
        let fixed = self.hazards.fixed_zones();
        let regions = &self.base.regions;
        let grid = &self.world.grid;
        let mut bits = vec![0u64; regions.len().div_ceil(64)];
        let mut queue: Vec<u32> = Vec::new();
        let mark = |bits: &mut Vec<u64>, queue: &mut Vec<u32>, r: u32| {
            let (word, bit) = (r as usize / 64, r % 64);
            if bits[word] >> bit & 1 == 0 {
                bits[word] |= 1 << bit;
                queue.push(r);
            }
        };
        for spawn in &self.world.map.spawns {
            if let Some(node) = grid.locate(spawn.position, 1.5) {
                mark(&mut bits, &mut queue, regions.of(node));
            }
        }
        if bits.iter().all(|&w| w == 0) {
            bits.iter_mut().for_each(|w| *w = u64::MAX);
        }
        while let Some(a) = queue.pop() {
            for &(b, _) in regions.out(a) {
                if !self.hazards.fixed_at(regions.middle(b)) {
                    mark(&mut bits, &mut queue, b);
                }
            }
        }
        let bits = Arc::new(bits);
        *cache = Some((fixed, bits.clone()));
        bits
    }

    /// Whether `node` is a dry island: a floor a walk from a spawn gets to and back from (no grid pocket: those are
    /// `escape.rs`'s), that no zone on all match marks, and that no walk from a spawn gets to without crossing one's floors
    /// ([`Self::past_fixed_zones`]). No route leads off it: the planner keeps off such zones, and a crossing does not walk a
    /// floor zones that switch mark too (School's fruit cloud, levels 2-5 nested). Floors no walk reaches (roofs, the
    /// ground past the map's edge: 43 of Vector Laboratory's 124,702 floors past its zones are reached) are not islands.
    #[cfg(test)]
    pub(crate) fn dry_island(&self, node: NodeId) -> bool {
        let grid = &self.world.grid;
        grid.reached(node) && !grid.in_pocket(node) && !self.hazards.fixed_at(node) && !self.past_fixed_zones(node)
    }

    /// [`Self::dry_island`] with `Tuning::hazard.leave_islands` on: a floor no way out of zones ends on, and one a body walks
    /// off over the ring ([`Self::zone_exit`], `drive`'s escape).
    pub(crate) fn on_island(&self, node: NodeId) -> bool {
        self.island_test()(node)
    }

    /// [`Self::on_island`] for many floors: the regions read once.
    pub(super) fn island_test(&self) -> impl Fn(NodeId) -> bool + '_ {
        let bits = self.past_fixed_regions();
        let grid = &self.world.grid;
        move |node| {
            let region = self.base.regions.of(node) as usize;
            grid.reached(node)
                && !grid.in_pocket(node)
                && !self.hazards.fixed_at(node)
                && !bits.get(region / 64).is_some_and(|word| word >> (region % 64) & 1 == 1)
        }
    }

    /// Whether a walk over the regions from `from`'s to `to`'s gets there
    /// with the regions zones on all match mark shut ([`Hazards::fixed_at`],
    /// as [`Self::past_fixed_zones`]) but those `open` gives open, off another
    /// side's spawn area: a crossing of such zones is then the only way
    /// (`crossing::wanted`). Not when it gets there with them shut too (the
    /// plain search failed for something else), nor when it does not with
    /// them open. A few thousand regions at most; the walk with them shut is the start region's kept set
    /// ([`Self::dry_reach`]), the walk with them open is made each time (it reads the body's `open`).
    ///
    /// A goal whose own floor such a zone marks is not reached with them shut, however near: the plain search refuses that
    /// floor as any other, while the walk over the regions lets the goal's region in whatever its floors (Chemical Plant's
    /// battery 0, match 1f52a49c of 2026-11-22: from the dry edge 5 m off, every take of the team ended "no way to its
    /// goal", "the regions rule it out", no crossing's search asked, while that search finds a 5.7 m way).
    /// Then only a crossing that may walk the goal's floor (`open`) gets there.
    pub(crate) fn only_across_fixed(
        &self,
        from: NodeId,
        to: NodeId,
        side: Option<i32>,
        objective: bool,
        open: impl Fn(NodeId) -> bool,
    ) -> bool {
        let regions = &self.base.regions;
        let (start, goal) = (regions.of(from), regions.of(to));
        let reach = |pass: &dyn Fn(NodeId) -> bool| {
            let mut seen = vec![false; regions.len()];
            seen[start as usize] = true;
            let mut queue = vec![start];
            while let Some(a) = queue.pop() {
                if a == goal {
                    return true;
                }
                for &(b, _) in regions.out(a) {
                    let middle = regions.middle(b);
                    if !seen[b as usize]
                        && (b == goal || (self.spawn_ok(middle, side, objective) && pass(middle)))
                    {
                        seen[b as usize] = true;
                        queue.push(b);
                    }
                }
            }
            false
        };
        let opened = |middle: NodeId| !self.hazards.fixed_at(middle) || open(middle);
        if self.hazards.fixed_at(to) {
            return open(to) && reach(&opened);
        }
        let dry = self.dry_reach(start, side, objective);
        dry[goal as usize / 64] >> (goal % 64) & 1 == 0 && reach(&opened)
    }

    /// [commander cost] The regions [`Self::only_across_fixed`]'s walk with the zones on all match shut gets to from region
    /// `start`, for a body of map side `side` (bound for their base if `objective`), a bit a region: `start`, the regions it
    /// passes through (off another side's spawn area, [`Self::spawn_ok`], and no zone on all match marking the middle,
    /// [`Hazards::fixed_at`]), and every region a link out of those leads to (the walk lets a goal in whatever its floors).
    /// The walk got to region `goal` exactly when its bit is set: it pops `start` and each region it passes, and pushes a
    /// region a link out of one leads to when that region is the goal or one it passes.
    ///
    /// Kept for the match by start, side and objective: the set reads the regions and the spawn areas (the base's, made
    /// once), the zones' baked marks (an `Arc` only [`Hazards::with_marks`] sets) and which zones switch
    /// ([`Hazard::switches`]: each zone's control, which only [`Hazards::attach`] sets), and no clock. The kept sets are
    /// dropped when the marks or the zones' switching differ from those they were made with (a test's attach after its
    /// first asks). Why: the plays' goal check (`Ctx::search_refuses`) asks `crossing::wanted` twice a refused goal, and
    /// each made this walk again; the bench's level_03 Batteries spent 22 ms a second of play in them (2026-12-11).
    ///
    /// [`Hazard::switches`]: super::super::hazards::Hazard::switches
    fn dry_reach(&self, start: u32, side: Option<i32>, objective: bool) -> Arc<Vec<u64>> {
        let marks = std::ptr::from_ref(self.hazards.marks()) as usize;
        let made_for = |kept: &DryReach| {
            kept.marks == marks && kept.switches.iter().copied().eq(self.hazards.zones.iter().map(|z| z.switches()))
        };
        let key = (start, side, objective);
        {
            let kept = self.dry_reach.lock().unwrap_or_else(|e| e.into_inner());
            if made_for(&kept)
                && let Some(set) = kept.sets.get(&key)
            {
                return set.clone();
            }
        }
        let regions = &self.base.regions;
        let n = regions.len();
        let mut set = vec![0u64; n.div_ceil(64)];
        let mut passed = vec![false; n];
        let mut mark = |r: u32| set[r as usize / 64] |= 1 << (r % 64);
        mark(start);
        passed[start as usize] = true;
        let mut queue = vec![start];
        while let Some(a) = queue.pop() {
            for &(b, _) in regions.out(a) {
                mark(b);
                let middle = regions.middle(b);
                if !passed[b as usize] && self.spawn_ok(middle, side, objective) && !self.hazards.fixed_at(middle) {
                    passed[b as usize] = true;
                    queue.push(b);
                }
            }
        }
        let set = Arc::new(set);
        let mut kept = self.dry_reach.lock().unwrap_or_else(|e| e.into_inner());
        if !made_for(&kept) {
            kept.marks = marks;
            kept.switches = self.hazards.zones.iter().map(|z| z.switches()).collect();
            kept.sets.clear();
        }
        // A match's bots stand in a few hundred regions; a bound all the same.
        if kept.sets.len() >= DRY_REACH_KEPT {
            kept.sets.clear();
        }
        kept.sets.insert(key, set.clone());
        set
    }

    /// [bot traps] The regions reached from floor `from`'s region by the regions' links, a bit a region: a superset of the
    /// floors any search from `from` can walk to (`unreachable.rs`'s part of the grid). Kept by region: it depends on the map
    /// alone.
    pub(crate) fn regions_reached(&self, from: NodeId) -> Arc<Vec<u64>> {
        let regions = self.regions();
        let start = regions.of(from);
        let mut kept = self.reached.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, set)) = kept.iter().find(|(r, _)| *r == start) {
            return set.clone();
        }
        let mut seen = vec![0u64; regions.len().div_ceil(64)];
        let mut queue = vec![start];
        seen[start as usize / 64] |= 1 << (start % 64);
        while let Some(r) = queue.pop() {
            for &(to, _) in regions.out(r) {
                let (word, bit) = (to as usize / 64, 1u64 << (to % 64));
                if seen[word] & bit == 0 {
                    seen[word] |= bit;
                    queue.push(to);
                }
            }
        }
        let set = Arc::new(seen);
        if kept.len() >= REACHED_KEPT {
            kept.remove(0);
        }
        kept.push((start, set.clone()));
        set
    }

    /// [bot traps] The reach of floor `start` for a body of map side `side` (bound for their base if `objective`): which goals a
    /// route or a crossing may ever get to from there ([`ReachFrom::way`]). Made on the regions, a few thousand: four floods of them
    /// (forward and back, by the spawn rule alone and with the zones on all match shut) once a strongly joined part, side and
    /// objective; then a bit test a goal. Made again when the zones on all match change.
    ///
    /// Exact: a region's floors share one label and reach each other, and regions link where a planned floor link does
    /// (`mapdata::regions`); the start's whole region is let in where a search lets in its floor only. So the sets may only be
    /// too wide: [`WayTo::Never`] is never said of a goal a search or a crossing reaches.
    pub(crate) fn reach(&self, start: NodeId, side: Option<i32>, objective: bool) -> ReachFrom<'_> {
        let regions = &self.base.regions;
        let root = regions.of(start);
        let sets = {
            let mut kept = self.reaches.lock().unwrap_or_else(|e| e.into_inner());
            let same_fixed = kept.fixed.len() == self.hazards.zones.len()
                && kept.fixed.iter().zip(&self.hazards.zones).all(|(&fixed, zone)| fixed != zone.switches());
            if !same_fixed {
                kept.sets.clear();
                kept.fixed = self.hazards.fixed_zones();
            }
            match kept.sets.iter().find(|s| s.holds(root, side, objective)) {
                Some(sets) => {
                    #[cfg(test)]
                    reach_counts::count(reach_counts::HITS);
                    sets.clone()
                }
                None => {
                    #[cfg(test)]
                    reach_counts::count(reach_counts::FLOODS);
                    let open = |r: u32| self.spawn_ok(regions.middle(r), side, objective);
                    let dry = |r: u32| open(r) && !self.hazards.fixed_at(regions.middle(r));
                    let sets = Arc::new(ReachSets {
                        side,
                        objective,
                        root,
                        open: self.region_flood(root, &open, false),
                        open_back: self.region_flood(root, &open, true),
                        dry: self.region_flood(root, &dry, false),
                        dry_back: self.region_flood(root, &dry, true),
                    });
                    if kept.sets.len() >= REACHES_KEPT {
                        kept.sets.remove(0);
                    }
                    kept.sets.push(sets.clone());
                    sets
                }
            }
        };
        ReachFrom { tactics: self, sets, pocket: self.world.grid.pocket_of(start) }
    }

    /// [bot traps] The regions `root` reaches entering only regions `enters` lets in (`back`: the regions that reach `root`
    /// so, every region after the first let in, `root` too), a bit a region; `root` is in either.
    fn region_flood(&self, root: u32, enters: &dyn Fn(u32) -> bool, back: bool) -> Vec<u64> {
        let regions = &self.base.regions;
        let mut seen = vec![0u64; regions.len().div_ceil(64)];
        seen[root as usize / 64] |= 1 << (root % 64);
        let mut queue = Vec::new();
        if !back || enters(root) {
            queue.push(root);
        }
        while let Some(a) = queue.pop() {
            let next: Box<dyn Iterator<Item = u32>> =
                if back { Box::new(regions.into(a).iter().copied()) } else { Box::new(regions.out(a).iter().map(|&(b, _)| b)) };
            for b in next {
                let (word, bit) = (b as usize / 64, 1u64 << (b % 64));
                if seen[word] & bit != 0 {
                    continue;
                }
                // Forward a region is marked only when entered; back it is marked as a start (which needs no entry) and
                // gone on from only when entered.
                if back {
                    seen[word] |= bit;
                    if enters(b) {
                        queue.push(b);
                    }
                } else if enters(b) {
                    seen[word] |= bit;
                    queue.push(b);
                }
            }
        }
        seen
    }

    /// [bot CPU] The strongly connected parts of the floors no zone always on shuts ([`NeverOpenParts`]): made at the first ask after the
    /// anomalies are attached (`Bots::map_ready` asks it then, off the match loop), kept while the same zones are always on
    /// (`Hazards::refresh` turns a zone always on when it does not switch or its schedule is not known; made again when that
    /// changes).
    pub(crate) fn never_open_parts(&self) -> Arc<NeverOpenParts> {
        let always: Vec<bool> = self.hazards.zones.iter().map(|zone| zone.activity == Activity::Always).collect();
        let mut kept = self.never_open.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((key, parts)) = kept.as_ref()
            && *key == always
        {
            return parts.clone();
        }
        #[cfg(test)]
        let started = std::time::Instant::now();
        let parts = Arc::new(NeverOpenParts::build(&self.world.grid, |node| {
            self.hazards.zones_at(node).any(|zone| zone.activity == Activity::Always)
        }));
        #[cfg(test)]
        {
            never_open_counts::count(never_open_counts::BUILDS, 1);
            never_open_counts::count(never_open_counts::BUILD_US, started.elapsed().as_micros() as u64);
        }
        *kept = Some((always, parts.clone()));
        parts
    }

    /// [bot CPU] Whether no route from `start` to `goal` can exist now, whatever the side, objective or filter: the search's floor
    /// test ([`Self::route_floor_open`]) never opens a floor a zone always on shuts (`Activity::Always` is never off:
    /// `Hazards::allowed_for`), but for the floors of the start's and the goal's band legs, and it takes only the links it plans
    /// (`WalkGrid::plans`). Over the strongly connected parts of the other floors ([`NeverOpenParts`]) and the start, the goal
    /// and the band legs' floors under such a zone, each a key, with the steps between keys the way their links go: no walk of
    /// steps from the start's key to the goal's is no way. A proof only: false says nothing.
    pub(crate) fn never_open_no_way(&self, start: NodeId, goal: NodeId) -> bool {
        if start == goal {
            return false;
        }
        let parts = self.never_open_parts();
        if parts.part(start).is_some() && parts.part(start) == parts.part(goal) {
            return false;
        }
        let grid = &self.world.grid;
        let legs = self.band_legs(start, goal);
        // The keys a route may stand on: a part (its floors reach each other), or the start, the goal or a band leg's floor under a
        // zone always on, alone.
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        enum Key {
            Floor(NodeId),
            Part(u32),
        }
        let key_of = |node: NodeId| match parts.part(node) {
            Some(part) => Some(Key::Part(part)),
            None => (node == start || node == goal || legs.has(node)).then_some(Key::Floor(node)),
        };
        // The steps between keys, each the way its link goes and only by a link the search plans (`WalkGrid::plans`: none into
        // a shut pocket from outside it, which the search prices past any way): out of each of those floors by its links, into
        // each by the floors that link into it, and from part to part by the parts' own ([`NeverOpenParts::next`]). Every step
        // of a route from key to key is one of them.
        let mut steps: std::collections::HashMap<Key, Vec<Key>> = std::collections::HashMap::new();
        let mut floors: Vec<NodeId> = vec![start, goal];
        floors.extend(legs.floors());
        for &node in &floors {
            let Some(here) = key_of(node) else { continue };
            for (b, _) in grid.links(node) {
                if let Some(there) = key_of(b)
                    && grid.plans(node, b)
                {
                    steps.entry(here).or_default().push(there);
                }
            }
            // `entered_from` takes a plain closure: the steps in are gathered through a cell.
            let into = std::cell::RefCell::new(Vec::new());
            grid.entered_from(node, |b| {
                if grid.plans(b, node) {
                    into.borrow_mut().extend(key_of(b));
                }
                false
            });
            for there in into.into_inner() {
                steps.entry(there).or_default().push(here);
            }
        }
        let (Some(s), Some(g)) = (key_of(start), key_of(goal)) else { return false };
        let mut seen = std::collections::HashSet::from([s]);
        let mut queue = vec![s];
        while let Some(k) = queue.pop() {
            if k == g {
                return false;
            }
            for &next in steps.get(&k).map_or(&[][..], Vec::as_slice) {
                if seen.insert(next) {
                    queue.push(next);
                }
            }
            if let Key::Part(part) = k {
                for &next in parts.next(part) {
                    if seen.insert(Key::Part(next)) {
                        queue.push(Key::Part(next));
                    }
                }
            }
        }
        #[cfg(test)]
        never_open_counts::count(never_open_counts::WALKED, seen.len() as u64);
        true
    }

    /// [goal check] Whether a plain route search ([`Self::start_route`]) from floor `start` to floor `goal` at `time`, with no
    /// filter of the body's own ([`RouteFilter::open`]), is answered "no way" before a floor is searched, and by which check: the
    /// checks of `Regions::start_route_search_reaching`, with this search's floor and region tests ([`Self::route_floor_open`],
    /// [`Self::route_region_open`]: the zones as the body arriving finds them, the spawn rule, the band legs). The plays ask it
    /// of a goal before they pick it, so a goal the drive's search refuses at once is never picked: the bench's "no way" ticks
    /// were bots standing at such goals, searched again every 0.5 s and given up for 5 s at a time (`unreachable.rs`).
    ///
    /// Exact for the open filter: the regions' search finds a chain of regions exactly when a breadth-first walk over the same
    /// links and the same region test does (the goal's region let in whatever its test, the start's always). A filter of the
    /// body's own (its shut landings, its team's traps' floors) only shuts more, so a goal refused here is refused by every search
    /// the drive makes for a plain route; a crossing of zones is the caller's to allow for (`crossing::wanted`).
    ///
    /// The regions let through from a start are kept by start, clock, side and objective: a bot's spots at one think share one walk
    /// over the regions (a few thousand), and each goal then costs a few bit tests (a goal on a zone margin's band walks again
    /// with its band leg in).
    pub(crate) fn search_rules_out(&self, start: NodeId, goal: NodeId, time: u32, side: Option<i32>, objective: bool) -> Option<RuledOut> {
        let grid = &self.world.grid;
        let n = grid.len();
        if start as usize >= n || goal as usize >= n || !grid.may_reach(start, goal) {
            return Some(RuledOut::Pieces);
        }
        if start == goal {
            return None;
        }
        let filter = RouteFilter::open();
        let at = grid.position(start);
        let legs = self.band_legs(start, goal);
        if !grid.entered_from(goal, |b| b == start || self.route_floor_open(b, Access { time, side, objective }, at, &filter, &legs)) {
            return Some(RuledOut::Entry);
        }
        let regions = &self.base.regions;
        let (rf, rt) = (regions.of(start), regions.of(goal));
        if rf == rt {
            return None;
        }
        // Joined over regions no zone marks and the spawn rule lets in: every one passes the region test at any clock, so the
        // regions' search finds a chain (most goals; no walk over the regions at this clock).
        let dry = self.dry_parts(side, objective);
        if let Some(part) = dry[rf as usize]
            && (dry[rt as usize] == Some(part) || regions.into(rt).iter().any(|&u| dry[u as usize] == Some(part)))
        {
            return None;
        }
        let has = |set: &[u64], r: u32| set[r as usize / 64] >> (r % 64) & 1 == 1;
        let joined = if legs.ways[1].as_ref().is_some_and(|way| !way.is_empty()) {
            // A goal on the band: its leg in opens its regions too, so this walk is its own.
            let open = self.open_regions_from(rf, |r| self.route_region_open(r, Access { time, side, objective }, at, &filter, &legs));
            has(&open, rt) || regions.into(rt).iter().any(|&u| has(&open, u))
        } else {
            let open = self.open_from(start, time, side, objective);
            has(&open, rt) || regions.into(rt).iter().any(|&u| has(&open, u))
        };
        (!joined).then_some(RuledOut::Corridor)
    }

    /// [goal check] Whether a goal floor `goal` that [`Self::search_rules_out`] refused from floor `start` at `time` is one the
    /// caller refuses (`refuses`: no crossing of zones is asked for it, `Ctx::search_refuses`), kept by start, goal, bot (`place`:
    /// the crossing's test reads its body, its health, pools and armour, which hold within one clock), clock, side and objective:
    /// the plays ask of one goal again and again at one think and at the commander's poll (the bench's level_03 Batteries:
    /// 287,079 refused asks in one match, each crossing test two floods of the regions). With whether the answer was made now
    /// (the caller's log line once).
    pub(crate) fn refusal_kept(
        &self,
        (start, goal, place): (NodeId, NodeId, usize),
        (time, side, objective): (u32, Option<i32>, bool),
        refuses: impl FnOnce() -> bool,
    ) -> (bool, bool) {
        let key = (start, goal, place, time, side, objective);
        if let Some(&kept) = self.refusals_kept.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
            return (kept, false);
        }
        let answer = refuses();
        let mut kept = self.refusals_kept.lock().unwrap_or_else(|e| e.into_inner());
        // One clock's answers are of no use at the next: dropped once there are many.
        if kept.len() >= REFUSALS_KEPT {
            kept.clear();
        }
        kept.insert(key, answer);
        (answer, true)
    }

    /// [goal check] The regions a plain search from floor `start` at `time` lets through with no goal on the band (the start's
    /// band leg out only), a bit a region ([`Self::search_rules_out`]), kept.
    fn open_from(&self, start: NodeId, time: u32, side: Option<i32>, objective: bool) -> Arc<Vec<u64>> {
        let key = (start, time, side, objective);
        if let Some((_, set)) = self.open_from.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| *k == key) {
            return set.clone();
        }
        let filter = RouteFilter::open();
        let at = self.world.grid.position(start);
        let legs = BandLegs { ways: [self.band_way(start, BandEnd::Out), None] };
        let regions = &self.base.regions;
        let set = Arc::new(self.open_regions_from(regions.of(start), |r| {
            self.route_region_open(r, Access { time, side, objective }, at, &filter, &legs)
        }));
        let mut kept = self.open_from.lock().unwrap_or_else(|e| e.into_inner());
        if kept.len() >= OPEN_FROM_KEPT {
            kept.remove(0);
        }
        kept.push((key, set.clone()));
        set
    }

    /// [goal check] The strongly joined parts of the regions no zone marks and the spawn rule lets in for `side` (bound for their
    /// base if `objective`), over the regions' links among them: per region its part's label, none for the others. Two
    /// regions of one part reach each other through regions [`Self::region_allowed_from`] lets through at every clock and from
    /// every start ([`Self::search_rules_out`]'s shortcut). Made once a match for each side and objective (the zones' baked
    /// marks and the spawn areas are the map's).
    fn dry_parts(&self, side: Option<i32>, objective: bool) -> DryParts {
        let key = (side, objective);
        if let Some((_, parts)) = self.dry_parts.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| *k == key) {
            return parts.clone();
        }
        let regions = &self.base.regions;
        let n = regions.len();
        let dry: Vec<bool> = (0..n as u32)
            .map(|r| {
                let middle = regions.middle(r);
                self.spawn_ok(middle, side, objective) && self.hazards.zone_of(middle).is_none()
            })
            .collect();
        // Kosaraju: the finishing order over the links out, then the parts over the links in, in reverse of it.
        let mut order = Vec::with_capacity(n);
        let mut seen = vec![false; n];
        for root in 0..n as u32 {
            if !dry[root as usize] || seen[root as usize] {
                continue;
            }
            seen[root as usize] = true;
            let mut stack = vec![(root, 0usize)];
            while let Some(&(r, next)) = stack.last() {
                match regions.out(r).get(next) {
                    Some(&(v, _)) => {
                        if let Some(top) = stack.last_mut() {
                            top.1 += 1;
                        }
                        if dry[v as usize] && !seen[v as usize] {
                            seen[v as usize] = true;
                            stack.push((v, 0));
                        }
                    }
                    None => {
                        order.push(r);
                        stack.pop();
                    }
                }
            }
        }
        let mut parts: Vec<Option<u32>> = vec![None; n];
        let mut label = 0;
        for &root in order.iter().rev() {
            if parts[root as usize].is_some() {
                continue;
            }
            parts[root as usize] = Some(label);
            let mut stack = vec![root];
            while let Some(r) = stack.pop() {
                for &u in regions.into(r) {
                    if dry[u as usize] && parts[u as usize].is_none() {
                        parts[u as usize] = Some(label);
                        stack.push(u);
                    }
                }
            }
            label += 1;
        }
        let parts = Arc::new(parts);
        self.dry_parts.lock().unwrap_or_else(|e| e.into_inner()).push((key, parts.clone()));
        parts
    }

    /// [goal check] The regions reached from region `start` over the regions' links through regions `open` lets through (the
    /// start's always), a bit a region.
    fn open_regions_from(&self, start: u32, open: impl Fn(u32) -> bool) -> Vec<u64> {
        let regions = &self.base.regions;
        let mut seen = vec![0u64; regions.len().div_ceil(64)];
        let mut queue = vec![start];
        seen[start as usize / 64] |= 1 << (start % 64);
        while let Some(r) = queue.pop() {
            for &(to, _) in regions.out(r) {
                let (word, bit) = (to as usize / 64, 1u64 << (to % 64));
                if seen[word] & bit == 0 && open(to) {
                    seen[word] |= bit;
                    queue.push(to);
                }
            }
        }
        seen
    }
}
