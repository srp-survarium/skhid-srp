//! [lane draw] A second lane for a long walk, and the draw between the two (the lane-spreading root cause, 2026-11-26).
//!
//! Before it, every play but Roam walked the one least-cost way of the drive's search (`RouteFilter::weight` has no per-bot or
//! teammate term), so between the same start and end a team's bots, and its lives, took the one lane: top lane share 0.878 on the
//! chain bench v47 against the live humans' 0.846, and a second lane within +15 % of the cheapest walked in 4-5 % of the groups of
//! long legs though the grids have one in 46 % of them (the C2 probe).
//!
//! What it does, at the start of a walk to a new goal (the drive's search when the bot holds no lane for the goal):
//! - **The lanes, on the regions' graph** (HPA*'s abstract level: the regions of 8 m blocks and their links, a few thousand on a
//!   map). L1 is the least-cost way between the start's and the goal's regions, its cost the links' (metres between the regions'
//!   middles plus the link kinds' penalties), counted between the walk's own ends ([`RegionWay::cost_between`]: the end regions'
//!   middles lie up to half a block off them). When it is longer than [`LaneDrawTuning::long_m`], L2 is the plateau method's
//!   ([`plateau_way`]; Abraham, Delling, Goldberg, Werneck 2010): of the ways through a chain of links on both full trees (forward
//!   from the start's region, backward from the goal's), the cheapest that is not L1, visits no region twice, has no more leap links
//!   than L1 and comes the lane test's [`LANE_TEST_M`] or more off L1 somewhere: another passage, not a copy of L1 shifted by
//!   `away_m` (lane draw v5; v3's shut ring gave a lane within +30 % in 61 of the probe's 177 lane groups, 7 of them 30 m or more off
//!   L1 on the floors; at `away_m` 30, 13 and 9; the plateaus 35 and 18, the two trees 0.49 ms at the median, once a walk). Both
//!   see only the regions the plain search may enter (the hazards, the spawn areas, the filter's regions).
//! - **The floors' search, once.** L1 drawn: the plain search, as before. L2 drawn: the plain search kept to L2's room (its
//!   regions and the open ones next to them, `RouteFilter::keeping_to`, as K1 keeps its weighed search to the costed corridor).
//!   So a walk costs one floors' search either way: a second floors' search would not fit the poll's floors (10,000 a team; the
//!   probe's L2 floor search took 19,000 at the median), and no tick pays for two. The room's search has the plain search's own
//!   filter: its stuck spots, traps, shut landings, zones and reach all hold, so L2 is a way the plain search would take were L1
//!   shut. No way in the room (a region link the body's reach refuses): the plain search, and L1 for the goal.
//! - **The true cost's cap.** The room's route is walked only when its length is within `band` times L1's cost on the regions
//!   ([`Room::cap_m`]; between the walk's ends the regions' L1 cost is the floors' route's within -1.1 % and +4.1 % at the
//!   quartiles, -6.5 % and +7.4 % at p5 and p95, on the probe's 146 long walks, against -3.4 % and +3.6 %, -9.2 % and +9.8 %
//!   counted from the end regions' middles); over it, the plain search and L1 (a nav line says so). On the probe 5 of 49 L2s in
//!   the band are over their cap (8 of 48 from the middles; 1 of them in the band on the floors, 4 before), and the routes
//!   walked are at most +15.6 % on the floors' L1.
//! - **Danger wins.** L2 is a candidate only within `band` of L1's cost and, when the bot knows a held shooter's lanes, through no
//!   more of their covered regions than L1 (metres of links into covered regions); the drive's detour round a lane then runs on
//!   whichever was drawn, as on any route. A replan for danger (a held shooter's lane ahead, a zone shut ahead, a crossing given
//!   up) is the plain search, and the hold turns to L1 for the walk.
//! - **No more leaps.** L2's floors' route is over the cap when it makes more leaps (jump, gap and drop links, [`route_leaps`])
//!   than L1's way on the regions has leap links ([`RegionWay::leaps`], [`Cap`]): a second lane asks no more jumps, gaps or drops
//!   of the body than the first (v65: L2's stuck per 100 starts 87-104 s against L1's 55-71 s from the same draws, its route-jump
//!   part 37.6 against 7.3 in TDM at 1.15). The test is on the floors, where L2's route is known: on the regions alone a way's
//!   leap links are not its route's (the probe's 177 lane groups: the regions' count would drop 13 of 23 L2s in the band the
//!   floors keep). L1's floors' route is not searched with L2's, so L1 counts its regions' leap links: they are its floors'
//!   route's in 130 of 174 groups (more in 35, fewer in 9), and the floors' test against them decides as against L1's floors'
//!   route in 49 of 53 L2s within +15 % and 102 of 110 within +30 %.
//! - **L1 the cheaper.** When L2 costs less than L1 between the walk's own ends (the regions rank the ways from their end regions'
//!   middles; 3 % of v65's two-lane draws), the two swap and the second lane is searched again off the new L1: the cap, the odds and
//!   the shut regions are measured from the cheaper lane.
//! - **Cover first.** More teammates on one lane now than on the other: the bot takes that lane, in their cover ([`cover`]; a
//!   teammate is on a lane by its walk's claim, or by its body within `away_m` of the lane's own stretch). Equal, or none: the
//!   draw by cost, times Roam's `death_factor` per teammate who died walking that lane within Roam's `fresh_s` ([`odds`]). (v65 C,
//!   from the same draws: a bot that left the lane its mates walked died unturned in 5.3 % of starts, one that went with them 3.6 %;
//!   Roam's weights changed only 593 of 5,081 draws and left a mate at ratio 1.12 a quarter of the time.)
//! - **The odds from the humans' lanes.** L2 weighs, against L1's 1, the live humans' legs in its 5 % bin of cost over L1's
//!   against their first bin's ([`HUMAN_LEGS`]), within the cap (`band`) and nothing past it: the cap and the odds are apart, and a
//!   dearer lane weighs what the humans' dearer lanes are walked, as measured. The draw's number is the life's own for the walk's 15 m goal cell (`Bot::life_key`): the same walk in one life draws the same,
//!   the next life draws anew.
//! - **One draw a walk.** The decision is held for the walk ([`LaneHold`]) until its route ends for good: arrived, a new play, the
//!   play's end, no goal or no way (`Bot::end_route`, [`ends_walk`]), or a new life. A replan in between, for any goal, keeps L2's
//!   shut regions (its way searched again on the regions from where the bot is to the goal now) or L1, and draws nothing (v65 C:
//!   303 of 1,763 L2 draws were drawn again within one play when the goal moved over 15 m, 173 of them lost L2 with three quarters
//!   of the way left).
//! - **The trace.** One nav line a long walk ([`line`]): the play, the goal, C1, C2 and their ratio, the teammates on each lane, the
//!   odds and the number drawn, the lane walked (rank 1 or 2) and its cost; or why there is one lane only; and the plateaus found
//!   and L2's via region ([`plateau_note`]).
//!
//! Roam keeps its human-route draw (its walks are not drawn here), and a carrier's walk home is a race (not drawn).
//!
//! The values ([`LaneDrawTuning`]) are measures, not fits: `long_m` is the lane test's long leg; `away_m` and `ends_m` the C2
//! probe's; `band` the cap: +15 %, where the live humans' lanes off their cheapest thin out ([`HUMAN_LEGS`]: 870, 658, 529 legs
//! per 5 % to +15 %, then 295), or +30 %, where the bins after hold about that level. The odds are the humans' bins as measured; the
//! death weight and window are Roam's own.

use std::sync::Arc;

use mapdata::{NodeId, Vec3};

use super::route_end::RouteEnd;
use super::tactics::Tactics;
use super::tuning::LaneDrawTuning;
use super::view::Place;

/// The lane test's cell, m: the draw's number is the life's own for the walk's goal cell.
const CELL_M: f32 = 15.0;

/// The live humans' legs off their group's cheapest lane, per 5 % bin of their lane's cost over the cheapest's: (1.00, 1.05],
/// (1.05, 1.10], ... (1.45, 1.50] (27,255 legs of 2,712 recordings in groups of 3+ legs by the lane test's 30 m Hausdorff;
/// `lane-band-humans-v2.py` on `legs3-H.tsv`). Not monotone: the bin (1.20, 1.25] holds more legs (355) than (1.15, 1.20] (295),
/// and (1.40, 1.45] (218) more than (1.35, 1.40] (190); the draw uses them as measured.
const HUMAN_LEGS: [u32; 10] = [870, 658, 529, 295, 355, 260, 240, 190, 218, 162];

/// The weight of a second lane `ratio` times L1's cost against L1's 1: its bin's humans' legs over the first bin's ([`HUMAN_LEGS`];
/// at or under L1's cost the first bin's); none past the table.
pub(super) fn human_weight(ratio: f32) -> f32 {
    let bin = ((ratio - 1.0) / 0.05).ceil().max(1.0) as usize - 1;
    HUMAN_LEGS.get(bin).map_or(0.0, |&legs| legs as f32 / HUMAN_LEGS[0] as f32)
}

/// Whether a route ending ends the walk, and with it the walk's lane ([`LaneHold`]): the walk got there, or its play or goal is
/// gone. Every other ending (a replan, the body off the route, a failed or refused jump, no progress, a trap, an escape, the
/// reckoning) is the same walk going on.
fn ends_walk(why: RouteEnd) -> bool {
    matches!(why, RouteEnd::Arrived | RouteEnd::NewAssignment | RouteEnd::EndPlay | RouteEnd::NoGoal | RouteEnd::NoWay | RouteEnd::NewLife)
}

/// A way on the regions' graph: its regions in order, from the start's to the goal's, each with the cost of the link into it (the
/// start's 0), and its cost.
#[derive(Clone, Debug, PartialEq)]
struct RegionWay {
    regions: Vec<(u32, f32)>,
    cost: f32,
}

impl RegionWay {
    /// The middles of its regions, in order.
    fn points(&self, tactics: &Tactics) -> Vec<Vec3> {
        let (grid, regions) = (&tactics.world.grid, tactics.regions());
        self.regions.iter().map(|&(r, _)| grid.position(regions.middle(r))).collect()
    }

    /// Its cost from the walk's own ends `from` and `to` rather than from its end regions' middles: the geometry of its first and last
    /// links (middle to middle) replaced by the legs from `from` to the second region's middle and from the last but one's to `to`, the
    /// links' kind penalties kept (one region: `from` to `to`; one link: its geometry `from` to `to`). The regions' cost counts the end
    /// regions' middles, up to half a block off the walk's ends at each; the floors' route starts and ends at the ends.
    fn cost_between(&self, tactics: &Tactics, from: Vec3, to: Vec3) -> f32 {
        let (grid, regions) = (&tactics.world.grid, tactics.regions());
        let at = |k: usize| grid.position(regions.middle(self.regions[k].0));
        let leg = |a: Vec3, b: Vec3| (b - a).length();
        let n = self.regions.len();
        match n {
            0 => 0.0,
            1 => leg(from, to),
            2 => self.cost - leg(at(0), at(1)) + leg(from, to),
            _ => self.cost - leg(at(0), at(1)) + leg(from, at(1)) - leg(at(n - 2), at(n - 1)) + leg(at(n - 2), to),
        }
    }

    /// Its leap links: those whose cost is over the distance between the two regions' middles by half the smallest leap kind's
    /// penalty or more (a link's cost is that distance plus its kind's penalty, `mapdata::regions`: 0 for a walk, a drop's or a
    /// jump's otherwise).
    fn leaps(&self, tactics: &Tactics) -> u32 {
        let (grid, regions) = (&tactics.world.grid, tactics.regions());
        let at = |r: u32| grid.position(regions.middle(r));
        let least = mapdata::grid::LinkKind::Drop.penalty() / 2.0;
        self.regions.windows(2).filter(|w| w[1].1 - (at(w[1].0) - at(w[0].0)).length() >= least).count() as u32
    }

    /// Metres of its links into regions `covered` gives true for.
    fn metres_into(&self, covered: impl Fn(u32) -> bool) -> f32 {
        self.regions.iter().filter(|&&(r, _)| covered(r)).map(|&(_, step)| step).sum()
    }
}

