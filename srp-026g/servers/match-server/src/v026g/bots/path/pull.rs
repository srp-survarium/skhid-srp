//! A grid path pulled straight ([`pull`]): only its real corners left, each straight leg tested ([`straight`]), and the planner's
//! records of its links put on the route.

use mapdata::{LinkKind, NodeId, WalkGrid};
use mapdata::grid::controlled::PullWalk;

use super::{Route, Waypoint};
use super::links::SPRINT_FLIGHT_MPS;
use super::presses::{DropLine, Leap, LetGo, RiserPress, RiserUp, WalkOffRelease};
use super::unverified_legs::{UnverifiedLeg, VERIFY_LEGS_AHEAD, unverified};
#[cfg(test)]
use mapdata::Vec3;
#[cfg(test)]
use super::counts::{SEARCHES, cpu_us_since};
#[cfg(test)]
use super::planning::plan;

/// A straight line is not tried farther than this (metres): the check
/// walks every cell of it.
const MAX_STRAIGHT_M: f32 = 40.0;

/// A route's floor heights ([`Route::progress`]) are kept where they change
/// by this much from the last kept (between, on the line), metres: well
/// under [`OFF_ROUTE_HEIGHT_M`], and a ramp of 30 m keeps a few dozen.
const FLOOR_SAMPLE_M: f32 = 0.1;

/// A grid path pulled straight: only the real corners left (module
/// documentation).
/// [marked walk] The routes found that take a marked walk ([`WalkGrid::walk_marked`], priced as a link no press makes, so taken
/// only where no other way goes), for the server's log ([`take_marked_walk_routes`]).
static MARKED_WALK_ROUTES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// [A334] The pulled legs kept straight since the last call though the poll's walk budget left them unwalked
/// ([`PullWalk::Unknown`], [`UnverifiedLeg`]), for the server's log ([`take_pull_walk_unknown`]).
static PULL_WALK_UNKNOWN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// [A334] The pulled legs kept unverified since the last call, the count set back to 0.
pub fn take_pull_walk_unknown() -> u64 {
    PULL_WALK_UNKNOWN.swap(0, std::sync::atomic::Ordering::Relaxed)
}

/// [marked walk] The routes that took a marked walk since the last call, the count set back to 0.
pub fn take_marked_walk_routes() -> u64 {
    MARKED_WALK_ROUTES.swap(0, std::sync::atomic::Ordering::Relaxed)
}

/// [marked walk] Counts (and logs at debug) a route found that takes a marked walk: a link the client's walk tick does not
/// walk, which the search took because no other way goes.
fn note_marked_walks(grid: &WalkGrid, path: &mapdata::Path) {
    if grid.walk_marked_count() == 0 {
        return;
    }
    let mut taken = path
        .nodes
        .windows(2)
        .zip(path.kinds.iter().skip(1))
        .filter(|&(w, &kind)| kind == LinkKind::Walk && grid.walk_marked(w[0], w[1]))
        .map(|(w, _)| (w[0], w[1]))
        .peekable();
    if let Some(&(a, b)) = taken.peek() {
        MARKED_WALK_ROUTES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if log::log_enabled!(log::Level::Debug) {
            let (p, q) = (grid.position(a), grid.position(b));
            log::debug!(
                "bots: a route takes {} marked walk(s), the first ({:.2}, {:.2}, {:.2}) -> ({:.2}, {:.2}, {:.2}): no other way goes",
                taken.count(),
                p.x,
                p.y,
                p.z,
                q.x,
                q.y,
                q.z
            );
        }
    }
}

/// Thread-local pooled bitset of nodes belonging to the current path in [`pull_straight_with`],
/// replacing sorted `Vec<NodeId>` + `binary_search` with O(1) bit lookups and zero per-call allocation.
struct OnPath<'a> {
    words: Vec<u64>,
    nodes: &'a [NodeId],
}

thread_local! {
    static ON_PATH_POOL: std::cell::Cell<Option<Vec<u64>>> = const { std::cell::Cell::new(None) };
}

impl<'a> OnPath<'a> {
    fn new(grid_len: usize, nodes: &'a [NodeId]) -> Self {
        let need = grid_len.div_ceil(64);
        let mut words = ON_PATH_POOL.try_with(|p| p.take()).ok().flatten().unwrap_or_default();
        if words.len() < need {
            words.resize(need, 0);
        }
        for &n in nodes {
            let idx = n as usize >> 6;
            if let Some(w) = words.get_mut(idx) {
                *w |= 1u64 << (n & 63);
            }
        }
        Self { words, nodes }
    }

