// SPDX-License-Identifier: GPL-3.0-or-later
//! What a pixel shows: one word in the targets `Surface` and `SampleSurface` (frame.md, 3.2).

use std::fmt::Write;

use crate::choice;

choice! {
    /// The word's upper three bits. A kind gets its number when a program first writes it.
    pub enum Kind: SEEN {
        /// What a target is cleared to.
        Sky = SKY,
        StillPlain = STILL_PLAIN,
    }
}

const KIND_SHIFT: u32 = 29;
const BACK: u32 = 1 << 28;

pub(crate) fn declare(into: &mut String) {
    Kind::CHOICE.declare(into);
    _ = writeln!(into, "const SEEN_KIND_SHIFT: u32 = {KIND_SHIFT}u;");
    _ = writeln!(into, "const SEEN_BACK: u32 = {BACK}u;\n");
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    Sky,
    /// A still model of which no more is known than its number.
    StillPlain {
        still: u32,
        side: Side,
    },
}

/// Of a surface's triangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Front,
    Back,
}

/// No program writes such a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnknownWord(pub u32);

impl Seen {
    pub fn read(word: u32) -> Result<Self, UnknownWord> {
        const SKY: u32 = Kind::Sky as u32;
        const STILL_PLAIN: u32 = Kind::StillPlain as u32;
        match word >> KIND_SHIFT {
            SKY if word == 0 => Ok(Self::Sky),
            STILL_PLAIN => Ok(Self::StillPlain {
                still: word & (BACK - 1),
                side: if word & BACK == 0 {
                    Side::Front
                } else {
                    Side::Back
                },
            }),
            _ => Err(UnknownWord(word)),
        }
    }
}