/// The least-cost way between regions `from` and `to` (A*: the links' costs, the middles' distance as the estimate) through the
/// regions `open` gives true for (the goal's always). None with no way.
fn region_way(tactics: &Tactics, from: u32, to: u32, open: impl Fn(u32) -> bool) -> Option<RegionWay> {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    let (grid, regions) = (&tactics.world.grid, tactics.regions());
    let n = regions.len();
    if from as usize >= n || to as usize >= n {
        return None;
    }
    let goal = grid.position(regions.middle(to));
    let h = |r: u32| grid.position(regions.middle(r)).distance_xz(goal);
    let mut cost = vec![f32::INFINITY; n];
    let mut parent: Vec<Option<(u32, f32)>> = vec![None; n];
    let mut closed = vec![false; n];
    let mut queue = BinaryHeap::new();
    // Ordered by the bits of a non-negative f32, which order as its value.
    let key = |c: f32| Reverse(c.max(0.0).to_bits());
    cost[from as usize] = 0.0;
    queue.push((key(h(from)), from));
    while let Some((_, u)) = queue.pop() {
        if std::mem::replace(&mut closed[u as usize], true) {
            continue;
        }
        if u == to {
            let mut way = vec![];
            let mut at = to;
            while let Some((up, step)) = parent[at as usize] {
                way.push((at, step));
                at = up;
            }
            way.push((from, 0.0));
            way.reverse();
            return Some(RegionWay { regions: way, cost: cost[to as usize] });
        }
        let cu = cost[u as usize];
        for &(v, step) in regions.out(u) {
            if closed[v as usize] || (v != to && !open(v)) {
                continue;
            }
            let c = cu + step;
            if c < cost[v as usize] {
                cost[v as usize] = c;
                parent[v as usize] = Some((u, step));
                queue.push((key(c + h(v)), v));
            }
        }
    }
    None
}

/// [objective way] A walk through some places in order on the regions' graph, or one lane of two ([`two_lanes`]): what it costs, and where
/// it goes.
pub(super) struct WayThrough {
    /// Its legs' costs, each counted between its own ends ([`RegionWay::cost_between`]), m.
    pub(super) cost: f32,
    /// The middles of the regions it goes by, in order.
    pub(super) points: Vec<Vec3>,
}

impl WayThrough {
    /// The way on for a man at `him`, in its first region, to its end `home`: the middles of the regions ahead of him, then `home`, each with
    /// his metres to it.
    pub(super) fn ahead(&self, him: Vec3, home: Vec3) -> impl Iterator<Item = (f32, Vec3)> {
        self.points.iter().skip(1).copied().chain([home]).scan((0.0, him), |(metres, from), at| {
            *metres += (at - *from).length();
            *from = at;
            Some((*metres, at))
        })
    }

    /// The point `metres` ahead of him on that way; none past its end.
    pub(super) fn point_ahead(&self, him: Vec3, home: Vec3, metres: f32) -> Option<Vec3> {
        let (mut from_m, mut from) = (0.0, him);
        for (to_m, to) in self.ahead(him, home) {
            if metres < to_m {
                return Some(from + (to - from) * ((metres - from_m) / (to_m - from_m)));
            }
            (from_m, from) = (to_m, to);
        }
        None
    }
}

/// [objective way] The least-cost walk from the first of `stops` through the others in order, each leg by the regions `open` gives
/// true for; none when a stop is on no floor or a leg has no way.
pub(super) fn way_through(tactics: &Tactics, stops: &[Vec3], open: &dyn Fn(u32) -> bool) -> Option<WayThrough> {
    let grid = &tactics.world.grid;
    let mut way = WayThrough { cost: 0.0, points: vec![] };
    for leg in stops.windows(2) {
        let [from, to] = [leg[0], leg[1]].map(|at| grid.locate(at, STOP_M).map(|node| tactics.regions().of(node)));
        let part = region_way(tactics, from?, to?, open)?;
        way.cost += part.cost_between(tactics, leg[0], leg[1]);
        way.points.extend(part.points(tactics));
    }
    Some(way)
}

/// [objective way] The floor of a stop of [`way_through`] is looked for this far across from it, m (as the plays find a goal's,
/// `Ctx::reachable`).
const STOP_M: f32 = 3.0;

/// The lane test's distance, m: two legs within it of each other all the way are one lane (its 30 m one-sided Hausdorff,
/// `lane-band-humans-v2.py`); [`HUMAN_LEGS`] was counted with it. A second lane is one only somewhere this far off L1.
pub(super) const LANE_TEST_M: f32 = 30.0;

/// A full tree on the regions from `root` (Dijkstra, no goal; the links' costs as [`region_way`]'s), through the regions `open`
/// gives true for: each region's cost, and its tree neighbour toward the root with the link's cost. `back`: over the links reversed
/// (each region's cost to the root).
fn region_tree(tactics: &Tactics, root: u32, open: &dyn Fn(u32) -> bool, back: bool) -> (Vec<f32>, Vec<Option<(u32, f32)>>) {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    let regions = tactics.regions();
    let n = regions.len();
    let mut cost = vec![f32::INFINITY; n];
    let mut next: Vec<Option<(u32, f32)>> = vec![None; n];
    let mut closed = vec![false; n];
    let mut queue = BinaryHeap::new();
    let key = |c: f32| Reverse(c.max(0.0).to_bits());
    if root as usize >= n {
        return (cost, next);
    }
    cost[root as usize] = 0.0;
    queue.push((key(0.0), root));
    while let Some((_, u)) = queue.pop() {
        if std::mem::replace(&mut closed[u as usize], true) {
            continue;
        }
        let cu = cost[u as usize];
        let mut relax = |v: u32, step: f32| {
            if !closed[v as usize] && open(v) && cu + step < cost[v as usize] {
                cost[v as usize] = cu + step;
                next[v as usize] = Some((u, step));
                queue.push((key(cu + step), v));
            }
        };
        if back {
            for &v in regions.into(u) {
                if let Some(&(_, step)) = regions.out(v).iter().find(|&&(w, _)| w == u) {
                    relax(v, step);
                }
            }
        } else {
            for &(v, step) in regions.out(u) {
                relax(v, step);
            }
        }
    }
    (cost, next)
}

/// How far off `lane` (its regions' middles) the farthest of `points` lies, m: the one-sided Hausdorff distance across that says
/// whether a way leaves a lane.
pub(super) fn farthest_off(points: &[Vec3], lane: &[Vec3]) -> f32 {
    points.iter().map(|p| lane.iter().map(|q| p.distance_xz(*q)).fold(f32::INFINITY, f32::min)).fold(0.0, f32::max)
}

/// [plateau] The second lane of a walk from region `from` to `to` on the plateau method (Abraham, Delling, Goldberg, Werneck,
/// "Alternative Routes in Road Networks", 2010): a full tree forward from `from` and one backward from `to` through the regions
/// `open` gives true for; a plateau is a chain of links on both trees, and each gives a way (the forward tree to it, it, the
/// backward tree on), its cost the two trees' sum at its regions. The cheapest that is not `first` (L1), visits no region twice,
/// has no more leap links than L1, and comes `away_m` ([`LANE_TEST_M`] in the draw) or more off L1's regions' middles somewhere
/// (one-sided Hausdorff): through another passage, not a shifted copy of L1; its cost between the walk's `ends`. With the number of plateaus and the
/// way's via region (its plateau's first). The band is the caller's (the cheapest kept is the cheapest within it, if any is).
fn plateau_way(
    tactics: &Tactics,
    from: u32,
    to: u32,
    open: impl Fn(u32) -> bool,
    first: &RegionWay,
    ends: [Vec3; 2],
    away_m: f32,
) -> (usize, Option<(RegionWay, f32, u32)>) {
    let open_or_end = |r: u32| r == from || r == to || open(r);
    let (df, fwd) = region_tree(tactics, from, &open_or_end, false);
    let (db, bwd) = region_tree(tactics, to, &open_or_end, true);
    let on_both = |v: u32| fwd[v as usize].is_some_and(|(u, _)| bwd[u as usize].is_some_and(|(w, _)| w == v));
    // The plateaus' first links' far regions (a plateau's first region on both trees whose tree parent is not), by cost.
    let mut cands: Vec<(f32, u32)> = (0..tactics.regions().len() as u32)
        .filter(|&v| on_both(v) && fwd[v as usize].is_some_and(|(u, _)| !on_both(u)))
        .map(|v| (df[v as usize] + db[v as usize], v))
        .filter(|(c, _)| c.is_finite())
        .collect();
    cands.sort_by(|a, b| a.0.total_cmp(&b.0));
    let plateaus = cands.len();
    let (points1, leaps1) = (first.points(tactics), first.leaps(tactics));
    let ids1: Vec<u32> = first.regions.iter().map(|r| r.0).collect();
    let kept = cands.iter().find_map(|&(_, via)| {
        let mut regions = vec![];
        let mut at = via;
        while let Some((up, step)) = fwd[at as usize] {
            regions.push((at, step));
            at = up;
        }
        regions.push((at, 0.0));
        regions.reverse();
        let mut at = via;
        while let Some((down, step)) = bwd[at as usize] {
            regions.push((down, step));
            at = down;
        }
        let ids: Vec<u32> = regions.iter().map(|r| r.0).collect();
        if ids == ids1 || ids.len() != ids.iter().collect::<std::collections::HashSet<_>>().len() {
            return None;
        }
        let way = RegionWay { cost: regions.iter().map(|r| r.1).sum(), regions };
        let off = farthest_off(&way.points(tactics), &points1);
        (way.leaps(tactics) <= leaps1 && off >= away_m).then(|| {
            let c2 = way.cost_between(tactics, ends[0], ends[1]);
            (way, c2, via)
        })
    });
    (plateaus, kept)
}

/// The two lanes between two places, for nobody in particular: what [`draw`] draws between for a bot that walks there.
pub(super) struct TwoLanes {
    /// The cheaper of the two.
    pub(super) first: WayThrough,
    /// Another passage; none where the map has none.
    pub(super) second: Option<WayThrough>,
}

/// The two lanes from floor `from` to floor `to` by the regions `open` gives true for: the least-cost way ([`region_way`]) and the plateau
/// method's second one ([`plateau_way`]), which comes `away_m` or more off the first somewhere. None with no way at all.
pub(super) fn two_lanes(tactics: &Tactics, [from, to]: [NodeId; 2], away_m: f32, open: &dyn Fn(u32) -> bool) -> Option<TwoLanes> {
    let (grid, regions) = (&tactics.world.grid, tactics.regions());
    let (regions_at, ends) = ([from, to].map(|node| regions.of(node)), [from, to].map(|node| grid.position(node)));
    let [start, goal] = regions_at;
    let second_of = |first: &RegionWay| {
        let (_, kept) = plateau_way(tactics, start, goal, open, first, ends, away_m);
        kept.map(|(way, cost, _)| (way, cost))
    };
    let mut first = region_way(tactics, start, goal, open)?;
    let mut cost = first.cost_between(tactics, ends[0], ends[1]);
    let mut second = second_of(&first);
    // The regions rank the ways from their end regions' middles: between the walk's own ends the other may be the cheaper ([`draw`]).
    if let Some((way, _)) = second.take_if(|(_, other)| *other < cost) {
        cost = way.cost_between(tactics, ends[0], ends[1]);
        second = second_of(&way);
        first = way;
    }
    let lane = |way: &RegionWay, cost: f32| WayThrough { cost, points: way.points(tactics) };
    Some(TwoLanes { first: lane(&first, cost), second: second.map(|(way, cost)| lane(&way, cost)) })
}

/// The two lanes by which `side` carries something from floor `from` to floor `to`: off the other side's spawn area and the zones that are on
/// all match, but for those round `from`, which its carrier has to walk out of. The second comes [`LANE_TEST_M`] or more off the first
/// somewhere.
pub(super) fn carrier_lanes(tactics: &Tactics, [from, to]: [NodeId; 2], side: Option<i32>) -> Option<TwoLanes> {
    let fixed_at = |node: NodeId| tactics.hazards.zones_at(node).filter(|zone| !zone.switches());
    let round_him: Vec<_> = fixed_at(from).collect();
    let open = |region: u32| {
        let middle = tactics.regions().middle(region);
        tactics.spawn_ok(middle, side, false) && fixed_at(middle).all(|zone| round_him.iter().any(|&his| std::ptr::eq(his, zone)))
    };
    two_lanes(tactics, [from, to], LANE_TEST_M, &open)
}

/// [plateau] The regions a held plateau lane keeps out of: all but its way's and those linked to them (its [`room`]).
fn outside(tactics: &Tactics, way: &RegionWay) -> Arc<Vec<bool>> {
    let regions = tactics.regions();
    let mut shut = vec![true; regions.len()];
    for &(r, _) in &way.regions {
        shut[r as usize] = false;
        for v in regions.out(r).iter().map(|&(v, _)| v).chain(regions.into(r).iter().copied()) {
            shut[v as usize] = false;
        }
    }
    Arc::new(shut)
}

