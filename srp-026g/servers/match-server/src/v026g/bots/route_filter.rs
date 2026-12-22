//! What a route search keeps out besides the tactics' own tests.
//!
//! One owned value for every search of a body (the plain one, its second
//! through the spots, the crossing's, a zone's way out), so a search that
//! goes on over several polls ([`super::search::Pending`]) is the same
//! search it started as, and a new rule (a region set, a zone's cost) has
//! one place to join.
//!
//! The filter has a *hard* part, the facts of the body that no search may
//! ignore (the landings of jumps and drops it gave up, [`super::stuck::Stuck::shut_landings`];
//! floors and regions a rule shuts), and a *soft* part, a preference the
//! plain search keeps and a second search drops when it finds no way or a
//! much longer one (the spots the body got stuck at,
//! [`super::stuck::Stuck::avoided_for`]).
//!
//! The floor and region parts agree: a region the filter shuts has all its
//! floors shut by the same rule ([`RouteFilter::shutting_regions`]), so the
//! whole-grid stage of a search, which tests floors only, cannot walk a
//! region the region stage refused; and floors shut do not shut their
//! region, which stays open while any of its floors may be.

use std::sync::Arc;

#[cfg(test)]
use mapdata::regions::Regions;
use mapdata::{NodeId, Vec3, WalkGrid};

use super::stuck;
use super::threat::{self, Covered};

type FloorRule = Arc<dyn Fn(NodeId) -> bool + Send + Sync>;
type RegionRule = Arc<dyn Fn(u32) -> bool + Send + Sync>;

/// Regions a corridor search is kept to (`RouteFilter::keeping_to`), stored directly on
/// [`RouteFilter`] so A* node expansion avoids nested `Arc<dyn Fn>` closure vtables.
#[derive(Clone)]
struct Room {
    mask: Arc<Vec<bool>>,
    region_of: threat::RegionOf,
}

impl Room {
    #[inline]
    fn region_open(&self, region: u32) -> bool {
        self.mask.get(region as usize).copied().unwrap_or(false)
    }

    #[inline]
    fn floor_open(&self, node: NodeId) -> bool {
        self.region_open((self.region_of)(node))
    }

    fn intersect(a: Option<Self>, b: Option<Self>) -> Option<Self> {
        match (a, b) {
            (Some(a), Some(b)) => {
                let len = a.mask.len().min(b.mask.len());
                let mask: Vec<bool> = (0..len).map(|i| a.mask[i] && b.mask[i]).collect();
                Some(Self { mask: Arc::new(mask), region_of: a.region_of })
            }
            (a, b) => a.or(b),
        }
    }
}

/// What a search keeps out ([module](self)).
#[derive(Clone, Default)]
pub struct RouteFilter {
    /// Landings of jumps and drops the body gave up: floors on them are shut (hard).
    landings: Vec<stuck::Shut>,
    /// [held fail-fast] Walk steps shut one way (hard): the walks the body was held at, and the match's dead walks
    /// (`Stuck::shut_walks`). None: none shut.
    walks: Option<Arc<mapdata::regions::ShutWalks>>,
    /// [shut links] The off-mesh links the team's own traps shut (hard, one way), kept apart from `walks`: the search keeps off those
    /// the route check would refuse for its ends ([`Self::walks`]). None: none shut.
    trap_links: Option<Arc<super::trap_clear::TrapLinks>>,
    /// [keep off] The links of the jumps the body's motor gave up for the match (hard, one way; `Stuck::given_up_jumps`), kept apart from
    /// `walks`, which a caller sets anew. The floors they land on are open to every other way. None: none shut.
    jumps: Option<Arc<mapdata::regions::ShutWalks>>,
    /// [shut links] The body's feet and the goal's floor for `trap_links` (none: not known, as outside every disc).
    trap_ends: (Option<Vec3>, Option<Vec3>),
    /// [shut links] [`Self::walks`], made at its first call; emptied by every change of `walks`, `trap_links`, `jumps` or `trap_ends`.
    walks_made: std::sync::OnceLock<Option<Arc<mapdata::regions::ShutWalks>>>,
    /// Spots the body got stuck at: floors near them are kept out (soft, as
    /// `soft` says).
    spots: Vec<Vec3>,
    /// [keep off] The landings of the jumps off the spots the body still stands at, sorted (soft, as `soft` says;
    /// [`Self::avoiding_from`]).
    leaps: Vec<NodeId>,
    /// Regions a corridor search is kept to (hard, [`Self::keeping_to`]).
    room: Option<Room>,
    /// A rule over floors, true for open (hard).
    floors: Option<FloorRule>,
    /// A rule over floors, true for open (soft, as `soft` says): the floors
    /// of the traps the body noticed ([`super::trap_react`]).
    soft_floors: Option<FloorRule>,
    /// A rule over regions, true for open (hard).
    regions: Option<RegionRule>,
    /// What the body takes of the grid's links (hard, [`mapdata::Reach`]): a body that cannot sprint takes a sprint link
    /// only by its walking press and clears [`mapdata::grid::STANDING_JUMP_M`] at most.
    reach: mapdata::Reach,
    /// The regions a held threat spot sees (soft, K1): kept out but near
    /// the route's ends.
    threat: Option<Arc<Threat>>,
    /// What the soft part (`spots`, `leaps`, `soft_floors`) does to a floor: shuts it,
    /// or costs it in a weighed search ([`Self::weighing_threat`]).
    soft: Soft,
    /// The weight on a floor near an open side ([`Self::weighing_open_sides`], A269c), more than 1.
    open_sides: Option<f32>,
    /// Once-failed match dead-link landings (`DeadLinks::failing_landings`), fed to runtime `LinkBias`.
    failing: Option<Arc<[(f32, f32, f32)]>>,
}