    #[inline]
    fn contains(&self, n: NodeId) -> bool {
        self.words
            .get(n as usize >> 6)
            .is_some_and(|&w| (w >> (n & 63)) & 1 != 0)
    }
}

impl Drop for OnPath<'_> {
    fn drop(&mut self) {
        for &n in self.nodes {
            if let Some(w) = self.words.get_mut(n as usize >> 6) {
                *w = 0;
            }
        }
        let words = std::mem::take(&mut self.words);
        let _ = ON_PATH_POOL.try_with(|p| {
            let prev = p.take();
            p.set(Some(match prev {
                Some(existing) if existing.capacity() >= words.capacity() => existing,
                _ => words,
            }));
        });
    }
}

/// RAII guard that pauses `pull_walk_verdict` budget spending once [`pull_straight_with`] moves past
/// [`VERIFY_LEGS_AHEAD`] legs, so already-cached verdicts apply immediately while uncached legs return
/// [`PullWalk::Unknown`] for lazy verification by [`Route::verify_ahead`].
struct DeferredPullBudget(std::cell::Cell<Option<u32>>);

impl DeferredPullBudget {
    fn new() -> Self {
        Self(std::cell::Cell::new(None))
    }

    fn pause(&self) {
        if self.0.get().is_none() {
            let left = mapdata::grid::controlled::pull_walk_budget_left();
            if left > 0 {
                mapdata::grid::controlled::set_pull_walk_budget(0);
            }
            self.0.set(Some(left));
        }
    }
}

impl Drop for DeferredPullBudget {
    fn drop(&mut self) {
        if let Some(left) = self.0.get()
            && left > 0
        {
            mapdata::grid::controlled::set_pull_walk_budget(left);
        }
    }
}

/// `shut`: the walk steps a pulled leg may not cross ([`mapdata::regions::ShutWalks`]; the search kept off them, and so does each straight leg).
pub(super) fn pull(grid: &WalkGrid, path: mapdata::Path, allowed: impl Fn(NodeId) -> bool, shut: Option<&mapdata::regions::ShutWalks>) -> Route {
    note_marked_walks(grid, &path);
    #[cfg(test)]
    let (started, started_cpu, floors) = (std::time::Instant::now(), super::super::cpu_time::thread(), path.nodes.len() as u64);
    #[cfg(test)]
    let checks = std::cell::Cell::new(0u64);
    let shut_step = |a: NodeId, b: NodeId| shut.is_some_and(|shut| shut.shut_walk_is(a, b));
    let deferred = DeferredPullBudget::new();
    let route = pull_straight_with(
        grid,
        path,
        &allowed,
        &|a, b| grid.walk_crouched(a, b),
        &|leg_idx, a, b| {
            if leg_idx > VERIFY_LEGS_AHEAD {
                deferred.pause();
            }
            grid.pull_walk_verdict(a, b)
        },
        &shut_step,
        &|| {
            #[cfg(test)]
            checks.set(checks.get() + 1);
        },
    );
    drop(deferred);
    #[cfg(test)]
    SEARCHES.with(|s| {
        let mut c = s.get();
        c.pulls += 1;
        c.pull_us += started.elapsed().as_secs_f64() * 1e6;
        c.pull_cpu_us += cpu_us_since(started_cpu);
        c.pull_floors += floors;
        c.straight_checks += checks.get();
        s.set(c);
    });
    route
}

/// `walk_crouched`: whether the Walk link `a` -> `b` is one only a crouching body walks (`WalkGrid::walk_crouched`; a test
/// marks its own). `verdict`: whether the client's walk tick walks a pulled leg (`WalkGrid::pull_walk_verdict`; a test gives its own).
/// `shut_step`: [held fail-fast] whether the step `a` -> `b` is shut to the search (`mapdata::regions::ShutWalks`): a straight leg
/// never crosses one.
#[allow(clippy::too_many_arguments)]
pub(super) fn pull_straight(
    grid: &WalkGrid,
    path: mapdata::Path,
    allowed: impl Fn(NodeId) -> bool,
    walk_crouched: &dyn Fn(NodeId, NodeId) -> bool,
    verdict: &dyn Fn(NodeId, NodeId) -> PullWalk,
    shut_step: &dyn Fn(NodeId, NodeId) -> bool,
    checked: &dyn Fn(),
) -> Route {
    pull_straight_with(grid, path, allowed, walk_crouched, &|_, a, b| verdict(a, b), shut_step, checked)
}