/// [pincer] The regions a flank lane keeps out of (by region): off the walk's start (`ends_m` or more from it), those within
/// `away_m` of a point of the teammate's lane `mate`, and those its lane passes (each point's region); within `ends_m` of the goal
/// only those its lane passes. The goal's own region never: the two lanes share only it at the end.
fn shut_flank(tactics: &Tactics, mate: &[Vec3], ends: [Vec3; 2], goal_region: u32, set: &LaneDrawTuning) -> Arc<Vec<bool>> {
    let (away, ends_m) = (set.away_m.get(), set.ends_m.get());
    let (grid, regions) = (&tactics.world.grid, tactics.regions());
    let on_mate: std::collections::HashSet<u32> = mate.iter().filter_map(|&p| grid.locate(p, 3.0)).map(|n| regions.of(n)).collect();
    let shut = (0..regions.len() as u32)
        .map(|r| {
            let m = grid.position(regions.middle(r));
            if r == goal_region || m.distance_xz(ends[0]) < ends_m {
                false
            } else if m.distance_xz(ends[1]) < ends_m {
                on_mate.contains(&r)
            } else {
                on_mate.contains(&r) || mate.iter().any(|p| p.distance_xz(m) < away)
            }
        })
        .collect();
    Arc::new(shut)
}

/// The room of a way for the floors' search (by region): its regions and those linked to them that `open` gives true for and
/// `shut` does not (as `threat::costed_corridor`'s room).
fn room(tactics: &Tactics, way: &RegionWay, shut: &[bool], open: impl Fn(u32) -> bool) -> Arc<Vec<bool>> {
    let regions = tactics.regions();
    let mut room = vec![false; regions.len()];
    for &(r, _) in &way.regions {
        room[r as usize] = true;
        for v in regions.out(r).iter().map(|&(v, _)| v).chain(regions.into(r).iter().copied()) {
            if !shut.get(v as usize).copied().unwrap_or(false) && open(v) {
                room[v as usize] = true;
            }
        }
    }
    Arc::new(room)
}

/// The points of `lane` farther than `away` from every point of `other`: the stretch only it walks.
fn own_stretch(lane: &[Vec3], other: &[Vec3], away: f32) -> Vec<Vec3> {
    lane.iter().copied().filter(|p| other.iter().all(|q| q.distance_xz(*p) >= away)).collect()
}

/// Which of two lanes (their own stretches, [`own_stretch`]) a teammate's lane `theirs` walks: the one more of whose own stretch
/// lies within `away` of it; none when it walks neither, or both alike.
fn walks(theirs: &[Vec3], stretches: [&[Vec3]; 2], away: f32) -> Option<usize> {
    let covered = |stretch: &[Vec3]| stretch.iter().filter(|p| theirs.iter().any(|q| q.distance_xz(**p) < away)).count();
    let (a, b) = (covered(stretches[0]), covered(stretches[1]));
    match a.cmp(&b) {
        std::cmp::Ordering::Greater => Some(0),
        std::cmp::Ordering::Less => Some(1),
        std::cmp::Ordering::Equal => None,
    }
}

/// The teammates on each of a walk's two lanes ([`TeamLanes::mates_on`]): those on it now (alive, walking it or standing on its own
/// stretch), and those who died walking it lately (within Roam's `fresh_s` of their death).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Mates {
    now: [u32; 2],
    died: [u32; 2],
}

/// Multiplier on L2's draw weight when at least one teammate is already covering L1
/// (`mates.now[0] > mates.now[1]`) and the walker is not in a grouped push/follow play,
/// spreading teammates onto L2 instead of herding everyone down L1.
const SPLIT_L2_BOOST: f32 = 2.0;

/// Whether `play` is a grouped push/follow play that should stay with teammates rather than
/// receiving an anti-herding split boost onto L2.
fn keeps_with_group(play: Option<super::plays::PlayKind>) -> bool {
    use super::plays::PlayKind;
    play.is_some_and(|kind| match kind {
        PlayKind::Breach | PlayKind::Escort | PlayKind::CoverHuman | PlayKind::Buddy | PlayKind::PairUp => true,
        PlayKind::Roam | PlayKind::Collect | PlayKind::Ambush | PlayKind::Intercept | PlayKind::Sneak | PlayKind::Flank
        | PlayKind::Crossfire | PlayKind::Retreat | PlayKind::HoldExit | PlayKind::LateDenial | PlayKind::GuardLead
        | PlayKind::Trade | PlayKind::Heal | PlayKind::Hunt | PlayKind::Station | PlayKind::Raid | PlayKind::Cut
        | PlayKind::Resupply | PlayKind::TrapSpot | PlayKind::Capture | PlayKind::Contest
        | PlayKind::Grab | PlayKind::Evade | PlayKind::Strike | PlayKind::Prowl | PlayKind::Bring | PlayKind::Sentry | PlayKind::LookInto | PlayKind::Round | PlayKind::Follow | PlayKind::Lead | PlayKind::Carry | PlayKind::Shelter => false,
    })
}

/// The lane forced by teammates now on the walk's lanes ([`Mates::now`]): when L1 is empty
/// while teammates are on L2 (`mates.now[0] == 0 && mates.now[1] > 0`), cover L1 (`Some(false)`);
/// otherwise return `None` so the draw runs (with a split boost toward L2 via [`draw_odds`]
/// when L1 already has more teammates than L2).
fn cover(mates: Mates) -> Option<bool> {
    if mates.now[0] == 0 && mates.now[1] > 0 {
        Some(false)
    } else {
        None
    }
}

/// The draw's odds of L2 (`ratio` its cost over L1's) with no teammate's cover to keep to: L1 weighs 1 and L2 the humans' weight of
/// its bin ([`human_weight`]) within the cap `band`, nothing past it; each times Roam's `death` factor per teammate who died walking
/// it lately (`died`).
#[cfg(test)]
fn odds(ratio: f32, band: f32, died: [u32; 2], death: f32) -> f32 {
    let place = if ratio <= band { human_weight(ratio) } else { 0.0 };
    let weight = |lane: usize| death.powi(died[lane] as i32);
    let (w1, w2) = (weight(0), place * weight(1));
    if w1 + w2 > 0.0 { w2 / (w1 + w2) } else { 0.0 }
}

/// L2 draw probability including the anti-herding split boost ([`SPLIT_L2_BOOST`]) when
/// `split_boost` is true and L1 already has more living teammates than L2 (`mates.now[0] > mates.now[1]`).
fn draw_odds(ratio: f32, band: f32, mates: Mates, death: f32, split_boost: bool) -> f32 {
    let place = if ratio <= band { human_weight(ratio) } else { 0.0 };
    let boost = if split_boost && mates.now[0] > mates.now[1] {
        SPLIT_L2_BOOST
    } else {
        1.0
    };
    let weight = |lane: usize| death.powi(mates.died[lane] as i32);
    let (w1, w2) = (weight(0), place * boost * weight(1));
    if w1 + w2 > 0.0 { w2 / (w1 + w2) } else { 0.0 }
}

/// The life's number for a walk to `goal` (in [0, 1)): one per life and 15 m goal cell.
fn number(life_key: u64, goal: Vec3) -> f32 {
    let cell = |v: f32| (v / CELL_M).floor() as i32 as u32 as u64;
    let walk = ((cell(goal.x) << 32) ^ cell(goal.z)).wrapping_mul(0xD1B5_4A32_D192_ED03);
    super::rng::Rng::new(life_key ^ walk).unit()
}

/// A bot's lane for its walk, held until the walk ends ([`ends_walk`]; a feature of the bot's, reset at a new life), and its
/// pincer ([`super::pincer`]), if its walk is in one.
#[derive(Clone, Debug, Default)]
pub(super) struct LaneHold {
    held: Option<Held>,
    pincer: Option<super::pincer::Pincer>,
    /// [pincer] The goal cell a flank lane was last refused for (none within the caps): not tried again for a goal near it (a new
    /// life forgets it).
    refused: Option<Vec3>,
    /// [pincer] A pincer under way that its walk's end took, and why (for its line, [`Self::take_ended`]).
    ended: Option<(super::pincer::Pincer, RouteEnd)>,
}

#[derive(Clone, Debug)]
struct Held {
    /// The goal the walk goes to now (moved with each replan).
    goal: Vec3,
    /// What was drawn: L1 (none), or L2.
    lane: Option<Second>,
}

/// A held L2: the regions it keeps out of, and its route's cap.
#[derive(Clone, Debug)]
struct Second {
    shut: Arc<Vec<bool>>,
    cap: Cap,
}

/// The most an L2 route may ask, against L1 on the regions: its length at most `metres` (the band times L1's cost: the true
/// cost's cap), its leaps ([`route_leaps`]) no more than L1's leap links (`leaps`, [`RegionWay::leaps`]). A route over either is not walked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cap {
    metres: f32,
    leaps: u32,
}

impl Cap {
    /// Whether a route of `length` m making `jumps` leaps is over it.
    pub(super) fn over(&self, length: f32, jumps: u32) -> bool {
        length > self.metres || jumps > self.leaps
    }
}

/// Where the floors' search of an L2 walk keeps to: the room of its way on the regions (`RouteFilter::keeping_to`), and its route's
/// cap.
#[derive(Clone, Debug)]
pub(super) struct Room {
    pub(super) regions: Arc<Vec<bool>>,
    pub(super) cap: Cap,
}

/// What a replan does with the lane ([`LaneHold::replan`]).
#[derive(Clone, Debug)]
pub(super) enum Replan {
    /// A new walk: draw, if it is long.
    Draw,
    /// The walk's lane is held: L1 (the plain search), or L2 (its way kept out of these regions).
    Held(Option<Arc<Vec<bool>>>),
}

impl super::features::Feature for LaneHold {
    fn new_life(&mut self, _life: &super::features::Life) {
        let Self { held, pincer, refused, ended } = self;
        *held = None;
        *pincer = None;
        *refused = None;
        *ended = None;
    }
}

impl LaneHold {
    /// A replan for `goal`: a draw for a new walk; else the walk's held lane, its goal moved to `goal`. A replan for danger
    /// (`danger`) holds L1 for the walk and draws nothing.
    pub(super) fn replan(&mut self, goal: Vec3, danger: bool) -> Replan {
        match self.held.as_mut() {
            Some(held) => {
                held.goal = goal;
                if danger {
                    held.lane = None;
                }
                Replan::Held(held.lane.as_ref().map(|second| second.shut.clone()))
            }
            None if danger => {
                self.held = Some(Held { goal, lane: None });
                Replan::Held(None)
            }
            None => Replan::Draw,
        }
    }

    /// The walk to `goal` was drawn: L1 (`lane` none) or L2 (the regions it keeps out of, and its route's cap).
    fn drawn(&mut self, goal: Vec3, lane: Option<(Arc<Vec<bool>>, Cap)>) {
        self.held = Some(Held { goal, lane: lane.map(|(shut, cap)| Second { shut, cap }) });
    }

    /// The route ended for `why`: the walk's lane goes with the walk ([`ends_walk`]), and its pincer (one under way kept for its
    /// line, [`Self::take_ended`]). The stage is on the walk's route: the hold keeps the route, nothing ends there.
    pub(super) fn route_ended(&mut self, why: RouteEnd) {
        if ends_walk(why) {
            self.held = None;
            if let Some(p) = self.pincer.take().filter(|p| p.phase != super::pincer::Phase::In) {
                self.ended = Some((p, why));
            }
        }
    }

    /// [pincer] The pincer under way its walk's end took, and why: once.
    pub(super) fn take_ended(&mut self) -> Option<(super::pincer::Pincer, RouteEnd)> {
        self.ended.take()
    }

    /// [pincer] No flank lane within the caps for its walk to `goal`.
    fn pincer_refused(&mut self, goal: Vec3) {
        self.refused = Some(goal);
    }

    /// [pincer] Whether a pairing was refused for its walk to a goal within `away_m` of `goal`.
    fn refused_for(&self, goal: Vec3, away_m: f32) -> bool {
        self.refused.is_some_and(|r| r.distance_xz(goal) <= away_m)
    }

    /// Its walk's pincer, if any.
    pub(super) fn pincer(&self) -> Option<super::pincer::Pincer> {
        self.pincer
    }

    /// Its walk held is in the pincer `p` from now (its lane as drawn: the flank's, or its own).
    pub(super) fn start_pincer(&mut self, p: super::pincer::Pincer) {
        if self.held.is_some() {
            self.pincer = Some(p);
        }
    }

    /// Its pincer's phase is `phase` from now.
    pub(super) fn pincer_phase(&mut self, phase: super::pincer::Phase) {
        if let Some(p) = self.pincer.as_mut() {
            p.phase = phase;
        }
    }

    /// [pincer] The goal of its held walk now, if any.
    pub(super) fn held_goal(&self) -> Option<Vec3> {
        self.held.as_ref().map(|held| held.goal)
    }

    /// Whether it walks a held walk now, and on L2.
    pub(super) fn walking(&self) -> Option<bool> {
        self.held.as_ref().map(|held| held.lane.is_some())
    }

    /// A held L2's room from where the bot is now: its route's cap from there.
    pub(super) fn capped(&mut self, cap: Cap) {
        if let Some(second) = self.held.as_mut().and_then(|held| held.lane.as_mut()) {
            second.cap = cap;
        }
    }

