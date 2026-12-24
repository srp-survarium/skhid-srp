/// Simulation milliseconds: the game's u32 clock, wrapping. Its arithmetic is here alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct GameTime(pub u32);

impl GameTime {
    /// What the game writes for a time that has not been. It counts with it as with any other: a millisecond before the
    /// clock's start.
    pub const NEVER: GameTime = GameTime(u32::MAX);

    pub const fn after(self, ms: u32) -> GameTime {
        GameTime(self.0.wrapping_add(ms))
    }

    /// Milliseconds from `earlier` to this, negative when this is the earlier one.
    pub const fn since(self, earlier: GameTime) -> i32 {
        self.0.wrapping_sub(earlier.0) as i32
    }

    /// Milliseconds from `earlier` to this, for what only looks back.
    pub const fn elapsed(self, earlier: GameTime) -> u32 {
        self.0.wrapping_sub(earlier.0)
    }

    pub const fn later(self, other: GameTime) -> GameTime {
        if self.since(other) >= 0 { self } else { other }
    }
}
