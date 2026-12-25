//! Where on a map's own geometry a man can sit: a flat top at a seat's height with floor before it for his boots, free
//! air over it and nothing in his way.

#![forbid(unsafe_code)]

use std::f32::consts::TAU;

use mapdata::{RayTree, Vec3};

/// The heights over the floor that the sitting clips serve, metres (measured on the body of the game).
const LOW_M: f32 = 0.30;
const HIGH_M: f32 = 0.56;
/// A man's boots are this far before the front edge of his seat: his hips are 0.55 m behind them.
const BOOTS_BEFORE_M: f32 = 0.35;
/// The flat that he needs, from its front edge inward and to each side of him.
const DEPTHS_M: [f32; 3] = [0.04, 0.18, 0.32];
const SIDES_M: [f32; 3] = [-0.2, 0.0, 0.2];
/// Heights on one seat differ by at most this, and floor before it from the floor by at most this.
const FLAT_M: f32 = 0.025;
const FLOOR_M: f32 = 0.07;
/// The cosine of 5 degrees: steeper is no seat.
const LEVEL: f32 = 0.996;
/// The free air over a seat.
const AIR_M: f32 = 1.0;
/// Into how many directions a seat is looked for from a floor, and how far in each, step by step.
const DIRECTIONS: u8 = 16;
const NEAREST_M: f32 = 0.15;
const FARTHEST_M: f32 = 0.9;
const STEP_M: f32 = 0.02;

/// A place on which a man can sit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    /// Where his boots are.
    pub boots: Vec3,
    /// The way he faces, as a compass: 0 looks north (+z) and 90 east (+x), in degrees.
    pub facing: f32,
    /// The seat over his boots.
    pub height: f32,
}

/// The seats that whoever stands at `floor` sees round him.
pub fn seats_round(solid: &RayTree, floor: Vec3) -> impl Iterator<Item = Found> + '_ {
    (0..DIRECTIONS).filter_map(move |direction| {
        let angle = TAU * f32::from(direction) / f32::from(DIRECTIONS);
        seat_towards(solid, floor, Vec3::new(angle.sin(), 0.0, angle.cos()))
    })
}

/// The seat whose front edge is met first from `floor` towards `to` (a level unit vector), if it serves as one.
pub fn seat_towards(solid: &RayTree, floor: Vec3, to: Vec3) -> Option<Found> {
    let steps = ((FARTHEST_M - NEAREST_M) / STEP_M) as u16;
    let along = |step: u16| NEAREST_M + f32::from(step) * STEP_M;
    // The first step up from the floor: what is met there is the seat's edge or no seat.
    let (edge_m, _) = (0..=steps)
        .map(|step| (along(step), top(solid, floor + to * along(step))))
        .find(|(_, top)| top.is_none_or(|(height, _)| height > FLOOR_M))?;
    let edge = floor + to * edge_m;
    let side = Vec3::new(to.z, 0.0, -to.x);
    let points = DEPTHS_M.iter().flat_map(|&depth| SIDES_M.map(|across| edge + to * depth + side * across));
    let tops: Vec<(Vec3, f32)> = points
        .map(|point| {
            let (height, normal) = top(solid, point)?;
            (normal >= LEVEL).then_some((point, height))
        })
        .collect::<Option<_>>()?;
    let mut heights: Vec<f32> = tops.iter().map(|&(_, height)| height).collect();
    heights.sort_by(f32::total_cmp);
    let height = heights[heights.len() / 2];
    let is_flat = heights.iter().all(|one| (one - height).abs() <= FLAT_M);
    if !is_flat || !(LOW_M..=HIGH_M).contains(&height) {
        return None;
    }
    let up = Vec3::new(0.0, 1.0, 0.0);
    let is_open = tops.iter().all(|&(point, top)| solid.ray_cast(point + up * (top + 0.03), up, AIR_M).is_none());
    let boots = edge - to * BOOTS_BEFORE_M;
    let is_floor = |point: Vec3| top(solid, point).is_some_and(|(height, _)| height.abs() <= FLOOR_M);
    let has_room = [-0.2, 0.0, 0.2].iter().all(|&across| is_floor(boots + side * across) && is_floor(boots - to * 0.25 + side * across));
    let facing = (-to.x).atan2(-to.z).to_degrees().rem_euclid(360.0);
    (is_open && has_room && is_free(solid, boots)).then_some(Found { boots, facing, height })
}

