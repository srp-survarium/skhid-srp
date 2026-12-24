//! A medicine that a player uses (0.26g `medkit`, 0x33CAC0 to 0x33E010: every medkit, bandage, painkiller and antitoxin).
//! After its use time it works for its activity time: it heals parts of the body, and a kind of modifier says that a drug
//! works. From the first moment on it keeps some damage off.

use crate::modifiers::{Modifier, Modifiers};

/// What its config gives of its times, ms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Times {
    /// How long it is used before it works,
    pub delay: u32,
    /// and how long it works.
    pub activity: u32,
    /// The part of what the skills change of the activity that counts for it.
    pub activity_share: f32,
}

impl Times {
    pub fn delay(&self, kit: &impl Modifiers) -> f32 {
        kit.applied(Modifier::DrugUsingTime, self.delay as f32)
    }

    pub fn activity(&self, kit: &impl Modifiers) -> f32 {
        kit.weighed(Modifier::DrugActivityTime, self.activity as f32, self.activity_share)
    }
}

/// How many a slot holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stock {
    One,
    Stack(u16),
}

impl Stock {
    /// Whether there is one to use.
    pub fn any(self) -> bool {
        self != Stock::Stack(0)
    }

    /// How many the slot counts after a use.
    pub fn used(self) -> u16 {
        match self {
            Stock::One => 0,
            Stock::Stack(count) => count.wrapping_sub(1),
        }
    }
}

/// What is left of one in use, ms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Course {
    pub delay: u32,
    pub activity: u32,
}

impl Course {
    /// Time passes: what of it is left for its activity, `None` if its use takes all of it.
    pub fn wait(&mut self, passed: u32) -> Option<u32> {
        if self.delay == 0 {
            return Some(passed);
        }
        let used = self.delay.min(passed);
        self.delay -= used;
        (self.delay == 0 && passed != used).then_some(passed - used)
    }

    /// Whether it has worked already, of an activity of `whole`.
    pub fn begun(&self, whole: u32) -> bool {
        self.delay == 0 && self.activity != whole
    }

    /// It works for some time: for how much of it.
    pub fn work(&mut self, passed: u32) -> u32 {
        let worked = self.activity.min(passed);
        self.activity -= worked;
        worked
    }
}

/// Less than this heals nothing.
const NOTHING: f32 = f32::from_bits(0x3586_37BD);

/// What a time of work gives a part of the body that gets `speed` a second.
pub fn healed(kit: &impl Modifiers, speed: f32, seconds: f32) -> Option<f32> {
    let amount = kit.applied(Modifier::DrugAmount, speed) * seconds;
    if NOTHING > amount { None } else { Some(amount) }
}

/// The coefficient of the damage it does not keep off.
pub fn let_through(kit: &impl Modifiers, coefficient: f32) -> f32 {
    kit.applied(Modifier::DrugHitCoeff, coefficient)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tick_that_ends_the_use_works_the_rest() {
        let mut course = Course { delay: 120, activity: 100 };
        assert_eq!(course.wait(50), None);
        assert_eq!(course.wait(50), None);
        assert!(!course.begun(100));
        let rest = course.wait(50);
        assert_eq!(rest, Some(30));
        assert_eq!(course.work(30), 30);
        assert!(course.begun(100));
        assert_eq!(course.wait(50), Some(50));
        assert_eq!((course.work(50), course.work(50)), (50, 20));
        assert_eq!(course, Course { delay: 0, activity: 0 });
    }

    #[test]
    fn a_tick_as_long_as_the_use_does_no_work() {
        assert_eq!(Course { delay: 50, activity: 100 }.wait(50), None);
    }
}