#[allow(clippy::too_many_arguments)]
fn pull_straight_with(
    grid: &WalkGrid,
    path: mapdata::Path,
    allowed: impl Fn(NodeId) -> bool,
    walk_crouched: &dyn Fn(NodeId, NodeId) -> bool,
    verdict: &dyn Fn(usize, NodeId, NodeId) -> PullWalk,
    shut_step: &dyn Fn(NodeId, NodeId) -> bool,
    checked: &dyn Fn(),
) -> Route {
    // [S6] The kind of the link into each node: the one the search took and priced (`Path::kinds`). One pair of floors may
    // have both a plain Jump and a flown GapJump (#1953); the first link a -> b was taken before, the Jump even where the
    // search priced the flown one.
    let mapdata::Path { nodes, kinds: into, .. } = path;
    debug_assert_eq!(into.len(), nodes.len(), "a path's link kinds, one per floor");
    for k in 1..nodes.len() {
        if let Some((_, first)) = grid.links(nodes[k - 1]).find(|(next, _)| *next == nodes[k])
            && first != into[k]
        {
            log::debug!(
                "nav: route step {} -> {}: searched {:?}, first link {:?}",
                nodes[k - 1],
                nodes[k],
                into[k],
                first
            );
        }
    }
    // O(N) prefix sums over the path's floors and steps: O(1) `low`, `risky`, and fast-path guards for `room` / `crouch_link`.
    let n_nodes = nodes.len();
    let mut low_node_prefix = Vec::with_capacity(n_nodes + 1);
    low_node_prefix.push(0u32);
    let mut tight_wall_prefix = Vec::with_capacity(n_nodes + 1);
    tight_wall_prefix.push(0u32);
    let mut crouch_link_prefix = Vec::with_capacity(n_nodes);
    let mut step_y_prefix = Vec::with_capacity(n_nodes);
    let pull_walk = grid.pull_walk();
    let mut prev_y = 0.0f32;
    for (k, &n) in nodes.iter().enumerate() {
        let low_n = u32::from(!grid.can_stand(n));
        low_node_prefix.push(low_node_prefix[k] + low_n);
        let tight = if pull_walk {
            u32::from(grid.wall_clearance(n).is_none_or(|c| c < crate::v026g::bots::tuning::PULL_HOLD_M))
        } else {
            0
        };
        tight_wall_prefix.push(tight_wall_prefix[k] + tight);
        let y = grid.position(n).y;
        if k == 0 {
            crouch_link_prefix.push(0u32);
            step_y_prefix.push(0u32);
        } else {
            crouch_link_prefix.push(crouch_link_prefix[k - 1] + u32::from(walk_crouched(nodes[k - 1], n)));
            let big_y = if pull_walk { u32::from((y - prev_y).abs() > PULL_WALK_LEVEL_M) } else { 0 };
            step_y_prefix.push(step_y_prefix[k - 1] + big_y);
        }
        prev_y = y;
    }
    // A leg is walked crouched where a floor of its path has no standing room, or a Walk link of its path only a crouching body
    // walks (`WalkGrid::walk_crouched`, [`mapdata::grid::WalkGait::Crouch`]: both floors may have standing room, the client's tick
    // refuses the standing body under a low ceiling between them; nav-team's stalls s5 and s40, #1770).
    let low = |from: usize, to: usize| {
        low_node_prefix[to + 1] > low_node_prefix[from] || crouch_link_prefix[to] > crouch_link_prefix[from]
    };
    // A line pulled straight crosses no lip, and no floor near a fall or
    // a lip ([`WalkGrid::near_fall`], [`WalkGrid::near_lip`]), that the
    // search kept off ([`WalkGrid::is_lip`]): cutting a corner over a
    // ledge's edge is how a bot strays off it (player_bots_stuck.md §8.5).
    // Half the unplanned falls on a route's leg were off such a cut (the
    // fall-class bench, 2026-10-25). A leg to a drop's take-off goes in
    // across the band, as the drop asks.
    // [A333] Likewise a floor nearer a wall than the client's body holds ([`WalkGrid::pull_tight`], the grid's pull hold:
    // `grid.wall_clear_pull`): a leg crosses it only as a floor of the path, so a leg pulled past a wall's corner or along a
    // wall keeps to the cells the search took (the client-tick stand-in stopped at such legs, A333).
    let edge = |n: NodeId| grid.is_lip(n) || grid.near_fall(n) || grid.near_lip(n);
    let on_path = OnPath::new(grid.len(), &nodes);
    let kept_back = |n: NodeId| allowed(n) && (on_path.contains(n) || (!edge(n) && !grid.pull_tight(n)));
    // The edge floors a drop's take-off is walked to over (the take-off,
    // and the edge floors before it to it).
    let mut to_drop = vec![false; nodes.len()];
    for k in (0..nodes.len().saturating_sub(1)).rev() {
        // A gap link's take-off is at an edge too.
        let leaves_edge = matches!(into[k + 1], LinkKind::Drop | LinkKind::GapDrop | LinkKind::GapJump);
        to_drop[k] = edge(nodes[k]) && (leaves_edge || (into[k + 1] == LinkKind::Walk && to_drop[k + 1]));
    }
    let mut unverified_legs: Vec<UnverifiedLeg> = Vec::new();
    let mut leg_paths: Vec<(NodeId, LinkKind)> = Vec::new();
    let mut points = vec![Waypoint {
        at: grid.position(nodes[0]),
        node: nodes[0],
        jump: None,
        low: false,
    }];
    let mut sprint_drops = Vec::new();
    let mut ledge_leads = Vec::new();
    let mut walk_offs = Vec::new();
    let mut ledge_tops = Vec::new();
    // [walk lane] The lane walks the route takes ([`Route::lane_walks`]).
    let mut lanes = Vec::new();
    // The floors of the leg from node `from` to node `to`, by distance
    // along the route (`start` at `from`).
    let mut floors = vec![(0.0, grid.position(nodes[0]).y)];
    let mut start = 0.0;
    // `side_m`: a step across onto a walk lane's line before the leg ([`WalkGrid::walk_lane`]), on the route's distance.
    let mut leg = |from: usize, to: usize, floors: &mut Vec<(f32, f32)>, side_m: f32| {
        start += side_m;
        let (a, b) = (grid.position(nodes[from]), grid.position(nodes[to]));
        let length = a.distance_xz(b);
        let (dx, dz) = if length < 1e-6 {
            (0.0, 0.0)
        } else {
            ((b.x - a.x) / length, (b.z - a.z) / length)
        };
        for k in from + 1..=to {
            let p = grid.position(nodes[k]);
            let along = ((p.x - a.x) * dx + (p.z - a.z) * dz).clamp(0.0, length);
            let last = floors.last().map_or(f32::NAN, |f| f.1);
            if k == to || (p.y - last).abs() >= FLOOR_SAMPLE_M {
                floors.push((start + along, p.y));
            }
        }
        start += length;
    };
    let mut i = 0;
    while i + 1 < nodes.len() {
        // A jump or a drop is taken as it is, corner to corner.
        if into[i + 1] != LinkKind::Walk {
            i += 1;
            points.push(Waypoint {
                at: grid.position(nodes[i]),
                node: nodes[i],
                jump: match into[i] {
                    LinkKind::Jump if grid.position(nodes[i]).y - grid.position(nodes[i - 1]).y > grid.body().max_jump => {
                        Some(Leap::SprintLedge)
                    }
                    LinkKind::Jump => Some(Leap::Ledge),
                    // A gap or rim link: pressed as the grid flew it ([`Leap::of_link`]), or walked off with no key (a plain
                    // leg the body falls along).
                    kind if kind.is_off_mesh() => grid.off_link(nodes[i - 1], nodes[i]).and_then(|l| Leap::of_link(&l)),
                    _ => None,
                },
                low: low(i - 1, i),
            });
            if into[i] == LinkKind::Jump
                && let Some(lead) = grid.press_lead(nodes[i - 1], nodes[i])
            {
                let least = grid.press_least(nodes[i - 1], nodes[i]).unwrap_or(0.0);
                ledge_leads.push((grid.position(nodes[i]), lead, least));
            }
            if into[i] == LinkKind::Jump {
                ledge_tops.push((grid.position(nodes[i]), top_depth(grid, nodes[i - 1], nodes[i])));
            }
            if into[i] == LinkKind::Drop {
                sprint_drops.push((grid.position(nodes[i]), grid.drop_harmless_at(nodes[i - 1], nodes[i], SPRINT_FLIGHT_MPS)));
                // [F2/F3] Its let-go, as the grid proves the drop's landing.
                walk_offs.push(WalkOffRelease {
                    take_off: grid.position(nodes[i - 1]),
                    landing: grid.position(nodes[i]),
                    let_go: LetGo::Standing,
                    crouched: false,
                    line: DropLine::ToLanding,
                });
            } else if into[i] == LinkKind::GapDrop
                && let Some(link) = grid.off_link(nodes[i - 1], nodes[i])
                && link.press.is_walk_off()
            {
                // A drop walked off the edge: made only where the body lands on one level at every walk-off speed, a
                // sprint's included (`gap::WALK_OFF_SPEEDS`), so it is harmless at a sprint. It is the route's own
                // fall: the lip guard (its take-off is a lip, #710) lets the body over the edge.
                // [taught presses] A crouched walk-off (`Takeoff::WalkOffCrouched`) lands only as the builder flew it, crouched
                // at the crouch speed (`drop_check::walk_off_rest` with the crouch key held from the take-off floor, through the
                // fall and the rest): the crouch held on its leg and through its let-go ([`WalkOffRelease::crouched`]); no sprint.
                let crouched = link.press.walks_off_crouched();
                sprint_drops.push((grid.position(nodes[i]), !crouched));
                // The flight starts crouched on the take-off floor's centre: the drop's leg is low, so both walks crouch (and
                // let the sprint go) from `motor::LOW_AHEAD_M` before the take-off; the client's capsule crouches on the key's
                // tick (`setup_crouch_state` 0x7F1A0, `controller::tick` `set_crouched`).
                if crouched && let Some(point) = points.last_mut() {
                    point.low = true;
                }
                walk_offs.push(WalkOffRelease {
                    take_off: grid.position(nodes[i - 1]),
                    landing: grid.position(nodes[i]),
                    let_go: LetGo::Standing,
                    crouched,
                    line: DropLine::of_link(&link),
                });
            } else if into[i] == LinkKind::GapDrop
                && let Some(link) = grid.off_link(nodes[i - 1], nodes[i])
                && let mapdata::grid::gap::Takeoff::Release { at, crouched } = link.press
            {
                // [A1b] A drop walked off at release: a planned drop the lip guard lets the body over, never sprinted into (the
                // release is the walk's), and its release for the motor.
                let (take_off, landing) = (grid.position(nodes[i - 1]), grid.position(nodes[i]));
                sprint_drops.push((landing, false));
                walk_offs.push(WalkOffRelease { take_off, landing, let_go: LetGo::At(at.metres()), crouched, line: DropLine::of_link(&link) });
            }
            leg(i - 1, i, &mut floors, 0.0);
            continue;
        }
        let mut j = i + 1;
        // A line pulled straight crosses a floor a standing body does not fit under only where the path's own floors of that
        // leg do: the leg is then marked low from them ([`Waypoint::low`]) and walked crouched. A line cut under a low ceiling
        // the search went round was marked standing, and the motor walked it standing into the ceiling (nav-team's stall s5,
        // Cologne: 725 of 164,001 legs not marked low crossed such a floor, the census
        // `pulled_legs_under_low_ceilings_on_a_real_map`).
        let room = |n: NodeId, upto: usize| {
            grid.can_stand(n) || (low_node_prefix[upto + 1] > low_node_prefix[i] && nodes[i..=upto].contains(&n))
        };
        // Likewise a Walk link only a crouching body walks: the line crosses one only where the path's own links of the leg do.
        // `walks_straight` asks for the floors in the line's order, so the floor before is the link's start.
        let crouch_link = |a: NodeId, b: NodeId, upto: usize| {
            walk_crouched(a, b)
                && (crouch_link_prefix[upto] == crouch_link_prefix[i] || !nodes[i..=upto].windows(2).any(|w| w[0] == a && w[1] == b))
        };
        // [A334] O(1) prefix-sum check: whether `nodes[i..=j]` includes a step over `PULL_WALK_LEVEL_M` or a tight-wall floor.
        let risky = |i: usize, j: usize| step_y_prefix[j] > step_y_prefix[i] || tight_wall_prefix[j + 1] > tight_wall_prefix[i];
        // A risky leg longer than [`PULL_WALK_LEG_M`] is first shortened to it (no walk): one walk test is then a bounded
        // number of client ticks, and a failed leg a bounded number of tests (the CPU spikes of long legs).
        let long = |i: usize, j: usize| grid.position(nodes[i]).distance_xz(grid.position(nodes[j])) > PULL_WALK_LEG_M;
        while j + 1 < nodes.len()
            && into[j + 1] == LinkKind::Walk
            && !(pull_walk && risky(i, j + 1) && long(i, j + 1))
            && {
                checked();
                let (before, crouch_end) = (std::cell::Cell::new(nodes[i]), std::cell::Cell::new(false));
                let line = |n: NodeId| {
                    let a = before.replace(n);
                    let crouch = crouch_link(a, n, j + 1);
                    // The walk takes the end floor whatever `allowed` says: a crouch link into it is refused here (`line` is asked first, so
                    // it sees every floor in order).
                    crouch_end.set(crouch_end.get() || (crouch && n == nodes[j + 1]));
                    room(n, j + 1) && !crouch && !shut_step(a, n)
                };
                let walks = if to_drop[j + 1] {
                    straight_where(grid, nodes[i], nodes[j + 1], |n| line(n) && allowed(n))
                } else {
                    straight_where(grid, nodes[i], nodes[j + 1], |n| line(n) && kept_back(n))
                };
                walks && !crouch_end.get()
            }
        {
            j += 1;
        }
        // [A334] A leg the client's walk tick does not walk is pulled back, a floor at a time, to one it walks or to the next
        // floor of the path (a grid link): `grid.pull_walk`, the grid's extra ([`WalkGrid::pull_walk_verdict`]). With the
        // client-tick stand-in 93 % of the routes stuck were on pulled legs over several cells (fx-zones' route-stuck table).
        // [pull unknown] A leg the budget left unwalked ([`PullWalk::Unknown`]) is kept straight and unverified
        // ([`UnverifiedLeg`]): it is tested before the body walks it ([`Route::verify_ahead`]), not pulled back a floor at a time.
        let leg_idx = points.len();
        let mut unknown = false;
        while j > i + 1 && pull_walk && risky(i, j) {
            if long(i, j) {
                j -= 1;
                continue;
            }
            match verdict(leg_idx, nodes[i], nodes[j]) {
                PullWalk::Walks => break,
                PullWalk::Fails => j -= 1,
                PullWalk::Unknown => {
                    unknown = true;
                    break;
                }
            }
        }
        let from = i;
        i = j;
        // [walk lane] A Walk link the client's walk tick makes only from a side line of the walk check
        // ([`WalkGrid::walk_lane`]; a straight line stops at its foot, [`WalkGrid::climbed_not_walked`]) is walked on that
        // line: from its start beside the foot to its end beside the top. batt-m3's floor 421325 up to 421323: bots walking
        // the centre line pushed under the riser at 0 m/s.
        if j == from + 1
            && let Some(lane) = grid.walk_lane(nodes[from], nodes[j])
        {
            let (start_at, end_at) = lane.line(grid.position(nodes[from]), grid.position(nodes[j]));
            let before = points.last().map_or(start_at, |p| p.at);
            points.push(Waypoint { at: start_at, node: nodes[from], jump: None, low: low(from, j) });
            points.push(Waypoint { at: end_at, node: nodes[j], jump: None, low: low(from, j) });
            lanes.push((nodes[from], nodes[j], lane));
            // The side step onto the line: the floors' distances along the route stay those of its points.
            leg(from, i, &mut floors, before.distance_xz(start_at));
            continue;
        }
        points.push(Waypoint {
            at: grid.position(nodes[i]),
            node: nodes[i],
            jump: None,
            low: low(from, i),
        });
        if unknown {
            PULL_WALK_UNKNOWN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            unverified::kept();
            let first = leg_paths.len() as u32;
            // The first floor's link in is the leg's start: a Walk, as a path's start is.
            leg_paths.extend(nodes[from..=i].iter().zip(&into[from..=i]).enumerate().map(|(k, (&n, &kind))| (n, if k == 0 { LinkKind::Walk } else { kind })));
            unverified_legs.push(UnverifiedLeg { a: nodes[from], b: nodes[i], to: points.len() - 1, floors: (first, (i + 1 - from) as u32) });
        }
        leg(from, i, &mut floors, 0.0);
    }
    let mut route = Route::with_floors(points, floors);
    route.unverified = unverified_legs;
    route.leg_paths = leg_paths;
    route.sprint_drops = sprint_drops;
    route.ledge_leads = ledge_leads;
    route.walk_offs = walk_offs;
    route.ledge_tops = ledge_tops;
    route.lane_walks = lanes;
    // [S1] And the tops of its sprint climbs (`mapdata::grid::gap::Takeoff::Climb`): a sprinting body climbs an edge to 1.15 m
    // with no jump, so the riser's way (sprint into it) is the client's for both.
    let climb = |i: usize| {
        if !into[i].is_off_mesh() {
            return None;
        }
        grid.off_link(nodes[i - 1], nodes[i]).filter(|l| l.press == mapdata::grid::gap::Takeoff::Climb)
    };
    route.risers = (1..nodes.len())
        .filter(|&i| {
            (into[i] == LinkKind::Walk && grid.link_gait(nodes[i - 1], nodes[i]) == Some(mapdata::grid::WalkGait::SprintOrJump))
                || climb(i).is_some()
        })
        .map(|i| RiserUp {
            top: grid.position(nodes[i]),
            take_off: grid.position(nodes[i - 1]),
            // [S1] A sprint climb is sprinted into; [S6] a body that may not sprint plays its walking press
            // ([`RiserPress::of_climb`]), else it is counted as a riser with no press.
            press: match climb(i) {
                Some(link) => RiserPress::of_climb(&link),
                None => RiserPress::of(grid.riser(nodes[i - 1], nodes[i])),
            },
        })
        .collect();
    // [S7] Its crouched climbs, for the log.
    route.crouch_climbs = (1..nodes.len())
        .filter(|&i| {
            into[i] == LinkKind::Walk
                && walk_crouched(nodes[i - 1], nodes[i])
                && grid.position(nodes[i]).y - grid.position(nodes[i - 1]).y > mapdata::grid::controlled::CUT_RISE_M
        })
        .map(|i| (grid.position(nodes[i - 1]), grid.position(nodes[i])))
        .collect();
    route.planned = true;
    route
}

