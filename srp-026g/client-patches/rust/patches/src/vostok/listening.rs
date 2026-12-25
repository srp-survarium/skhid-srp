//! A scene's sounds as patch 540 (listening) hears them: where each one is, what it plays and its voice. All of it goes on on
//! the sound thread, which alone makes, changes and frees them (`docs/notes/sound-engine.md`).

use core::iter::successors;
use core::marker::PhantomData;

use alloc::vec::Vec;
use engine_math::Vec3;
use engine_math::curve::Key;
use sound::listener::Listener;
use sound::loudness::{Falloff, Playing};
use sound::speakers::{Channels, Mix};
use sound::way::Source;

use super::curves::keys;
use super::hook::{Handle, Thread};
use super::loop_audio::decode_pitch;
use super::shapes::handles;
use super::world::{floats, read, write_floats};
use crate::raw;

/// A proxy's sound_type for what is in the listener's head and for what sounds one way; anything else is a point.
const HUD: u32 = 3;
const CONE: u32 = 1;
/// A voice is told of a change from here on.
const TOLD_FROM: f32 = 1.0e-5;
/// XAUDIO2_FILTER_PARAMETERS::Type: the lows pass.
const LOWS_PASS: u32 = 0;

handles! {
    /// A sound scene, for its listener (a sound_scene).
    HeardScene(SoundScene);
}

/// What `get` writes.
fn vector(get: impl FnOnce(*mut f32)) -> Vec3 {
    let mut out = [0.0_f32; 3];
    get(out.as_mut_ptr());
    Vec3::from_array(out)
}

/// Who hears `scene`.
///
/// # Safety
/// The scene is alive and has been given its listener.
pub(super) unsafe fn listener(scene: raw::SoundScene) -> Listener {
    // SAFETY: the caller's; each reads one atomic half3 of the scene by a cmpxchg8b that leaves it as it is, on any thread, and
    // writes three floats.
    let (at, front, top) = unsafe {
        (
            vector(|out| _ = raw::engine_listener_position(Some(scene), out)),
            vector(|out| _ = raw::engine_listener_front(Some(scene), out)),
            vector(|out| _ = raw::engine_listener_top(Some(scene), out)),
        )
    };
    Listener::new(at, front, top)
}

impl HeardScene<'_> {
    pub fn listener(&self) -> Listener {
        // SAFETY: the scene that ticks, which only hears when it has a listener (0x57CA5).
        unsafe { listener(self.raw()) }
    }

    /// All that plays in it, or waits to, in its order.
    pub fn sounds(&self) -> Vec<Sound<'_>> {
        // SAFETY: the scene's proxies and their propagators, which nobody else changes while its tick runs.
        let proxies = unsafe { successors(self.raw().first_proxy(), |proxy| proxy.next()) };
        proxies
            .flat_map(|proxy| {
                let source = source(proxy);
                // SAFETY: as above.
                let own = unsafe { successors(proxy.first_propagator(), |propagator| propagator.next()) };
                own.map(move |this| Sound { this, proxy, source, _tick: PhantomData })
            })
            .collect()
    }
}

/// Where a proxy of the scene is heard from.
fn source(proxy: raw::SoundInstanceProxy) -> Source {
    // SAFETY: a proxy that plays; its position and its direction are atomic half3s, which the game's thread may be writing.
    unsafe {
        let at = || vector(|out| _ = raw::engine_proxy_position(Some(proxy), out));
        match read(proxy.sound_type()) {
            HUD => Source::Head,
            CONE => {
                Source::Cone { at: at(), along: vector(|out| _ = raw::engine_proxy_direction(Some(proxy), out)) }
            }
            _ => Source::Point { at: at() },
        }
    }
}

/// One recording that plays in the scene, or waits to (a new_sound_propagator), while the scene ticks.
#[derive(Clone, Copy)]
pub struct Sound<'t> {
    this: raw::NewSoundPropagator,
    proxy: raw::SoundInstanceProxy,
    source: Source,
    _tick: PhantomData<&'t ()>,
}

