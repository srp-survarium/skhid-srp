//! [#2081] [shut links] The clearance a way keeps from a bear trap's disc, and the off-mesh links a team's trap discs shut
//! to the route searches by it ([`TrapLinks`]): the one rule of the route check (`traps::route_keeps_clear`), `keep_off` and
//! the side step, so the search keeps off exactly the links the check would refuse. Ground geometry: the route filter holds
//! the links, and what knows the traps (`trap_know`) and the habit that puts them down (`traps`) read it from here.

use std::sync::Arc;

use mapdata::regions::ShutWalks;
use mapdata::{NodeId, Vec3, WalkGrid};

/// [#2081] The feet off the route of a body walking it within `traps::TIGHT_ZONE_M` of a standing own trap, P90 and P50, metres: the
/// bench's 1,735 thinks of the walk mover (no weave, side step, step apart or sprint) in 16 plain matches (m8, Rudnya TDM and
/// Batteries, 600 s; the matches' quantiles weighted by their samples; P95 0.58, P99 0.83, max 1.32).
#[expect(dead_code, reason = "the measured walk the docs of the own-trap guard name")]
const TIGHT_WALK_P90_M: f32 = 0.47;
const TIGHT_WALK_P50_M: f32 = 0.18;

/// The slack of the clearance test, metres: a leg between two open floors of the walk grid (`mapdata::CELL` 0.25 m apart, a
/// diagonal 0.354 m) passes at most 0.011 m nearer a disc of 1.47 m than its two ends.
pub(super) const CLEAR_SLACK_M: f32 = 0.05;

/// A trap this far above or below a leg's ends is on another floor (the field's own rule for its shut floors).
pub(super) const OTHER_FLOOR_M: f32 = 1.0;

/// [#2081] Where a body touches a trap's sensor, metres between the trap's point and the body's centre: the sensor cylinder's radius
/// 0.25 m (`booby_trap_core::on_enter` 0x304BD0, `docs/notes/thrown_and_placed.md`) + the body capsule's radius 0.38 m (`mapdata`
/// `grid/controlled.rs`: startup.cfg's stand size 0.76 x 1.8) + the controller's 0.04 m move margin (`mapdata` `controller/tick.rs`).
/// Which shape the sensor tests is not proven; the 0.6 m of a foot point seen live (565 of 566 samples) lies inside it.
pub(super) const OWN_TRAP_CONTACT_M: f32 = 0.67;

/// [#2081] The nearest a way from inside a disc ever comes to the trap, metres: the contact and the tight walk's median drift.
pub(super) const INSIDE_FLOOR_M: f32 = OWN_TRAP_CONTACT_M + TIGHT_WALK_P50_M;

/// [#2081] The nearest `points` may come to a disc, for an end `at` metres from it (`traps::keeps_clear`'s rule).
pub(super) fn clearance_for(at: f32, reach: f32) -> f32 {
    if at >= reach { reach - CLEAR_SLACK_M } else { (at - mapdata::CELL).max(INSIDE_FLOOR_M).min(reach) }
}

/// [#2081] [`clearance_for`] for the start of a way: never above the feet's own distance (less the slack), so a body nearer than the
/// inside floor already walks out (the bench's tdm s7: a bot 0.71 m from its trap refused every way out 464 times). A goal keeps
/// [`clearance_for`]: a way never ends nearer than the inside floor.
pub(super) fn clearance_leaving(at: f32, reach: f32) -> f32 {
    clearance_for(at, reach).min(at - CLEAR_SLACK_M)
}

/// [#2081] [shut links] The nearest a way walked from `from` to `goal` may pass `disc` (`traps::route_keeps_clear`'s need): the start's
/// rule ([`clearance_leaving`]; none, a start outside the disc) and the goal's ([`clearance_for`]; none, a step). The searches' trap
/// links shut a link by the same need (`TrapLinks::for_ends`), so the search and the check agree on every link.
pub(super) fn clearance_need(disc: Vec3, from: Option<Vec3>, goal: Option<Vec3>, reach: f32) -> f32 {
    let need = from.map_or(reach - CLEAR_SLACK_M, |from| clearance_leaving(from.distance_xz(disc), reach));
    goal.map_or(need, |g| need.min(clearance_for(g.distance_xz(disc), reach)))
}

/// [shut links] Whether the leg from `a` to `b` passes the disc at `disc` nearer than `need` with an end on its floor (within
/// [`OTHER_FLOOR_M`] of its height): `traps::route_keeps_clear`'s test of a leg whose ends are both `need` or more from the disc.
fn leg_passes_disc(disc: Vec3, a: Vec3, b: Vec3, need: f32) -> bool {
    let near = |p: Vec3| (p.y - disc.y).abs() < OTHER_FLOOR_M;
    (near(a) || near(b)) && off_route_m(&[a, b], disc) < need
}

