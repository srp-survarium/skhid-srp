//! Where in a gun's spread each shot and each pellet goes (0.26g `weapon_core`, 0x2E1D50 and 0x2E2120): turned away from the
//! sight by half the spread at most, more often by little, to any side. Every game draws the same, each gun having a
//! generator of its own.

use core::f32::consts::{PI, TAU};

use engine_math::Vec3;
use engine_math::trig::{cosine, ln, sine};

/// A gun's random numbers: the next is 48271 times the last, modulo 2^31 - 1. Never 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Draws(pub u32);

const MODULUS: u32 = 0x7FFF_FFFF;

impl Draws {
    /// The next, less one: 0 to 2^31 - 3.
    fn next(&mut self) -> u32 {
        let product = u64::from(self.0) * 48_271;
        // 2^31 counts as 1
        let folded = (product as u32 & MODULUS) + (product >> 31) as u32;
        self.0 = if folded >= MODULUS { folded - MODULUS } else { folded };
        self.0.saturating_sub(1)
    }

    /// Evenly from 0 to `most`, which it never is.
    fn below(&mut self, most: f32) -> f32 {
        loop {
            let drawn = (f64::from(self.next()) * f64::from(most)) as f32 * (1.0 / 2_147_483_648.0);
            if most > drawn {
                return drawn;
            }
        }
    }

    /// How far out, as a share of half a spread, -1 to 1: a normal number of deviation `sigma`, its whole part off.
    fn out(&mut self, sigma: f32) -> f32 {
        let (turn, share) = (self.below(1.0), self.below(1.0));
        let length = core::f32::math::sqrt(ln(f64::from(1.0 - share)) as f32 * -2.0);
        let normal = length * sigma * cosine(turn * TAU) as f32;
        // it is within 7 of 0
        normal - normal as i32 as f32
    }

    /// Where a shot at `eyes` goes, its spread in degrees. `sigma` is the game's setting `dispersion_bullet_sigma`, which
    /// it reads at every shot: a half, as its exe and its startup.cfg have it.
    pub fn shot(&mut self, eyes: &Eyes, spread: f32, sigma: f32) -> Vec3 {
        self.around(eyes.forward, spread, sigma, |_| eyes.right)
    }

    /// Where a pellet of a shot goes. `spread` is `None` for ammunition whose pellets keep together; `sigma` the setting
    /// `dispersion_buckshot_sigma`.
    pub fn pellet(&mut self, shot: Vec3, spread: Option<f32>, sigma: f32) -> Vec3 {
        match spread {
            Some(spread) => self.around(shot, spread, sigma, across),
            None => shot,
        }
    }

    fn around(&mut self, forward: Vec3, spread: f32, sigma: f32, side: impl Fn(Vec3) -> Vec3) -> Vec3 {
        let out = self.out(sigma) * spread * 0.5;
        let to = turned(side(forward), forward, self.below(TAU));
        turned(forward, to, out * (1.0 / 180.0) * PI)
    }
}

/// Where a shooter looks from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eyes {
    pub right: Vec3,
    pub forward: Vec3,
}

/// A direction across another.
fn across(of: Vec3) -> Vec3 {
    const NOTHING: f32 = 1e-5;
    let Vec3 { x, y, z } = of;
    let one = if x.abs() >= NOTHING {
        Vec3::new(-((z + y) / x), 1.0, 1.0)
    } else if y.abs() >= NOTHING {
        Vec3::new(1.0, (z + x) * (-1.0 / y), 1.0)
    } else {
        Vec3::new(1.0, 1.0, (y + x) * (-1.0 / z))
    };
    one * (1.0 / core::f32::math::sqrt(one.z * one.z + one.y * one.y + one.x * one.x))
}

/// A direction turned about an axis of length one (0.26g `rotation_around_axis`, 0xEF370, in its order of operations).
pub fn turned(at: Vec3, about: Vec3, by: f32) -> Vec3 {
    let (sine, cosine) = (sine(by) as f32, cosine(by) as f32);
    let Vec3 { x, y, z } = about;
    let rest = 1.0 - cosine;
    let (xy, yz, zx) = (y * x * rest, z * y * rest, z * x * rest);
    let (sx, sy, sz) = (x * sine, y * sine, z * sine);
    let along = |axis: f32| (1.0 - axis * axis) * cosine + axis * axis;
    Vec3::new(
        (sz + xy) * at.y + (zx - sy) * at.z + along(x) * at.x,
        (xy - sz) * at.x + along(y) * at.y + (sx + yz) * at.z,
        (sy + zx) * at.x + (yz - sx) * at.y + along(z) * at.z,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shot_stays_within_its_spread() {
        let eyes = Eyes { right: Vec3::new(1.0, 0.0, 0.0), forward: Vec3::new(0.0, 0.0, 1.0) };
        let mut draws = Draws(1);
        let (mut sum, mut furthest) = (Vec3::ZERO, 0.0f32);
        for _ in 0..10_000 {
            let shot = draws.shot(&eyes, 10.0, 0.5);
            assert!((shot.length() - 1.0).abs() < 1.0e-5);
            furthest = furthest.max(shot.z.acos().to_degrees());
            sum = sum + shot;
            let pellet = draws.pellet(shot, Some(2.0), 0.5);
            assert!(pellet.dot(shot).min(1.0).acos().to_degrees() < 1.1);
        }
        assert!((4.9..5.01).contains(&furthest), "{furthest}");
        assert!(sum.x.abs() < 40.0 && sum.y.abs() < 40.0, "{sum:?}");
        assert_eq!(draws.pellet(eyes.forward, None, 0.5), eyes.forward);
    }

    #[test]
    fn the_generator_is_minstd() {
        let mut draws = Draws(1);
        (0..10_000).for_each(|_| {
            draws.next();
        });
        // C++'s own check of minstd_rand
        assert_eq!(draws.0, 399_268_537);
    }
}