    /// The cap of a held L2's route (`length` m, `jumps` jumps, to a goal within `away_m` of the walk's) when the route is over it.
    pub(super) fn over_cap(&self, goal: Vec3, length: f32, jumps: u32, away_m: f32) -> Option<Cap> {
        let held = self.held.as_ref().filter(|held| held.goal.distance_xz(goal) <= away_m)?;
        held.lane.as_ref().map(|second| second.cap).filter(|cap| cap.over(length, jumps))
    }

    /// Whether it holds L2 for a goal within `away_m` of `goal`.
    pub(super) fn second_for(&self, goal: Vec3, away_m: f32) -> bool {
        self.held.as_ref().is_some_and(|held| held.lane.is_some() && held.goal.distance_xz(goal) <= away_m)
    }

    /// The held L2 had no way (a region link the body's reach refuses), or its route was over the cap: L1 for the walk from now.
    pub(super) fn drop_lane(&mut self) {
        if let Some(held) = self.held.as_mut() {
            held.lane = None;
        }
    }
}

/// A team's lanes walked now, and walked by teammates who died on them lately (a feature of the team's).
#[derive(Clone, Debug, Default)]
pub(super) struct TeamLanes {
    claims: Vec<Claim>,
    /// Active coordinated double-swing objectives (`Push::Commit` / `TdmStrike::Commit`) keyed by member place.
    swing: Vec<(Place, super::pincer::Objective)>,
}

#[derive(Clone, Debug)]
struct Claim {
    who: Place,
    /// The walk's two lanes' points (L2's empty for a walk of one lane).
    lanes: Arc<[Vec<Vec3>; 2]>,
    /// Whether it walks L2.
    second: bool,
    /// When its walker was first seen dead with the walk under way.
    died: Option<u32>,
    /// [pincer] What the walk is for: its play, its goal and its objective.
    play: Option<super::plays::PlayKind>,
    goal: Vec3,
    objective: Option<super::pincer::Objective>,
    /// [pincer] Its route as its walker publishes it ([`Ahead`]).
    ahead: Option<Ahead>,
    /// [pincer] Whether its walker has a target now (no pairing with a walker in a fight).
    fighting: bool,
    /// [pincer] Its pincer: the teammate, and where it is.
    pincer: Option<Paired>,
}

/// [pincer] A walk's route as its walker publishes it for a teammate's pincer: the metres left to its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Ahead {
    pub(super) to_end_m: f32,
}

/// [pincer] A claim's pincer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Paired {
    pub(super) mate: Place,
    pub(super) state: super::pincer::Shared,
}

/// [pincer] What a walk knows of its claim for a pincer: its play, goal and objective.
#[derive(Clone, Copy, Debug, PartialEq)]
struct WalkFor {
    play: Option<super::plays::PlayKind>,
    goal: Vec3,
    objective: Option<super::pincer::Objective>,
}

impl Claim {
    fn points(&self) -> &[Vec3] {
        &self.lanes[usize::from(self.second)]
    }
}

impl TeamLanes {
    /// `who`'s walk at `time` (`walking`: a walk held, and whether on L2; none: no walk), with `alive` the team's living bodies: its
    /// claim follows the walk's lane, or goes with the walk; a claim under way whose walker is not alive died then; a death is kept
    /// `keep_ms`.
    pub(super) fn walking(&mut self, who: Place, walking: Option<bool>, time: u32, keep_ms: u32, alive: impl Fn(Place) -> bool) {
        for claim in self.claims.iter_mut().filter(|c| c.died.is_none()) {
            if claim.who != who && !alive(claim.who) {
                claim.died = Some(time);
            }
        }
        match walking {
            Some(second) => {
                for claim in self.claims.iter_mut().filter(|c| c.who == who && c.died.is_none()) {
                    claim.second = second;
                }
            }
            None => self.claims.retain(|c| c.who != who || c.died.is_some()),
        }
        self.claims.retain(|c| c.died.is_none_or(|died| time <= died.saturating_add(keep_ms)));
    }

    /// `who` walks `lanes` (`second`: on L2) from now, for `walk` (its claim under way before is replaced).
    fn claim(&mut self, who: Place, lanes: Arc<[Vec<Vec3>; 2]>, second: bool, walk: WalkFor) {
        self.claims.retain(|c| c.who != who || c.died.is_some());
        self.claims.push(Claim {
            who,
            lanes,
            second,
            died: None,
            play: walk.play,
            goal: walk.goal,
            objective: walk.objective,
            ahead: None,
            fighting: false,
            pincer: None,
        });
    }

    fn live(&self, who: Place) -> Option<&Claim> {
        self.claims.iter().find(|c| c.who == who && c.died.is_none())
    }

    fn live_mut(&mut self, who: Place) -> Option<&mut Claim> {
        self.claims.iter_mut().find(|c| c.who == who && c.died.is_none())
    }

    /// [pincer] `who`'s walk's route facts (`ahead`, when it has a route), and whether its walker has a target, as it walks it.
    pub(super) fn publish(&mut self, who: Place, ahead: Option<Ahead>, fighting: bool) {
        if let Some(c) = self.live_mut(who) {
            c.ahead = ahead.or(c.ahead);
            c.fighting = fighting;
        }
    }

    /// [pincer] Whether `who` has a claim under way.
    pub(super) fn claimed(&self, who: Place) -> bool {
        self.live(who).is_some()
    }

    /// Update active coordinated double-swing objectives for members currently in `Push::Commit` or `TdmStrike::Commit`.
    pub(super) fn set_swing(&mut self, swing: impl IntoIterator<Item = (Place, super::pincer::Objective)>) {
        self.swing.clear();
        self.swing.extend(swing);
    }

    /// Coordinated double-swing objective for `who`, if currently active in `Push::Commit` or `TdmStrike::Commit`.
    pub(super) fn swing_of(&self, who: Place) -> Option<super::pincer::Objective> {
        self.swing.iter().find(|&&(p, _)| p == who).map(|&(_, obj)| obj)
    }

    /// Pincer hold cap (ms) for `who`'s active claimed walk (`SWING_HOLD_CAP_MS` for `Strike`/`Push`, else `HOLD_CAP_MS`).
    pub(super) fn hold_cap_ms(&self, who: Place) -> u32 {
        self.live(who)
            .and_then(|c| c.objective)
            .map_or(super::pincer::HOLD_CAP_MS, super::pincer::Objective::cap_ms)
    }

    /// [pincer] A teammate's walk (not `who`'s) under way to the same objective as `objective` (`same`), of a pincer's play, in no
    /// pincer yet, its route published, its walker in no fight: its walker, goal, route facts and the lane it walks.
    fn pincer_mate(&self, who: Place, same: impl Fn(super::pincer::Objective) -> bool) -> Option<(Place, Vec3, Ahead, Vec<Vec3>)> {
        self.claims
            .iter()
            .filter(|c| {
                c.who != who
                    && c.died.is_none()
                    && c.pincer.is_none()
                    && !c.fighting
                    && c.play
                        .is_some_and(|k| super::pincer::plays_objective(k, c.objective))
            })
            .find_map(|c| c.objective.filter(|o| same(*o)).and(c.ahead).map(|a| (c.who, c.goal, a, c.points().to_vec())))
    }

    /// [pincer] `first` and `second` in one pincer, both walking to their stages. Both claims must be under way.
    fn pair(&mut self, first: Place, second: Place) {
        use super::pincer::Shared;
        for (who, mate) in [(first, second), (second, first)] {
            if let Some(c) = self.live_mut(who) {
                c.pincer = Some(Paired { mate, state: Shared::Walking });
            }
        }
    }

    /// [pincer] `who`'s claim's pincer, if any.
    pub(super) fn paired(&self, who: Place) -> Option<Paired> {
        self.live(who).and_then(|c| c.pincer)
    }

    /// [pincer] `who`'s pincer's state is `state` from now.
    pub(super) fn share(&mut self, who: Place, state: super::pincer::Shared) {
        if let Some(p) = self.live_mut(who).and_then(|c| c.pincer.as_mut()) {
            p.state = state;
        }
    }

    /// [pincer] Where `who`'s teammate in its pincer is: its state, or gone (its claim ended, its walker dead, or no pincer).
    pub(super) fn mate_state(&self, who: Place) -> super::pincer::Shared {
        use super::pincer::Shared;
        self.paired(who)
            .and_then(|p| self.live(p.mate).and_then(|c| c.pincer).filter(|q| q.mate == who))
            .map_or(Shared::Gone, |q| q.state)
    }

    /// The teammates (not `who`) on each of two lanes (their own stretches) of a walk to `goal`: now, each living one of `bodies`
    /// whose walk's claim goes to a goal within `away_m` of `goal`, on the lane its claim walks ([`walks`]); died, each claim whose
    /// walker died within `keep_ms` of `time`.
    #[allow(clippy::too_many_arguments, reason = "one ask of the claims: the walk, its two lanes and the clock go no further together")]
    fn mates_on(&self, who: Place, goal: Vec3, stretches: [&[Vec3]; 2], away_m: f32, time: u32, keep_ms: u32, bodies: &[Place]) -> Mates {
        let mut mates = Mates::default();
        for &mate in bodies.iter().filter(|&&mate| mate != who) {
            let claimed = self
                .claims
                .iter()
                .find(|c| c.who == mate && c.died.is_none() && c.goal.distance_xz(goal) <= away_m)
                .and_then(|c| walks(c.points(), stretches, away_m));
            if let Some(lane) = claimed {
                mates.now[lane] += 1;
            }
        }
        for claim in self.claims.iter().filter(|c| c.who != who) {
            if let Some(died) = claim.died
                && time <= died.saturating_add(keep_ms)
                && let Some(lane) = walks(claim.points(), stretches, away_m)
            {
                mates.died[lane] += 1;
            }
        }
        mates
    }
}

/// The draw's verdict on a long walk, for its line and the walk.
#[derive(Clone, Debug)]
enum Verdict {
    /// No second lane: why (no room off the ends, no way, over the band, more exposed).
    One(&'static str),
    /// Two lanes: L2's cost, the teammates on each; the lane their cover gave (`cover`), or the odds of L2 and the number drawn;
    /// `second` when L2 was taken; `swapped` when the regions' ranking was swapped (L1 the cheaper between the walk's ends).
    Two { c2: f32, mates: Mates, cover: bool, odds: f32, number: f32, second: bool, swapped: bool },
}

/// Why a walk has no second lane ([`Verdict::One`]).
const NO_PLATEAU: &str = "no plateau lane";
const OVER_BAND: &str = "over the band";
const MORE_EXPOSED: &str = "more exposed";

/// [plateau] The draw line's tail: the plateaus found and the second lane's via region (none kept: `-`).
fn plateau_note((plateaus, via): (usize, Option<Vec3>)) -> String {
    let via = via.map_or("-".to_owned(), |v| format!("({:.1}, {:.1})", v.x, v.z));
    format!("; plateaus {plateaus}, via {via}")
}

/// The nav line of a drawn walk: `nav: lane draw: <play> to (x, z): C1 m, <verdict>`.
fn line(play: impl std::fmt::Debug, goal: Vec3, c1: f32, verdict: &Verdict) -> String {
    let head = format!("{}lane draw: {play:?} to ({:.1}, {:.1}): C1 {c1:.1} m", super::nav_log::PREFIX, goal.x, goal.z);
    match verdict {
        Verdict::One(why) => format!("{head}, one lane ({why}), walks L1"),
        Verdict::Two { c2, mates, cover, odds, number, second, swapped } => {
            let how = if *cover { "with the mates".to_string() } else { format!("p(L2) {odds:.3}, drew {number:.3}") };
            format!(
                "{head}, C2 {c2:.1} m ({:.3}){}, mates now L1 {} L2 {}, died L1 {} L2 {}, {how}: walks {} (rank {}), {:.1} m",
                c2 / c1.max(0.1),
                if *swapped { ", swapped" } else { "" },
                mates.now[0],
                mates.now[1],
                mates.died[0],
                mates.died[1],
                if *second { "L2" } else { "L1" },
                if *second { 2 } else { 1 },
                if *second { *c2 } else { c1 },
            )
        }
    }
}

/// What the drive knows of a new walk, for [`draw`] and [`held_room`].
pub(super) struct Walk<'a> {
    /// The start's and the goal's floors.
    pub(super) ends: (NodeId, NodeId),
    pub(super) goal: Vec3,
    pub(super) time: u32,
    /// Whether a region is open to the plain search (`Tactics::region_allowed_from` and the filter's).
    pub(super) open: &'a dyn Fn(u32) -> bool,
    /// [pincer] The play and the objective it walks for.
    pub(super) play: Option<super::plays::PlayKind>,
    pub(super) objective: Option<super::pincer::Objective>,
}

impl Walk<'_> {
    fn walk_for(&self) -> WalkFor {
        WalkFor { play: self.play, goal: self.goal, objective: self.objective }
    }
}

