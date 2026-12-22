//! The way-in point of a place an enemy holds ([`WaysIn`]): where on his ways there the camper trap goes.
//!
//! A team's camper came from his side's spawns, so one way is searched, from the nearest of them. Where every player is alone he
//! may have spawned at any solo point: the ways from several are searched, one after the other in the same share of a pass, and
//! the trap goes where the most of them have come together.

use mapdata::Vec3;

use super::super::side::Side;
use super::super::tactics::Tactics;
use super::super::threat::HeldLine;
use super::super::trap_clear::OTHER_FLOOR_M;
use super::super::tuning::CamperJob;
use super::camper_job::{Answered, NoWayIn, approach_way_ask, out_of_his_sight, points_before_end};
use super::spot::may_lie_at_a_solo_point;

/// The solo points whose ways to a held place are searched, at most. GUESS: a place has two or three ways in, and each search
/// costs the pass its floors.
const LONE_HOMES: usize = 4;

/// Where the holder of the place `held` may have come from, in the order the ways are searched: a team's enemy from the nearest
/// spawn of the other sides; a lone side's from the nearest solo points, those past the ring the trap goes in
/// ([`CamperJob::far_m`]) first: a way from a nearer one starts inside it.
pub(super) fn homes(tactics: &Tactics, side: Side, map_side: Option<i32>, held: Vec3, j: &CamperJob) -> Vec<Vec3> {
    let mut homes: Vec<Vec3> = tactics.spawns.of_others(map_side).map(|s| s.position).collect();
    let across = |home: &Vec3| home.distance_xz(held);
    match side {
        Side::Team(_) => homes.into_iter().min_by(|a, b| across(a).total_cmp(&across(b))).into_iter().collect(),
        Side::Lone(_) => {
            homes.sort_by(|a, b| (across(a) < j.far_m).cmp(&(across(b) < j.far_m)).then(across(a).total_cmp(&across(b))));
            homes.truncate(LONE_HOMES);
            homes
        }
    }
}

/// A way to a held place: its length, and its points before the place ([`points_before_end`]), nearest first.
#[derive(Clone, Debug)]
struct Way {
    way_m: f32,
    points: Vec<Vec3>,
}

impl Way {
    /// Whether it comes by `at`: a point of it within the points' own spacing, on the same floor.
    fn passes(&self, at: Vec3, step_m: f32) -> bool {
        self.points.iter().any(|p| p.distance_xz(at) <= step_m && (p.y - at.y).abs() < OTHER_FLOOR_M)
    }
}

/// The ways to one held place, as far as they are searched ([`Self::ask`]). Kept between the passes (`trap_know::TeamTraps::ways_in`).
#[derive(Clone, Debug)]
pub(crate) struct WaysIn {
    /// The held spot's line.
    pub(super) spot: u32,
    held: Vec3,
    /// What the search from each home gave, once it ended.
    found: Vec<(Vec3, Result<Way, NoWayIn>)>,
    /// The asks and the floors of the searches that ended.
    searched: Option<(u32, usize)>,
}

impl WaysIn {
    /// Those kept for `line` in `kept`, taken out of it; new ones when there are none or its place has moved.
    pub(super) fn take(kept: &mut Vec<Self>, line: &HeldLine) -> Self {
        let was = kept.iter().position(|ways| ways.spot == line.id).map(|i| kept.remove(i));
        was.filter(|ways| ways.held == line.at).unwrap_or(Self { spot: line.id, held: line.at, found: Vec::new(), searched: None })
    }

    /// The first of `homes` whose way is not known yet.
    pub(super) fn next(&self, homes: &[Vec3]) -> Option<Vec3> {
        homes.iter().copied().find(|home| !self.found.iter().any(|(from, _)| from == home))
    }

    /// A pass: the ways from `homes` not known yet are searched with at most `iters` floors popped, kept for `side`
    /// ([`approach_way_ask`]). None while one goes on; else the point ([`Self::point`]), and what the searches took.
    pub(super) fn ask(&mut self, tactics: &Tactics, homes: &[Vec3], j: &CamperJob, side: Side, iters: &mut usize) -> Option<Answered<Vec3>> {
        while let Some(home) = self.next(homes) {
            let (way, searched) = approach_way_ask(tactics, home, self.held, side, iters)?;
            if let Some((asks, popped)) = searched {
                let (all_asks, all_popped) = self.searched.unwrap_or_default();
                self.searched = Some((all_asks + asks, all_popped + popped));
            }
            self.found.push((home, way.map(|route| Way { way_m: route.length(), points: points_before_end(&route, j) })));
        }
        Some((self.point(tactics, j), self.searched))
    }

