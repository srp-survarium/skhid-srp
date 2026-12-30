//! A grenade from its pin to its blast: when it goes off, what a wall it hits does to it, and what its thrower's skills make
//! of its numbers.

use engine_math::{GameTime, Vec3};

use crate::modifiers::{Modifier, Modifiers};
use crate::step::Steps;

/// When one whose pin goes out now goes off: at a step, so that every game has it at the same one.
pub fn goes_off(now: GameTime, fuse: u16, steps: Steps) -> GameTime {
    steps.reached(now.after(fuse.into()).0)
}

/// What a world keeps of a grenade's pin and blast. The two are told apart: a blast puts the pin's clock out first, and a
/// world may still say both of one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fuse {
    /// When it goes off, while its pin is out.
    pub ends: Option<GameTime>,
    /// It went off since its pin last went out.
    pub spent: bool,
}

/// What happens to a fuse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The pin goes out: it goes off then, and is whole until then.
    PinOut { ends: GameTime },
    /// Its clock stops: it went off, was taken back, or a loaded world has its pin in.
    Stops,
    /// It went off.
    Blast,
}

impl Fuse {
    pub fn after(self, change: Change) -> Fuse {
        match change {
            Change::PinOut { ends } => Fuse { ends: Some(ends), spent: false },
            Change::Stops => Fuse { ends: None, ..self },
            Change::Blast => Fuse { spent: true, ..self },
        }
    }
}

/// Whether what a grenade touches sets it off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    /// Its fuse has burnt far enough: at the world's next step.
    SetsOff,
    /// It came too early, and nothing it touches will set it off any more.
    Duds,
}

/// What the first touch does to a grenade that goes off by one, `left` before its fuse ends. It has to come in the last
/// `within` of the fuse.
pub fn touched(left: u32, within: u32) -> Touch {
    if left >= within { Touch::Duds } else { Touch::SetsOff }
}

/// How a grenade leaves the hand of who looks along `aim`.
pub fn thrown(kit: &impl Modifiers, aim: Vec3, power: f32) -> Vec3 {
    aim * kit.applied(Modifier::GrenadeThrowPower, power)
}

/// What a blast does, before what its owner's skills make of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Power {
    pub radius: f32,
    /// What it does at its edge, and at its middle.
    pub least: f32,
    pub most: f32,
    /// What it takes of the stamina of whom it hurts, and of their speed.
    pub tires: f32,
    pub stops: f32,
}

impl Power {
    pub fn of(self, kit: &impl Modifiers) -> Power {
        let by_damage = |base| kit.applied(Modifier::DeviceDamage, base);
        Power {
            radius: kit.applied(Modifier::SplashRadius, self.radius),
            least: by_damage(self.least),
            most: by_damage(self.most),
            tires: by_damage(self.tires),
            stops: by_damage(self.stops),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEPS: Steps = Steps { first: 50, each: 50 };

    #[test]
    fn a_fuse_ends_at_a_step() {
        let end = |now, fuse| goes_off(GameTime(now), fuse, STEPS).0;
        assert_eq!([end(1000, 3000), end(1000, 3001), end(1000, 2999), end(1010, 3000)], [4000, 4050, 4000, 4050]);
        assert_eq!([end(0, 0), end(50, 0), end(50, 1)], [100, 100, 100]);
    }

    #[test]
    fn a_touch_sets_off_only_late_in_the_fuse() {
        assert_eq!([touched(501, 500), touched(500, 500), touched(499, 500)], [Touch::Duds, Touch::Duds, Touch::SetsOff]);
    }
}
