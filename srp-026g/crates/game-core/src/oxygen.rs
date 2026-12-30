//! An oxygen tank: its air, which it gives while it is on, and the condition that costs it.

use engine_math::floor;

/// The air of a tank, in milliseconds of use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Air {
    pub left: u32,
    pub capacity: u32,
}

impl Air {
    pub fn is_out(self) -> bool {
        self.left == 0
    }

    pub fn is_whole(self) -> bool {
        self.left >= self.capacity
    }

    /// Some milliseconds pass with the tank on: how many of them it had air for.
    pub fn spend(&mut self, passed: u32) -> u32 {
        let spent = passed.min(self.left);
        self.left -= spent;
        spent
    }

    /// A tank's condition after it gave `spent` of its air: a whole tank of it costs `degrade_per_use`.
    pub fn condition_after(self, spent: u32, degrade_per_use: f32, condition: f32) -> f32 {
        let lost = spent as f32 * degrade_per_use / self.capacity as f32;
        condition - if lost > condition { condition } else { lost }
    }

    /// The whole seconds left, as a player's screen says them.
    pub fn seconds(self) -> u32 {
        floor(self.left as f32 * 0.001) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tank_gives_no_more_than_it_has() {
        let mut air = Air { left: 120, capacity: 60_000 };
        assert_eq!((air.spend(50), air.left), (50, 70));
        assert_eq!((air.spend(100), air.left), (70, 0));
        assert!(air.is_out());
        assert_eq!(air.spend(50), 0);
    }

    #[test]
    fn a_whole_tank_costs_its_degrade_and_never_more_than_is_left() {
        let air = Air { left: 30_000, capacity: 60_000 };
        assert_eq!(air.condition_after(60_000, 0.25, 1.0), 0.75);
        assert_eq!(air.condition_after(15_000, 0.25, 1.0), 0.9375);
        assert_eq!(air.condition_after(60_000, 0.25, 0.125), 0.0);
    }

    #[test]
    fn the_screen_says_whole_seconds() {
        assert_eq!(Air { left: 59_999, capacity: 60_000 }.seconds(), 59);
        assert_eq!(Air { left: 999, capacity: 60_000 }.seconds(), 0);
    }
}