/// How deep the top of the jump link `a` to `b` is past its face, metres, along the jump: the floors walked on past `b`
/// in the jump's direction, each a Walk link (up to [`TOP_DEPTH_MAX_M`]), and the half cell from the face to `b`'s
/// centre. The sprint lift needs a top this deep to carry the body up ([`motor::LIFT_TOP_M`]).
pub(crate) fn top_depth(grid: &WalkGrid, a: NodeId, b: NodeId) -> f32 {
    let (pa, pb) = (grid.position(a), grid.position(b));
    let across = pa.distance_xz(pb);
    if across < 1e-3 {
        return 0.0;
    }
    let (ux, uz) = ((pb.x - pa.x) / across, (pb.z - pa.z) / across);
    let (mut at, mut run) = (b, 0.0f32);
    while run < TOP_DEPTH_MAX_M {
        let here = grid.position(at);
        let next = grid.links(at).find(|&(n, kind)| {
            let p = grid.position(n);
            let len = here.distance_xz(p);
            kind == LinkKind::Walk && len > 1e-3 && ((p.x - here.x) * ux + (p.z - here.z) * uz) / len > 0.99
        });
        let Some((n, _)) = next else { break };
        run += here.distance_xz(grid.position(n));
        at = n;
    }
    run + 0.5 * grid.cell_size()
}

