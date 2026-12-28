//! The same field with no grid, as a check of the grid's: the method of "Monte Carlo Geometry Processing" (Sawhney and
//! Crane, 2020) with walls that give back what comes to them (the 2023 follow-up's subject), in its plainest form.
//!
//! The strength at a place is the chance that something wandering about from there comes to the source before it is
//! lost. While nothing is near, it need not be followed step by step: it leaves the largest empty ball about it at a
//! place of the ball's surface like any other, and on the way it is not lost with the chance `(r/L) / sinh(r/L)`. By a wall
//! it goes on in short steps, and one that would end at the wall or behind it is not taken: it stays where it is.

use ao_grid::field::{Door, Source};
use mapdata::{RayTree, Vec3};

use crate::threads;

/// The empty balls asked for, largest first, and the length of a step where none is: metres.
const BALLS: [f32; 7] = [2.56, 1.28, 0.64, 0.32, 0.16, 0.08, 0.04];
const STEP: f32 = 0.04;
/// The nearest to a wall a step may end, metres: far over what a number is rounded by on a map, or a step begun there could
/// begin behind the wall. And how far past its end a step is looked along for a wall it would end beside.
const OFF: f32 = 0.001;
const AHEAD: f32 = 0.2;
const MOST: usize = 400_000;

/// Numbers from 0 to 1 (splitmix64).
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    fn direction(&mut self) -> Vec3 {
        let (up, turn) = (2.0 * self.next() - 1.0, std::f32::consts::TAU * self.next());
        let flat = (1.0 - up * up).max(0.0).sqrt();
        Vec3::new(flat * turn.cos(), up, flat * turn.sin())
    }
}

pub struct World<'a> {
    pub faces: &'a RayTree,
    /// The door's box when it is shut.
    pub door: Option<Door>,
    pub source: Source,
    pub reach: f32,
}

impl World<'_> {
    /// The first wall along a way: how far it is, and its normal on this side.
    fn wall(&self, from: Vec3, way: Vec3, far: f32) -> Option<(f32, Vec3)> {
        let face = self.faces.ray_hit(from, way, far).map(|hit| (hit.t, hit.normal));
        let door = self.door.and_then(|door| {
            let (mut enter, mut leave, mut side) = (0.0f32, far, Vec3::ZERO);
            for k in 0..3 {
                let ways = [door.low[k], door.high[k]].map(|plane| (plane - from.axis(k)) / way.axis(k));
                let near = ways[0].min(ways[1]);
                if near > enter {
                    enter = near;
                    side = crate::grid::axis(k) * -way.axis(k).signum();
                }
                leave = leave.min(ways[0].max(ways[1]));
            }
            (enter < leave && enter > 0.0).then_some((enter, side))
        });
        [face, door].into_iter().flatten().min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Whether the box of half a side `half` about a place has nothing in it.
    fn empty(&self, at: Vec3, half: f32) -> bool {
        let about = Vec3::new(half, half, half);
        let door = self.door.is_some_and(|door| {
            (0..3).all(|k| door.low[k] <= at.axis(k) + half && door.high[k] >= at.axis(k) - half)
        });
        !door && !self.faces.any_in_box(at - about, at + about)
    }

    fn comes(&self, from: Vec3, dice: &mut Dice) -> bool {
        let middle = Vec3::from_array(self.source.middle);
        let stays = |length: f32, dice: &mut Dice| {
            let share = length / self.reach;
            dice.next() < share / share.sinh()
        };
        let (mut at, mut first) = (from, 0usize);
        for _ in 0..MOST {
            let away = (at - middle).length() - self.source.radius;
            if away <= 0.0 {
                return true;
            }
            // The ball may not reach into the source either: near it, by its distance.
            first = first.saturating_sub(1);
            while first < BALLS.len() && !self.empty(at, BALLS[first]) {
                first += 1;
            }
            let way = dice.direction();
            if let Some(&ball) = BALLS.get(first) {
                let ball = (0.98 * ball).min(away.max(0.005));
                if !stays(ball, dice) {
                    return false;
                }
                at = at + way * ball;
                continue;
            }
            if !stays(STEP, dice) {
                return false;
            }
            let clear = (self.wall(at, way, STEP + AHEAD))
                .is_none_or(|(far, normal)| (far - STEP) * way.dot(normal).abs() >= OFF);
            if clear {
                at = at + way * STEP;
            }
        }
        false
    }

    /// The strength at a place from `walks` walks, and how far off it may well be (two standard errors).
    pub fn strength(&self, at: Vec3, walks: usize) -> (f32, f32) {
        let mut came = vec![0u32; 64];
        let each = walks.div_ceil(came.len());
        threads::each_chunk(&mut came, 1, |lot, came| {
            let mut dice = Dice((lot as u64 + 1).wrapping_mul(0xD1B5_4A32_D192_ED03));
            came[0] = (0..each).filter(|_| self.comes(at, &mut dice)).count() as u32;
        });
        let all = (each * came.len()) as f32;
        let share = came.iter().sum::<u32>() as f32 / all;
        (share, 2.0 * (share * (1.0 - share) / all).sqrt())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::tests::{SOURCE, field, rooms, rooms_at};

    fn world(faces: &RayTree) -> World<'_> {
        World { faces, door: None, source: SOURCE, reach: 8.0 }
    }

    /// Where a map's rooms are, far from its origin, a number is rounded to hundredths of a millimetre: walls a walk comes
    /// that near to must hold too.
    #[test]
    fn no_walk_goes_through_a_sheet() {
        let away = Vec3::new(150.3, 24.7, -90.1);
        let faces = rooms_at(away, 0.07, 0.0);
        let source = Source { middle: (Vec3::from_array(SOURCE.middle) + away).to_array(), ..SOURCE };
        let world = World { source, ..world(&faces) };
        assert_eq!(world.strength(Vec3::new(0.6, 1.5, 0.0) + away, 4_000).0, 0.0);
    }

    #[test]
    fn the_walks_and_the_grid_agree_through_a_door() {
        let faces = rooms(0.07, 1.0);
        let volume = field(&faces, None);
        for at in [Vec3::new(-0.5, 1.0, 0.5), Vec3::new(0.7, 1.0, 0.5), Vec3::new(2.5, 1.5, -1.0)] {
            let (walked, off) = world(&faces).strength(at, 4_000);
            let grid = volume.read(at);
            assert!((walked - grid).abs() < 0.04 + off, "{at:?}: {walked} +- {off} for {grid}");
        }
    }
}
