//! The sounds of the last few seconds ([`Sounds`]) and how far a listener has come in them ([`Heard`]).
//!
//! A sound is stamped with the moment it was made, and a player's comes to the server with the input that made it: his ping later, after
//! sounds made since. So nobody asks for the sounds made after some moment, where one that came late would be lost: a listener takes those
//! that came since he last listened, each of them once.

use std::ops::Deref;

use super::Sound;

/// The sounds of the last few seconds, in the order they came to the server.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Sounds {
    kept: Vec<Sound>,
    /// How many came before the first of `kept`.
    gone: usize,
}

/// How many of the match's sounds a listener has taken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Heard(usize);

impl Sounds {
    pub(crate) fn push(&mut self, sound: Sound) {
        self.kept.push(sound);
    }

    /// Lets go of the oldest, those made before `time`.
    pub(super) fn forget(&mut self, time: u32) {
        let old = self.kept.iter().take_while(|sound| sound.time < time).count();
        self.kept.drain(..old);
        self.gone += old;
    }
}

impl Deref for Sounds {
    type Target = [Sound];

    fn deref(&self) -> &[Sound] {
        &self.kept
    }
}

impl From<Vec<Sound>> for Sounds {
    fn from(kept: Vec<Sound>) -> Self {
        Self { kept, gone: 0 }
    }
}

impl Heard {
    /// Those of `sounds` not taken yet, now taken.
    pub(crate) fn take<'a>(&mut self, sounds: &'a Sounds) -> &'a [Sound] {
        let new = &sounds.kept[self.kept_before(sounds)..];
        *self = Self(sounds.gone + sounds.kept.len());
        new
    }

    /// The first of `sounds` not taken yet, now taken.
    pub(crate) fn next(&mut self, sounds: &Sounds) -> Option<Sound> {
        let next = self.kept_before(sounds);
        let sound = sounds.kept.get(next).copied()?;
        *self = Self(sounds.gone + next + 1);
        Some(sound)
    }

    /// How many of the kept `sounds` he has taken.
    fn kept_before(self, sounds: &Sounds) -> usize {
        self.0.saturating_sub(sounds.gone).min(sounds.kept.len())
    }
}

#[cfg(test)]
mod tests {
    use mapdata::Vec3;

    use super::super::SoundKind;
    use super::*;

    /// Each sound is taken once, one stamped before others taken already too, and the sounds let go of move nobody's place.
    #[test]
    fn a_listener_takes_each_sound_once() {
        let sound = |time| Sound { from: 0, kind: SoundKind::Jump, at: Vec3::ZERO, time, reach_m: None };
        let times = |new: &[Sound]| new.iter().map(|sound| sound.time).collect::<Vec<_>>();
        let mut sounds = Sounds::from(vec![sound(100), sound(200), sound(150)]);
        let (mut all, mut each) = (Heard::default(), Heard::default());
        assert_eq!(times(all.take(&sounds)), [100, 200, 150]);
        assert_eq!(times(all.take(&sounds)), [0; 0]);
        assert_eq!(each.next(&sounds), Some(sound(100)));
        sounds.forget(150);
        assert_eq!(times(&sounds), [200, 150], "the oldest that came, up to the first that is not old");
        sounds.push(sound(50));
        assert_eq!(times(all.take(&sounds)), [50]);
        assert_eq!([(); 4].map(|()| each.next(&sounds)), [Some(sound(200)), Some(sound(150)), Some(sound(50)), None]);
        assert_eq!(times(Heard::default().take(&sounds)), [200, 150, 50], "one who begins to listen now");
    }
}
