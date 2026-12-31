//! The sounds of the last few seconds ([`Sounds`]), the shots of silenced guns beside them ([`QuietShot`]), and how far a listener has come
//! in them ([`Heard`]).
//!
//! A sound is stamped with the moment it was made, and a player's comes to the server with the input that made it: his ping later, after
//! sounds made since. So nobody asks for the sounds made after some moment, where one that came late would be lost: a listener takes those
//! that came since he last listened, each of them once.

use std::ops::Deref;

use mapdata::Vec3;

use super::super::geom::view_dir;
use super::{Blast, Place, Sound};

/// How long a man's shot counts as one of a moment ago, ms: its flash, and what it does to the leaves that hide him.
pub(crate) const SHOT_MS: u32 = 1_000;

/// What happened in the last few seconds, in the order it came to the server.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Recent<T> {
    kept: Vec<T>,
    /// How many came before the first of `kept`.
    gone: usize,
}

pub(crate) type Sounds = Recent<Sound>;
pub(crate) type Blasts = Recent<Blast>;

/// A thing that is kept for a while after its moment.
pub(crate) trait Timed {
    fn time(&self) -> u32;
}

impl Timed for Sound {
    fn time(&self) -> u32 {
        self.time
    }
}

impl Timed for Blast {
    fn time(&self) -> u32 {
        self.time
    }
}

/// A shot of a gun with a silencer, as the shooter looked when he fired it: whoever does not hear the gun can hear the bullet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct QuietShot {
    pub(crate) by: Place,
    pub(crate) time: u32,
    pub(crate) eye: Vec3,
    /// Of his view, as [`super::PlaceView`] has them.
    pub(crate) yaw: f32,
    pub(crate) pitch: f32,
}

impl QuietShot {
    /// Where the bullet comes nearest to `point`, if nothing stops it.
    pub(crate) fn nearest_to(&self, point: Vec3) -> Vec3 {
        let way = view_dir(self.yaw, self.pitch);
        self.eye + way * (point - self.eye).dot(way).max(0.0)
    }
}

impl Timed for QuietShot {
    fn time(&self) -> u32 {
        self.time
    }
}

/// How many of the match's sounds a listener has taken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Heard(usize);

impl<T> Default for Recent<T> {
    fn default() -> Self {
        Self { kept: Vec::new(), gone: 0 }
    }
}

impl<T> Recent<T> {
    pub(crate) fn push(&mut self, new: T) {
        self.kept.push(new);
    }

    pub(super) fn extend(&mut self, new: impl IntoIterator<Item = T>) {
        self.kept.extend(new);
    }

    /// For a test that makes the sounds anew: those before are gone, as if their time had passed.
    #[cfg(test)]
    pub(crate) fn clear(&mut self) {
        self.gone += self.kept.len();
        self.kept.clear();
    }
}

impl<T: Timed> Recent<T> {
    /// Lets go of the oldest, those of before `time`.
    pub(super) fn forget(&mut self, time: u32) {
        let old = self.kept.iter().take_while(|kept| kept.time() < time).count();
        self.kept.drain(..old);
        self.gone += old;
    }
}

impl<T> Deref for Recent<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.kept
    }
}

impl<T> From<Vec<T>> for Recent<T> {
    fn from(kept: Vec<T>) -> Self {
        Self { kept, gone: 0 }
    }
}

impl Heard {
    /// Those of `sounds` not taken yet, now taken.
    pub(crate) fn take<'a, T>(&mut self, sounds: &'a Recent<T>) -> &'a [T] {
        let new = &sounds.kept[self.kept_before(sounds)..];
        *self = Self(sounds.gone + sounds.kept.len());
        new
    }

    /// The first of `sounds` not taken yet, now taken.
    pub(crate) fn next<T: Copy>(&mut self, sounds: &Recent<T>) -> Option<T> {
        let next = self.kept_before(sounds);
        let sound = sounds.kept.get(next).copied()?;
        *self = Self(sounds.gone + next + 1);
        Some(sound)
    }

    /// How many of the kept `sounds` he has taken.
    fn kept_before<T>(self, sounds: &Recent<T>) -> usize {
        self.0.saturating_sub(sounds.gone).min(sounds.kept.len())
    }
}

#[cfg(test)]
mod tests {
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