/// The ground distance from `at` to the polyline through `points`; far if
/// there are none.
pub(super) fn off_route_m(points: &[Vec3], at: Vec3) -> f32 {
    let mut best = f32::MAX;
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (dx, dz) = (b.x - a.x, b.z - a.z);
        let length2 = dx * dx + dz * dz;
        let along = if length2 > 1e-9 {
            (((at.x - a.x) * dx + (at.z - a.z) * dz) / length2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let nearest = Vec3::new(a.x + along * dx, at.y, a.z + along * dz);
        best = best.min(nearest.distance_xz(at));
    }
    if points.len() == 1 {
        best = points[0].distance_xz(at);
    }
    best
}

/// [shut links] The off-mesh links a trap field shuts to the route searches, one way, by disc. The route check refuses a leg that
/// passes a disc nearer than `trap_know::TrapField::reach` less the check's slack with an end on its floor
/// (`traps::route_keeps_clear`), while the field shuts floors only: on level_07 a drop from a ledge into a pit, both
/// ends 1.48 m or more from the trap at its foot and its leg 0.40 m off it, was the search's way again and again, refused each
/// time (a bot of each play stood there 10-25 s). Walk, drop and jump links join neighbouring floors (0.71 m at most), which pass
/// no disc nearer than the slack where both ends are open, so only the off-mesh links are looked at.
///
/// That clearance is the check's for ends outside the disc. With the body's feet or the goal within a disc's reach (in xz, at
/// any height) the check holds the way to less (`clearance_leaving`, `clearance_for`: a body on a ledge above its own trap, a
/// guard's spot 1.2-1.4 m from its trap), so [`Self::for_ends`] shuts a disc's link only where it passes nearer than the check's
/// own need for those ends ([`clearance_need`]): the search keeps off exactly the links the check would refuse.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct TrapLinks {
    /// The discs that shut any link (ends outside them).
    discs: Vec<DiscLinks>,
    /// Every disc's links: what a search whose ends lie outside every disc keeps off. None: no link shut.
    all: Option<Arc<ShutWalks>>,
}

/// [shut links] A disc of a [`TrapLinks`] and the links it shuts for ends outside it.
#[derive(Clone, Debug, PartialEq)]
struct DiscLinks {
    at: Vec3,
    /// Its field's reach, metres.
    reach: f32,
    /// The links with an end on its floor whose leg passes it nearer than its reach less the slack, each with how near (xz),
    /// metres; sorted, each once.
    links: Vec<((NodeId, NodeId), f32)>,
}

impl TrapLinks {
    /// The links of the discs `discs` at `reach`, between floors outside `shut` (sorted, shut already).
    pub(super) fn crossing(discs: &[Vec3], grid: &WalkGrid, reach: f32, shut: &[NodeId]) -> Self {
        let need = reach - CLEAR_SLACK_M;
        let open = |n: NodeId| shut.binary_search(&n).is_err();
        let mut by_disc: Vec<DiscLinks> = discs.iter().map(|&at| DiscLinks { at, reach, links: Vec::new() }).collect();
        if !discs.is_empty() {
            for l in grid.off_links().iter().filter(|l| open(l.from) && open(l.to)) {
                let (a, b) = (grid.position(l.from), grid.position(l.to));
                for disc in by_disc.iter_mut().filter(|disc| leg_passes_disc(disc.at, a, b, need)) {
                    disc.links.push(((l.from, l.to), off_route_m(&[a, b], disc.at)));
                }
            }
        }
        by_disc.retain(|disc| !disc.links.is_empty());
        for disc in by_disc.iter_mut() {
            disc.links.sort_unstable_by_key(|x| x.0);
            disc.links.dedup_by(|x, y| x.0 == y.0);
        }
        Self::of(by_disc)
    }

    fn of(discs: Vec<DiscLinks>) -> Self {
        let all = Self::merged(discs.iter().map(|disc| (disc, f32::INFINITY)));
        Self { discs, all }
    }

    /// The links of each disc passing it nearer than its need.
    fn merged<'a>(discs: impl Iterator<Item = (&'a DiscLinks, f32)>) -> Option<Arc<ShutWalks>> {
        let pairs: Vec<(NodeId, NodeId)> =
            discs.flat_map(|(disc, need)| disc.links.iter().filter(move |(_, pass)| *pass < need).map(|(link, _)| *link)).collect();
        (!pairs.is_empty()).then(|| Arc::new(ShutWalks::shut_walks_of(pairs)))
    }

    /// Whether no link is shut.
    pub(super) fn is_empty(&self) -> bool {
        self.all.is_none()
    }

    /// Every disc's links, for ends outside every disc (none: no link shut).
    pub(super) fn all(&self) -> Option<&ShutWalks> {
        self.all.as_deref()
    }

    /// The links a search keeps off for a body with its feet at `feet` going to `goal` (none: not known, as outside every disc):
    /// each disc's links that pass it nearer than the route check's need for those ends ([`clearance_need`]). None: none.
    pub(super) fn for_ends(&self, feet: Option<Vec3>, goal: Option<Vec3>) -> Option<Arc<ShutWalks>> {
        let full = |disc: &DiscLinks| disc.reach - CLEAR_SLACK_M;
        let need = |disc: &DiscLinks| clearance_need(disc.at, feet, goal, disc.reach);
        if self.discs.iter().all(|disc| need(disc) >= full(disc)) {
            return self.all.clone();
        }
        Self::merged(self.discs.iter().map(|disc| (disc, need(disc))))
    }

    /// Both sets: a link shut by either.
    #[cfg(test)]
    pub(super) fn and(&self, other: &Self) -> Self {
        Self::of(self.discs.iter().chain(&other.discs).cloned().collect())
    }
}
