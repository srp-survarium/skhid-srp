//! [tie-safe] Worlds with a ground laid twice, for the tests of the settled plays ([`crate::controller::ties`]).
//!
//! A tie that turns on the order of its contacts is made of two faces with the same corners: one a body always walks on
//! ([`WalkerBehaviour::Walk`]: the tick takes its ground's normal as straight up) and one no body walks on
//! ([`WalkerBehaviour::DontWalk`]: the tick tilts a sloped one's normal past the walkable slope). A sweep down onto them meets
//! both at one fraction, point and normal; only the surface differs, no place rule lies between two faces of a world of
//! triangles, and the one handed over first is kept. On the first the client's tick stands and walks the body; on the second
//! it slides.

use crate::{Triangle, Vec3, WalkerBehaviour};

/// The quad `a b c d` of `walker` faces.
pub(crate) fn quad(tris: &mut Vec<Triangle>, [a, b, c, d]: [Vec3; 4], walker: WalkerBehaviour) {
    tris.push(Triangle { v: [a, b, c], walker });
    tris.push(Triangle { v: [a, c, d], walker });
}

/// The width of the worlds along z, m.
pub(crate) const WIDE_M: f32 = 6.0;
/// The grid's area over [`twin_ground`].
pub(crate) const AREA: [f32; 4] = [-2.0, 0.0, 12.0, WIDE_M];

/// The height of [`twin_ground`]'s ground at `z`, m.
pub(crate) fn ground_y(tilt: f32, z: f32) -> f32 {
    tilt * (z - WIDE_M / 2.0)
}

/// Ground from x -2 to 5 that rises `tilt` m a metre of z (0 on the middle line z 3), and a block from x 5 to 12 whose level
/// top is `top` high. With `twin` the ground is laid twice (module documentation); without, once, walked on always: what a
/// grid is built from, so that its floors are no matter of the tie.
pub(crate) fn twin_ground(tilt: f32, top: f32, twin: bool) -> Vec<Triangle> {
    let mut tris = Vec::new();
    let g = |x: f32, z: f32| Vec3::new(x, ground_y(tilt, z), z);
    let ground = [g(-2.0, 0.0), g(-2.0, WIDE_M), g(5.0, WIDE_M), g(5.0, 0.0)];
    quad(&mut tris, ground, WalkerBehaviour::Walk);
    if twin {
        quad(&mut tris, ground, WalkerBehaviour::DontWalk);
    }
    let low = ground_y(tilt, 0.0).min(ground_y(tilt, WIDE_M)) - 0.5;
    let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    quad(&mut tris, [p(5.0, top, 0.0), p(5.0, top, WIDE_M), p(12.0, top, WIDE_M), p(12.0, top, 0.0)], WalkerBehaviour::BySlope);
    quad(&mut tris, [p(5.0, low, 0.0), p(5.0, top, 0.0), p(5.0, top, WIDE_M), p(5.0, low, WIDE_M)], WalkerBehaviour::BySlope);
    tris
}

