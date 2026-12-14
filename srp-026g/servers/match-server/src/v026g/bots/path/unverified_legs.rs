//! The legs a pull kept straight with no walk test yet ([`UnverifiedLeg`]): tested as the body comes near
//! ([`Route::verify_ahead`]), and a failing one laid again or the route cut before it.

use mapdata::{LinkKind, NodeId, Vec3, WalkGrid};
use mapdata::grid::controlled::PullWalk;

use super::{Route, Waypoint};
use super::pull::pull_straight;

/// [bot traps] A leg whose ends differ less than this in height counts as flat: [`Route::cut_at`] may end a route inside it.
/// A chosen bound, well under the walker's step-up (`mapdata::grid::STEP_UP_M`), so a point inside such a leg stays near its
/// floors' height; a climb, a drop or a ramp steeper than that is cut only at a waypoint.
pub(crate) const CUT_FLAT_M: f32 = 0.3;

/// [pull unknown] A pulled leg kept straight though its walk test was not run ([`PullWalk::Unknown`]: the poll's walk budget
/// spent): its floors and the waypoint it ends at. The route walks it only once the test says it walks ([`Route::verify_ahead`],
/// before the body is on it or on it); a failing one ends the route and the body plans again from where it is. Pulling such a
/// leg back a floor at a time (#2624) made the routes zigzag over the cells' centres where the budget was spent (the B arm of
/// the combined bench: calm sprint -8.2 %, z -7.4; srp-route-sprint-v2: 24-81 waypoints a route against 8-26, the share a
/// sprint may start on 0.22-0.62 against 0.38-0.77).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct UnverifiedLeg {
    pub(super) a: NodeId,
    pub(super) b: NodeId,
    /// The waypoint the leg ends at: the leg is the route's segment `to - 1`.
    pub(super) to: usize,
    /// Its floors in the route's [`Route::leg_paths`]: (first, count); (0, 0) for none kept.
    pub(super) floors: (u32, u32),
}

/// [pull unknown] What [`Route::verify_ahead`] found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LegCheck {
    /// No leg it tested fails (some may wait for budget).
    Clear,
    /// A leg ahead of the body the client's walk tick does not walk, from waypoint `start` (its foot, `from`) to `to`: the
    /// route is cut back to `start` ([`Route::cut_before`]) and the body walks on while a plan from it is made.
    FailsAhead { from: Vec3, to: Vec3, start: usize, leg: UnverifiedLeg },
    /// The leg under the body fails (its verdict came late): the route ends and is planned again from where the body is.
    FailsUnderBody { from: Vec3, to: Vec3, leg: UnverifiedLeg },
}

/// [pull unknown] How far ahead [`Route::verify_ahead`] tests the unverified legs: the one the body is on and the next.
pub(super) const VERIFY_LEGS_AHEAD: usize = 2;

/// [pull unknown] A failing leg is laid again from the body's nearest floor of it, not its start, when the body is farther than
/// this along it, m ([`Route::relaid_leg`]): the 'under the body' failures of the v91 bench had the feet 0.10 m along (p50),
/// 0.41 m (p90).
const RELAY_FROM_BODY_M: f32 = 0.5;

/// [pull unknown] The unverified legs' outcomes (the match-end lines): kept (by a pull), walked (tested,
/// the client walks it), failed ahead (tested before the body was on it), failed on it (late), and passed untested (the body
/// got past its end before the budget let it be tested).
pub(crate) mod unverified {
    use super::super::super::counters::{Count, here, parts};

    /// The places in the match's `unverified_legs`, as its line has them.
    const KEPT: usize = 0;
    const WALKED: usize = 1;
    const FAILED_AHEAD: usize = 2;
    const FAILED_ON_LEG: usize = 3;
    const PASSED: usize = 4;
    /// The places in its `unverified_relaid`.
    const RELAID_AHEAD: usize = 0;
    const RELAID_UNDER: usize = 1;
    const RELAY_NONE: usize = 2;

    /// A failing leg laid again in place ([`super::Route::relaid_leg`]): ahead of the body or under it; or none could be.
    pub(crate) fn relaid(under_body: bool) {
        here(|c| c.unverified_relaid[if under_body { RELAID_UNDER } else { RELAID_AHEAD }].add(1));
    }
    pub(crate) fn relay_none() {
        here(|c| c.unverified_relaid[RELAY_NONE].add(1));
    }

    pub(crate) fn kept() {
        here(|c| c.unverified_legs[KEPT].add(1));
    }
    pub(super) fn walked() {
        here(|c| c.unverified_legs[WALKED].add(1));
    }
    pub(super) fn failed(on_leg: bool) {
        here(|c| c.unverified_legs[if on_leg { FAILED_ON_LEG } else { FAILED_AHEAD }].add(1));
    }
    pub(super) fn passed() {
        here(|c| c.unverified_legs[PASSED].add(1));
    }