// SAFETY, for all of it: a propagator of the scene, its proxy, its emitter (the sound, which its proxy keeps) and its voice are
// there until the sound thread frees them, and that thread is in the scene's tick.
impl<'t> Sound<'t> {
    pub fn source(&self) -> Source {
        self.source
    }

    /// How long the listener has been hearing it, ms; none before it has come to them.
    pub fn heard_for(&self) -> Option<u32> {
        // SAFETY: see above.
        unsafe { read(self.this.elapsed()).checked_sub(read(self.this.reach())) }
    }

    fn emitter(&self) -> raw::SoundPropagatorEmitter {
        // SAFETY: see above.
        unsafe { self.this.emitter() }.expect("listening: a propagator's emitter")
    }

    fn options(&self) -> raw::SoundOptions {
        // SAFETY: see above; slot +8 returns the address of the sound's options.
        unsafe { raw::engine_sound_options(Some(self.emitter())) }.expect("listening: a sound's options")
    }

    /// The recording's.
    fn encoded(&self) -> raw::EncodedSound {
        // SAFETY: see above; slot +4 returns the address of the pointer to the recording, whatever the quality.
        unsafe { raw::engine_encoded_sound(Some(self.emitter()), 0).and_then(|slot| slot.sound()) }
            .expect("listening: a sound's recording")
    }

    pub fn falloff(&self) -> Falloff<impl DoubleEndedIterator<Item = Key> + Clone + use<>> {
        let options = self.options();
        // SAFETY: see above; a sound with a line has its lines.
        unsafe {
            if read(options.by_line()) == 0 {
                Falloff::Open
            } else {
                Falloff::Drawn(keys(options.lines().expect("listening: a sound's lines").gain()))
            }
        }
    }

    /// What Rattle leaves of it (patch 59).
    pub fn left_by_rattle(&self) -> f32 {
        // SAFETY: see above.
        f32::from(u16::MAX - unsafe { read(self.proxy.quiet()) }) / f32::from(u16::MAX)
    }

    /// Unless it keeps the one it has.
    pub fn set_gain(&self, gain: f32) {
        // SAFETY: see above.
        unsafe {
            if read(self.this.gain_stays()) == 0 {
                self.this.gain().write_volatile(gain);
            }
        }
    }

    /// Its gain: that of the first of those it goes after.
    pub fn gain(&self) -> f32 {
        // SAFETY: see above; the masters are the scene's too.
        unsafe {
            let first = successors(self.this.master(), |master| master.master()).last();
            read(first.unwrap_or(self.this).gain())
        }
    }

    pub fn playing(&self) -> Playing {
        // SAFETY: see above.
        if unsafe { read(self.this.looped()) } == 0 { Playing::Once } else { Playing::Looped }
    }

    /// The recording's, ms.
    pub fn length(&self) -> u32 {
        // SAFETY: see above.
        unsafe { read(self.this.length()) }
    }

    /// How loud its recording is `at` ms from its start, within its length.
    pub fn rms(&self, at: u32) -> f32 {
        // SAFETY: see above; it reads the recording's own array.
        unsafe { raw::engine_rms_by_time(Some(self.encoded()), at, 0) }
    }

    pub fn can_be_displaced(&self) -> bool {
        // SAFETY: see above.
        unsafe { read(self.options().can_be_displaced()) != 0 }
    }

    pub fn channels(&self) -> Channels {
        // SAFETY: see above; the proxy's byte is patch 269's, written before the proxy had a propagator.
        unsafe {
            match (read(self.encoded().channels()), read(self.proxy.force_mono())) {
                (1, _) => Channels::One,
                (_, 0) => Channels::Two,
                _ => Channels::LeftOfTwo,
            }
        }
    }

    pub fn placed(&self) -> bool {
        // SAFETY: see above.
        unsafe { read(self.options().pan_3d()) != 0 }
    }

    /// Its own volume, by its options.
    pub fn volume(&self) -> f32 {
        // SAFETY: see above.
        unsafe { read(self.options().volume()) }
    }