/// What a filter's soft part does to the floors it keeps out.
#[derive(Clone, Debug, Default)]
enum Soft {
    /// Shut (a second search without the soft part goes through them).
    #[default]
    Shut,
    /// Costed [`SOFT_COST`] times, with a covered region's floor costed by
    /// the weights' lane cost (K1 A2's fine pass).
    Costed(Arc<Weights>),
}

/// What a weighed search costs a floor ([`RouteFilter::weight`]): a covered
/// region's floor `lane` times its length, but near the route's ends; a
/// floor the soft part shuts (traps it noticed, spots it got stuck at)
/// [`SOFT_COST`] times.
#[derive(Debug)]
struct Weights {
    covered: Arc<Covered>,
    ends: [Vec3; 2],
    lane: f32,
}

/// What a floor the soft part keeps out costs a weighed search, times its
/// length: the soft part's "only if there is no other way" as a cost, as
/// Valve's `func_nav_avoid` raises an area's cost (24 times there) rather
/// than shuts it. 10 is our choice (register G654), no claim about the
/// game: more than any lane (`ThreatTuning::lane_cost` 3 makes 4), so a
/// trap is walked round before a lane is.
const SOFT_COST: f32 = 10.0;

/// The regions held threat spots see ([`Covered`]) and the points of a
/// route's ends, round which nothing is kept out ([`threat::FREE_M`]).
#[derive(Debug)]
struct Threat {
    covered: Arc<Covered>,
    /// The route's start and goal.
    ends: [Vec3; 2],
    /// Covered regions with a middle near an end: open.
    free_regions: Vec<u32>,
}

impl Threat {
    fn floor_open(&self, grid: &WalkGrid, node: NodeId) -> bool {
        !self.covered.floor(node) || {
            let at = grid.position(node);
            self.ends.iter().any(|end| end.distance_xz(at) < threat::FREE_M)
        }
    }

    fn region_open(&self, region: u32) -> bool {
        !self.covered.region(region) || self.free_regions.contains(&region)
    }
}

impl std::fmt::Debug for RouteFilter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RouteFilter")
            .field("landings", &self.landings.len())
            .field("walks", &self.walks.as_ref().map_or(0, |w| w.shut_walk_pairs().len()))
            .field("trap_links", &self.trap_links.as_ref().and_then(|l| l.all()).map_or(0, |w| w.shut_walk_pairs().len()))
            .field("jumps", &self.jumps.as_ref().map_or(0, |w| w.shut_walk_pairs().len()))
            .field("spots", &self.spots.len())
            .field("leaps", &self.leaps.len())
            .field("room", &self.room.is_some())
            .field("floors", &self.floors.is_some())
            .field("soft_floors", &self.soft_floors.is_some())
            .field("regions", &self.regions.is_some())
            .field("reach", &self.reach)
            .field("threat", &self.threat.is_some())
            .field("soft", &self.soft)
            .field("open_sides", &self.open_sides)
            .field("failing", &self.failing.as_ref().map_or(0, |f| f.len()))
            .finish()
    }
}

impl RouteFilter {
    /// Keeps nothing out.
    pub fn open() -> Self {
        Self::default()
    }

    /// [held fail-fast] Keeps the search off `walks`' steps, one way (none: as before), in place of the walk steps set before. The
    /// trap links ([`Self::shutting_trap_links`]) are kept apart and stay.
    pub(super) fn shutting_walks(mut self, walks: Option<Arc<mapdata::regions::ShutWalks>>) -> Self {
        self.walks = walks.filter(|w| !w.shut_walks_none());
        self.walks_made = Default::default();
        self
    }

    /// [shut links] Keeps the search off `links` (the team's own traps' off-mesh links, `TrapField::links`), as [`Self::walks`]
    /// gives them for the ends set ([`Self::with_trap_ends`]; none, as outside every disc).
    pub(super) fn shutting_trap_links(mut self, links: &Arc<super::trap_clear::TrapLinks>) -> Self {
        self.trap_links = (!links.is_empty()).then(|| links.clone());
        self.walks_made = Default::default();
        self
    }

    /// [shut links] The body's feet and the goal (its floor's point) of the search this filter is for: a trap link the route check
    /// takes from those feet to that goal stays open ([`Self::walks`]).
    pub(super) fn with_trap_ends(mut self, feet: Vec3, goal: Option<Vec3>) -> Self {
        self.trap_ends = (Some(feet), goal);
        self.walks_made = Default::default();
        self
    }

    /// [keep off] Keeps the search off the links `jumps`, one way (`Stuck::given_up_jumps`; none: as before).
    pub(super) fn shutting_jumps(mut self, jumps: Option<Arc<mapdata::regions::ShutWalks>>) -> Self {
        self.jumps = jumps;
        self.walks_made = Default::default();
        self
    }

    /// The links [`Self::shutting_jumps`] shuts, for a search that tests floors and takes no other shut step.
    pub(super) fn jumps(&self) -> Option<Arc<mapdata::regions::ShutWalks>> {
        self.jumps.clone()
    }

    /// Whether the body gave up any jump or drop this filter keeps it off, by its landing or by its link.
    pub(super) fn gave_up_any(&self) -> bool {
        !self.landings.is_empty() || self.jumps.is_some()
    }

    /// What the body gave up alone ([`Self::gave_up_any`]), with none of the filter's other rules.
    pub(super) fn gave_up_alone(&self) -> Self {
        RouteFilter { landings: self.landings.clone(), jumps: self.jumps.clone(), ..Self::default() }
    }