    // The match's `unverified_carried`.
    parts! {
        splice: Count,
        cut: Count,
        jump_stand: Count,
    }

    /// Legs carried into a route made from another: through a splice
    /// ([`super::Route::spliced`]: a threat detour or a relay, the route's own legs on both sides and the detour's), a jump or a
    /// stand put on it ([`super::Route::then_jump`], [`super::Route::from_stand`]); and the route's own legs a splice replaced
    /// with its stretch (the detour's legs in their place).
    pub(crate) fn carried_splice(n: usize) {
        here(|c| c.unverified_carried.splice.add(n as u64));
    }
    pub(crate) fn cut_splice(n: usize) {
        here(|c| c.unverified_carried.cut.add(n as u64));
    }
    pub(crate) fn carried_jump_stand(n: usize) {
        here(|c| c.unverified_carried.jump_stand.add(n as u64));
    }
    /// Those counts, set back to 0: carried through door gates (always 0), through a splice, through a jump or a stand; cut with a
    /// spliced stretch.
    pub(crate) fn take_carried() -> [u64; 4] {
        here(|c| {
            let Parts { splice, cut, jump_stand } = &c.unverified_carried;
            [0, splice.take(), jump_stand.take(), cut.take()]
        })
    }
}

impl Route {
    /// [pull unknown] The legs kept straight with no walk test yet ([`UnverifiedLeg`]).
    pub(crate) fn unverified(&self) -> &[UnverifiedLeg] {
        &self.unverified
    }

    /// [pull unknown] This route with its failing unverified leg `leg` laid again from the search's own floors between its ends
    /// ([`Self::leg_paths`]), pulled by `verdict` with the leg's own straight line failing, in place of the leg: the points
    /// before the leg's start and after its end are kept, the unverified legs before it as they are, those after it moved by
    /// the points put in, and the relaid stretch's own unverified legs added. From the leg's floor nearest `feet` when the body
    /// is more than [`RELAY_FROM_BODY_M`] along the leg. None when the leg kept no floors or the relaid stretch is no way (fewer
    /// than two points).
    pub(crate) fn relaid_leg(&self, leg: UnverifiedLeg, grid: &WalkGrid, feet: Vec3, verdict: &dyn Fn(NodeId, NodeId) -> PullWalk) -> Option<Self> {
        let (first, count) = (leg.floors.0 as usize, leg.floors.1 as usize);
        if count < 2 || first + count > self.leg_paths.len() || leg.to >= self.points.len() {
            return None;
        }
        let floors = &self.leg_paths[first..first + count];
        // The leg's start: the last waypoint before its end on its first floor (a wall-clear corner may split the leg).
        let start = (0..leg.to).rev().find(|&k| self.points[k].node == leg.a).unwrap_or(leg.to - 1);
        let (pa, pb) = (self.points[start].at, self.points[leg.to].at);
        let way = Vec3::new(pb.x - pa.x, 0.0, pb.z - pa.z);
        let length = way.length();
        let along = if length > 1e-4 { ((feet.x - pa.x) * way.x + (feet.z - pa.z) * way.z) / length } else { 0.0 };
        // Past RELAY_FROM_BODY_M along it: from the leg's floor nearest the feet.
        let from = if along > RELAY_FROM_BODY_M {
            (0..count - 1).min_by(|&i, &j| grid.position(floors[i].0).distance_xz(feet).total_cmp(&grid.position(floors[j].0).distance_xz(feet))).unwrap_or(0)
        } else {
            0
        };
        let floors = &floors[from..];
        let path = mapdata::Path { nodes: floors.iter().map(|f| f.0).collect(), kinds: floors.iter().enumerate().map(|(k, f)| if k == 0 { LinkKind::Walk } else { f.1 }).collect(), cost: 0.0 };
        let bad = (leg.a, leg.b);
        let first_bad = (floors[0].0, leg.b);
        // Never splice another UnverifiedLeg back into a stretch that just failed verification:
        // when the poll's walk budget is spent (`PullWalk::Unknown`), treat risky straight pulls
        // as failing so `pull_straight` falls back to cached verified pulls or the proven A* grid
        // corridor links instead of looping 1 cell per poll.
        let mid = pull_straight(
            grid,
            path,
            |_| true,
            &|a, b| grid.walk_crouched(a, b),
            &|a, b| {
                if (a, b) == bad || (a, b) == first_bad {
                    PullWalk::Fails
                } else {
                    match verdict(a, b) {
                        PullWalk::Walks => PullWalk::Walks,
                        PullWalk::Fails | PullWalk::Unknown => PullWalk::Fails,
                    }
                }
            },
            &|_, _| false,
            &|| {},
        );
        if mid.points.len() < 2 {
            return None;
        }
        log::debug!(
            "nav: relaid_leg {:?}->{:?} from={} floors={} -> points={} unverified={}",
            leg.a,
            leg.b,
            from,
            floors.len(),
            mid.points.len(),
            mid.unverified.len()
        );
        let (s0, s1) = (self.along[start], self.along[leg.to]);
        // Spliced: the points before `start`, then mid's, then the ones after `leg.to`; the unverified legs before it kept, those
        // after it moved by the points put in, the relaid stretch's own added ([`Self::spliced_legs`]), the failing one gone.
        let mut route = self.spliced(s0, s1, &mid);
        route.segment = self.segment.min(start);
        Some(route)
    }