    pub fn voice(&self) -> Option<Voice<'t>> {
        // SAFETY: see above.
        let (this, pitch) = unsafe { (self.this.voice()?, read(self.proxy.pitch_byte())) };
        Some(Voice { this, ratio: (pitch != 0).then(|| decode_pitch(pitch)), _tick: PhantomData })
    }

    /// Asks the world for a voice; false when it has none left.
    pub fn take_voice(&self) -> bool {
        // SAFETY: see above; the world is the proxy's, and the voice comes from its pool.
        unsafe {
            let world = self.proxy.user().and_then(|user| user.world());
            let emitter = self.emitter().address() as usize as *const core::ffi::c_void;
            let voice = raw::engine_create_sound_voice(world, self.proxy.scene(), Some(self.this), emitter);
            self.this.set_voice(voice);
            if let Some(voice) = voice {
                voice.waits().write_volatile(1);
            }
            voice.is_some()
        }
    }

    /// Its voice stops and goes back to the world.
    pub fn leave_voice(&self) {
        // SAFETY: see above; it has one.
        unsafe { raw::engine_detach_voice(Some(self.this)) }
    }
}

/// A sound's voice (a sound_voice): an XAudio2 source voice, and what it was last told (its voice_bridge).
pub struct Voice<'t> {
    this: raw::SoundVoice,
    /// How much faster than recorded, where patch 423 gave its proxy a pitch.
    ratio: Option<f32>,
    _tick: PhantomData<&'t ()>,
}

impl Voice<'_> {
    /// Plays its recording like that; one that has not begun begins.
    pub fn play(&self, mix: Mix, volume: f32) {
        // SAFETY: as a `Sound`'s; the source voice is the bridge's until the bridge goes.
        unsafe {
            let bridge = self.this.bridge().expect("listening: a voice's bridge");
            let source = bridge.source_voice().expect("listening: a bridge's source voice");
            if let Some(ratio) = self.ratio {
                raw::engine_source_voice_set_frequency_ratio(Some(source), ratio, 0);
            }
            let open = match mix {
                Mix::One { open, .. } if read(bridge.filtered()) != 0 => Some(open),
                Mix::One { .. } | Mix::Two { .. } => None,
            };
            if read(self.this.waits()) != 0 {
                if let Some(open) = open {
                    bridge.filter().write_volatile(LOWS_PASS);
                    bridge.open().write_volatile(open);
                }
                write_floats(bridge.matrix(), matrix(mix));
                bridge.volume().write_volatile(volume);
                self.this.waits().write_volatile(0);
                raw::engine_start_voice(Some(self.this));
                return;
            }
            let together = read(raw::image::operation_set().number());
            if let Some(open) = open
                && (told(read(bridge.open()), open) || read(bridge.filter()) != LOWS_PASS)
            {
                bridge.filter().write_volatile(LOWS_PASS);
                bridge.open().write_volatile(open);
                raw::engine_source_voice_set_filter(Some(source), bridge.filter().cast_const().cast(), 0);
            }
            let (was, matrix) = (floats::<4>(bridge.matrix()), matrix(mix));
            if was.into_iter().zip(matrix).any(|(was, is)| told(was, is)) {
                write_floats(bridge.matrix(), matrix);
                let (channels, sides) = (u32::from(read(bridge.channels())), u32::from(read(bridge.sides())));
                raw::engine_source_voice_set_matrix(Some(source), bridge.submix(), channels, sides, bridge.matrix(), together);
            }
            if told(read(bridge.volume()), volume) {
                bridge.volume().write_volatile(volume);
                raw::engine_source_voice_set_volume(Some(source), volume, together);
            }
        }
    }
}

/// Whether a voice is told of a value that was another.
fn told(was: f32, is: f32) -> bool {
    (was - is).abs() >= TOLD_FROM
}

/// As XAudio2 has it: what of each channel goes left, then right.
fn matrix(mix: Mix) -> [f32; 4] {
    match mix {
        Mix::One { to, .. } => [to.left, to.right, 0.0, 0.0],
        Mix::Two { left, right } => [left.left, right.left, left.right, right.right],
    }
}