    /// [held fail-fast] The walk steps shut ([`Self::shutting_walks`]), [shut links] the trap links the route check would refuse
    /// for the filter's ends ([`super::trap_clear::TrapLinks::for_ends`]) and the jumps given up ([`Self::shutting_jumps`]), one way,
    /// for the search and its pull. None: none.
    pub(super) fn walks(&self) -> Option<Arc<mapdata::regions::ShutWalks>> {
        self.walks_made
            .get_or_init(|| {
                let traps = self.trap_links.as_ref().and_then(|links| links.for_ends(self.trap_ends.0, self.trap_ends.1));
                [self.walks.clone(), traps, self.jumps.clone()].into_iter().flatten().reduce(|a, b| {
                    Arc::new(mapdata::regions::ShutWalks::shut_walks_of(a.shut_walk_pairs().iter().chain(b.shut_walk_pairs()).copied().collect()))
                })
            })
            .clone()
    }

    /// [shut links] Whether a trap link shut to this filter's search ([`Self::walks`]) starts on a floor the search reached
    /// (`reached`, `path::Planning::reached`): the search met it, so its no-way is no proof for the plays, as the route check takes
    /// some such legs at the guard's contact (the narrow fallback's search finds them). Links it never came to prove nothing.
    pub(super) fn met_trap_links(&self, reached: impl Fn(NodeId) -> bool) -> bool {
        self.trap_links.as_ref().is_some_and(|links| {
            links
                .for_ends(self.trap_ends.0, self.trap_ends.1)
                .is_some_and(|walks| walks.shut_walk_pairs().iter().any(|&(from, _)| reached(from)))
        })
    }

    /// Soft-penalises landings of once-failed match dead-links via runtime `LinkBias`.
    pub(super) fn biasing_failing(mut self, failing: Option<Arc<[(f32, f32, f32)]>>) -> Self {
        self.failing = failing.filter(|f| !f.is_empty());
        self
    }

    /// Once-failed landings passed to runtime `LinkBias` ([`Self::biasing_failing`]).
    pub(super) fn failing(&self) -> Option<Arc<[(f32, f32, f32)]>> {
        self.failing.clone()
    }

    /// Keeps out the floors on `landings`, the landings of jumps and drops the
    /// body gave up.
    pub(super) fn shutting_landings(landings: Vec<stuck::Shut>) -> Self {
        RouteFilter {
            landings,
            ..Self::default()
        }
    }

    /// With the floors near `spots` kept out as a preference (soft).
    pub(super) fn avoiding(mut self, spots: Vec<Vec3>) -> Self {
        self.spots = spots;
        self
    }

    /// [keep off] [`Self::avoiding`] for a body at `feet`. Of a spot it still stands at, only the landings of the jumps off it are kept
    /// out ([`stuck::jumps_off`]): with every floor round the body kept out the search ended where it began, and the next one, which
    /// drops the whole soft part, went over the next jump of the same rock.
    pub(super) fn avoiding_from(self, feet: Vec3, spots: Vec<Vec3>, grid: &WalkGrid) -> Self {
        let (under, away): (Vec<Vec3>, Vec<Vec3>) = spots.into_iter().partition(|&spot| stuck::near(spot, feet));
        let mut leaps: Vec<NodeId> = under.into_iter().flat_map(|spot| stuck::jumps_off(grid, spot)).collect();
        leaps.sort_unstable();
        leaps.dedup();
        RouteFilter { leaps, ..self.avoiding(away) }
    }

    /// With the floors `open` gives false kept out as a preference (soft).
    pub(super) fn avoiding_floors(mut self, open: impl Fn(NodeId) -> bool + Send + Sync + 'static) -> Self {
        self.soft_floors = Some(Arc::new(open));
        self
    }

    /// With the regions the team's held threat spots see kept out as a
    /// preference (soft), but for the floors within [`threat::FREE_M`] of
    /// the route's ends `from` and `to`, and the covered regions
    /// `free_regions` (with a middle near an end). Nothing when none is
    /// covered.
    #[cfg(test)]
    fn avoiding_threat(mut self, covered: Arc<Covered>, from: Vec3, to: Vec3, free_regions: Vec<u32>) -> Self {
        self.threat = (!covered.is_empty()).then(|| {
            Arc::new(Threat {
                covered,
                ends: [from, to],
                free_regions,
            })
        });
        self
    }

    /// A weighed search (K1 A2, the owner's best-practice rule): a floor of
    /// a region `covered` costs `1 + lane_cost` times its length, but within
    /// [`threat::FREE_M`] of the route's ends `from` and `to`; the soft part
    /// (the spots and floors it keeps out) shuts nothing and costs
    /// [`SOFT_COST`] instead; the hard part is as it was. The search reads
    /// it as a weight on each link ([`Self::weight`]; Detour's
    /// `dtQueryFilter` area costs, Valve's path cost functor). The regions'
    /// corridor of the search is not weighed: the coarse pass is
    /// `threat::costed_corridor`, whose room the search is kept to
    /// ([`Self::keeping_to`]), and this is the fine pass in it (HPA*'s
    /// abstract path, then the refined one).
    pub(super) fn weighing_threat(mut self, covered: Arc<Covered>, from: Vec3, to: Vec3, lane_cost: f32) -> Self {
        self.soft = Soft::Costed(Arc::new(Weights { covered, ends: [from, to], lane: 1.0 + lane_cost.max(0.0) }));
        self
    }