/// [A334] A step between two path floors over this, metres, makes a pulled leg one the client's walk tick checks
/// ([`WalkGrid::pull_walk_verdict`]): under it the floors are level (a cell's own floor reads within a few centimetres).
const PULL_WALK_LEVEL_M: f32 = 0.1;

/// [A334] A risky pulled leg is at most this long, metres: Detour's crowd checks a path's visibility only this near
/// (`pathOptimizationRange`, "often agent radius x 30"; the stand radius 0.38 m x 30).
pub(super) const PULL_WALK_LEG_M: f32 = 0.38 * 30.0;

/// [A334] The client walk ticks the pulled legs' walk tests may run in one bots' poll, all bots of the match together
/// (`mapdata::grid::controlled::set_pull_walk_budget`, from [`super::Bots::poll_budgets`]): a leg past it is not walked
/// this poll (as with the switch off) and a later pull walks it. A walk starts while any is left, so a poll runs one walk
/// over at most (a leg of [`PULL_WALK_LEG_M`]: 68 ticks). Measured (8v8, 16 matches): the worst poll 126 ms against
/// 140 ms with the switch off, bots +9.8 %; at 120 ticks +21 %; unbounded a single pull ran 346 walks (13 s).
pub(crate) const PULL_WALK_TICKS_A_POLL: u32 = 40;