    /// [A324] The way-in point: of the points of his ways there, `near_m`..`far_m` before it, out of his sight both ways for a
    /// placer crouched there ([`out_of_his_sight`]: the `TrapSpot` play stays on it crouched) and in no side's spawn area (his
    /// side's has no way for the walk, the team's own is no place for a trap), the one the most ways pass; among equals the
    /// nearest to the place. Else why there is none (the longest way's length told).
    fn point(&self, tactics: &Tactics, j: &CamperJob) -> Result<Vec3, NoWayIn> {
        let ways: Vec<&Way> = self.found.iter().filter_map(|(_, way)| way.as_ref().ok()).collect();
        let Some(longest) = ways.iter().map(|way| way.way_m).reduce(f32::max) else {
            return Err(self.found.iter().find_map(|(_, way)| way.as_ref().err().copied()).unwrap_or(NoWayIn::NoFloor));
        };
        let points: usize = ways.iter().map(|way| way.points.len()).sum();
        if points == 0 {
            return Err(NoWayIn::TooShort { way_m: longest });
        }
        let mut in_spawn = 0;
        let mut best: Option<(usize, Vec3)> = None;
        let most = ways.iter().map(|way| way.points.len()).max().unwrap_or(0);
        for &at in (0..most).flat_map(|nth| ways.iter().filter_map(move |way| way.points.get(nth))) {
            if tactics.in_spawn_area(at, None) || may_lie_at_a_solo_point(&tactics.spawns, at) {
                in_spawn += 1;
                continue;
            }
            let passing = ways.iter().filter(|way| way.passes(at, j.step_m)).count();
            if best.is_none_or(|(most, _)| passing > most) && out_of_his_sight(&tactics.world.sight, self.held, at) {
                best = Some((passing, at));
                if passing == ways.len() {
                    break;
                }
            }
        }
        best.map(|(_, at)| at).ok_or(NoWayIn::AllRefused { way_m: longest, points, in_spawn })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use mapdata::Spawn;
    use survarium::v026g::maps::{SOLO_TEAM, Sides};

    use super::super::super::tactics::{TacticsBase, tests::field_with};
    use super::super::super::tuning::TrapTuning;
    use super::*;

    /// Just past the wall of the tests' field (at x = 40, from z = 0 to 25): seen from the east, hidden from the west but for its
    /// open end.
    const HELD: Vec3 = Vec3::new(42.0, 0.0, 10.0);

    /// The field of a match where every player is alone, with solo points at `points` and a team's point beside the place.
    fn lone_field(points: &[(f32, f32)]) -> Tactics {
        let spawn = |team: i32, (x, z): (f32, f32)| Spawn {
            position: Vec3::new(x, 0.0, z),
            rotation: Vec3::ZERO,
            team,
            priority: 0,
            point_id: 0,
            layer: String::new(),
        };
        let world = field_with(|map| {
            map.spawns = std::iter::once(spawn(0, (44.0, 12.0))).chain(points.iter().map(|&at| spawn(SOLO_TEAM, at))).collect();
        });
        Tactics::of(Arc::new(TacticsBase::build(world, 1.0)), Sides::Own)
    }

    fn job() -> CamperJob {
        TrapTuning::default().camper_job.expect("on by default")
    }

    fn line() -> HeldLine {
        HeldLine::for_test(7, 3, HELD, &[], Some(1_000))
    }

    /// The point and the passes it took, `iters` floors a pass.
    fn asked(tactics: &Tactics, side: Side, iters: usize) -> (Result<Vec3, NoWayIn>, u32) {
        let mut kept = Vec::new();
        for pass in 1..200 {
            let mut ways = WaysIn::take(&mut kept, &line());
            let homes = homes(tactics, side, None, HELD, &job());
            if let Some((point, _)) = ways.ask(tactics, &homes, &job(), side, &mut { iters }) {
                return (point, pass);
            }
            kept.push(ways);
        }
        panic!("the ways are never all known");
    }

    #[test]
    fn a_lone_sides_enemy_came_from_the_nearest_solo_points_past_the_ring() {
        let far = |points: &[(f32, f32)]| -> Vec<f32> {
            homes(&lone_field(points), Side::Lone(1), None, HELD, &job()).iter().map(|home| home.x).collect()
        };
        assert_eq!(far(&[(50.0, 10.0), (5.0, 10.0), (75.0, 10.0), (10.0, 10.0), (72.0, 10.0), (2.0, 10.0)]), [72.0, 10.0, 75.0, 5.0], "four at most");
        assert_eq!(far(&[(50.0, 10.0), (60.0, 10.0), (75.0, 10.0)]), [75.0, 50.0, 60.0], "nearer ones when there are no others");
    }

    /// A team's enemy came from the one spawn nearest the place, as ever.
    #[test]
    fn a_teams_enemy_came_from_the_nearest_spawn_of_the_others() {
        let tactics = Tactics::new(field_with(|_| {}), 1.0);
        let near = |map_side| homes(&tactics, Side::FIRST, map_side, HELD, &job());
        assert_eq!(near(Some(0)), [Vec3::new(75.0, 0.0, 10.0)]);
        assert_eq!(near(Some(1)), [Vec3::new(5.0, 0.0, 10.0)]);
    }

    /// Two points west of the wall and one east of the place: the ways from the west come together at the wall's open end, and the
    /// way from the east is in his sight all along. The trap goes where the two pass, behind the wall.
    #[test]
    fn the_point_is_where_most_of_the_ways_come_together_out_of_his_sight() {
        let tactics = lone_field(&[(5.0, 6.0), (12.0, 34.0), (75.0, 10.0)]);
        let (point, _) = asked(&tactics, Side::Lone(1), usize::MAX);
        let point = point.expect("a way in");
        assert!(out_of_his_sight(&tactics.world.sight, HELD, point), "{point:?}");
        let mut ways = WaysIn::take(&mut Vec::new(), &line());
        let all = homes(&tactics, Side::Lone(1), None, HELD, &job());
        assert_eq!(all.len(), 3);
        assert!(ways.ask(&tactics, &all, &job(), Side::Lone(1), &mut { usize::MAX }).is_some(), "no bound on the floors");
        let passing = ways.found.iter().filter(|(_, way)| way.as_ref().is_ok_and(|way| way.passes(point, job().step_m))).count();
        assert_eq!(passing, 2, "{point:?}: {:?}", ways.found);
        // One way alone gives its own nearest point out of his sight.
        let (one, _) = asked(&lone_field(&[(5.0, 6.0)]), Side::Lone(1), usize::MAX);
        assert!(one.is_ok_and(|one| out_of_his_sight(&tactics.world.sight, HELD, one)));
    }

    /// The searches go on from pass to pass, and what one found is kept for the next: the same point, in more passes.
    #[test]
    fn the_ways_searched_in_slices_give_the_same_point() {
        let tactics = lone_field(&[(5.0, 6.0), (12.0, 34.0), (75.0, 10.0)]);
        let whole = asked(&tactics, Side::Lone(1), usize::MAX);
        let sliced = asked(&tactics, Side::Lone(1), 300);
        assert_eq!((whole.0, whole.1), (sliced.0, 1));
        assert!(sliced.1 > 2, "{} passes", sliced.1);
    }

    /// No solo point is near enough to a way out of his sight, or on the place: why is told.
    #[test]
    fn a_place_with_no_point_out_of_his_sight_says_why() {
        let (point, _) = asked(&lone_field(&[(75.0, 10.0), (72.0, 30.0)]), Side::Lone(1), usize::MAX);
        assert!(matches!(point, Err(NoWayIn::AllRefused { in_spawn: 0, .. })), "{point:?}");
        let (point, _) = asked(&lone_field(&[(43.0, 10.0)]), Side::Lone(1), usize::MAX);
        assert!(matches!(point, Err(NoWayIn::TooShort { .. })), "{point:?}");
    }
}
