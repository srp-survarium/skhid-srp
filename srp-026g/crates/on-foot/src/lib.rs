//! What a man on foot does not go: the one meaning of "on foot" for the match server's bots, whose men of a mission do
//! their duty so, and for the tools that check a mission's routes.

#![forbid(unsafe_code)]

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