/// The top of a jump link is measured to this depth at most, metres.
const TOP_DEPTH_MAX_M: f32 = 3.5;

/// Whether a body walks from `a` to `b` in a straight line: every half
/// cell of the line is on a floor walked to from the one before (no jump,
/// no drop), and the line stays within a step's height of the floors.
pub fn straight(grid: &WalkGrid, a: NodeId, b: NodeId) -> bool {
    straight_where(grid, a, b, |_| true)
}

/// [`straight`] over allowed floors only.
pub fn straight_where(
    grid: &WalkGrid,
    a: NodeId,
    b: NodeId,
    allowed: impl Fn(NodeId) -> bool,
) -> bool {
    grid.walks_straight(a, b, MAX_STRAIGHT_M, allowed)
}

/// [`straight_where`] as it was before [`WalkGrid::walks_straight`]: the
/// floors' places looked up at every step. Kept to prove the new one gives
/// the same answers.
#[cfg(test)]
pub(super) fn straight_by_places(
    grid: &WalkGrid,
    a: NodeId,
    b: NodeId,
    allowed: impl Fn(NodeId) -> bool,
) -> bool {
    let (from, to) = (grid.position(a), grid.position(b));
    let length = from.distance_xz(to);
    if length > MAX_STRAIGHT_M {
        return false;
    }
    let half = grid.cell_size() * 0.5;
    let steps = ((length / half).ceil() as usize).max(1);
    let mut node = a;
    for k in 1..=steps {
        let t = k as f32 / steps as f32;
        let point = Vec3::new(
            from.x + (to.x - from.x) * t,
            0.0,
            from.z + (to.z - from.z) * t,
        );
        let within = |n: NodeId| {
            let p = grid.position(n);
            (p.x - point.x).abs() <= half + 1e-4 && (p.z - point.z).abs() <= half + 1e-4
        };
        if within(node) {
            continue;
        }
        match grid
            .links(node)
            .filter(|(_, kind)| *kind == LinkKind::Walk)
            .map(|(next, _)| next)
            .find(|&next| within(next))
        {
            Some(next) if allowed(next) || next == b => node = next,
            _ => return false,
        }
    }
    node == b
}

