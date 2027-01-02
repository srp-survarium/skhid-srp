//! The match's units. A time is `engine_math::GameTime` (the game's wrapping millisecond clock);
//! here is the time that may not have been.

use core::num::NonZeroU32;

use engine_math::GameTime;

use crate::column::Row;

/// A time that has been. The game writes 0xFFFFFFFF for one that has not; a row says
/// `Option<Moment>`, which is four bytes with "never" as all bits zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct Moment(NonZeroU32);

// Its one number, and never nought.
crate::told::one_number!(Moment(NonZeroU32), or none);

impl Moment {
    /// What the wire's u32 says: `None` for the game's "never".
    pub const fn of_wire(ms: u32) -> Option<Moment> {
        match NonZeroU32::new(!ms) {
            Some(held) => Some(Moment(held)),
            None => None,
        }
    }

    /// The wire's u32 of a time that may not have been.
    pub const fn wire(moment: Option<Moment>) -> u32 {
        match moment {
            Some(moment) => moment.ms(),
            None => u32::MAX,
        }
    }

    pub const fn ms(self) -> u32 {
        !self.0.get()
    }

    pub const fn time(self) -> GameTime {
        GameTime(self.ms())
    }
}

impl Row for Moment {
    const EMPTY: Self = match Moment::of_wire(0) {
        Some(start) => start,
        None => panic!("0 is a time"),
    };
}

impl Row for Option<Moment> {
    const EMPTY: Self = None;
}

const _: () = assert!(size_of::<Option<Moment>>() == 4);