/// Level ground from x -2 to 5 and a top from x 5 to 12, `rise` over the ground on the middle line z 3 and rising `tilt` m a
/// metre of z. With `twin` the top is laid twice (module documentation).
pub(crate) fn twin_step(tilt: f32, rise: f32, twin: bool) -> Vec<Triangle> {
    let mut tris = Vec::new();
    let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    quad(&mut tris, [p(-2.0, 0.0, 0.0), p(-2.0, 0.0, WIDE_M), p(5.0, 0.0, WIDE_M), p(5.0, 0.0, 0.0)], WalkerBehaviour::BySlope);
    let t = |x: f32, z: f32| Vec3::new(x, rise + ground_y(tilt, z), z);
    let top = [t(5.0, 0.0), t(5.0, WIDE_M), t(12.0, WIDE_M), t(12.0, 0.0)];
    quad(&mut tris, top, WalkerBehaviour::Walk);
    if twin {
        quad(&mut tris, top, WalkerBehaviour::DontWalk);
    }
    quad(&mut tris, [p(5.0, -0.5, 0.0), t(5.0, 0.0), t(5.0, WIDE_M), p(5.0, -0.5, WIDE_M)], WalkerBehaviour::BySlope);
    tris
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::jump::{self, Kits};
    use crate::controller::{ties, Collision};
    use crate::grid::Body;

    /// What the tests' worlds rest on: on the ground laid twice the two orders part on a standing body (held or not), on a
    /// drop onto it and on a press's run-up, and not on a walk along it.
    #[test]
    fn the_orders_part_on_a_ground_laid_twice() {
        let body = Body { exe_collision: true, start_witness: true, ..Body::client() };
        let (caster, s) = body.controller();
        let start = body.walk_start();
        let tilt = 0.1;
        let world = Collision::build(&twin_ground(tilt, 1.0, true)).with_caster(caster);
        let at = |x: f32, z: f32| Vec3::new(x, ground_y(tilt, z), z);
        let kits = Kits { body: jump::WALK_CAP_MS, fastest: body.fastest_walk_cap };
        let own = jump::neighbourhood()[0];
        let plays = [0u8, 1].map(|order| {
            ties::raw(order, || {
                (
                    crate::motion::rest::holds(&world, &s, at(2.0, 3.0), 3.0, body.step),
                    crate::grid::wall_give_back::stands(&world, &s, at(2.0, 3.0)),
                    crate::grid::drop_check::walk_drop(&world, &s, start, Vec3::new(5.1, 1.0, 3.0), at(4.6, 3.0)),
                    crate::motion::flights::press_flights(&world, &s, at(4.75, 3.0), (1.0, 0.0), jump::Kind::Walk, 0.6, own, kits, jump::Ground::Steps(jump::STAY_STEPS))
                        .is_some(),
                    crate::grid::controlled::walk_share(&world, &s, start, at(2.0, 3.0), at(2.5, 3.0)),
                )
            })
        });
        let (a, b) = (&plays[0], &plays[1]);
        assert!(a.0 != b.0 && a.1 != b.1 && a.2 != b.2 && a.3 != b.3, "the orders part: {plays:?}");
        assert_eq!(a.4, b.4, "a walk along it is the same: {plays:?}");
    }

    /// [tie-safe] A grid of a world with ties is a matter of its content: the same faces handed over in three orders (as laid,
    /// turned round, shuffled) build byte-equal grids ([`WalkGrid::digest_full`]: the file's every byte) with the same counts,
    /// and the rule decided plays in it.
    #[test]
    fn a_world_with_ties_handed_over_in_three_orders_builds_one_grid() {
        use crate::grid::{OffMeshLinks, WalkGrid, STANDING_JUMP_M};
        let body = Body {
            rim_jumps: true,
            held_floors: true,
            rest_floors: true,
            exe_collision: true,
            start_witness: true,
            max_jump: STANDING_JUMP_M,
            ..Body::client()
        };
        let start = [Vec3::new(1.0, 0.0, 3.0)];
        // The ground laid twice and a 1 m top, and beside the top a second, lower one on ground laid once.
        let mut laid = twin_ground(0.1, 1.0, true);
        let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        quad(&mut laid, [p(-2.0, 0.0, WIDE_M), p(-2.0, 0.0, 12.0), p(12.0, 0.0, 12.0), p(12.0, 0.0, WIDE_M)], WalkerBehaviour::BySlope);
        quad(&mut laid, [p(5.0, 0.6, 8.0), p(5.0, 0.6, 11.0), p(9.0, 0.6, 11.0), p(9.0, 0.6, 8.0)], WalkerBehaviour::BySlope);
        let turned: Vec<Triangle> = laid.iter().rev().cloned().collect();
        let mut shuffled = laid.clone();
        let mut seed = 53u64;
        for k in (1..shuffled.len()).rev() {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            shuffled.swap(k, (seed >> 33) as usize % (k + 1));
        }
        assert!(shuffled != laid && shuffled != turned, "three orders");
        let area = [-2.0, 0.0, 12.0, 12.0];
        let built = |tris: &[Triangle]| {
            let (grid, stats) = WalkGrid::build_kept_with_links(tris, area, 0.25, body, &start, &start, OffMeshLinks::Gaps);
            (grid.digest_full(), grid.len(), grid.off_links().len(), stats.ties)
        };
        let first = built(&laid);
        eprintln!("three orders: {} floors, {} off links, ties {:?}", first.1, first.2, first.3);
        assert!(first.1 > 0, "a grid with floors");
        assert!(first.3.iter().any(|&(_, _, _, decided)| decided > 0), "the rule decided plays: {:?}", first.3);
        assert_eq!(built(&turned), first, "the faces turned round");
        assert_eq!(built(&shuffled), first, "the faces shuffled");
        // The content order alone gives that much (the faces' digests differ, so their order is the same however they are
        // handed over). The rule's own part: a settled answer is the same whichever of its orders is played first. The same
        // world with every settled play played first in the order turned round, then again in the content order, builds
        // the same bytes; the plays it decides are as many.
        let was = ties::set_first_order(1);
        let turned_first = built(&laid);
        ties::set_first_order(was);
        assert_eq!((turned_first.0, turned_first.1, turned_first.2), (first.0, first.1, first.2), "the turned order played first");
        let decided = |ties: &[(&'static str, u64, u64, u64)]| ties.iter().map(|t| (t.0, t.3)).collect::<Vec<_>>();
        assert_eq!(decided(&turned_first.3), decided(&first.3), "the plays decided, by kind");
        // And the plays decided reach the grid: with nothing settled (every settled play played once, in the content order,
        // its answer taken) the same world builds other bytes. A rule that kept the first of two answers that differ would
        // build these bytes in the content order, and fail here.
        let alone = ties::nothing_settled(|| built(&laid));
        eprintln!("nothing settled: {} floors, {} off links", alone.1, alone.2);
        assert_ne!(alone.0, first.0, "the content order alone builds another grid");
        assert!(alone.3.is_empty(), "nothing settled, nothing counted: {:?}", alone.3);
    }

    /// And at a 0.3 m step whose top is laid twice the two orders part on a walk up it: the walk check's and the exe's.
    #[test]
    fn the_orders_part_on_a_step_laid_twice() {
        use crate::grid::controlled::{put_at, walk_on, walk_share, Stance, Walked, SPARE_TICKS};
        let body = Body { exe_collision: true, start_witness: true, ..Body::client() };
        let (caster, s) = body.controller();
        let start = body.walk_start();
        let (rise, tilt) = (0.3, 0.1);
        let world = Collision::build(&twin_step(tilt, rise, true)).with_caster(caster);
        let (low, high) = (Vec3::new(4.5, 0.0, 3.0), Vec3::new(5.5, rise, 3.0));
        let plays = [0u8, 1].map(|order| {
            ties::raw(order, || {
                let mut c = put_at(&world, start, Stance::Standing, low, crate::motion::yaw_of((1.0, 0.0)));
                (
                    walk_share(&world, &s, start, low, high).1,
                    matches!(walk_on(&world, &s, &mut c, Stance::Standing, low, high, SPARE_TICKS, body.step), Walked::At | Walked::AtEnd(_)),
                    crate::grid::walk_gait::exe_walk(&world, &s, low, high),
                )
            })
        });
        let (a, b) = (plays[0], plays[1]);
        assert!(a.0 != b.0 && a.1 != b.1 && a.2 != b.2, "the orders part: {plays:?}");
    }
}