    /// A search that weighs a floor near an open side (`mapdata::WalkGrid::near_open_side`: within the body's radius and
    /// [`mapdata::grid::FALL_EDGE_MARGIN_M`] of a side the client's capsule walks off where the grid has no link, A269) `weight` times
    /// its links' cost (`kin.open_edge_cost` + 1, A269c): a way keeps a body's width in from such an edge where the floor allows, as
    /// [`mapdata::grid::FALL_EDGE_PENALTY`] does at a deep fall's, and a walkway open both sides is still the way (a cost, not a shut).
    /// Nothing for a weight of 1 or less, or on a grid without the table of open sides.
    #[cfg(test)]
    fn weighing_open_sides(mut self, weight: f32) -> Self {
        self.open_sides = (weight > 1.0).then_some(weight);
        self
    }

    /// Whether the search weighs its floors ([`Self::weighing_threat`], [`Self::weighing_open_sides`]).
    pub(super) fn weighs(&self) -> bool {
        matches!(self.soft, Soft::Costed(_)) || self.open_sides.is_some()
    }

    /// What a link into floor `node` costs times its length, at least 1:
    /// 1 unless the filter weighs ([`Self::weighing_threat`], [`Self::weighing_open_sides`]).
    pub(super) fn weight(&self, grid: &WalkGrid, node: NodeId) -> f32 {
        let open = self.open_sides.filter(|_| grid.near_open_side(node)).unwrap_or(1.0);
        let Soft::Costed(w) = &self.soft else {
            return open;
        };
        let at = || grid.position(node);
        let soft = !self.spots.is_empty() && self.spots.iter().any(|&spot| stuck::near(spot, at()))
            || self.leaps.binary_search(&node).is_ok()
            || self.soft_floors.as_ref().is_some_and(|f| !f(node));
        if soft {
            return SOFT_COST * open;
        }
        if w.covered.floor(node) && !w.ends.iter().any(|end| end.distance_xz(at()) < threat::FREE_M) {
            w.lane * open
        } else {
            open
        }
    }

    /// Keeps the search to the regions `room` gives true (by region) and
    /// their floors (hard): the room of a way weighed round the threat
    /// spots' lanes (`threat::costed_corridor`, K1 A2). Floors and regions
    /// agree, so no stage of the search walks out of the room.
    pub(super) fn keeping_to(mut self, room: Arc<Vec<bool>>, region_of: threat::RegionOf) -> Self {
        self.room = Room::intersect(self.room.take(), Some(Room { mask: room, region_of }));
        self
    }

    /// Keeps out the floors `open` gives false.
    pub(super) fn with_floors(mut self, open: impl Fn(NodeId) -> bool + Send + Sync + 'static) -> Self {
        self.floors = Some(Arc::new(open));
        self
    }

    /// [S6] For a body the client gives no sprint (hard, [`mapdata::SprintReach::Cannot`]): a sprint link only by its walking
    /// press, no jump link above `max_rise` metres (`None`: the grid's own).
    pub fn without_sprint(mut self, max_rise: Option<f32>) -> Self {
        self.reach = self.reach.and(mapdata::Reach::no_sprint(max_rise));
        self
    }

    /// [S6] For a body that takes no more of the links than `reach` (hard): its sprint and the falls it survives.
    pub(super) fn with_reach(mut self, reach: mapdata::Reach) -> Self {
        self.reach = self.reach.and(reach);
        self
    }

    /// What the body takes of the grid's links.
    pub fn reach(&self) -> mapdata::Reach {
        self.reach
    }

    /// Keeps out the regions `shut` gives true for, and every floor of
    /// them.
    #[cfg(test)]
    fn shutting_regions(
        mut self,
        regions: Arc<Regions>,
        shut: impl Fn(u32) -> bool + Send + Sync + 'static,
    ) -> Self {
        let shut: Arc<dyn Fn(u32) -> bool + Send + Sync> = Arc::new(shut);
        let (of, rule) = (regions, shut.clone());
        let before = self.floors.take();
        self.floors = Some(Arc::new(move |node| {
            !rule(of.of(node)) && before.as_ref().is_none_or(|f| f(node))
        }));
        let before = self.regions.take();
        self.regions = Some(Arc::new(move |region| {
            !shut(region) && before.as_ref().is_none_or(|f| f(region))
        }));
        self
    }

    /// Whether any of the filter is soft (a second search without it is
    /// worth making).
    pub(super) fn has_soft(&self) -> bool {
        !self.spots.is_empty() || !self.leaps.is_empty() || self.threat.is_some() || self.soft_floors.is_some()
    }

    /// This filter without its soft part.
    pub(super) fn without_soft(&self) -> Self {
        RouteFilter {
            spots: Vec::new(),
            leaps: Vec::new(),
            threat: None,
            soft: Soft::Shut,
            soft_floors: None,
            ..self.clone()
        }
    }

    /// Whether floor `node` is open to a search (hard and soft; a weighed
    /// search costs the soft part instead, [`Self::weight`]).
    pub(super) fn floor_open(&self, grid: &WalkGrid, node: NodeId) -> bool {
        if let Soft::Costed(_) = self.soft {
            return self.hard_open(grid, node) && self.threat.as_ref().is_none_or(|t| t.floor_open(grid, node));
        }
        self.hard_open(grid, node)
            && (self.spots.is_empty() || {
                let at = grid.position(node);
                !self.spots.iter().any(|&spot| stuck::near(spot, at))
            })
            && self.leaps.binary_search(&node).is_err()
            && self.threat.as_ref().is_none_or(|t| t.floor_open(grid, node))
            && self.soft_floors.as_ref().is_none_or(|f| f(node))
    }