/// [walk lane] A test grid: a ground at 0 for x 0-10 and a deck 0.6 m up for x 10-20 (a step the client's walking body
/// climbs), and, with `lanes`, every Walk link up the step walked on its Plus line ([`WalkGrid::walk_lane`]); the route
/// planned along z 5.125 from x 2.125 to 18.125.
#[cfg(test)]
pub(crate) fn lane_step_route(lanes: bool) -> (WalkGrid, Route) {
    use crate::v026g::bots::body::tests::floor;
    use mapdata::grid::controlled::WalkLane;
    let mut tris = floor(0.0, 0.0, 10.0, 10.0, 0.0).to_vec();
    tris.extend(floor(10.0, 0.0, 20.0, 10.0, 0.6));
    let grid = WalkGrid::build(&tris, [0.0, 0.0, 20.0, 10.0], 0.25, mapdata::Body::client());
    let up: Vec<(NodeId, NodeId, WalkLane)> = (0..grid.len() as NodeId)
        .flat_map(|a| grid.links(a).map(move |(b, kind)| (a, b, kind)))
        .filter(|&(a, b, kind)| kind == LinkKind::Walk && grid.position(a).y < 0.3 && grid.position(b).y > 0.3)
        .map(|(a, b, _)| (a, b, WalkLane::Plus))
        .collect();
    assert!(!up.is_empty(), "Walk links up the step");
    let grid = if lanes { grid.with_walk_lanes(up).expect("Walk links") } else { grid };
    let at = |x: f32, y: f32| grid.locate(Vec3::new(x, y, 5.125), 0.05).expect("a floor");
    let route = plan(&grid, at(2.125, 0.0), at(18.125, 0.6)).expect("a route");
    (grid, route)
}
