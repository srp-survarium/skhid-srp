//! Which sounds play when there are more of them than voices.

use crate::loudness::FAINT;

/// What a sound has of the world's voices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
    None,
    /// One that another sound may take.
    Lent,
    /// One that it keeps, however quiet it gets.
    Kept,
}

/// The sounds of a scene and the world's voices, as the host has them.
pub trait Stage {
    type Sound: Copy;

    /// How loud it can be where the listener is, 0 to 1.
    fn gain(&self, sound: Self::Sound) -> f32;
    /// How loud its recording is in itself at the moment.
    fn own_loudness(&self, sound: Self::Sound) -> f32;
    fn voice(&self, sound: Self::Sound) -> Voice;
    /// Gives a voice to a sound that has none; false when there is none left.
    fn give(&mut self, sound: Self::Sound) -> bool;
    fn take(&mut self, sound: Self::Sound);
}

/// A sound takes another's voice when it is louder than this many times it: two alike never take it back and forth.
const MARGIN: f32 = 2.0;

/// Gives a voice to each sound of `heard` that is loud enough, and takes it from those that are not any more.
pub fn share<S: Stage>(stage: &mut S, heard: &[S::Sound]) {
    for &sound in heard {
        let loud = stage.gain(sound) > FAINT;
        match stage.voice(sound) {
            Voice::None if loud => {
                if !stage.give(sound) {
                    displace(stage, heard, sound);
                }
            }
            Voice::Lent if !loud => stage.take(sound),
            Voice::None | Voice::Lent | Voice::Kept => {}
        }
    }
}

/// The voice of the quietest sound for `sound`, when that is much louder (patch 96).
fn displace<S: Stage>(stage: &mut S, heard: &[S::Sound], sound: S::Sound) {
    let loudness = |sound| stage.gain(sound) * stage.own_loudness(sound);
    let quietest = heard
        .iter()
        .filter(|&&other| stage.voice(other) == Voice::Lent)
        .map(|&other| (loudness(other), other))
        .min_by(|(one, _), (other, _)| one.total_cmp(other));
    if let Some((held, victim)) = quietest
        && held * MARGIN < loudness(sound)
    {
        stage.take(victim);
        stage.give(sound);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Few {
        /// gain, own loudness, voice
        sounds: Vec<(f32, f32, Voice)>,
        free: usize,
    }

    impl Stage for Few {
        type Sound = usize;

        fn gain(&self, sound: usize) -> f32 {
            self.sounds[sound].0
        }

        fn own_loudness(&self, sound: usize) -> f32 {
            self.sounds[sound].1
        }

        fn voice(&self, sound: usize) -> Voice {
            self.sounds[sound].2
        }

        fn give(&mut self, sound: usize) -> bool {
            let Some(left) = self.free.checked_sub(1) else { return false };
            self.free = left;
            self.sounds[sound].2 = Voice::Lent;
            true
        }

        fn take(&mut self, sound: usize) {
            self.free += 1;
            self.sounds[sound].2 = Voice::None;
        }
    }

    fn shared(free: usize, sounds: &[(f32, f32, Voice)]) -> Vec<bool> {
        let mut stage = Few { sounds: sounds.to_vec(), free };
        share(&mut stage, &(0..sounds.len()).collect::<Vec<_>>());
        stage.sounds.iter().map(|sound| sound.2 != Voice::None).collect()
    }

    #[test]
    fn a_faint_sound_has_no_voice_but_one_that_is_its_own() {
        use Voice::{Kept, Lent, None};
        assert_eq!(shared(2, &[(0.01, 1.0, Lent), (0.01, 1.0, Kept), (0.01, 1.0, None), (0.02, 1.0, None)]), [false, true, false, true]);
    }

    #[test]
    fn the_quietest_gives_way_to_what_is_twice_as_loud() {
        use Voice::{Kept, Lent, None};
        assert_eq!(shared(0, &[(0.5, 0.4, Lent), (0.9, 0.1, Lent), (0.1, 0.1, Kept), (0.5, 0.5, None)]), [true, false, true, true]);
        assert_eq!(shared(0, &[(0.5, 0.4, Lent), (0.5, 0.8, None)]), [true, false]);
        assert_eq!(shared(0, &[(0.5, 0.4, Lent), (0.5, 0.81, None)]), [false, true]);
    }
}