    /// [A390] This filter with the landings of the jumps and drops the body gave up open again (its other rules kept, and the
    /// sprint links the client refuses it now, [`stuck::ShutKind::Refused`], still shut): a body a zone's way out would leave
    /// under its give-up takes any way out (`crossing::escape_borne`). [jump loop v2] The jumps its motor gave up for the match
    /// (`spent`, `Stuck::spent_landings`) stay shut too: the motor refuses a route over one at once, and the way out over it was
    /// handed again every tick (the confirm bench of 2026-11-23, Vector Laboratory batteries: 2,043 and 867 ways out over a shut
    /// landing, each failed at once, by one bot in a zone in batt-m7-s1 and in batt-m7-s2).
    pub(super) fn landings_opened(&self, spent: &[mapdata::Vec3]) -> RouteFilter {
        let mut opened = self.clone();
        opened.landings.retain(|shut| shut.kind == stuck::ShutKind::Refused || stuck::spent_covers(spent, shut));
        opened
    }

    /// Whether floor `node` is open to a search that drops the soft part
    /// (a crossing's, [`super::crossing`]).
    pub(super) fn hard_open(&self, grid: &WalkGrid, node: NodeId) -> bool {
        self.room.as_ref().is_none_or(|room| room.floor_open(node))
            && (self.landings.is_empty() || {
                let at = grid.position(node);
                !self.landings.iter().any(|shut| shut.covers(at))
            })
            && self.floors.as_ref().is_none_or(|f| f(node))
    }

    /// Whether the link from floor `a` to floor `b` is open to a search that tests floors alone: `b` is ([`Self::hard_open`]), and the
    /// link is none of a jump the body gave up ([`Self::shutting_jumps`]).
    pub(super) fn step_open(&self, grid: &WalkGrid, a: NodeId, b: NodeId) -> bool {
        self.hard_open(grid, b) && self.jumps.as_ref().is_none_or(|jumps| !jumps.shut_walk_is(a, b))
    }

    /// Whether region `region` is open to the region stage of a search.
    pub(super) fn region_open(&self, region: u32) -> bool {
        self.room.as_ref().is_none_or(|room| room.region_open(region))
            && self.regions.as_ref().is_none_or(|f| f(region))
            && self.threat.as_ref().is_none_or(|t| t.region_open(region))
    }

    /// The landings the body gave up, for the tests that read them.
    pub(super) fn landings(&self) -> &[stuck::Shut] {
        &self.landings
    }

