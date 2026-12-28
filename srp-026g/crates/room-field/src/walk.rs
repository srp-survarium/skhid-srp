//! The same field with no grid, as a check of the grid's: the method of "Monte Carlo Geometry Processing" (Sawhney and
//! Crane, 2020) with walls that give back what comes to them (the 2023 follow-up's subject), in its plainest form.
//!
//! The strength at a place is the chance that something wandering about from there comes to the source before it is
//! lost. While nothing is near, it need not be followed step by step: it leaves the largest empty ball about it at a
//! place of the ball's surface like any other, and on the way it is not lost with the chance `(r/L) / sinh(r/L)`. By a wall
//! it goes on in short straight steps that bounce off.

use ao_grid::field::{Door, Source};
use mapdata::{RayTree, Vec3};

use crate::threads;

/// The empty balls asked for, largest first, and the length of a step where none is: metres.
const BALLS: [f32; 7] = [2.56, 1.28, 0.64, 0.32, 0.16, 0.08, 0.04];
const STEP: f32 = 0.04;
/// Off a wall after a bounce, metres.
const OFF: f32 = 0.001;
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
                let ball = ball.min(away.max(0.005));
                if !stays(ball, dice) {
                    return false;
                }
                at = at + way * ball;
                continue;
            }
            if !stays(STEP, dice) {
                return false;
            }
            let (mut way, mut left) = (way, STEP);
            for _ in 0..8 {
                let Some((far, normal)) = self.wall(at, way, left) else {
                    at = at + way * left;
                    break;
                };
                at = at + way * far + normal * OFF;
                left -= far;
                way = way - normal * (2.0 * way.dot(normal));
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
