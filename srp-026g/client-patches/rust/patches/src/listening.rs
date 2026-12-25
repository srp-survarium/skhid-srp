//! Patch 540: what the listener hears of a scene's sounds, by `crates/sound` in place of sound_scene::notify_listener2
//! (0x5C280) and all behind it (docs/PLAN-RUST-ENGINE.md, part 7a). Every tick of the sound thread: how loud each sound is
//! where the listener is, which ones have a voice, and what of each comes out of which speaker. With it what patches 59
//! (Rattle's quiet steps and shots), 96 (a voice goes to the louder sound), 269 (a sound out of another room plays its left
//! channel) and 423 (a recording's pitch) do there.

#![forbid(unsafe_code)]

use core::marker::PhantomData;

use alloc::vec::Vec;
use sound::loudness;
use sound::speakers;
use sound::voices::{self, Stage, Voice};
use sound::way;

use crate::vostok::listening::{HeardScene, Sound};

/// The scene's sounds and the world's voices.
struct Voices<'t>(PhantomData<Sound<'t>>);

impl<'t> Stage for Voices<'t> {
    type Sound = Sound<'t>;

    fn gain(&self, sound: Sound<'t>) -> f32 {
        sound.gain()
    }

    fn own_loudness(&self, sound: Sound<'t>) -> f32 {
        let at = sound.heard_for().and_then(|since| sound.playing().at(since, sound.length()));
        loudness::own(at.map(|at| sound.rms(at)))
    }

    fn voice(&self, sound: Sound<'t>) -> Voice {
        match sound.voice() {
            None => Voice::None,
            Some(_) if sound.can_be_displaced() => Voice::Lent,
            Some(_) => Voice::Kept,
        }
    }

    fn give(&mut self, sound: Sound<'t>) -> bool {
        sound.take_voice()
    }

    fn take(&mut self, sound: Sound<'t>) {
        sound.leave_voice();
    }
}

/// A scene's tick, once its sounds have gone on by `_elapsed` ms.
pub fn on_hear(scene: &mut HeardScene<'_>, _elapsed: u32) {
    let listener = scene.listener();
    // How a sound gets to the listener is this one function (docs/PLAN-RUST-ENGINE.md, 7a).
    let sounds: Vec<_> = scene.sounds().into_iter().map(|sound| (sound, way::straight(sound.source(), &listener))).collect();
    let heard: Vec<_> = sounds.iter().filter(|(sound, _)| sound.heard_for().is_some()).copied().collect();
    for (sound, arrival) in &heard {
        sound.set_gain(sound.falloff().after(arrival.distance) * sound.left_by_rattle());
    }
    let in_order: Vec<_> = heard.iter().map(|&(sound, _)| sound).collect();
    voices::share(&mut Voices(PhantomData), &in_order);
    for (sound, arrival) in &sounds {
        if let Some(voice) = sound.voice() {
            let volume = (sound.volume() * sound.gain()).clamp(0.0, 1.0);
            voice.play(speakers::mix(sound.channels(), sound.placed(), arrival), volume);
        }
    }
}
