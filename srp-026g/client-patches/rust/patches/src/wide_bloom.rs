//! Optional pyramid for the native bloom path. Keep both of the game's
//! combine shaders and their level meanings. During reduction the fine
//! levels live in the old horizontal blur scratch. The reverse traversal
//! writes the actual bloom levels, always reading a different target.
#![forbid(unsafe_code)]

use core::ffi::CStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Levels {
    Three,
    Six,
}

/// The order here is also the order in the effect, after the three
/// native and three 0.11e techniques. res_effect has 32 slots (0x3DF6E1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum Pass {
    First = 6,
    Gather,
    Tent,
    Down8,
    Down16,
    Down32,
    Down64,
    Down128,
    Up64,
    Up32,
    Up16,
    Up8,
    Up4,
}

use Pass::*;

const ORDER: [Pass; 13] = [
    First, Gather, Tent, Down8, Down16, Down32, Down64, Down128, Up64, Up32, Up16, Up8, Up4,
];

impl Pass {
    pub(crate) fn next(self) -> Option<Pass> {
        ORDER.get((self as usize - First as usize) + 1).copied()
    }

    pub(crate) fn shader(self) -> &'static CStr {
        match self {
            First => c"wide_bloom_first",
            Gather => c"wide_bloom_gather",
            Tent => c"wide_bloom_tent",
            Down8 | Down16 | Down32 | Down64 | Down128 => c"wide_bloom_down",
            Up64 | Up32 | Up16 | Up8 | Up4 => c"wide_bloom_up",
        }
    }

    /// The source and, only on the way back up, the saved fine level.
    pub(crate) fn inputs(self) -> (&'static CStr, Option<&'static CStr>) {
        match self {
            First => (c"$user$generic0", None),
            Gather => (c"$user$bright_pixels_2x", None),
            Tent => (c"$user$bloom_4x", None),
            Down8 => (c"$user$bloom_temp_4x", None),
            Down16 => (c"$user$bloom_temp_8x", None),
            Down32 => (c"$user$bloom_temp_16x", None),
            Down64 => (c"$user$bloom_temp_32x", None),
            Down128 => (c"$user$bloom_temp_64x", None),
            Up64 => (c"$user$bloom_128x", Some(c"$user$bloom_temp_64x")),
            Up32 => (c"$user$bloom_64x", Some(c"$user$bloom_temp_32x")),
            Up16 => (c"$user$bloom_32x", Some(c"$user$bloom_temp_16x")),
            Up8 => (c"$user$bloom_16x", Some(c"$user$bloom_temp_8x")),
            Up4 => (c"$user$bloom_8x", Some(c"$user$bloom_temp_4x")),
        }
    }

    pub(crate) fn target(self, levels: Levels) -> u32 {
        match self {
            First => 38,
            Gather | Up4 => 40,
            Tent => 46,
            Down8 => 47,
            Down16 if levels == Levels::Three => 42,
            Down16 => 48,
            Down32 => 49,
            Down64 => 50,
            Down128 => 45,
            Up64 => 44,
            Up32 => 43,
            Up16 => 42,
            Up8 => 41,
        }
    }
}

impl Levels {
    /// At this point the optional native flare has also finished with
    /// rt 46. The three-level path stops at 16x and writes it directly.
    pub(crate) fn after_flare(self) -> &'static [Pass] {
        match self {
            Self::Three => &[Tent, Down8, Down16, Up8, Up4],
            Self::Six => &ORDER[2..],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compile_order_matches_techniques() {
        let mut next = Some(First);
        for (index, pass) in ORDER.iter().enumerate() {
            assert_eq!(next, Some(*pass));
            assert_eq!(*pass as usize, 6 + index);
            next = pass.next();
        }
        assert_eq!(next, None);
    }

    #[test]
    fn both_paths_feed_the_original_combine() {
        for (levels, targets) in [
            (Levels::Three, &[46, 47, 42, 41, 40][..]),
            (Levels::Six, &[46, 47, 48, 49, 50, 45, 44, 43, 42, 41, 40][..]),
        ] {
            assert!(levels.after_flare().iter().map(|pass| pass.target(levels)).eq(targets.iter().copied()));
        }
    }
}