/// The top of what lies at `point` of a floor, from a metre over it down: how high it is over that floor, and how level.
fn top(solid: &RayTree, point: Vec3) -> Option<(f32, f32)> {
    const FROM_M: f32 = 0.95;
    let down = Vec3::new(0.0, -1.0, 0.0);
    let hit = solid.ray_hit(point + Vec3::new(0.0, FROM_M, 0.0), down, FROM_M + 0.3)?;
    Some((FROM_M - hit.t, hit.normal.y))
}

/// Whether a man can stand at `feet`: nothing within a body's width of him at his knees, hips or chest.
fn is_free(solid: &RayTree, feet: Vec3) -> bool {
    const HALF_WIDE_M: f32 = 0.24;
    [0.25, 0.8, 1.35].iter().all(|&up| {
        let from = feet + Vec3::new(0.0, up, 0.0);
        (0..8_u8).all(|direction| {
            let angle = TAU * f32::from(direction) / 8.0;
            solid.ray_cast(from, Vec3::new(angle.sin(), 0.0, angle.cos()), HALF_WIDE_M).is_none()
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The two triangles of a level rectangle.
    fn level(x: [f32; 2], z: [f32; 2], y: f32) -> [[Vec3; 3]; 2] {
        let at = |i: usize, k: usize| Vec3::new(x[i], y, z[k]);
        [[at(0, 0), at(1, 0), at(1, 1)], [at(0, 0), at(1, 1), at(0, 1)]]
    }

    /// A floor, and a box whose near edge is 0.5 m north of the middle.
    fn ground_with_a_box(height: f32, more: &[[Vec3; 3]]) -> RayTree {
        let floor = level([-3.0, 3.0], [-3.0, 3.0], 0.0);
        let top = level([-0.5, 0.5], [0.5, 1.1], height);
        RayTree::from_corners(floor.into_iter().chain(top).chain(more.iter().copied()))
    }

    const NORTH: Vec3 = Vec3::new(0.0, 0.0, 1.0);

    #[test]
    fn a_box_at_a_seats_height_is_sat_on_with_the_back_to_it() {
        let found = seat_towards(&ground_with_a_box(0.42, &[]), Vec3::ZERO, NORTH).expect("a seat");
        assert!((found.height - 0.42).abs() < 0.001 && (found.facing - 180.0).abs() < 0.01, "{found:?}");
        assert!((found.boots.z - 0.15).abs() < STEP_M && found.boots.y == 0.0, "{found:?}");
    }

    #[test]
    fn a_step_a_table_a_low_roof_or_a_wall_before_it_leave_no_seat() {
        for height in [0.2, 0.8] {
            assert_eq!(seat_towards(&ground_with_a_box(height, &[]), Vec3::ZERO, NORTH), None, "{height}");
        }
        let roof = level([-1.0, 1.0], [0.4, 1.2], 1.1);
        assert_eq!(seat_towards(&ground_with_a_box(0.42, &roof), Vec3::ZERO, NORTH), None);
        let wall = |z: f32| [[Vec3::new(-1.0, 0.0, z), Vec3::new(1.0, 0.0, z), Vec3::new(0.0, 2.0, z)]];
        assert_eq!(seat_towards(&ground_with_a_box(0.42, &wall(0.0)), Vec3::new(0.0, 0.0, 0.2), NORTH), None);
    }
}
