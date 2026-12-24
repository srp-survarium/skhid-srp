//! A bullet from its shot to its end (0.26g `bullet`, 0x32BA60 to 0x32EE90). Its path is made of stretches: one from the
//! shot, and one from every wall it goes through or off. Along a stretch the air takes from its speed and gravity bends it,
//! until most of the speed is gone; from then on it only falls.
//!
//! The order of every sum here is the game's: another order is another last bit.

use engine_math::{GameTime, Vec3};

/// Less than this is nothing.
const NOTHING: f32 = 1.0e-5;

fn root(value: f32) -> f32 {
    core::f32::math::sqrt(value)
}

/// The length of a vector whose squares are summed in this order.
fn length([first, second, third]: [f32; 3]) -> f32 {
    root(first * first + second * second + third * third)
}

/// A bullet's path from the shot, or from the last wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub start: Vec3,
    pub velocity: Vec3,
    /// What the air takes, as a share of the start's speed a second.
    pub drag: f32,
}

/// The speeds between which a bullet's damage falls: over `most` it is whole, under `least` it is the least.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Falloff {
    pub most: f32,
    pub least: f32,
}

impl Stretch {
    /// How long the air slows it, s.
    fn slows_for(&self) -> f32 {
        let time = 1.0 / (self.drag * 1.1);
        if 0.0 > time { 0.0 } else { time }
    }

    /// Whether it goes straight up or down: the game counts no air then.
    fn upright(&self) -> bool {
        NOTHING > (self.velocity.z * self.velocity.z + self.velocity.x * self.velocity.x).abs()
    }

    /// Where it is while the air slows it.
    fn slowed_position(&self, gravity: Vec3, time: f32) -> Vec3 {
        let half = time * time * 0.5;
        let along = self.start + self.velocity * time;
        let along = if self.upright() { along } else { along + self.velocity * -self.drag * half };
        along + gravity * half
    }

    fn slowed_velocity(&self, gravity: Vec3, time: f32) -> Vec3 {
        let along = if self.upright() {
            self.velocity
        } else {
            let left = 1.0 - self.drag * time;
            self.velocity * if 0.0 > left { 0.0 } else { left }
        };
        along + gravity * time
    }

    /// Where it is `time` seconds after the start.
    pub fn position(&self, gravity: Vec3, time: f32) -> Vec3 {
        let slowed = self.slows_for();
        let falls = time - slowed;
        if 0.0 > falls {
            return self.slowed_position(gravity, time);
        }
        let (start, velocity) = (self.slowed_position(gravity, slowed), self.slowed_velocity(gravity, slowed));
        start + velocity * falls + gravity * (falls * falls * 0.5)
    }

    pub fn velocity(&self, gravity: Vec3, time: f32) -> Vec3 {
        let slowed = self.slows_for();
        let falls = time - slowed;
        if 0.0 > falls {
            return self.slowed_velocity(gravity, time);
        }
        self.slowed_velocity(gravity, slowed) + gravity * falls
    }

    /// The speeds it has, were there no gravity, at the distances its damage begins to fall at and is least from.
    pub fn falloff(&self, round: &Round) -> Falloff {
        let slowed = self.slows_for();
        let Vec3 { x, y, z } = self.slowed_position(Vec3::ZERO, slowed) - self.start;
        let farthest = length([z, y, x]);
        let Vec3 { x, y, z } = self.velocity;
        let speed = length([y, x, z]);
        let speed_after = |distance: f32| {
            let distance = if farthest > distance { distance } else { farthest };
            let time = (1.0 - root(1.0 - distance * self.drag * 2.0 * (1.0 / speed))) * (1.0 / self.drag);
            self.slowed_velocity(Vec3::ZERO, if slowed > time { time } else { slowed })
        };
        let (most, least) = (speed_after(round.falls_from), speed_after(round.falls_to));
        Falloff { most: length([most.x, most.z, most.y]), least: length([least.z, least.y, least.x]) }
    }
}

/// What a gun changes of the rounds it fires.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Barrel {
    pub pierce: f32,
    pub falls_from: f32,
    pub falls_to: f32,
}

