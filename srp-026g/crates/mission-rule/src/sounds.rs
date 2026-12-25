//! What is heard at a place of the map: a sound of the mission that the server begins and ends. The state
//! keeps since when each plays; which of its strokes is due then follows from the world's time, so every
//! game plays the same, and one that comes in while it plays hears the next stroke.

use crate::command::{PointRow, SOUNDS, SoundRow};
use crate::state::State;
use crate::tables::Tables;

/// What sounds. The number of each is its byte in the match's options and is never given to another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SoundKind {
    /// A bell that is struck by hand, an alarm.
    #[default]
    Bell,
    /// A cable that is cut through: a blade on thin metal, and the current's last crackle.
    CableCut,
}

impl SoundKind {
    pub(crate) const fn number(self) -> u8 {
        match self {
            SoundKind::Bell => 1,
            SoundKind::CableCut => 2,
        }
    }

    pub(crate) const fn of(number: u8) -> Option<SoundKind> {
        match number {
            1 => Some(SoundKind::Bell),
            2 => Some(SoundKind::CableCut),
            _ => None,
        }
    }

    /// The sound that a mission's author names so. A bell has no name: it rings where a site's alarm hangs.
    pub fn named(name: &str) -> Option<SoundKind> {
        match name {
            "cable_cut" => Some(SoundKind::CableCut),
            _ => None,
        }
    }

    /// The time from one stroke to the next, and how many there are.
    pub const fn strokes(self) -> (u32, u32) {
        match self {
            SoundKind::Bell => (750, 8),
            // The blade, then the crackle as it parts.
            SoundKind::CableCut => (300, 2),
        }
    }
}

/// One of the mission's sounds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sound {
    /// Where it is heard from.
    pub point: PointRow,
    pub kind: SoundKind,
}

/// A stroke of a sound: the sound's beginning and the number of the stroke name it for good, so that a game
/// plays none twice, whatever it has rolled back. A later one is greater.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stroke {
    pub begun: u32,
    pub number: u32,
}

impl State {
    /// Since when `sound` plays, if the server has begun it and not ended it since.
    pub fn sound(&self, sound: SoundRow) -> Option<u32> {
        self.sounds[usize::from(sound.get())]
    }

    /// The last stroke of `sound` that has begun by `now`; none if it does not play, is over, or is none of the
    /// match's.
    pub fn stroke(&self, tables: &Tables, sound: SoundRow, now: u32) -> Option<Stroke> {
        let (_, kind) = tables.sound(sound)?;
        let begun = self.sound(sound)?;
        let (every, count) = kind.strokes();
        let number = now.checked_sub(begun)? / every;
        (number < count).then_some(Stroke { begun, number })
    }

    /// The stroke of `sound` that begins about `now`: what a game plays, once. One that began [`LATE_MS`] ago or
    /// more is not begun in its middle.
    pub fn stroke_to_begin(&self, tables: &Tables, sound: SoundRow, now: u32) -> Option<Stroke> {
        let (_, kind) = tables.sound(sound)?;
        let (every, _) = kind.strokes();
        self.stroke(tables, sound, now).filter(|stroke| (now - stroke.begun) % every < LATE_MS)
    }
}

/// By so much a game may begin a stroke late: a few ticks of a game that hangs, and too little to be heard as late.
pub(crate) const LATE_MS: u32 = 250;

/// Each sound of a mission.
pub fn sounds() -> impl Iterator<Item = SoundRow> {
    (0..SOUNDS).filter_map(SoundRow::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_is_told_by_a_byte_of_its_own_and_an_author_names_all_but_the_bell() {
        for kind in [SoundKind::Bell, SoundKind::CableCut] {
            assert_eq!(SoundKind::of(kind.number()), Some(kind));
        }
        assert_eq!(SoundKind::named("cable_cut"), Some(SoundKind::CableCut));
        assert_eq!(SoundKind::named("bell"), None);
    }
}
