//! What a man on foot does not go: the one meaning of "on foot" for the match server's bots, whose men of a mission do
//! their duty so, and for the tools that check a mission's routes.

#![forbid(unsafe_code)]

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use mapdata::grid::WalkGait;
use mapdata::regions::ShutWalks;
use mapdata::{LinkKind, NodeId, WalkGrid};

/// The highest step that a man on foot goes up, metres. The game's walk gets up higher ones as a rule and not always:
/// before one of 0.54 m on map 800 everybody who came by was held, at any pace.
const STEP_M: f32 = 0.4;

/// The links of `grid` that nobody walks: every jump, gap and drop, every step up of more than [`STEP_M`], and the lower
/// edges that only a sprint or a jump gets up. A search that keeps off them finds the ways on foot.
pub fn links_off_foot(grid: &WalkGrid) -> ShutWalks {
    /// No edge lower than this has to be jumped, metres: whether one has costs a look at all the links of its floor.
    const LOW_M: f32 = 0.2;
    let is_off_foot = |from, to, kind| {
        let up_m = grid.position(to).y - grid.position(from).y;
        let takes_a_press = || grid.link_gait(from, to) == Some(WalkGait::SprintOrJump);
        kind != LinkKind::Walk || up_m > STEP_M || up_m > LOW_M && takes_a_press()
    };
    let of_floor = |from: NodeId| {
        let shut = grid
            .links(from)
            .filter(move |&(to, kind)| is_off_foot(from, to, kind));
        shut.map(move |(to, _)| (from, to))
    };
    ShutWalks::shut_walks_of((0..grid.len() as NodeId).flat_map(of_floor).collect())
}

/// The highest step that a man goes up or down as he walks calmly, metres, and the steepest ground, degrees: above it no
/// calm walk looks right.
const CALM_STEP_M: f32 = 0.2;
const CALM_SLOPE_DEG: f32 = 25.0;

/// [`links_off_foot`], and every link that a man does not walk calmly: a step of more than 0.2 m, or ground steeper than 25 degrees.
pub fn links_off_calm(grid: &WalkGrid) -> ShutWalks {
    let is_steep = |floor| grid.ramp_slope_deg(floor).is_some_and(|slope| slope > CALM_SLOPE_DEG);
    let floors = 0..grid.len() as NodeId;
    let links = floors.flat_map(|from| grid.links(from).map(move |(to, _)| (from, to)));
    let off_calm = links.filter(|&(from, to)| {
        (grid.position(to).y - grid.position(from).y).abs() > CALM_STEP_M || is_steep(from) || is_steep(to)
    });
    let off_foot = links_off_foot(grid);
    ShutWalks::shut_walks_of(off_calm.chain(off_foot.shut_walk_pairs().iter().copied()).collect())
}

/// The floors of the shortest way on foot from one floor to another, both with them: no step of it is among `off_foot`
/// ([`links_off_foot`]). It is no longer than `longest_m` and goes over no floor that is `kept_out`, but for its end. None:
/// there is no such way. A short way costs only the floors round it, whatever the map's size.
pub fn way_on_foot(
    grid: &WalkGrid,
    off_foot: &ShutWalks,
    from: NodeId,
    to: NodeId,
    longest_m: f32,
    kept_out: impl Fn(NodeId) -> bool,
) -> Option<Vec<NodeId>> {
    /// The open floors are in the order of whole millimetres.
    const MM: f32 = 1_000.0;
    // Of each floor met: the metres to it, and the floor before it.
    let mut met = BTreeMap::from([(from, (0.0, from))]);
    let mut open = BinaryHeap::from([(Reverse(0), from)]);
    while let Some((_, floor)) = open.pop() {
        let so_far = met[&floor].0;
        if floor == to {
            let mut way = vec![to];
            let mut at = to;
            while at != from {
                at = met[&at].1;
                way.push(at);
            }
            way.reverse();
            return Some(way);
        }
        let steps = grid.links(floor).filter(|&(next, _)| {
            !off_foot.shut_walk_is(floor, next) && (next == to || !kept_out(next))
        });
        for (next, _) in steps {
            let all = so_far + (grid.position(next) - grid.position(floor)).length();
            let is_nearer = met.get(&next).is_none_or(|&(metres, _)| all < metres);
            if all <= longest_m && is_nearer {
                met.insert(next, (all, floor));
                open.push((Reverse((all * MM) as u64), next));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use mapdata::{Body, Triangle, Vec3, WalkerBehaviour};

    use super::*;

    /// A floor 6 m by 2 m at this height, from `x` on.
    fn floor(x: f32, y: f32) -> [Triangle; 2] {
        let [a, b, c, d] =
            [(x, 0.0), (x + 6.0, 0.0), (x + 6.0, 2.0), (x, 2.0)].map(|(x, z)| Vec3::new(x, y, z));
        [[a, b, c], [a, c, d]].map(|v| Triangle {
            v,
            walker: WalkerBehaviour::BySlope,
        })
    }

    /// Whether anybody goes from the first floor onto the second one, and back, and whether a man on foot does.
    fn goes(gap_m: f32, up_m: f32) -> [[bool; 2]; 2] {
        let floors = [floor(0.0, 0.0), floor(6.0 + gap_m, up_m)].concat();
        let grid = WalkGrid::build(&floors, [0.0, 0.0, 14.0, 2.0], 0.25, Body::default());
        let shut = links_off_foot(&grid);
        let is_far = |node| grid.position(node).x > 6.0 + gap_m / 2.0;
        [false, true].map(|on_foot| {
            [false, true].map(|back| {
                let mut links = (0..grid.len() as NodeId)
                    .flat_map(|from| grid.links(from).map(move |(to, _)| (from, to)));
                let is_open = |from, to| !on_foot || !shut.shut_walk_is(from, to);
                links.any(|(from, to)| {
                    is_far(from) == back && is_far(to) != back && is_open(from, to)
                })
            })
        })
    }

    #[test]
    fn a_calm_man_takes_no_step_higher_than_a_stair() {
        for (up_m, is_calm) in [(0.0, true), (0.15, true), (0.3, false)] {
            let floors = [floor(0.0, 0.0), floor(6.0, up_m)].concat();
            let grid = WalkGrid::build(&floors, [0.0, 0.0, 14.0, 2.0], 0.25, Body::default());
            let [on_foot, calm] = [links_off_foot(&grid), links_off_calm(&grid)];
            let crosses = |shut: &ShutWalks| {
                let mut links = (0..grid.len() as NodeId).flat_map(|from| grid.links(from).map(move |(to, _)| (from, to)));
                links.any(|(from, to)| {
                    grid.position(from).x < 6.0 && grid.position(to).x > 6.0 && !shut.shut_walk_is(from, to)
                })
            };
            assert_eq!([crosses(&on_foot), crosses(&calm)], [true, is_calm], "a step of {up_m} m");
        }
    }

    #[test]
    fn a_man_on_foot_takes_a_low_step_and_no_ledge_or_gap() {
        const BOTH_WAYS: [bool; 2] = [true, true];
        let cases = [
            ("a floor", 0.0, 0.0, BOTH_WAYS),
            ("a low step", 0.0, 0.3, BOTH_WAYS),
            ("a high step, which he goes down", 0.0, 0.54, [false, true]),
            ("a ledge", 0.0, 0.95, [false, false]),
            ("a gap", 1.2, 0.0, [false, false]),
        ];
        for (what, gap_m, up_m, on_foot) in cases {
            assert_eq!(
                goes(gap_m, up_m),
                [BOTH_WAYS, on_foot],
                "{what}: anybody, and a man on foot"
            );
        }
    }
}