/// A new walk's lane ([module](self)): L1 and L2 on the regions, one taken, held for the walk, claimed for the team and logged
/// (a walk not over `set.long_m` on the regions, or with no way there: L1 held, no line). The room the floors' search keeps to:
/// L2's when taken, else none (the plain search).
#[allow(clippy::too_many_arguments, reason = "the new walk is one argument already (`Walk`); the bot, what it sees and the team's lanes are each their own")]
pub(super) fn draw(
    bot: &mut super::Bot,
    me: &super::view::PlaceView,
    view: &super::view::MatchView,
    tactics: &Tactics,
    tuning: &super::tuning::Tuning,
    set: &LaneDrawTuning,
    walk: Walk<'_>,
    lanes: &mut TeamLanes,
) -> Option<Room> {
    let (grid, regions) = (&tactics.world.grid, tactics.regions());
    let (away, band) = (set.away_m.get(), set.band.get());
    let (from, to) = (regions.of(walk.ends.0), regions.of(walk.ends.1));
    let ends = [grid.position(walk.ends.0), grid.position(walk.ends.1)];
    // The ways' costs between the walk's own ends (`RegionWay::cost_between`).
    let first = region_way(tactics, from, to, walk.open).map(|first| {
        let c1 = first.cost_between(tactics, ends[0], ends[1]);
        (first, c1)
    });
    // [pincer] A teammate's walk to the same objective: the flank lane, when one is within the caps,
    // or the zero-A* fast-path when Bot B's goal approach is already >= 30 deg apart on a swing.
    if let Some((way, c1)) = first.as_ref()
        && let Some(room) = flank(bot, me, view, tactics, set, &walk, lanes, way, *c1)
    {
        return room;
    }
    let long = first.as_ref().is_some_and(|&(_, c1)| c1 > set.long_m.get());
    // [pincer] A short walk of a pincer's play is claimed too (its one lane), for a teammate's flank to pair with.
    let short = (!long
        && walk
            .play
            .is_some_and(|k| super::pincer::plays_objective(k, walk.objective))
        && walk.objective.is_some())
        .then(|| first.as_ref().map_or_else(|| vec![ends[0], ends[1]], |(way, _)| way.points(tactics)));
    let Some((mut first, mut c1)) = first.filter(|_| long) else {
        bot.features.lane.drawn(walk.goal, None);
        if let Some(points) = short {
            lanes.claim(bot.place, Arc::new([points, Vec::new()]), false, walk.walk_for());
        }
        return None;
    };
    let num = |number| tuning.number(number);
    let (death, keep_ms) = (num(super::plays::roam::n::DEATH_FACTOR), (num(super::plays::roam::n::FRESH_S) * 1000.0) as u32);
    // [plateau] The second way off a first: the plateau method's ([`plateau_way`]), its cost between the ends and the regions it
    // keeps out of (all but its room); the plateaus counted and its via, for the line.
    let mut plateaus = (0, None);
    let mut second_of = |first: &RegionWay| {
        let (n, kept) = plateau_way(tactics, from, to, walk.open, first, ends, LANE_TEST_M);
        plateaus = (n, kept.as_ref().map(|k| grid.position(regions.middle(k.2))));
        let (way, c2, _) = kept.ok_or(NO_PLATEAU)?;
        let shut = outside(tactics, &way);
        Ok::<_, &'static str>((way, c2, shut))
    };
    let mut points1 = first.points(tactics);
    let mut second = second_of(&first);
    // L1 the cheaper between the walk's ends: the regions' ranking from the end regions' middles swapped, the second way searched
    // again off the new first.
    let mut swapped = false;
    if let Ok((way, c2, _)) = &second
        && *c2 < c1
    {
        (first, c1) = (way.clone(), *c2);
        points1 = first.points(tactics);
        second = second_of(&first);
        swapped = true;
    }
    // Metres of a way's links into the regions the team's held shooters see (none known: 0).
    let exposed = |way: &RegionWay| {
        if !bot.dangers.threat.is_empty() { way.metres_into(|r| bot.dangers.threat.region(r)) } else { 0.0 }
    };
    let leaps1 = first.leaps(tactics);
    let second = second.and_then(|(way, c2, shut)| {
        if c2 > band * c1 {
            Err(OVER_BAND)
        } else if exposed(&way) > exposed(&first) {
            Err(MORE_EXPOSED)
        } else {
            Ok((way, c2, shut))
        }
    });
    let play = bot.playing.assignment.as_ref().map(|a| a.kind);
    let (verdict, lane, lanes_walked) = match second {
        Err(why) => (Verdict::One(why), None, Arc::new([points1, Vec::new()])),
        Ok((way, c2, shut)) => {
            let points2 = way.points(tactics);
            let stretches = [own_stretch(&points1, &points2, away), own_stretch(&points2, &points1, away)];
            let living: Vec<Place> = view.mates_of(me.scope()).map(|p| p.place).collect();
            let mates = lanes.mates_on(bot.place, walk.goal, [&stretches[0], &stretches[1]], away, walk.time, keep_ms, &living);
            let (number, covered) = (number(bot.life.life_key, walk.goal), cover(mates));
            let split_boost = !keeps_with_group(play);
            let (odds, second) = match covered {
                Some(second) => (if second { 1.0 } else { 0.0 }, second),
                None => {
                    let odds = draw_odds(c2 / c1.max(0.1), band, mates, death, split_boost);
                    (odds, number < odds)
                }
            };
            let verdict = Verdict::Two { c2, mates, cover: covered.is_some(), odds, number, second, swapped };
            (verdict, second.then_some((way, shut)), Arc::new([points1, points2]))
        }
    };
    bot.logs.nav_log.push(super::nav_log::Kind::Lane, walk.time, format!("{}{}", line(play, walk.goal, c1, &verdict), plateau_note(plateaus)));
    let cap = Cap { metres: band * c1, leaps: leaps1 };
    match lane {
        Some((way, shut)) => {
            let room = Room { regions: room(tactics, &way, &shut, walk.open), cap };
            bot.features.lane.drawn(walk.goal, Some((shut, cap)));
            lanes.claim(bot.place, lanes_walked, true, walk.walk_for());
            Some(room)
        }
        None => {
            bot.features.lane.drawn(walk.goal, None);
            lanes.claim(bot.place, lanes_walked, false, walk.walk_for());
            None
        }
    }
}

/// [pincer] The flank of a new walk ([`super::pincer`]): with a teammate's walk under way to the same objective (a pincer's play,
/// no carrier, neither in a fight, more than the hold's cap of the round left), a lane off the teammate's lane all the way in
/// ([`shut_flank`]) within the lane draw's caps on its own L1 (`first`, `c1`: the band on its cost, no more leaps), and the two
/// arrivals within the cap of each other: held as its L2 for the walk, claimed, the two paired, logged. None (the draw goes on)
/// with no teammate, or with a refusal logged: a goal with no flank lane within the caps is remembered (not tried again for it).
#[allow(clippy::too_many_arguments, reason = "`draw`'s own arguments and its first lane, for its one call")]
fn flank(
    bot: &mut super::Bot,
    me: &super::view::PlaceView,
    view: &super::view::MatchView,
    tactics: &Tactics,
    set: &LaneDrawTuning,
    walk: &Walk<'_>,
    lanes: &mut TeamLanes,
    first: &RegionWay,
    c1: f32,
) -> Option<Option<Room>> {
    use super::pincer::{self, Phase, Pincer};
    let (away, band) = (set.away_m.get(), set.band.get());
    let objective = walk.objective?;
    let kind = walk.play.filter(|&k| pincer::plays_objective(k, Some(objective)))?;
    let cap_ms = objective.cap_ms();
    if !view.objective().free_for_a_job(me)
        || bot.reflex.target().is_some()
        || view.time.ends_within(cap_ms)
        || bot.features.lane.refused_for(walk.goal, away)
    {
        return None;
    }
    let enemy_at = |p: Place| view.enemies_of(me.side).find(|e| e.place == p).map(|e| e.feet);
    let near = |a: Place, b: Place| enemy_at(a).zip(enemy_at(b)).is_some_and(|(x, y)| x.distance_xz(y) <= pincer::CLUSTER_M);
    let (mate, mate_goal, ahead, mate_lane) = lanes.pincer_mate(bot.place, |o| objective.same(o, near, away))?;
    let (grid, regions) = (&tactics.world.grid, tactics.regions());
    let (from, to) = (regions.of(walk.ends.0), regions.of(walk.ends.1));
    let ends = [grid.position(walk.ends.0), grid.position(walk.ends.1)];
    let leaps1 = first.leaps(tactics);
    // Zero-A* fast-path for Strike / Push double-swings when Bot B's goal approach is already >= 30 deg apart.
    if objective.is_swing() {
        let mate_start = view
            .place(mate)
            .map(|p| p.feet)
            .or_else(|| mate_lane.first().copied());
        if let Some(mate_start) = mate_start
            && pincer::apart_deg(
                pincer::bearing_in(ends[0], walk.goal),
                pincer::bearing_in(mate_start, mate_goal),
            ) >= pincer::SWING_APART_DEG
        {
            let gap_s = (c1 - ahead.to_end_m).abs() / pincer::SPEED_MPS;
            if gap_s * 1000.0 > cap_ms as f32 {
                let why = format!("arrivals {gap_s:.1} s apart: {c1:.1} m against b{mate}'s {:.1} m", ahead.to_end_m);
                bot.logs.nav_log.push(super::nav_log::Kind::Lane, walk.time, pincer::lines::shared(kind, mate, &why));
                return None;
            }
            bot.features.lane.drawn(walk.goal, None);
            lanes.claim(bot.place, Arc::new([first.points(tactics), Vec::new()]), false, walk.walk_for());
            lanes.pair(mate, bot.place);
            bot.features.lane.start_pincer(Pincer {
                mate,
                goal: walk.goal,
                phase: Phase::ToStage { found: None },
                flank: false,
                since: walk.time,
            });
            let line = pincer::lines::paired(kind, mate, walk.goal, (c1, leaps1), (c1, leaps1), ahead.to_end_m, gap_s);
            bot.logs.nav_log.push(super::nav_log::Kind::Lane, walk.time, line);
            return Some(None);
        }
    }
    let shut = shut_flank(tactics, &mate_lane, ends, to, set);
    let way = region_way(tactics, from, to, |r| !shut[r as usize] && (walk.open)(r))
        .map(|way| {
            let cf = way.cost_between(tactics, ends[0], ends[1]);
            let leaps = way.leaps(tactics);
            (way, cf, leaps)
        })
        .filter(|&(_, cf, leaps)| cf <= band * c1 && leaps <= leaps1);
    let Some((way, cf, leaps)) = way else {
        bot.features.lane.pincer_refused(walk.goal);
        let why = format!("no flank lane within the caps: {:.1} m, {leaps1} leaps", band * c1);
        bot.logs.nav_log.push(super::nav_log::Kind::Lane, walk.time, pincer::lines::shared(kind, mate, &why));
        return None;
    };
    let gap_s = (cf - ahead.to_end_m).abs() / pincer::SPEED_MPS;
    if gap_s * 1000.0 > cap_ms as f32 {
        let why = format!("arrivals {gap_s:.1} s apart: {cf:.1} m against b{mate}'s {:.1} m", ahead.to_end_m);
        bot.logs.nav_log.push(super::nav_log::Kind::Lane, walk.time, pincer::lines::shared(kind, mate, &why));
        return None;
    }
    let cap = Cap { metres: band * c1, leaps: leaps1 };
    let room = Room { regions: room(tactics, &way, &shut, walk.open), cap };
    bot.features.lane.drawn(walk.goal, Some((shut, cap)));
    lanes.claim(bot.place, Arc::new([first.points(tactics), way.points(tactics)]), true, walk.walk_for());
    lanes.pair(mate, bot.place);
    bot.features.lane.start_pincer(Pincer { mate, goal: walk.goal, phase: Phase::ToStage { found: None }, flank: true, since: walk.time });
    let line = pincer::lines::paired(kind, mate, walk.goal, (cf, leaps), (c1, leaps1), ahead.to_end_m, gap_s);
    bot.logs.nav_log.push(super::nav_log::Kind::Lane, walk.time, line);
    Some(Some(room))
}

/// A held L2's room from where the bot is now (`walk.ends`) to the walk's goal now: its way on the regions kept out of `shut`, its
/// cap from L1 there; none with no way there.
pub(super) fn held_room(tactics: &Tactics, shut: &[bool], band: f32, walk: &Walk<'_>) -> Option<Room> {
    let regions = tactics.regions();
    let (from, to) = (regions.of(walk.ends.0), regions.of(walk.ends.1));
    let first = region_way(tactics, from, to, walk.open)?;
    let open = |r: u32| !shut.get(r as usize).copied().unwrap_or(false) && (walk.open)(r);
    let way = region_way(tactics, from, to, open)?;
    let grid = &tactics.world.grid;
    let c1 = first.cost_between(tactics, grid.position(walk.ends.0), grid.position(walk.ends.1));
    Some(Room { regions: room(tactics, &way, shut, walk.open), cap: Cap { metres: band * c1, leaps: first.leaps(tactics) } })
}