    /// [pull unknown] This route cut back to its waypoint `start` (it ends there): a leg after it failed its walk test
    /// ([`LegCheck::FailsAhead`]). The points, their distances and floors past it go, and the unverified legs past it; the body
    /// is on a leg before it (a failure ahead is past the leg it is on).
    pub(crate) fn cut_before(&mut self, start: usize) {
        let keep = (start + 1).clamp(1, self.points.len());
        let end_m = self.along[keep - 1];
        self.points.truncate(keep);
        self.along.truncate(keep);
        self.floors.retain(|&(along, _)| along <= end_m + 1e-4);
        self.unverified.retain(|leg| leg.to < keep);
        self.segment = self.segment.min(keep.saturating_sub(1));
    }

    /// [bot traps] This route cut at `s` metres along it. At one of its waypoints it ends there. Inside a leg it ends at its
    /// point there on the floor `node` (none: no floor there), only on a leg between two waypoints within [`CUT_FLAT_M`] in height that no jump
    /// reaches (a climb, a drop or a jump's leg would end in the air). None past its end, at its start or on such a leg. The
    /// corners before `s`, their floors and the leg up to `s` are kept.
    pub(crate) fn cut_at(&self, s: f32, node: Option<NodeId>) -> Option<Route> {
        if s <= 0.0 || s >= self.length() {
            return None;
        }
        if let Some(i) = self.along.iter().position(|&a| (a - s).abs() < 1e-4) {
            let mut cut = self.clone();
            cut.cut_before(i);
            return Some(cut);
        }
        let keep = self.along.partition_point(|&a| a < s).max(1);
        let next = *self.points.get(keep)?;
        if next.jump.is_some() || (next.at.y - self.points[keep - 1].at.y).abs() >= CUT_FLAT_M {
            return None;
        }
        let node = node?;
        let at = self.point_at(s);
        let mut cut = self.clone();
        cut.points.truncate(keep);
        cut.along.truncate(keep);
        cut.floors.retain(|&(along, _)| along <= s + 1e-4);
        cut.points.push(Waypoint { at, node, jump: None, low: next.low });
        cut.along.push(s);
        if cut.floors.last().is_none_or(|&(along, _)| along < s) {
            cut.floors.push((s, at.y));
        }
        cut.unverified.retain(|leg| leg.to <= keep);
        cut.segment = cut.segment.min(keep - 1);
        Some(cut)
    }

    /// [pull unknown] Tests the unverified legs the body is on or is to walk next ([`VERIFY_LEGS_AHEAD`]) by `verdict`
    /// (`WalkGrid::pull_walk_verdict`, from the poll's walk budget): one the client walks is dropped from the list, one the
    /// budget does not reach waits for a later poll, one that fails is the answer ([`LegCheck::FailsAhead`]: the route is cut
    /// back to its foot; [`LegCheck::FailsUnderBody`]: the route ends). A leg the body got past untested is dropped and counted.
    pub(crate) fn verify_ahead(&mut self, verdict: &mut dyn FnMut(NodeId, NodeId) -> PullWalk) -> LegCheck {
        let segment = self.segment;
        let mut k = 0;
        while k < self.unverified.len() {
            let leg = self.unverified[k];
            if leg.to <= segment {
                self.unverified.remove(k);
                unverified::passed();
                continue;
            }
            if leg.to > segment + VERIFY_LEGS_AHEAD {
                k += 1;
                continue;
            }
            match verdict(leg.a, leg.b) {
                PullWalk::Walks => {
                    self.unverified.remove(k);
                    unverified::walked();
                }
                PullWalk::Unknown => k += 1,
                PullWalk::Fails => {
                    let on_leg = leg.to == segment + 1;
                    unverified::failed(on_leg);
                    let from = self.points[leg.to - 1].at;
                    let to = self.points[leg.to].at;
                    return if on_leg { LegCheck::FailsUnderBody { from, to, leg } } else { LegCheck::FailsAhead { from, to, start: leg.to - 1, leg } };
                }
            }
        }
        LegCheck::Clear
    }
}
