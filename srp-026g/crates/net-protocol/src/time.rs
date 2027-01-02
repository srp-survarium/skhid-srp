//! Match time bytes, independent of a platform clock. The native local-time
//! readers/writers are 0x318416, 0x3185F0 and 0x318620 (match.md §1.3).

pub const TICK_MS: u32 = 50;

/// Absolute game milliseconds, distinct from a platform timer or tick count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GameTime(u32);

impl GameTime {
    pub const fn from_millis(ms: u32) -> Self {
        Self(ms)
    }
    pub const fn millis(self) -> u32 {
        self.0
    }

    /// Forward distance modulo the native u32 game clock.
    pub const fn wrapping_since(self, earlier: Self) -> u32 {
        self.0.wrapping_sub(earlier.0)
    }

    /// Nearby ordering; an exact half-range difference is unordered.
    pub const fn is_after(self, other: Self) -> bool {
        let distance = self.wrapping_since(other);
        distance != 0 && distance < 0x8000_0000
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TickByte(u8);

impl TickByte {
    pub const fn new(byte: u8) -> Self {
        Self(byte)
    }
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// Milliseconds within a tick. Invalid offsets cannot enter a parsed time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TickOffset(u8);

impl TickOffset {
    pub const fn new(ms: u8) -> Option<Self> {
        if (ms as u32) < TICK_MS {
            Some(Self(ms))
        } else {
            None
        }
    }
    pub const fn get(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WireTime {
    Grid(TickByte),
    Precise { tick: TickByte, offset: TickOffset },
}

impl WireTime {
    pub fn grid(time: GameTime) -> Self {
        Self::Grid(TickByte(tick_byte(time.0)))
    }

    pub fn precise(time: GameTime) -> Self {
        Self::Precise {
            tick: TickByte(tick_byte(time.0)),
            offset: TickOffset((time.0 % TICK_MS) as u8),
        }
    }

    pub const fn tick(self) -> TickByte {
        match self {
            Self::Grid(tick) | Self::Precise { tick, .. } => tick,
        }
    }

    pub const fn offset(self) -> Option<TickOffset> {
        match self {
            Self::Grid(_) => None,
            Self::Precise { offset, .. } => Some(offset),
        }
    }

    fn near_millis(self, clock: GameTime) -> i64 {
        let current = i64::from(clock.0 / TICK_MS);
        let tick = current + i64::from(sdiff8(self.tick().get(), current as u8));
        tick * i64::from(TICK_MS) + i64::from(self.offset().map_or(0, TickOffset::get))
    }

    /// Server boundary policy: reject times outside the u32 game-time range.
    /// Exactly half a byte range resolves backwards, as signed i8 arithmetic.
    pub fn resolve_checked(self, clock: GameTime) -> Option<GameTime> {
        u32::try_from(self.near_millis(clock)).ok().map(GameTime)
    }

    /// Native reader policy: unsigned arithmetic wraps at either end. The
    /// caller must deliberately select this instead of the server's rejection.
    pub fn resolve_wrapping(self, clock: GameTime) -> GameTime {
        GameTime(self.near_millis(clock) as u32)
    }
}

pub fn sdiff8(a: u8, b: u8) -> i32 {
    i32::from(a.wrapping_sub(b) as i8)
}
pub fn tick_byte(time_ms: u32) -> u8 {
    (time_ms / TICK_MS) as u8
}

/// Compatibility function for the server's original checked tick decoder.
pub fn tick_time(byte: u8, clock_ms: u32) -> Option<u32> {
    WireTime::Grid(TickByte(byte))
        .resolve_checked(GameTime(clock_ms))
        .map(GameTime::millis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_are_validated_once_and_precise_times_keep_every_millisecond() {
        for byte in 0..=255 {
            assert_eq!(
                TickOffset::new(byte).map(TickOffset::get),
                (byte < 50).then_some(byte)
            );
        }
        for ms in (0..=25_600).chain(u32::MAX - 100..=u32::MAX) {
            let clock = GameTime::from_millis(ms);
            assert_eq!(WireTime::precise(clock).resolve_checked(clock), Some(clock));
            assert_eq!(
                WireTime::grid(clock)
                    .resolve_checked(clock)
                    .unwrap()
                    .millis(),
                ms / 50 * 50
            );
        }
    }

    #[test]
    fn checked_and_native_wrap_policies_are_explicit_at_both_ends() {
        let before_zero = WireTime::Grid(TickByte(255));
        assert_eq!(before_zero.resolve_checked(GameTime(0)), None);
        assert_eq!(
            before_zero.resolve_wrapping(GameTime(0)).millis(),
            0u32.wrapping_sub(50)
        );
        let after_end = WireTime::Precise {
            tick: TickByte(tick_byte(u32::MAX)),
            offset: TickOffset(49),
        };
        assert_eq!(after_end.resolve_checked(GameTime(u32::MAX)), None);
        assert_eq!(after_end.resolve_wrapping(GameTime(u32::MAX)).millis(), 3);
        assert_eq!(tick_time(128, 12_800), Some(6_400));
        assert_eq!(tick_time(127, 12_800), Some(19_150));
    }
}