    /// Both filters at once: a floor or region open only if open to both;
    /// the soft part of both.
    #[cfg(test)]
    fn and(mut self, other: &Self) -> Self {
        self.landings.extend(other.landings.iter().copied());
        self.walks = match (self.walks.take(), other.walks.clone()) {
            (Some(a), Some(b)) => Some(Arc::new(mapdata::regions::ShutWalks::shut_walks_of(
                a.shut_walk_pairs().iter().chain(b.shut_walk_pairs()).copied().collect(),
            ))),
            (a, b) => a.or(b),
        };
        self.jumps = [self.jumps.take(), other.jumps.clone()].into_iter().flatten().reduce(|a, b| {
            Arc::new(mapdata::regions::ShutWalks::shut_walks_of(a.shut_walk_pairs().iter().chain(b.shut_walk_pairs()).copied().collect()))
        });
        self.trap_links = match (self.trap_links.take(), other.trap_links.clone()) {
            (Some(a), Some(b)) => Some(Arc::new(a.and(&b))),
            (a, b) => a.or(b),
        };
        self.trap_ends = (self.trap_ends.0.or(other.trap_ends.0), self.trap_ends.1.or(other.trap_ends.1));
        self.walks_made = Default::default();
        self.spots.extend(other.spots.iter().copied());
        self.leaps.extend(other.leaps.iter().copied());
        self.leaps.sort_unstable();
        self.room = Room::intersect(self.room.take(), other.room.clone());
        self.reach = self.reach.and(other.reach);
        if self.threat.is_none() {
            self.threat = other.threat.clone();
        }
        if let Soft::Shut = self.soft {
            self.soft = other.soft.clone();
        }
        self.open_sides = match (self.open_sides, other.open_sides) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        self.failing = match (self.failing.take(), other.failing.clone()) {
            (Some(a), Some(b)) => Some(a.iter().chain(b.iter()).copied().collect()),
            (a, b) => a.or(b),
        };
        if let Some(theirs) = other.soft_floors.clone() {
            let mine = self.soft_floors.take();
            self.soft_floors = Some(Arc::new(move |node| {
                mine.as_ref().is_none_or(|f| f(node)) && theirs(node)
            }));
        }
        if let Some(theirs) = other.floors.clone() {
            let mine = self.floors.take();
            self.floors = Some(Arc::new(move |node| {
                mine.as_ref().is_none_or(|f| f(node)) && theirs(node)
            }));
        }
        if let Some(theirs) = other.regions.clone() {
            let mine = self.regions.take();
            self.regions = Some(Arc::new(move |region| {
                mine.as_ref().is_none_or(|f| f(region)) && theirs(region)
            }));
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::tactics::tests::field_with;

    /// A269c: a filter weighing the open sides puts its weight on a floor near one (a slab 6 m over the field: its edge has no link
    /// and no wall) and 1 on the others, the soft part's costs times it; nothing on a grid without the table of open sides; a weight
    /// of 1 or less is none; both filters at once weigh with the larger.
    #[test]
    fn the_open_sides_weigh_only_the_floors_near_them() {
        use crate::v026g::bots::body::tests::floor;
        use crate::v026g::bots::tactics::tests::{field_with_open_sides, field_with_solids};
        let slab = floor(50.0, 30.0, 56.0, 36.0, 6.0);
        let world = field_with_open_sides(&slab);
        let grid = &world.grid;
        let at = |grid: &WalkGrid, x: f32| grid.locate(Vec3::new(x, 6.0, 33.0), 0.3).unwrap();
        let (edge, middle) = (at(grid, 55.9), at(grid, 53.0));
        assert!(grid.near_open_side(edge) && !grid.near_open_side(middle));
        let open = RouteFilter::open().weighing_open_sides(3.0);
        assert!(open.weighs() && !RouteFilter::open().weighs());
        assert_eq!(open.weight(grid, edge), 3.0);
        assert_eq!(open.weight(grid, middle), 1.0);
        assert_eq!(open.clone().avoiding_floors(move |n| n != edge).weighing_threat(Arc::default(), Vec3::ZERO, Vec3::ZERO, 3.0).weight(grid, edge), SOFT_COST * 3.0);
        assert!(!RouteFilter::open().weighing_open_sides(1.0).weighs());
        assert_eq!(RouteFilter::open().weighing_open_sides(2.0).and(&open).weight(grid, edge), 3.0);
        assert_eq!(open.without_soft().weight(grid, edge), 3.0, "a cost, not a soft rule");
        let bare = field_with_solids(&slab, |_| {});
        assert_eq!(open.weight(&bare.grid, at(&bare.grid, 55.9)), 1.0, "no table, no weight");
    }

    /// [A390] With the landings opened, a floor a shut landing covers is open again, and the filter's other hard rules stay.
    #[test]
    fn opened_landings_open_their_floors_and_keep_the_other_rules() {
        let (world, _) = field();
        let grid = &world.grid;
        let (a, b) = (grid.locate(Vec3::new(20.0, 0.0, 20.0), 1.5).unwrap(), grid.locate(Vec3::new(30.0, 0.0, 20.0), 1.5).unwrap());
        let c = grid.locate(Vec3::new(40.0, 0.0, 20.0), 1.5).unwrap();
        let refused = stuck::Shut { kind: stuck::ShutKind::Refused, landing: grid.position(c), lasts: stuck::Lasts::Until(u32::MAX) };
        let shut = RouteFilter::shutting_landings(vec![stuck::Shut::jump(grid.position(a)), refused]).with_floors(move |n| n != b);
        assert!(!shut.hard_open(grid, a) && !shut.hard_open(grid, b) && !shut.hard_open(grid, c));
        let opened = shut.landings_opened(&[]);
        assert!(opened.hard_open(grid, a), "the landing's floor is open again");
        assert!(!opened.hard_open(grid, b), "the floor rule stays");
        assert!(!opened.hard_open(grid, c), "a sprint the client refuses stays shut");
        // [jump loop v2] A jump the body's motor gave up stays shut.
        let spent = shut.landings_opened(&[grid.position(a)]);
        assert!(!spent.hard_open(grid, a), "a spent jump's landing stays shut");
    }

    /// A grid and its regions to test on.
    fn field() -> (Arc<mapdata::World>, Arc<Regions>) {
        let world = field_with(|_| {});
        let regions = Arc::new(Regions::build(&world.grid, None));
        (world, regions)
    }

    fn nodes(grid: &WalkGrid) -> impl Iterator<Item = NodeId> {
        0..grid.len() as NodeId
    }

    #[test]
    fn soft_floors_are_kept_out_by_the_plain_search_and_dropped_with_the_soft_part() {
        let (world, _) = field();
        let one = nodes(&world.grid).nth(10).unwrap();
        let filter = RouteFilter::open().avoiding_floors(move |n| n != one);
        assert!(filter.has_soft());
        assert!(!filter.floor_open(&world.grid, one));
        assert!(filter.floor_open(&world.grid, one + 1));
        assert!(filter.hard_open(&world.grid, one));
        let hard = filter.without_soft();
        assert!(!hard.has_soft() && hard.floor_open(&world.grid, one));
        let both = filter.and(&RouteFilter::open().avoiding_floors(move |n| n != one + 1));
        assert!(!both.floor_open(&world.grid, one) && !both.floor_open(&world.grid, one + 1));
    }

    #[test]
    fn an_open_filter_keeps_nothing_out() {
        let (world, _) = field();
        let filter = RouteFilter::open();
        assert!(!filter.has_soft());
        assert!(nodes(&world.grid).all(|n| filter.floor_open(&world.grid, n)));
        assert!(filter.region_open(0) && filter.region_open(7));
    }

    #[test]
    fn two_filters_keep_the_lower_jump() {
        use mapdata::Reach;
        let high = RouteFilter::open().without_sprint(Some(1.0));
        let low = RouteFilter::open().without_sprint(Some(0.8));
        assert_eq!(RouteFilter::open().reach(), Reach::FULL);
        assert_eq!(high.clone().and(&RouteFilter::open()).reach(), Reach::no_sprint(Some(1.0)));
        assert_eq!(RouteFilter::open().and(&low).reach(), Reach::no_sprint(Some(0.8)));
        assert_eq!(high.and(&low).reach(), Reach::no_sprint(Some(0.8)));
        // No sprint without a jump limit still keeps the other's limit.
        let no_sprint = RouteFilter::open().without_sprint(None);
        assert_eq!(no_sprint.and(&low.clone()).reach(), Reach::no_sprint(Some(0.8)));
        // Not a soft part: the second search without the spots keeps it.
        assert_eq!(low.without_soft().reach(), Reach::no_sprint(Some(0.8)));
    }

    #[test]
    fn landings_are_hard_and_spots_soft() {
        let (world, _) = field();
        let grid = &world.grid;
        let node = nodes(grid).next().unwrap();
        let at = grid.position(node);
        let filter = RouteFilter::shutting_landings(vec![stuck::Shut::jump(at)]);
        assert!(!filter.floor_open(grid, node) && !filter.hard_open(grid, node));
        let spots = RouteFilter::open().avoiding(vec![at]);
        assert!(spots.has_soft());
        assert!(!spots.floor_open(grid, node), "kept clear of");
        assert!(spots.hard_open(grid, node), "but not a hard fact");
        let through = spots.without_soft();
        assert!(!through.has_soft() && through.floor_open(grid, node));
        // Both: the second search keeps the hard part.
        let both = filter.clone().and(&spots);
        assert!(!both.without_soft().floor_open(grid, node));
        assert_eq!(both.landings().len(), 1);
    }

    /// [keep off] A body that still stands at a spot it failed at: only the landings of the jumps off that spot are kept out (soft), so
    /// a search gets off it on foot; the plain rule keeps out every floor round the body. A spot it has left is kept out as before.
    #[test]
    fn a_spot_under_the_feet_keeps_out_the_jumps_off_it_alone() {
        use crate::v026g::bots::body::tests::floor;
        // A ground at 0 (x 0-10) and a deck 1.0 m up beside it (x 10-20): jumps all along the edge.
        let mut tris = floor(0.0, 0.0, 10.0, 20.0, 0.0).to_vec();
        tris.extend(floor(10.0, 0.0, 20.0, 20.0, 1.0));
        let grid = &WalkGrid::build(&tris, [0.0, 0.0, 20.0, 20.0], 0.25, mapdata::Body::client());
        let (spot, far) = (Vec3::new(9.6, 0.0, 5.0), Vec3::new(3.0, 0.0, 15.0));
        let ground = grid.locate(Vec3::new(9.0, 0.0, 5.0), 0.3).unwrap();
        let landings = stuck::jumps_off(grid, spot);
        assert!(!landings.is_empty() && landings.iter().all(|&n| grid.position(n).y > 0.9), "the deck's edge");
        let here = RouteFilter::open().avoiding_from(spot, vec![spot, far], grid);
        assert!(here.has_soft());
        for &landing in &landings {
            assert!(!here.floor_open(grid, landing) && here.hard_open(grid, landing) && here.without_soft().floor_open(grid, landing));
        }
        assert!(here.floor_open(grid, ground), "the ground round it is open");
        assert!(!RouteFilter::open().avoiding(vec![spot]).floor_open(grid, ground), "where the plain rule shuts it");
        let other = grid.locate(far, 0.3).unwrap();
        assert!(!here.floor_open(grid, other), "a spot it has left");
        // From elsewhere the spot is one it has left.
        let away = RouteFilter::open().avoiding_from(far, vec![spot], grid);
        assert!(!away.floor_open(grid, ground));
    }

    /// A region the filter shuts has every floor of it shut; the floors it
    /// shuts do not shut their region.
    #[test]
    fn floors_and_regions_agree() {
        let (world, regions) = field();
        let grid = &world.grid;
        let shut_region = regions.of(nodes(grid).next().unwrap());
        let filter = RouteFilter::open().shutting_regions(regions.clone(), move |r| r == shut_region);
        assert!(!filter.region_open(shut_region));
        for node in nodes(grid) {
            assert_eq!(
                filter.floor_open(grid, node),
                regions.of(node) != shut_region,
                "floor {node:?}"
            );
        }
        let one = nodes(grid).next().unwrap();
        let floors = RouteFilter::open().with_floors(move |n| n != one);
        assert!(!floors.floor_open(grid, one));
        assert!(floors.region_open(regions.of(one)), "the region stays open");
        // And of the two shuts both.
        let both = filter.and(&floors);
        assert!(!both.floor_open(grid, one) && !both.region_open(shut_region));
    }

    /// A weighed filter (K1 A2): a covered floor costs `1 + lane_cost` but
    /// near the ends, a soft-shut floor costs `SOFT_COST` and stays open;
    /// the weighed search goes round a costly strip the plain one crosses.
    #[test]
    fn a_weighed_filter_costs_the_lanes_and_the_soft_part_and_the_search_goes_round() {
        let (world, regions) = field();
        let grid = &world.grid;
        // The strip x 20-30, z 0-20 covered (the wall at x 40 leaves the way
        // round by z 25-40).
        let strip: Vec<u32> = (0..regions.len() as u32)
            .filter(|&r| {
                let m = grid.position(regions.middle(r));
                (20.0..30.0).contains(&m.x) && m.z < 20.0
            })
            .collect();
        let of = regions.clone();
        let covered = Arc::new(Covered::build(strip.clone(), regions.len(), Arc::new(move |n| of.of(n))));
        let (a, b) = (Vec3::new(5.0, 0.0, 10.0), Vec3::new(38.0, 0.0, 10.0));
        let (na, nb) = (grid.locate(a, 1.5).unwrap(), grid.locate(b, 1.5).unwrap());
        let hot = mapdata::grid::HotIndex::for_grid(grid);
        // A covered floor far from both ends: the middle of the strip's region
        // nearest (25, 10).
        let mid = |r: u32| grid.position(regions.middle(r));
        let r = *strip.iter().min_by(|x, y| mid(**x).distance_xz(Vec3::new(25.0, 0.0, 10.0)).total_cmp(&mid(**y).distance_xz(Vec3::new(25.0, 0.0, 10.0)))).unwrap();
        let inside = regions.middle(r);
        let plain = RouteFilter::open();
        assert!(!plain.weighs() && plain.weight(grid, inside) == 1.0);
        let weighed = RouteFilter::open().weighing_threat(covered.clone(), a, b, 3.0);
        assert!(weighed.weighs());
        assert_eq!(weighed.weight(grid, inside), 4.0);
        assert_eq!(weighed.weight(grid, na), 1.0, "the start's own ground is free");
        // The soft part: open, at its cost.
        let soft = RouteFilter::open().avoiding_floors(move |n| n != inside).weighing_threat(covered.clone(), a, b, 3.0);
        assert!(soft.floor_open(grid, inside));
        assert_eq!(soft.weight(grid, inside), SOFT_COST);
        // The searches: the plain one crosses the strip, a costly one goes round.
        let search = |filter: &RouteFilter| {
            let weight = |n| filter.weight(grid, n);
            let mut iters = usize::MAX;
            crate::v026g::bots::path::plan_start(
                crate::v026g::bots::path::Ground { grid, regions: &regions, hot: &hot },
                na,
                nb,
                |n| filter.floor_open(grid, n),
                |r| filter.region_open(r),
                crate::v026g::bots::path::Limits {
                    reach: filter.reach(),
                    weight: filter.weighs().then_some(&weight as &dyn Fn(NodeId) -> f32),
                    shut: filter.walks(),
                    failing: None,
                },
                &mut iters,
            )
            .ok()
            .flatten()
            .unwrap()
        };
        let in_strip = |route: &crate::v026g::bots::path::Route| {
            route.points().windows(2).any(|w| {
                (0..=10).any(|k| {
                    let p = w[0].at + (w[1].at - w[0].at) * (k as f32 / 10.0);
                    covered.exposed_at(grid, p) && p.distance_xz(a) > threat::FREE_M && p.distance_xz(b) > threat::FREE_M
                })
            })
        };
        assert!(in_strip(&search(&plain)), "the plain route crosses the strip");
        // The two passes (K1 A2): the costed regions' corridor gives the room,
        // the weighed floor search runs in it. The regions' own corridor of
        // `plan_start` is not weighed: alone, the costly strip is crossed at
        // its cost when the corridor runs through it.
        let free = [regions.of(na), regions.of(nb)];
        let room = threat::costed_corridor(&threat::LaneMap { grid, regions: &regions, covered: &covered, free: &free }, regions.of(na), regions.of(nb), 30.0, |_| true).unwrap();
        let of = regions.clone();
        let round = search(
            &RouteFilter::open()
                .keeping_to(Arc::new(room), Arc::new(move |n| of.of(n)))
                .weighing_threat(covered.clone(), a, b, 30.0),
        );
        assert!(!in_strip(&round), "{round:?}");
    }

    /// The regions a held threat spot sees are kept out as a preference,
    /// but for the ends' own ground; a second search drops them.
    #[test]
    fn a_threats_covered_regions_are_soft_and_the_ends_stay_open() {
        let (world, regions) = field();
        let grid = &world.grid;
        let first = nodes(grid).next().unwrap();
        let covered_region = regions.of(first);
        let covered = Arc::new(Covered::build(vec![covered_region], regions.len(), { let regions = regions.clone(); Arc::new(move |n| regions.of(n)) }));
        let far = Vec3::new(1_000.0, 0.0, 1_000.0);
        let filter = RouteFilter::open().avoiding_threat(covered.clone(), far, far, vec![]);
        assert!(filter.has_soft());
        assert!(!filter.region_open(covered_region));
        for node in nodes(grid) {
            assert_eq!(filter.floor_open(grid, node), regions.of(node) != covered_region);
            assert!(filter.hard_open(grid, node), "not a hard fact");
        }
        // An end on the covered ground keeps the floors within 10 m of it
        // open, and a free region is open.
        let at = grid.position(first);
        let near = RouteFilter::open().avoiding_threat(covered.clone(), at, far, vec![covered_region]);
        assert!(near.floor_open(grid, first) && near.region_open(covered_region));
        // The second search is the plain one.
        let through = filter.without_soft();
        assert!(!through.has_soft() && through.region_open(covered_region));
        // Nothing covered: no soft part at all.
        let none = RouteFilter::open().avoiding_threat(Arc::default(), far, far, vec![]);
        assert!(!none.has_soft());
        // Joined with another filter, the threat stays.
        assert!(!RouteFilter::open().and(&filter).region_open(covered_region));
    }

    #[test]
    fn keeping_to_concrete_room_matches_regions_floors_and_intersection() {
        let (world, regions) = field();
        let grid = &world.grid;
        let n = regions.len();
        assert!(n >= 2, "field grid should have at least 2 regions");
        let r0 = 0u32;
        let r1 = 1u32;
        let mut mask_a = vec![false; n];
        mask_a[r0 as usize] = true;
        mask_a[r1 as usize] = true;
        let mut mask_b = vec![false; n];
        mask_b[r1 as usize] = true;
        let of_a: threat::RegionOf = {
            let regions = regions.clone();
            Arc::new(move |node| regions.of(node))
        };
        let of_b: threat::RegionOf = {
            let regions = regions.clone();
            Arc::new(move |node| regions.of(node))
        };
        let fa = RouteFilter::open().keeping_to(Arc::new(mask_a), of_a.clone());
        assert!(fa.region_open(r0) && fa.region_open(r1));
        assert!(!fa.region_open(n as u32), "out-of-range region is shut");
        for node in nodes(grid) {
            let r = regions.of(node);
            let want = r == r0 || r == r1;
            assert_eq!(fa.hard_open(grid, node), want);
            assert_eq!(fa.floor_open(grid, node), want);
        }
        // Hard rule: survives without_soft() and landings_opened().
        let hard = fa.without_soft().landings_opened(&[]);
        assert!(hard.region_open(r0) && hard.region_open(r1));
        // Intersecting via a second keeping_to or `and` keeps only r1.
        let both_chained = fa.clone().keeping_to(Arc::new(mask_b.clone()), of_a);
        let both_anded = fa.and(&RouteFilter::open().keeping_to(Arc::new(mask_b), of_b));
        for filter in [&both_chained, &both_anded] {
            assert!(!filter.region_open(r0) && filter.region_open(r1));
            for node in nodes(grid) {
                assert_eq!(filter.hard_open(grid, node), regions.of(node) == r1);
            }
        }
    }
}
