//! How a match's world goes on (0.26g `game_world_core::tick_events` 0x2D21E0): to the end of each step, and on the way to
//! each time at which what a player does changes.

use engine_math::GameTime;

/// The steps of a world: when its first ends, and how long each is, ms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Steps {
    pub first: u32,
    pub each: u32,
}

impl Steps {
    fn end_past(self, past: u32) -> GameTime {
        GameTime((past / self.each + 1).wrapping_mul(self.each).wrapping_add(self.first))
    }

    /// The step a time is reached at. Nothing is reached at the first one.
    pub(crate) fn reached(self, time: u32) -> GameTime {
        self.end_past(if time > self.first { time - self.first - 1 } else { 0 })
    }

    /// The end of the step that begins at `now`, or that `now` is within.
    fn after(self, now: GameTime) -> GameTime {
        self.end_past(now.0.wrapping_sub(self.first))
    }

    /// Where a world that is at `now`, and goes on to `until`, stops next. `change` is when somebody next does another thing.
    pub fn next_stop(self, now: GameTime, change: Option<GameTime>, until: GameTime) -> Stop {
        let step = self.after(now);
        let at = GameTime(change.map_or(until.0, |change| change.0.min(until.0)).min(step.0));
        Stop { at, is_change: change == Some(at), is_step: at == step }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stop {
    pub at: GameTime,
    /// What somebody does changes then: it is so before the world goes there.
    pub is_change: bool,
    /// A step ends there: what the world is then is kept.
    pub is_step: bool,
}

/// Places of a match, a bit each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Places(pub u32);

impl Places {
    pub fn has(self, place: usize) -> bool {
        self.0 >> place & 1 != 0
    }

    pub fn with(self, place: usize) -> Places {
        Places(self.0 | 1 << place)
    }

    pub fn without(self, place: usize) -> Places {
        Places(self.0 & !(1 << place))
    }

    pub fn but(self, others: Places) -> Places {
        Places(self.0 & !others.0)
    }

    /// From the lowest on: a step for each place that is there, none for the others.
    pub fn iter(self) -> impl Iterator<Item = usize> {
        let mut left = self.0;
        core::iter::from_fn(move || {
            (left != 0).then(|| {
                let place = left.trailing_zeros() as usize;
                left &= left - 1;
                place
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEPS: Steps = Steps { first: 50, each: 50 };

    fn stop(now: u32, change: Option<u32>, until: u32) -> (u32, bool, bool) {
        let Stop { at, is_change, is_step } = STEPS.next_stop(GameTime(now), change.map(GameTime), GameTime(until));
        (at.0, is_change, is_step)
    }

    #[test]
    fn a_world_stops_at_the_end_of_each_step_and_where_something_changes() {
        assert_eq!(stop(50, None, 1000), (100, false, true));
        assert_eq!(stop(60, None, 1000), (100, false, true));
        assert_eq!(stop(50, Some(73), 1000), (73, true, false));
        assert_eq!(stop(73, Some(100), 1000), (100, true, true));
        assert_eq!(stop(73, Some(150), 90), (90, false, false));
        assert_eq!(stop(100, Some(100), 1000), (100, true, false));
    }

    #[test]
    fn places_go_from_the_lowest_on() {
        let here = Places(0).with(3).with(19).with(0);
        assert!(here.iter().eq([0, 3, 19]));
        assert!(here.but(Places(8)).iter().eq([0, 19]));
        assert_eq!(here.without(19), Places(9));
    }
}