impl Barrel {
    /// A blow with the gun itself: its numbers are whole already.
    pub const BLOW: Barrel = Barrel { pierce: 1.0, falls_from: 1.0, falls_to: 1.0 };
}

/// A round as its gun fires it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    pub drag: f32,
    pub pierce: f32,
    /// The distances its damage begins to fall at and is least from, m.
    pub falls_from: f32,
    pub falls_to: f32,
}

impl Round {
    /// `self` is the round's own numbers.
    pub fn from(self, barrel: &Barrel) -> Round {
        Round {
            drag: self.drag,
            pierce: self.pierce * barrel.pierce,
            falls_from: self.falls_from * barrel.falls_from,
            falls_to: self.falls_to * barrel.falls_to,
        }
    }
}

/// What of a bullet changes on its way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bullet {
    pub stretch: Stretch,
    /// When the stretch began.
    pub born: GameTime,
    /// How far along the stretch it is, s, and where that is.
    pub life: f32,
    pub position: Vec3,
    pub velocity: Vec3,
    /// How far it went in all, m.
    pub flown: f32,
    pub damage: f32,
    pub pierce: f32,
    pub falloff: Falloff,
    /// How many stretches are behind it, and how many of them ended in a ricochet.
    pub turns: u32,
    pub ricochets: u8,
}

impl Bullet {
    pub fn shot(round: &Round, damage: f32, start: Vec3, velocity: Vec3, now: GameTime) -> Bullet {
        let stretch = Stretch { start, velocity, drag: round.drag };
        Bullet {
            stretch,
            born: now,
            life: 0.0,
            position: start,
            velocity,
            flown: 0.0,
            damage,
            pierce: round.pierce,
            falloff: stretch.falloff(round),
            turns: 0,
            ricochets: 0,
        }
    }

    /// Puts it where its stretch has it: a world keeps only how far along it is.
    pub fn placed(self, gravity: Vec3) -> Bullet {
        Bullet {
            position: self.stretch.position(gravity, self.life),
            velocity: self.stretch.velocity(gravity, self.life),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOWN: Vec3 = Vec3::new(0.0, -9.81, 0.0);

    fn rifle() -> Stretch {
        Stretch { start: Vec3::new(1.0, 2.0, 3.0), velocity: Vec3::new(700.0, 0.0, 100.0), drag: 0.9 }
    }

    #[test]
    fn the_air_slows_a_bullet_until_it_only_falls() {
        let bullet = rifle();
        let speeds = [0.0, 0.3, 0.9, 1.0].map(|time| bullet.velocity(Vec3::ZERO, time).x);
        assert!(speeds.windows(2).all(|pair| pair[0] > pair[1]), "{speeds:?}");
        assert_eq!(bullet.velocity(Vec3::ZERO, 1.5).x, bullet.velocity(Vec3::ZERO, 30.0).x);
        let (before, after) = (bullet.velocity(DOWN, 10.0), bullet.velocity(DOWN, 11.0));
        assert!((before.y - after.y - 9.81).abs() < 1e-3 && before.x == after.x);
    }

    #[test]
    fn a_shot_straight_up_is_not_slowed() {
        let up = Stretch { velocity: Vec3::new(0.0, 50.0, 0.0), ..rifle() };
        assert_eq!(up.velocity(Vec3::ZERO, 0.5), up.velocity);
    }

    #[test]
    fn damage_falls_between_the_speeds_of_its_two_distances() {
        let round = Round { drag: 0.9, pierce: 2.0, falls_from: 50.0, falls_to: 200.0 };
        let bullet = Bullet::shot(&round, 40.0, Vec3::ZERO, Vec3::new(800.0, 0.0, 0.0), GameTime(5));
        let Falloff { most, least } = bullet.falloff;
        assert!(800.0 > most && most > least && least > 0.0, "{most} {least}");
        let at_50 = bullet.stretch.velocity(Vec3::ZERO, 0.0644).x;
        assert!((at_50 - most).abs() < 5.0, "{at_50} {most}");
    }
}