/// The leaps a floors' route makes: its legs that are one link of the grid's other than a walk (a jump, a gap's or a drop: the
/// planner's route has a corner at each end of every such link, `path::pull`).
pub(super) fn route_leaps(route: &super::path::Route, grid: &mapdata::WalkGrid) -> u32 {
    use mapdata::grid::LinkKind;
    route.points().windows(2).filter(|w| grid.links(w[0].node).any(|(to, kind)| to == w[1].node && kind != LinkKind::Walk)).count() as u32
}

/// The nav line of an L2 route over its cap: `nav: lane draw: L2 to (x, z) over its cap: L m against C m, J leaps against L1's K,
/// walks L1`.
pub(super) fn over_cap_line(goal: Vec3, length: f32, jumps: u32, cap: Cap) -> String {
    format!(
        "{}lane draw: L2 to ({:.1}, {:.1}) over its cap: {length:.1} m against {:.1} m, {jumps} leaps against L1's {}, walks L1",
        super::nav_log::PREFIX,
        goal.x,
        goal.z,
        cap.metres,
        cap.leaps
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::side::Side;

    /// A man on a way that turns: his metres to each point ahead, and the point so many metres on.
    #[test]
    fn a_ways_metres_are_counted_from_the_man_on_it() {
        let [him, turn, home] = [(2.0, 0.0), (10.0, 0.0), (10.0, 20.0)].map(|(x, z)| Vec3::new(x, 0.0, z));
        let way = WayThrough { cost: 30.0, points: vec![Vec3::ZERO, turn] };
        assert_eq!(way.ahead(him, home).collect::<Vec<_>>(), [(8.0, turn), (28.0, home)], "none behind him");
        let at = |metres| way.point_ahead(him, home, metres);
        assert_eq!([at(0.0), at(4.0), at(8.0), at(13.0)], [him, Vec3::new(6.0, 0.0, 0.0), turn, Vec3::new(10.0, 0.0, 5.0)].map(Some));
        assert_eq!(at(28.5), None, "past its end");
    }

    /// The odds are the humans' bins as measured: each bin's weight is its legs over the first bin's, the cap cuts them, and deaths
    /// weigh a lane down.
    #[test]
    fn the_odds_are_the_humans_bins_within_the_cap_and_fall_with_deaths() {
        let none = [0, 0];
        let p = |w: f32| w / (1.0 + w);
        for (k, &legs) in HUMAN_LEGS.iter().enumerate() {
            let w = legs as f32 / 870.0;
            for ratio in [1.0 + 0.05 * k as f32 + 0.01, 1.0 + 0.05 * (k + 1) as f32 - 0.01] {
                assert!((human_weight(ratio) - w).abs() < 1e-6, "bin {k} at {ratio}");
                assert!((odds(ratio, 1.5, none, 0.4) - p(w)).abs() < 1e-6, "bin {k} at {ratio}");
            }
        }
        assert_eq!(human_weight(1.0), 1.0, "at L1's cost: the first bin");
        assert_eq!(human_weight(0.9), 1.0);
        assert_eq!(human_weight(1.51), 0.0, "past the table");
        // Equal cost: even. The cap cuts the bins past it.
        assert!((odds(1.0, 1.15, none, 0.4) - 0.5).abs() < 1e-6);
        assert!((odds(1.12, 1.15, none, 0.4) - p(529.0 / 870.0)).abs() < 1e-6);
        assert_eq!(odds(1.17, 1.15, none, 0.4), 0.0, "past the cap: never");
        assert!((odds(1.17, 1.3, none, 0.4) - p(295.0 / 870.0)).abs() < 1e-6);
        assert!((odds(1.22, 1.3, none, 0.4) - p(355.0 / 870.0)).abs() < 1e-6, "as measured: more legs at +20-25 % than at +15-20 %");
        // A mate who died on L1 makes L2 likelier, one on L2 less; one on each: as none.
        let alone = odds(1.07, 1.15, none, 0.4);
        assert!(odds(1.07, 1.15, [1, 0], 0.4) > alone && odds(1.07, 1.15, [0, 1], 0.4) < alone);
        assert!((odds(1.07, 1.15, [1, 1], 0.4) - alone).abs() < 1e-6);
    }

    #[test]
    fn the_mates_on_a_lane_now_cover_empty_l1_and_split_boost_onto_l2() {
        let m = |now: [u32; 2]| Mates { now, died: [0, 0] };
        assert_eq!(cover(m([0, 0])), None);
        assert_eq!(cover(m([1, 1])), None);
        // L1 empty with a mate on L2: covers L1.
        assert_eq!(cover(m([0, 1])), Some(false));
        assert_eq!(cover(m([0, 2])), Some(false));
        // L1 already covered: does not force L1; instead gives a split boost onto L2 for non-pushing walkers.
        assert_eq!(cover(m([1, 0])), None);
        assert_eq!(cover(m([2, 1])), None);
        // Deaths do not force a lane: they weigh the draw.
        assert_eq!(cover(Mates { now: [0, 0], died: [3, 0] }), None);

        let base = odds(1.12, 1.42, [0, 0], 0.4);
        let boosted = draw_odds(1.12, 1.42, m([1, 0]), 0.4, true);
        let grouped = draw_odds(1.12, 1.42, m([1, 0]), 0.4, false);
        assert!(boosted > base, "L1 covered -> split boost toward L2 ({boosted} vs {base})");
        assert!((grouped - base).abs() < 1e-6, "grouped push/follow plays keep base odds");
        assert!(keeps_with_group(Some(super::super::plays::PlayKind::Breach)));
        assert!(!keeps_with_group(Some(super::super::plays::PlayKind::Collect)));
        // Over band cap: still 0 even with split boost.
        assert_eq!(draw_odds(1.45, 1.42, m([2, 0]), 0.4, true), 0.0);
    }

    #[test]
    fn a_life_draws_one_number_a_walk() {
        let b = Vec3::new(200.0, 0.0, 50.0);
        let n = number(7, b);
        assert!((0.0..1.0).contains(&n));
        assert_eq!(n, number(7, b + Vec3::new(1.0, 0.0, 1.0)), "the same goal cell: the same number");
        assert_ne!(n, number(8, b), "another life");
        assert_ne!(n, number(7, Vec3::new(10.0, 0.0, 10.0)), "another goal");
        // Spread: the numbers of many lives are about uniform.
        let below = (0..1000u64).filter(|&k| number(k.wrapping_mul(0x9E37_79B9_7F4A_7C15), b) < 0.5).count();
        assert!((400..600).contains(&below), "{below}");
    }

    #[test]
    fn a_held_lane_lasts_the_walk_and_danger_turns_it_to_l1() {
        let mut hold = LaneHold::default();
        let goal = Vec3::new(100.0, 0.0, 0.0);
        assert!(matches!(hold.replan(goal, false), Replan::Draw));
        assert_eq!(hold.walking(), None);
        let shut = Arc::new(vec![true, false]);
        hold.drawn(goal, Some((shut.clone(), Cap { metres: 115.0, leaps: 0 })));
        assert_eq!(hold.walking(), Some(true));
        // The goal moves, a little or far: L2 held, no draw.
        assert!(matches!(hold.replan(goal + Vec3::new(5.0, 0.0, 0.0), false), Replan::Held(Some(_))));
        assert!(matches!(hold.replan(Vec3::new(0.0, 0.0, 100.0), false), Replan::Held(Some(_))));
        // Endings of the same walk keep it.
        for why in [RouteEnd::Replanned, RouteEnd::Off, RouteEnd::JumpFailed, RouteEnd::NoProgress, RouteEnd::TrapAhead] {
            hold.route_ended(why);
            assert_eq!(hold.walking(), Some(true), "{why:?}");
        }
        // Danger: L1 for the walk, kept after.
        assert!(matches!(hold.replan(goal, true), Replan::Held(None)));
        assert!(matches!(hold.replan(goal, false), Replan::Held(None)));
        assert_eq!(hold.walking(), Some(false));
        // The walk ends: a new draw.
        for why in [RouteEnd::Arrived, RouteEnd::NewAssignment, RouteEnd::EndPlay, RouteEnd::NoGoal, RouteEnd::NoWay] {
            let mut held = hold.clone();
            held.route_ended(why);
            assert!(matches!(held.replan(goal, false), Replan::Draw), "{why:?}");
        }
        // A danger replan with no lane held: L1, held.
        let mut fresh = LaneHold::default();
        assert!(matches!(fresh.replan(goal, true), Replan::Held(None)));
        assert!(matches!(fresh.replan(goal, false), Replan::Held(None)));
    }

    /// Two lanes from (0, 0) to (100, 0): L1 straight, L2 by z 40 from x 20 to 80. A living mate walking to the same goal is on the
    /// lane its walk's claim walks; one walking elsewhere, or with no claim, is on neither; one who died walking a lane counts on it
    /// for the window after the death.
    #[test]
    fn mates_are_counted_on_the_lane_they_walk_to_the_same_goal_and_by_their_deaths() {
        let line = |z: f32| (0..=50).map(|k| Vec3::new(k as f32 * 2.0, 0.0, if (10..=40).contains(&k) { z } else { 0.0 })).collect::<Vec<_>>();
        let (l1, l2) = (line(0.0), line(40.0));
        let (s1, s2) = (own_stretch(&l1, &l2, 15.0), own_stretch(&l2, &l1, 15.0));
        assert!(!s1.is_empty() && !s2.is_empty());
        let both = Arc::new([l1.clone(), l2.clone()]);
        let mut lanes = TeamLanes::default();
        let goal = Vec3::new(100.0, 0.0, 0.0);
        let w = WalkFor { play: None, goal, objective: None };
        lanes.claim(1, both.clone(), false, w);
        lanes.claim(2, both.clone(), true, w);
        lanes.claim(3, both.clone(), true, w);
        lanes.claim(5, both.clone(), true, WalkFor { goal: Vec3::new(100.0, 0.0, 40.0), ..w });
        let m = |now: [u32; 2], died: [u32; 2]| Mates { now, died };
        let s = [&s1[..], &s2[..]];
        assert_eq!(lanes.mates_on(0, goal, s, 15.0, 0, 15_000, &[0, 1, 2, 3, 5]), m([1, 2], [0, 0]), "not mate 5: another goal");
        assert_eq!(lanes.mates_on(0, Vec3::new(100.0, 0.0, 40.0), s, 15.0, 0, 15_000, &[0, 1, 2, 3, 5]), m([0, 1], [0, 0]));
        assert_eq!(lanes.mates_on(2, goal, s, 15.0, 0, 15_000, &[0, 1, 2, 3]), m([1, 1], [0, 0]), "not its own");
        // Mate 3 dies at 2 s (seen by a teammate's tick): died on L2 till 17 s, then dropped.
        lanes.walking(0, None, 2_000, 15_000, |p| p != 3);
        assert_eq!(lanes.mates_on(0, goal, s, 15.0, 17_000, 15_000, &[0, 1, 2]), m([1, 1], [0, 1]));
        lanes.walking(0, None, 17_001, 15_000, |_| true);
        assert_eq!(lanes.mates_on(0, goal, s, 15.0, 17_001, 15_000, &[0, 1, 2]), m([1, 1], [0, 0]));
        // Its next life's claim does not wipe a death.
        lanes.walking(0, None, 18_000, 15_000, |p| p != 2);
        lanes.claim(2, both.clone(), false, w);
        assert_eq!(lanes.mates_on(0, goal, s, 15.0, 18_000, 15_000, &[0, 1, 2]), m([2, 0], [0, 1]));
        // Mate 1's walk ends: with no claim it is on neither.
        lanes.walking(1, None, 19_000, 15_000, |_| true);
        assert_eq!(lanes.mates_on(0, goal, s, 15.0, 19_000, 15_000, &[1]), m([0, 0], [0, 1]));
        // A walk turned to L1 counts on L1.
        lanes.walking(2, Some(false), 19_000, 15_000, |_| true);
        assert_eq!(lanes.mates_on(0, goal, s, 15.0, 19_000, 15_000, &[2]), m([1, 0], [0, 1]));
        // A lane along neither stretch: no one's.
        assert_eq!(walks(&line(-60.0)[20..=30], [&s1, &s2], 15.0), None);
    }

    #[test]
    fn the_line_names_the_lanes_and_the_draw() {
        let goal = Vec3::new(1.0, 0.0, 2.0);
        let mates = Mates { now: [1, 1], died: [0, 2] };
        let two = Verdict::Two { c2: 110.0, mates, cover: false, odds: 0.4, number: 0.2, second: true, swapped: false };
        let text = line("Collect", goal, 100.0, &two);
        assert!(
            text.starts_with("nav: lane draw: \"Collect\" to (1.0, 2.0): C1 100.0 m, C2 110.0 m (1.100), mates now L1 1 L2 1, died L1 0 L2 2"),
            "{text}"
        );
        assert!(text.ends_with("p(L2) 0.400, drew 0.200: walks L2 (rank 2), 110.0 m"), "{text}");
        let mates = Mates { now: [2, 0], died: [0, 0] };
        let cover = Verdict::Two { c2: 98.0, mates, cover: true, odds: 0.0, number: 0.2, second: false, swapped: true };
        let text = line("Collect", goal, 100.0, &cover);
        assert!(text.contains("C2 98.0 m (0.980), swapped, mates now L1 2 L2 0") && text.ends_with("with the mates: walks L1 (rank 1), 100.0 m"), "{text}");
        assert!(line("Cut", goal, 80.0, &Verdict::One(MORE_EXPOSED)).ends_with("one lane (more exposed), walks L1"));
    }

    /// On the test field (80 by 40 m, a wall at x 40 from z 0 to 25): the regions' way from (10, 10) to (70, 10) goes by the gap
    /// above the wall, its cost no less than the straight distance and with no leap; no plateau lane comes 100 m off it on the field,
    /// and a held lane's room with every region shut is none; with nothing shut the room holds the way's regions.
    #[test]
    fn the_second_way_keeps_off_the_first_and_the_field_has_one_gap() {
        let world = crate::v026g::bots::tactics::tests::field_with(|_| {});
        let tactics = Tactics::new(world, 1.0);
        let grid = &tactics.world.grid;
        let (a, b) = (grid.locate(Vec3::new(10.0, 0.0, 10.0), 1.5).unwrap(), grid.locate(Vec3::new(70.0, 0.0, 10.0), 1.5).unwrap());
        let regions = tactics.regions();
        let way = region_way(&tactics, regions.of(a), regions.of(b), |_| true).unwrap();
        let points = way.points(&tactics);
        assert!(points.iter().any(|p| p.z > 25.0 && (35.0..45.0).contains(&p.x)), "{points:?}");
        assert!(way.cost >= grid.position(a).distance_xz(grid.position(b)), "{}", way.cost);
        assert_eq!(way.regions.first().map(|r| r.0), Some(regions.of(a)));
        assert_eq!(way.regions.last().map(|r| r.0), Some(regions.of(b)));
        assert_eq!(way.leaps(&tactics), 0, "a flat field: walk links only");
        let ends = [grid.position(a), grid.position(b)];
        // Between the walk's own ends: no shorter than the straight line, and the way's own cost when the ends are its end
        // regions' middles; one region is the straight leg, one link its kind's penalty on the straight leg.
        let between = way.cost_between(&tactics, ends[0], ends[1]);
        assert!(between >= ends[0].distance_xz(ends[1]) && between < way.cost + 2.0 * 8.0, "{between} {}", way.cost);
        let middles = [grid.position(regions.middle(regions.of(a))), grid.position(regions.middle(regions.of(b)))];
        assert!((way.cost_between(&tactics, middles[0], middles[1]) - way.cost).abs() < 1e-3);
        let one = RegionWay { regions: vec![(regions.of(a), 0.0)], cost: 0.0 };
        assert!((one.cost_between(&tactics, ends[0], ends[1]) - (ends[1] - ends[0]).length()).abs() < 1e-4);
        let (_, kept) = plateau_way(&tactics, regions.of(a), regions.of(b), |_| true, &way, ends, 100.0);
        assert!(kept.is_none(), "nothing 100 m off L1 on an 80 by 40 m field");
        let shut = vec![true; regions.len()];
        let open = |_: u32| true;
        let walk = Walk { ends: (a, b), goal: grid.position(b), time: 0, open: &open, play: None, objective: None };
        assert!(held_room(&tactics, &shut, 1.15, &walk).is_none());
        let room = held_room(&tactics, &vec![false; regions.len()], 1.15, &walk).unwrap();
        assert!(way.regions.iter().all(|&(r, _)| room.regions[r as usize]));
        assert!((room.cap.metres - 1.15 * between).abs() < 1e-3, "nothing shut: L2 is L1, the cap the band on its cost between the ends");
        assert_eq!(room.cap.leaps, 0);
    }

    /// [plateau] The test field with a second wall at x 40 from z 28 to 37: two gaps (z 25-28, 37-40). From (10, 10) to (70, 10) L1
    /// goes by the near gap; a plateau lane comes as far off L1 as asked, visits no region twice, has no more leap links and costs no
    /// less; none when nothing is that far off; its room's regions are open, the rest shut.
    #[test]
    fn a_plateau_lane_takes_the_other_passage() {
        let solids = crate::v026g::bots::body::tests::wall_x(40.0, 28.0, 37.0);
        let world = crate::v026g::bots::tactics::tests::field_with_solids(&solids, |_| {});
        let tactics = Tactics::new(world, 1.0);
        let grid = &tactics.world.grid;
        let (a, b) = (grid.locate(Vec3::new(10.0, 0.0, 10.0), 1.5).unwrap(), grid.locate(Vec3::new(70.0, 0.0, 10.0), 1.5).unwrap());
        let regions = tactics.regions();
        let first = region_way(&tactics, regions.of(a), regions.of(b), |_| true).unwrap();
        let ends = [grid.position(a), grid.position(b)];
        let near_gap = |w: &RegionWay| w.points(&tactics).iter().any(|p| (35.0..45.0).contains(&p.x) && p.z < 32.0);
        assert!(near_gap(&first), "L1 by the near gap");
        let (plateaus, kept) = plateau_way(&tactics, regions.of(a), regions.of(b), |_| true, &first, ends, 5.0);
        assert!(plateaus >= 1);
        let (way, c2, via) = kept.expect("a lane 5 m off L1");
        let points1 = first.points(&tactics);
        let off = way.points(&tactics).iter().map(|p| points1.iter().map(|q| p.distance_xz(*q)).fold(f32::INFINITY, f32::min)).fold(0.0, f32::max);
        assert!(off >= 5.0, "{off}");
        assert!(way.regions.iter().map(|r| r.0).ne(first.regions.iter().map(|r| r.0)), "not L1");
        assert!(way.leaps(&tactics) <= first.leaps(&tactics));
        assert!(way.cost + 1e-3 >= first.cost && c2 > 0.0 && way.regions.iter().any(|r| r.0 == via), "L1 the least-cost way");
        let ids: Vec<u32> = way.regions.iter().map(|r| r.0).collect();
        assert_eq!(ids.len(), ids.iter().collect::<std::collections::HashSet<_>>().len(), "no region twice");
        assert!(plateau_way(&tactics, regions.of(a), regions.of(b), |_| true, &first, ends, 100.0).1.is_none(), "nothing 100 m off L1");
        let shut = outside(&tactics, &way);
        assert!(way.regions.iter().all(|&(r, _)| !shut[r as usize]) && shut.iter().any(|&s| s));
        assert!(plateau_note((plateaus, Some(Vec3::new(40.0, 0.0, 38.5)))).ends_with(&format!("plateaus {plateaus}, via (40.0, 38.5)")));
    }

    /// The two lanes between two places on that field with its two gaps, for nobody in particular: by the near gap, and by the other one,
    /// dearer. With the far gap closed to it a body has one lane, with both closed none.
    #[test]
    fn two_places_have_two_lanes_where_the_map_has_two_passages() {
        let solids = crate::v026g::bots::body::tests::wall_x(40.0, 28.0, 37.0);
        let tactics = Tactics::new(crate::v026g::bots::tactics::tests::field_with_solids(&solids, |_| {}), 1.0);
        let (grid, regions) = (&tactics.world.grid, tactics.regions());
        let ends = [10.0, 70.0].map(|x| grid.locate(Vec3::new(x, 0.0, 10.0), 1.5).expect("a floor"));
        let shut_from = |z: f32| move |r: u32| {
            let at = grid.position(regions.middle(r));
            !((32.0..48.0).contains(&at.x) && at.z > z)
        };
        let lanes = two_lanes(&tactics, ends, 5.0, &|_| true).expect("a way");
        let second = lanes.second.expect("a second passage");
        assert!(lanes.first.cost <= second.cost, "{} {}", lanes.first.cost, second.cost);
        assert!(farthest_off(&second.points, &lanes.first.points) >= 5.0, "{:?}", second.points);
        let one = two_lanes(&tactics, ends, 5.0, &shut_from(32.0)).expect("the near gap");
        assert!(one.second.is_none_or(|other| other.points.iter().all(|at| at.z < 32.0 || !(32.0..48.0).contains(&at.x))), "the far gap is shut");
        assert!(two_lanes(&tactics, ends, 5.0, &shut_from(16.0)).is_none(), "both gaps are shut");
    }

    /// A way's leap links are those whose cost is over its middles' distance by a drop's half penalty or more.
    #[test]
    fn a_way_counts_its_leap_links_by_their_penalty() {
        let world = crate::v026g::bots::tactics::tests::field_with(|_| {});
        let tactics = Tactics::new(world, 1.0);
        let grid = &tactics.world.grid;
        let (a, b) = (grid.locate(Vec3::new(10.0, 0.0, 10.0), 1.5).unwrap(), grid.locate(Vec3::new(70.0, 0.0, 10.0), 1.5).unwrap());
        let regions = tactics.regions();
        let mut way = region_way(&tactics, regions.of(a), regions.of(b), |_| true).unwrap();
        assert!(way.regions.len() >= 3);
        let drop = mapdata::grid::LinkKind::Drop.penalty();
        way.regions[1].1 += drop;
        assert_eq!(way.leaps(&tactics), 1, "a drop's penalty");
        way.regions[2].1 += drop / 2.0 - 0.01;
        assert_eq!(way.leaps(&tactics), 1, "under half a drop's penalty: a walk");
        way.regions[2].1 += 0.02;
        assert_eq!(way.leaps(&tactics), 2);
    }

    /// [pincer] A walk to an objective a teammate's walk under way heads for (its route published, its walker in no fight) pairs
    /// with it; the pair's states are read by each; a teammate gone (its claim ended) is gone. Walks of other objectives or plays,
    /// or a walker in a fight, do not pair.
    #[test]
    fn two_walks_to_one_objective_pair_and_read_each_other() {
        use super::super::pincer::{Objective, Shared};
        use super::super::plays::PlayKind;
        let mut lanes = TeamLanes::default();
        let lane = Arc::new([vec![Vec3::ZERO, Vec3::new(80.0, 0.0, 0.0)], vec![]]);
        let walk = |play, objective| WalkFor { play: Some(play), goal: Vec3::new(80.0, 0.0, 0.0), objective: Some(objective) };
        lanes.claim(1, lane.clone(), false, walk(PlayKind::Collect, Objective::Battery(3)));
        lanes.claim(4, lane.clone(), false, walk(PlayKind::Escort, Objective::Battery(3)));
        lanes.claim(6, lane.clone(), false, walk(PlayKind::Crossfire, Objective::Battery(3)));
        let ahead = Ahead { to_end_m: 60.0 };
        let same = |o: Objective| o == Objective::Battery(3);
        assert_eq!(lanes.pincer_mate(2, same), None, "its route is not published yet");
        for who in [1, 4, 6] {
            lanes.publish(who, Some(ahead), false);
        }
        assert_eq!(lanes.pincer_mate(2, same), Some((1, Vec3::new(80.0, 0.0, 0.0), ahead, lane[0].clone())), "not the escort, not a position play");
        assert_eq!(lanes.pincer_mate(2, |o| o == Objective::Battery(4)), None);
        lanes.publish(1, None, true);
        assert_eq!(lanes.pincer_mate(2, same), None, "its walker in a fight");
        lanes.publish(1, None, false);
        assert!(lanes.pincer_mate(2, same).is_some(), "its route facts kept with no route this tick");
        lanes.claim(2, lane.clone(), true, walk(PlayKind::Collect, Objective::Battery(3)));
        lanes.pair(1, 2);
        assert_eq!(lanes.paired(2).map(|p| p.mate), Some(1));
        assert_eq!(lanes.mate_state(2), Shared::Walking);
        assert_eq!(lanes.pincer_mate(3, same), None, "one pincer a walk");
        lanes.share(1, Shared::Staged);
        assert_eq!(lanes.mate_state(2), Shared::Staged);
        lanes.share(2, Shared::Go);
        assert_eq!(lanes.mate_state(1), Shared::Go, "the second there lets both go");
        lanes.walking(1, None, 1_000, 15_000, |_| true);
        assert_eq!(lanes.mate_state(2), Shared::Gone, "its teammate's walk ended");
        assert_eq!(lanes.mate_state(9), Shared::Gone, "no pincer");
    }

    /// [pincer] A pincer is on a held walk; the walk's end takes it, and a pincer under way is kept once for its line; the stage
    /// ends nothing (the hold keeps the route). A refusal holds for its goal, past the walk's end, not for another goal.
    #[test]
    fn a_pincer_goes_with_its_walk_and_its_end_is_told_once() {
        use super::super::pincer::{Phase, Pincer};
        let goal = Vec3::new(80.0, 0.0, 0.0);
        let p = Pincer { mate: 1, goal, phase: Phase::ToStage { found: None }, flank: true, since: 0 };
        let mut hold = LaneHold::default();
        hold.start_pincer(p);
        assert!(hold.pincer().is_none(), "no walk held: no pincer");
        hold.drawn(goal, Some((Arc::new(vec![true]), Cap { metres: 100.0, leaps: 0 })));
        hold.start_pincer(p);
        assert_eq!(hold.pincer(), Some(p));
        assert!(matches!(hold.replan(goal, false), Replan::Held(Some(_))), "the flank's lane held");
        assert_eq!(hold.held_goal(), Some(goal));
        hold.route_ended(RouteEnd::Replanned);
        assert!(hold.pincer().is_some() && hold.take_ended().is_none());
        hold.route_ended(RouteEnd::NewAssignment);
        assert!(hold.pincer().is_none() && hold.walking().is_none());
        assert_eq!(hold.take_ended(), Some((p, RouteEnd::NewAssignment)));
        assert_eq!(hold.take_ended(), None, "once");
        // One that went in is not told.
        hold.drawn(goal, None);
        hold.start_pincer(Pincer { phase: Phase::In, ..p });
        hold.route_ended(RouteEnd::Arrived);
        assert_eq!(hold.take_ended(), None);
        hold.pincer_refused(goal);
        assert!(hold.refused_for(goal + Vec3::new(3.0, 0.0, 0.0), 15.0) && !hold.refused_for(Vec3::ZERO, 15.0));
        hold.route_ended(RouteEnd::Arrived);
        assert!(hold.refused_for(goal, 15.0));
    }

    /// [pincer] On the test field (a wall at x 40 from z 0 to 25, one gap above it): a flank off the regions' way from (10, 10) to
    /// (70, 10) keeps out of the regions that way passes and those near it, but never the goal's region nor any near the start; near
    /// the goal only the way's own regions are shut. The field has one gap: no flank way.
    #[test]
    fn a_flank_keeps_off_its_teammates_lane_but_shares_the_goals_region() {
        let world = crate::v026g::bots::tactics::tests::field_with(|_| {});
        let tactics = Tactics::new(world, 1.0);
        let grid = &tactics.world.grid;
        let (a, b) = (grid.locate(Vec3::new(10.0, 0.0, 10.0), 1.5).unwrap(), grid.locate(Vec3::new(70.0, 0.0, 10.0), 1.5).unwrap());
        let regions = tactics.regions();
        let way = region_way(&tactics, regions.of(a), regions.of(b), |_| true).unwrap();
        let points = way.points(&tactics);
        let set = LaneDrawTuning::default();
        let ends = [grid.position(a), grid.position(b)];
        let shut = shut_flank(&tactics, &points, ends, regions.of(b), &set);
        assert!(!shut[regions.of(b) as usize], "the goal's region");
        for r in 0..regions.len() as u32 {
            let m = grid.position(regions.middle(r));
            if m.distance_xz(ends[0]) < set.ends_m.get() {
                assert!(!shut[r as usize], "near the start: {m:?}");
            }
            if r != regions.of(b) && m.distance_xz(ends[1]) < set.ends_m.get() {
                assert_eq!(shut[r as usize], way.regions.iter().any(|&(w, _)| w == r), "near the goal only its lane's: {m:?}");
            }
        }
        assert!(way.regions.iter().any(|&(r, _)| shut[r as usize]), "its lane off the ends");
        assert!(region_way(&tactics, regions.of(a), regions.of(b), |r| !shut[r as usize]).is_none(), "one gap");
    }

    #[test]
    fn a_held_second_lane_is_known_for_its_goal_and_capped_by_length_and_jumps() {
        let mut hold = LaneHold::default();
        let goal = Vec3::new(100.0, 0.0, 0.0);
        assert!(!hold.second_for(goal, 15.0));
        let cap = Cap { metres: 115.0, leaps: 1 };
        hold.drawn(goal, Some((Arc::new(vec![true]), cap)));
        assert!(hold.second_for(goal + Vec3::new(10.0, 0.0, 0.0), 15.0) && !hold.second_for(Vec3::ZERO, 15.0));
        // Its cap: a route over it, by length or by jumps, is named; one within it not; the cap from where the bot is now replaces it.
        assert_eq!(hold.over_cap(goal, 120.0, 0, 15.0), Some(cap));
        assert_eq!(hold.over_cap(goal, 110.0, 2, 15.0), Some(cap));
        assert_eq!(hold.over_cap(goal, 110.0, 1, 15.0), None);
        assert_eq!(hold.over_cap(Vec3::ZERO, 120.0, 0, 15.0), None, "another goal");
        let near = Cap { metres: 90.0, leaps: 0 };
        hold.capped(near);
        assert_eq!(hold.over_cap(goal, 100.0, 0, 15.0), Some(near));
        assert!(over_cap_line(goal, 100.0, 1, near).ends_with("lane draw: L2 to (100.0, 0.0) over its cap: 100.0 m against 90.0 m, 1 leaps against L1's 0, walks L1"));
        hold.drop_lane();
        assert!(!hold.second_for(goal, 15.0));
    }

    #[test]
    fn swing_zero_astar_fast_path_pairs_disjoint_approaches_and_enforces_4s_cap() {
        use super::super::pincer::{Objective, SWING_HOLD_CAP_MS};
        use super::super::plays::PlayKind;
        use super::super::objective::{Mode, TeamMode};
        use super::super::view::{MatchView, PlaceView};
        use crate::v026g::bots::{Bot, tuning::Tuning};

        let pv = |place: Place, team: u8, feet: Vec3| PlaceView {
            place,
            side: Side::of_byte(team),
            part: crate::v026g::bots::side::Part::Whole,
            bot: true,
            present: true,
            alive: true,
            feet,
            yaw: 0.0,
            pitch: 0.0,
            velocity: [0.0, 0.0],
            keys: 0,
            health: 1.0,
            spawned: 0,
            kills: 0,
            deaths: 0,
            streak: 0,
            carried: Carried::Nothing,
            seen_at: 0,
            late_ms: 0,
            known_at: 0,
            quiet_steps: 0.0,
            capsule_crouched: false,
            seat_height_m: None,
            fix_feet: None,
            colliding_with_player: false,
            by_night: Default::default(),
        };
        let world = crate::v026g::bots::tactics::tests::field_with(|_| {});
        let tactics = Tactics::new(world, 1.0);
        let grid = &tactics.world.grid;
        let tuning = Tuning::default();
        let set = LaneDrawTuning::default();

        let goal = Vec3::new(68.0, 0.0, 30.0);
        let mate_feet = Vec3::new(35.0, 0.0, 38.0); // bearing ~ -13.6 deg
        let fast_feet = Vec3::new(68.0, 0.0, 2.0); // bearing +90 deg (>= 30 deg apart)
        let goal_gap = Vec3::new(70.0, 0.0, 10.0);
        let mate_gap_feet = Vec3::new(10.0, 0.0, 10.0);
        let same_feet = Vec3::new(15.0, 0.0, 10.0); // bearing 0 deg (< 30 deg apart) through single gap

        let view = MatchView {
            world_time: 10_000,
            mode: Mode::Teams(TeamMode::Batteries),
            time: crate::v026g::bots::view::MatchTime::before_the_end(300.0, 600.0),
            standing: crate::v026g::bots::view::Standing::Teams { points: [0, 1], can_respawn: [true, true] },
            ..MatchView::for_test(
                10_000,
                vec![
                    pv(0, 1, Vec3::ZERO),
                    pv(1, 0, mate_feet),
                    pv(2, 0, fast_feet),
                    pv(3, 0, same_feet),
                    pv(4, 0, mate_gap_feet),
                ],
            )
        };

        let setup_lanes = |mate: Place, goal_at: Vec3, pts: Vec<Vec3>, ahead_m: f32| {
            let mut lanes = TeamLanes::default();
            let lane = Arc::new([pts, Vec::new()]);
            lanes.claim(mate, lane, false, WalkFor {
                play: Some(PlayKind::Raid),
                goal: goal_at,
                objective: Some(Objective::Push(1)),
            });
            lanes.publish(mate, Some(Ahead { to_end_m: ahead_m }), false);
            lanes
        };

        // 1. Disjoint prong (>= 30 deg) with close arrival (gap <= 4.0 s):
        //    succeeds on 1-gap field via zero-A* fast-path (`flank: false`, returns None Room).
        let open = |_: u32| true;
        let regions = tactics.regions();
        let ends_fast = (grid.locate(fast_feet, 1.5).unwrap(), grid.locate(goal, 1.5).unwrap());
        let fast_way = region_way(&tactics, regions.of(ends_fast.0), regions.of(ends_fast.1), open).unwrap();
        let fast_c1 = fast_way.cost_between(&tactics, grid.position(ends_fast.0), grid.position(ends_fast.1));
        let mut bot2 = Bot::new(1, 2, Side::FIRST, None, &tuning);
        let mut lanes = setup_lanes(1, goal, vec![mate_feet, goal], fast_c1);
        let walk = Walk {
            ends: ends_fast,
            goal,
            time: 10_000,
            open: &open,
            play: Some(PlayKind::CoverHuman),
            objective: Some(Objective::Push(1)),
        };
        let room = draw(&mut bot2, &view.places[2], &view, &tactics, &tuning, &set, walk, &mut lanes);
        assert!(room.is_none(), "fast-path requires no extra L2 Room A* filter");
        assert!(lanes.paired(2).is_some(), "Bot 2 paired with Mate 1 via zero-A* fast-path");
        assert_eq!(lanes.hold_cap_ms(2), SWING_HOLD_CAP_MS);
        let pincer = bot2.features.lane.pincer().expect("fast-path started pincer");
        assert!(!pincer.flank, "fast-path preserves L1 pincer without flank room");
        assert!(matches!(pincer.phase, super::super::pincer::Phase::ToStage { .. }));

        // 2. Same bearing (< 30 deg) on 1-gap field cannot take fast-path -> falls back to shut_flank and refuses.
        let ends_mate_gap = (grid.locate(mate_gap_feet, 1.5).unwrap(), grid.locate(goal_gap, 1.5).unwrap());
        let mate_gap_way = region_way(&tactics, regions.of(ends_mate_gap.0), regions.of(ends_mate_gap.1), open).unwrap();
        let ends_same = (grid.locate(same_feet, 1.5).unwrap(), grid.locate(goal_gap, 1.5).unwrap());
        let same_way = region_way(&tactics, regions.of(ends_same.0), regions.of(ends_same.1), open).unwrap();
        let same_c1 = same_way.cost_between(&tactics, grid.position(ends_same.0), grid.position(ends_same.1));
        let mut bot3 = Bot::new(2, 3, Side::FIRST, None, &tuning);
        let mut lanes_same = setup_lanes(4, goal_gap, mate_gap_way.points(&tactics), same_c1);
        let walk_same = Walk {
            ends: ends_same,
            goal: goal_gap,
            time: 10_000,
            open: &open,
            play: Some(PlayKind::CoverHuman),
            objective: Some(Objective::Push(1)),
        };
        let _ = draw(&mut bot3, &view.places[3], &view, &tactics, &tuning, &set, walk_same, &mut lanes_same);
        assert!(lanes_same.paired(3).is_none(), "same-bearing prong has no fast-path and no 2nd gap on 1-gap field");
        assert!(bot3.features.lane.refused_for(goal_gap, 15.0));

        // 3. Disjoint prong with arrival gap > 4.0 s (fast_c1 + 20 m -> ~6.5 s > 4.0 s):
        //    rejected by tight SWING_HOLD_CAP_MS even though < 10.6 s.
        let mut bot2_late = Bot::new(3, 2, Side::FIRST, None, &tuning);
        let mut lanes_late = setup_lanes(1, goal, vec![mate_feet, goal], fast_c1 + 20.0);
        let walk_late = Walk {
            ends: ends_fast,
            goal,
            time: 10_000,
            open: &open,
            play: Some(PlayKind::CoverHuman),
            objective: Some(Objective::Push(1)),
        };
        let _ = draw(&mut bot2_late, &view.places[2], &view, &tactics, &tuning, &set, walk_late, &mut lanes_late);
        assert!(lanes_late.paired(2).is_none(), "arrival gap > SWING_HOLD_CAP_MS must not pair");
        assert!(bot2_late.features.lane.pincer().is_none());
    }
}
