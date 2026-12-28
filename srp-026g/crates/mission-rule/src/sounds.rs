//! What is heard at a place of the map: a sound of the mission that the server begins and ends. The state
//! keeps since when each plays; which of its strokes is due then follows from the world's time, so every
//! game plays the same, and one that comes in while it plays hears the next stroke.

use crate::command::{PointRow, SOUNDS, SoundRow};
use crate::state::State;
use crate::tables::Tables;

/// The count of strokes of a sound that goes on until the server ends it.
const LOOPED: u32 = u32::MAX;

macro_rules! sound_kinds {
    ($($(#[$doc:meta])* $variant:ident = $number:literal, $name:literal, takes $takes:literal, every $every:literal, times $times:expr;)*) => {
        /// What sounds. The number of each is its byte in the match's options and is never given to another.
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
        pub enum SoundKind {
            /// A bell that is struck by hand, an alarm.
            #[default]
            Bell,
            $($(#[$doc])* $variant,)*
        }

        impl SoundKind {
            /// Each of them.
            pub const ALL: &'static [SoundKind] = &[SoundKind::Bell, $(SoundKind::$variant),*];

            pub const fn number(self) -> u8 {
                match self {
                    SoundKind::Bell => 1,
                    $(SoundKind::$variant => $number,)*
                }
            }

            /// Its name, which its recordings bear too. A mission's author names each so but the bell.
            pub const fn name(self) -> &'static str {
                match self {
                    SoundKind::Bell => "bell",
                    $(SoundKind::$variant => $name,)*
                }
            }

            /// How many recordings of it the pack mission-camp-sounds has; none for the bell and the cut cable, whose
            /// takes are fixed stroke by stroke.
            pub const fn takes(self) -> u8 {
                match self {
                    SoundKind::Bell => 0,
                    $(SoundKind::$variant => $takes,)*
                }
            }

            /// Whether it goes on until the server ends it.
            pub const fn goes_on(self) -> bool {
                self.strokes().1 == LOOPED
            }

            /// The time from one stroke to the next, ms, and how many there are.
            pub const fn strokes(self) -> (u32, u32) {
                match self {
                    SoundKind::Bell => (750, 8),
                    $(SoundKind::$variant => ($every, $times),)*
                }
            }
        }
    };
}

// The pack's script cuts each take to these times (scripts/mission-camp-sounds/make_pack.py): one that goes on is as
// long as the time from a stroke to the next and its crossfade, one that sounds once no longer than it.
sound_kinds! {
    /// A cable that is cut through: a blade on thin metal, and the current's last crackle.
    CableCut = 2, "cable_cut", takes 0, every 300, times 2;
    /// The hiss of a radio set that is on.
    RadioHiss = 3, "radio_hiss", takes 3, every 3600, times LOOPED;
    /// The squelch with which a call of a radio begins or ends.
    RadioCall = 4, "radio_call", takes 5, every 1200, times 1;
    /// A fire that crackles in a barrel.
    FireCrackle = 5, "fire_crackle", takes 3, every 5500, times LOOPED;
    NightWind = 6, "night_wind", takes 2, every 12500, times LOOPED;
    Crickets = 7, "crickets", takes 3, every 10500, times LOOPED;
    /// A dog that barks far off.
    FarDog = 8, "far_dog", takes 4, every 9500, times 1;
    Cough = 9, "cough", takes 5, every 1900, times 1;
    /// A pot or a cup of metal.
    Pot = 10, "pot", takes 4, every 800, times 1;
    /// The bolt of a rifle.
    Bolt = 11, "bolt", takes 3, every 700, times 1;
    /// Paper that is unfolded.
    Paper = 12, "paper", takes 3, every 1600, times 1;
    Cloth = 13, "cloth", takes 4, every 700, times 1;
    /// A bag that is opened or shut.
    Bag = 14, "bag", takes 3, every 3000, times 1;
    /// The latch of a case.
    CaseLatch = 15, "case_latch", takes 2, every 1100, times 1;
    /// A blind dog's growl behind a shut door.
    DogGrowl = 16, "dog_growl", takes 2, every 2400, times 1;
}

impl SoundKind {
    pub(crate) fn of(number: u8) -> Option<SoundKind> {
        SoundKind::ALL.iter().copied().find(|kind| kind.number() == number)
    }

    /// The sound that a mission's author names so. A bell has no name: it rings where a site's alarm hangs.
    pub fn named(name: &str) -> Option<SoundKind> {
        SoundKind::ALL.iter().copied().find(|kind| *kind != SoundKind::Bell && kind.name() == name)
    }

    /// Whether a man makes it himself: then it may be heard from him and not only from a point of the map.
    pub const fn is_of_a_man(self) -> bool {
        matches!(
            self,
            SoundKind::Cough | SoundKind::Pot | SoundKind::Bolt | SoundKind::Paper | SoundKind::Cloth | SoundKind::Bag
        )
    }

    /// Which of its takes is heard: one that `seed` picks, but never `last`, which was heard before. None for a
    /// kind without takes of its own.
    pub fn take(self, seed: u32, last: Option<u8>) -> Option<u8> {
        let takes = u32::from(self.takes());
        let picked = seed.checked_rem(takes)?;
        let picked = if last.is_some_and(|last| u32::from(last) == picked) { (picked + 1) % takes } else { picked };
        u8::try_from(picked).ok()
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

/// How long a sound that goes on takes to fall silent once the server has ended it, ms.
pub const SOUND_FADE_MS: u32 = 300;

/// The quiet of a take whose sound was ended `ago` ms ago, as a game's voice takes it: 0 is as loud as it plays,
/// [`u16::MAX`] silent. It falls evenly; None once it is silent and can be let go.
pub fn faded(ago: u32) -> Option<u16> {
    (ago < SOUND_FADE_MS).then(|| (ago * u32::from(u16::MAX) / SOUND_FADE_MS) as u16)
}

/// Each sound of a mission.
pub fn sounds() -> impl Iterator<Item = SoundRow> {
    (0..SOUNDS).filter_map(SoundRow::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_is_told_by_a_byte_of_its_own_and_an_author_names_all_but_the_bell() {
        for &kind in SoundKind::ALL {
            assert_eq!(SoundKind::of(kind.number()), Some(kind));
            assert_eq!(SoundKind::named(kind.name()), (kind != SoundKind::Bell).then_some(kind));
        }
        assert_eq!(SoundKind::of(0), None);
        assert_eq!(SoundKind::named("cable"), None);
    }

    #[test]
    fn an_ended_sound_is_silent_in_a_third_of_a_second_at_any_frame_rate() {
        for frame in [20, 25] {
            let quiets: Vec<u16> = (0..).map(|number| faded(number * frame)).map_while(|quiet| quiet).collect();
            assert_eq!(quiets.len() as u32, SOUND_FADE_MS.div_ceil(frame), "{frame} ms");
            assert!(quiets[0] == 0 && quiets.windows(2).all(|pair| pair[0] < pair[1]), "{quiets:?}");
        }
        assert_eq!((faded(SOUND_FADE_MS - 1).is_some(), faded(SOUND_FADE_MS)), (true, None));
    }

    #[test]
    fn a_take_is_never_heard_twice_in_a_row() {
        for &kind in SoundKind::ALL.iter().filter(|kind| kind.takes() > 1) {
            let mut last = None;
            for seed in [0, 0, 0, 1, 7, 7, 14, u32::MAX, u32::MAX] {
                let take = kind.take(seed, last).expect("it has takes");
                assert!(take < kind.takes() && last != Some(take), "{kind:?} {seed}");
                last = Some(take);
            }
        }
        assert_eq!(SoundKind::Bell.take(3, None), None);
    }

    #[test]
    fn a_mans_own_sound_has_takes_and_sounds_once() {
        for &kind in SoundKind::ALL.iter().filter(|kind| kind.is_of_a_man()) {
            assert!(kind.takes() > 0 && kind.strokes().1 == 1 && kind.number() < 16, "{kind:?}");
        }
    }
}
