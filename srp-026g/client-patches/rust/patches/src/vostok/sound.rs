//! The sound world as the music (patch 88) plays in it (docs/notes/music.md):
//! a sound scene of its own (the bus), kept among the world's active scenes
//! by the sound thread and given its volume there, and looping hud sounds
//! in it.
//!
//! - [`SoundUser`]: the game's sound world and its logic world user, as
//!   long as the game (read at `game.tick`);
//! - [`BusScene`]: the music's scene, made once and never let go (the
//!   sound thread ticks every active scene while the world lives);
//! - [`Emitter`], [`Voice`]: a loaded single sound and a playing hud sound,
//!   each holding a reference of its own and letting it go when dropped;
//! - [`SoundTick`]: the sound thread's tick (`sound_world.tick`), where the
//!   bus is kept active and its volume set;
//! - [`GeneralPass`]: the tick's general pass (`sound_world.general`), where
//!   every active scene gets its factor: the Game slider's (patch 144) for
//!   every scene but the bus;
//! - [`TrackPath`]: a track's resource path, read once from the mode's
//!   `ui.loading_music` (`level_loading.ui`) or made from a patch's name.

use core::ffi::CStr;
use core::marker::PhantomData;
use core::ptr::null;
use core::sync::atomic::{AtomicU32, Ordering};

use super::config::ConfigValue;
use super::context::Context;
use super::hook::Thread;
use crate::raw;

/// A hud sound's playback mode (play 0x5ABA0's first argument).
const LOOPED: u32 = 1;
/// Once (the game's own hud sounds, 0x23F6F0).
const ONCE: u32 = 0;
/// A scene's fade state: fading in (process_fade 0x5C061).
const FADING_IN: u32 = 1;
/// A propagator's state: it plays (its first tick's work done), or it has not ticked yet.
const PLAYING: u32 = 0;
const NEW: u32 = 3;
/// The bytes of a track path, its zero too (a game path is shorter).
const PATH_ROOM: usize = 64;

/// The game's sound world and its logic world user (every game sound's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundUser {
    world: raw::SoundWorld,
    user: raw::WorldUser,
}

// SAFETY: the sound world and its world users are the engine's, made
// before the game and alive after it; a SoundUser is only kept in a patch's
// lock and used on the game's thread (the world user is the logic thread's).
unsafe impl Send for SoundUser {}

impl SoundUser {
    /// The game's, at `game.tick` (EBX the game).
    pub fn at_game_tick(ctx: &Context<'_>) -> Option<SoundUser> {
        // SAFETY: the site's EBX is the game, alive and ticking on this
        // thread; its sound world (+5350h) and the world's logic user
        // (+0B0h, get_logic_world_user 0x9F7E0) are the engine's.
        unsafe {
            let world = raw::site::game_tick::game(ctx)?.sound_world()?;
            Some(SoundUser { world, user: world.logic_user()? })
        }
    }

    /// The game's, at `game_world.listener` (ESI the game world).
    pub fn at_game_world_listener(ctx: &Context<'_>) -> Option<SoundUser> {
        // SAFETY: the site's ESI is the game world, ticking on this thread;
        // its game (+9Ch), the game's sound world and its logic user are the
        // engine's, as at game.tick.
        unsafe {
            let world = raw::site::game_world_listener::world(ctx)?.game()?.sound_world()?;
            Some(SoundUser { world, user: world.logic_user()? })
        }
    }

    /// `emitter` as a hud sound in `bus` that is yet to be started: its voice,
    /// None when the scene's proxies are all taken. It starts at the bus's volume.
    pub fn looped(&self, _: &Thread, bus: BusScene, emitter: &Emitter) -> Option<Voice> {
        let mut scene = Some(bus.0);
        let mut out = None;
        // SAFETY: the game's own path for a hud sound (damage_sound_effect
        // 0x23F6A0, object_sound::insert 0x294A7B): emit_hud_sound fills
        // `out` with a new proxy holding one reference (ours, the Voice's),
        // or 0. On the game's thread, the logic user's.
        unsafe {
            raw::engine_emit_hud_sound(Some(emitter.0), &mut scene, Some(self.user), &mut out);
            out.map(Voice)
        }
    }

    /// [`SoundUser::looped`], started.
    pub fn play_looped(&self, thread: &Thread, bus: BusScene, emitter: &Emitter) -> Option<Voice> {
        let voice = self.looped(thread, bus, emitter)?;
        voice.play_looped(thread);
        Some(voice)
    }
}

/// A voice that is to begin in its sound's middle: what the sound thread is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceStart {
    proxy: u32,
    ms: u32,
}

impl Voice {
    /// Starts it, looping.
    pub fn play_looped(&self, _: &Thread) {
        // SAFETY: the live proxy of our reference, on the game's thread;
        // play's mode 1 loops, with no producer and no receiver to ignore.
        unsafe { raw::engine_play_voice(Some(self.0), LOOPED, null(), null()) }
    }

    /// Its first pass from `ms` in ([`SoundTick::begin_in_the_middle`]).
    pub fn start_at(&self, ms: u32) -> VoiceStart {
        VoiceStart { proxy: self.0.address(), ms }
    }
}

impl super::world::GameWorld<'_> {
    /// `emitter` played once at `at`, a point sound of the world's scene
    /// (game_world::play_sound 0x25B940, what a bullet's hit sound comes to):
    /// heard as far as its spl_preset carries.
    pub fn play_sound_at(&self, emitter: &Emitter, at: super::geometry::WorldPoint) {
        let slot = emitter.0.address();
        // SAFETY: the live game world, on the game's thread (its own sounds
        // play there); play_sound takes a reference of the emitter for the
        // call, the proxy it makes its own; the point is three f32.
        unsafe { raw::engine_world_play_sound(Some(self.this), &slot, at.coordinates().as_ptr()) }
    }

    /// `emitter` played once from `at`, a point sound of the world's scene that can be moved while it plays
    /// ([`Voice::move_to`]): its voice, which stops when let go. None when no proxy is free or the world has no
    /// scene.
    pub fn play_moving_sound(&self, _: &Thread, emitter: &Emitter, at: super::geometry::WorldPoint) -> Option<Voice> {
        // SAFETY: the live game world's scene and its game's sound world's logic user, on the game's thread;
        // emit fills `out` with a proxy of one reference (the Voice's); the point is three f32.
        unsafe {
            let mut scene = Some(self.this.sound_scene()?);
            let user = self.this.game()?.sound_world()?.logic_user()?;
            let mut out = None;
            raw::engine_emit_point_sound(Some(emitter.0), &mut scene, &mut out, Some(user));
            let proxy = out?;
            raw::engine_proxy_set_position(Some(proxy), at.coordinates().as_ptr());
            raw::engine_play_voice(Some(proxy), ONCE, null(), null());
            Some(Voice(proxy))
        }
    }
}

/// `emitter` played once as a hud sound in the game world's scene (its
/// +94h), as the game's own hud sounds (damage_sound_effect 0x23F676..
/// 0x23F6F8: emit_hud_sound, then the proxy's play in mode 0): its voice,
/// which stops when let go; None when no proxy is free or the world has no
/// scene.
pub(in crate::vostok) fn play_once(world: raw::GameWorld, _: &Thread, emitter: &Emitter) -> Option<Voice> {
    // SAFETY: the live game world's scene and its game's sound world's
    // logic user, on the game's thread; emit fills `out` with a proxy of
    // one reference (the Voice's).
    unsafe {
        let mut scene = Some(world.sound_scene()?);
        let user = world.game()?.sound_world()?.logic_user()?;
        let mut out = None;
        raw::engine_emit_hud_sound(Some(emitter.0), &mut scene, Some(user), &mut out);
        let proxy = out?;
        raw::engine_play_voice(Some(proxy), ONCE, null(), null());
        Some(Voice(proxy))
    }
}

/// The music's sound scene. The game never makes it current: the sound
/// thread keeps it active ([`SoundTick::keep`]). It is never let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BusScene(raw::SoundScene);

// SAFETY: the scene holds a reference of ours that is never let go, so it
// lives as long as the sound world; the game's thread emits into it and the
// sound thread ticks it, as the game's own scenes are used.
unsafe impl Send for BusScene {}

/// The bus's listener: at the origin, looking down +z, up +y. A hud sound is
/// heard the same wherever the listener is; the engine only needs one.
const ORIGIN: [f32; 3] = [0.0, 0.0, 0.0];
const FRONT: [f32; 3] = [0.0, 0.0, 1.0];
const TOP: [f32; 3] = [0.0, 1.0, 0.0];

impl BusScene {
    /// # Safety
    /// `scene` holds a reference that is now the bus's, forever.
    pub(super) unsafe fn of(scene: raw::SoundScene) -> BusScene {
        BusScene(scene)
    }

    /// Gives the bus a listener. A scene's sounds get voices only once its
    /// listener is set: its tick calls notify_listener2 (0x5C280, the only
    /// path to create_sound_voice) only then (0x57C9C). The game sets its
    /// own scenes' every frame; the bus's never moves, so once is enough.
    pub fn listen(&self, _: &Thread) {
        // SAFETY: the game's own call (game_world 0x1F7653, the lobby
        // 0x21D689), from the game's thread: it stores the three vectors as
        // atomic halves the sound thread reads, and sets +2FAh. The bus is
        // alive (its reference is never let go).
        unsafe { raw::engine_set_listener(Some(self.0), ORIGIN.as_ptr(), FRONT.as_ptr(), TOP.as_ptr()) }
    }
}

/// A loaded single sound, one reference of its own.
pub struct Emitter(raw::SoundEmitter);

// SAFETY: its count is atomic (the game's own takers lock xadd it); it is
// kept in a patch's lock and played and let go on the game's thread.
unsafe impl Send for Emitter {}

impl Emitter {
    /// # Safety
    /// `emitter` holds a reference that is now this Emitter's.
    pub(super) unsafe fn owning(emitter: raw::SoundEmitter) -> Emitter {
        Emitter(emitter)
    }

    /// Its handle, for a play call of another vostok module (the reference stays this Emitter's).
    pub(super) fn handle(&self) -> raw::SoundEmitter {
        self.0
    }
}

/// A further reference of the same sound: to be played with no lock held.
impl Clone for Emitter {
    fn clone(&self) -> Emitter {
        // SAFETY: our reference keeps the emitter alive; its count is atomic (lock xadd), as the game's own takers
        // raise it, and the new reference is the new Emitter's.
        unsafe {
            AtomicU32::from_ptr(self.0.references()).fetch_add(1, Ordering::AcqRel);
            Emitter(self.0)
        }
    }
}

impl Drop for Emitter {
    fn drop(&mut self) {
        let mut slot = Some(self.0);
        // SAFETY: our reference, let go once, by the game's own release of
        // an unmanaged resource (0x11540: count +0D0h, deleted at 0).
        unsafe { raw::engine_release_emitter(&mut slot) }
    }
}

/// A playing hud sound (a sound_instance_proxy), one reference of its own.
/// Letting it go stops it: the proxy's free_object (0x5B390) queues its
/// destruction to the sound thread, which stops its voice, as when the game
/// lets go of a looping scene sound (object_sound::remove 0x294A90).
pub struct Voice(raw::SoundInstanceProxy);

impl Voice {
    /// # Safety
    /// `proxy` holds one caller-owned reference.
    pub(in crate::vostok) unsafe fn from_raw(proxy: raw::SoundInstanceProxy) -> Self {
        Self(proxy)
    }

    pub(in crate::vostok) fn proxy(&self) -> raw::SoundInstanceProxy {
        self.0
    }

    /// Opaque address of the underlying `sound_instance_proxy` for cross-thread matching.
    pub fn proxy_address(&self) -> u32 {
        self.0.address()
    }

    /// How much of it is not heard from the sound thread's next tick on: 0 is as loud as it plays, `u16::MAX` silent.
    /// The gain is the one that exe patch rattle gives to single sounds (docs/notes/rattle.md).
    pub fn quiet(&self, quiet: u16) {
        // SAFETY: our proxy, on the game's thread; an aligned u16 that the sound thread only reads.
        unsafe { self.0.quiet().write(quiet) }
    }

    /// Where a point sound is heard from from now on ([`super::world::GameWorld::play_moving_sound`]).
    pub fn move_to(&self, at: super::geometry::WorldPoint) {
        // SAFETY: our proxy, on the game's thread (the Voice is kept there); the point is three f32.
        unsafe { raw::engine_proxy_set_position(Some(self.0), at.coordinates().as_ptr()) }
    }
}

// SAFETY: its count is not atomic (single_threading_policy): a Voice is
// kept in a patch's lock that only the game's thread takes, made and let go
// there, as the game's own proxies are.
unsafe impl Send for Voice {}

impl Drop for Voice {
    fn drop(&mut self) {
        // SAFETY: our reference, let go once on the game's thread, as
        // intrusive_ptr<sound_instance_proxy>::dec (0x56800) does: the count
        // (+28h, not atomic) down by one, the proxy's free_object at 0.
        unsafe {
            let references = self.0.references();
            *references -= 1;
            if *references == 0 {
                raw::engine_free_voice(Some(self.0));
            }
        }
    }
}

/// A scene's volume, 0 to 1 (its fade's; the engine multiplies it by the
/// general volume).
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Volume(f32);

impl Volume {
    pub const SILENT: Volume = Volume(0.0);
    pub const FULL: Volume = Volume(1.0);

    /// `value` within 0..=1 (a NaN is silent).
    pub fn new(value: f32) -> Volume {
        Volume(if value >= 1.0 { 1.0 } else if value > 0.0 { value } else { 0.0 })
    }

    pub fn get(self) -> f32 {
        self.0
    }
}

/// A voice about to start (`sound_voice.start_cursor`): how far into its sound, and the sound's rate.
#[derive(Clone, Copy)]
pub struct VoiceCursor {
    pub ms: u32,
    pub rate: u32,
}

impl VoiceCursor {
    pub fn at(ctx: &Context<'_>) -> Option<VoiceCursor> {
        // SAFETY: the site's ECX is the propagator whose voice starts and EDI its encoded sound, both alive
        // on the sound thread.
        unsafe {
            let propagator = raw::site::sound_voice_start_cursor::propagator(ctx)?;
            let sound = raw::site::sound_voice_start_cursor::sound(ctx)?;
            let ms = (*propagator.elapsed()).wrapping_sub(*propagator.reach());
            Some(VoiceCursor { ms, rate: *sound.rate() })
        }
    }
}

/// The sound thread's tick, after its orders and before its active scenes
/// tick (`sound_world.tick`).
pub struct SoundTick<'t> {
    world: raw::SoundWorld,
    elapsed: u32,
    thread: PhantomData<&'t Thread>,
}

impl<'t> SoundTick<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<SoundTick<'t>> {
        // SAFETY: the site's EDI is the ticking sound world, EBX the ms
        // since its last tick, on the sound thread.
        unsafe {
            let world = raw::site::sound_world_tick::world(ctx)?;
            Some(SoundTick { world, elapsed: raw::site::sound_world_tick::elapsed(ctx), thread: PhantomData })
        }
    }

    /// The ms since the world's last tick.
    pub fn elapsed(&self) -> u32 {
        self.elapsed
    }

    /// Sets the voice of `start` to where it is to begin, if the engine has taken its play order and not yet
    /// ticked it: whether it was found. The engine's own start reads that place (sound_voice 0x63200: the
    /// propagator's elapsed) and seeks there; the pass ends at the sound's end and the loop goes on from its
    /// beginning. Whole seconds: the engine starts on its grid of them.
    pub fn begin_in_the_middle(&self, bus: BusScene, start: VoiceStart) -> bool {
        // SAFETY: on the sound thread, after its orders and before its scenes' ticks: the scene's list of
        // proxies and their propagators are this thread's. Only a proxy that is in the list is read.
        unsafe {
            let mut next = bus.0.first_proxy();
            while let Some(proxy) = next {
                if proxy.address() == start.proxy {
                    let Some(propagator) = proxy.first_propagator() else { return false };
                    let length = *propagator.length();
                    if *propagator.state() == NEW && length > 0 {
                        *propagator.elapsed() = start.ms % length / 1000 * 1000;
                        *propagator.state() = PLAYING;
                    }
                    return true;
                }
                next = proxy.next_proxy();
            }
            false
        }
    }

    /// Keeps `bus` among the active scenes at `volume`. The engine gives
    /// the scene's submix `volume x general` in this tick: the scene is left
    /// fading in, so its process_fade (0x5C060, in the scene's tick right
    /// after this) writes it, with an endless fade-in that adds nothing.
    pub fn keep(&self, bus: BusScene, volume: Volume) {
        let scene = bus.0;
        // SAFETY: on the sound thread, between its orders and its scenes'
        // ticks, the scene list is not being walked; the bus is alive (its
        // reference is never let go). add_scene_to_active (0x59FB0) appends
        // it and sets its general factor and submix volume; the caller sets
        // the active flag, as set_active_sound_scene_impl (0x5A062). The
        // game never makes the bus current, so nothing else fades it.
        unsafe {
            if *scene.active() == 0 {
                raw::engine_add_active_scene(Some(self.world), Some(scene));
                *scene.active() = 1;
            }
            *scene.volume() = volume.get();
            *scene.fade_in_time() = u32::MAX;
            *scene.fade_state() = FADING_IN;
        }
    }
}

/// The sound thread's tick at its general pass, after the active scenes
/// ticked (`sound_world.general`): where each active scene gets its factor
/// of General (+2E8h), which the engine's process_fade, and this pass on a
/// change, multiply its volume by for its submix. [`GeneralPass::mix`] is
/// the pass in the engine's place: the factor's one writer once a scene is
/// active (add_scene_to_active gives it General's alone, which the pass
/// corrects in the same tick).
pub struct GeneralPass<'t> {
    world: raw::SoundWorld,
    /// s_general_volume's value truncated, as the engine compares it (AL).
    general: u8,
    thread: PhantomData<&'t Thread>,
}

impl<'t> GeneralPass<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<GeneralPass<'t>> {
        // SAFETY: the site's EDI is the ticking sound world, EAX General
        // truncated (cvttss2si), on the sound thread.
        unsafe {
            let world = raw::site::sound_world_general::world(ctx)?;
            let general = raw::site::sound_world_general::general(ctx) as u8;
            Some(GeneralPass { world, general, thread: PhantomData })
        }
    }

    /// Reads `.high.rms` playback amplitude (`new_sound_propagator.level`) for any active proxy
    /// address listed in `proxies`, returning the matched level per place (`0.0` if absent/finished).
    pub fn sample_proxies(&self, proxies: &[u32; crate::vostok::PLACES as usize]) -> [f32; crate::vostok::PLACES as usize] {
        let mut levels = [0.0f32; crate::vostok::PLACES as usize];
        if proxies.iter().all(|&p| p == 0) {
            return levels;
        }
        // SAFETY: on the sound thread, right after the active scenes' ticks; walking active scenes
        // and their proxies/propagators is single-threaded to the sound thread.
        unsafe {
            let mut next_scene = self.world.first_active();
            while let Some(scene) = next_scene {
                let mut next_proxy = scene.first_proxy();
                while let Some(proxy) = next_proxy {
                    let addr = proxy.address();
                    for (slot, &wanted) in levels.iter_mut().zip(proxies) {
                        if wanted != 0 && wanted == addr {
                            if let Some(propagator) = proxy.first_propagator()
                                && *propagator.state() == PLAYING
                            {
                                *slot = *propagator.level();
                            }
                        }
                    }
                    next_proxy = proxy.next_proxy();
                }
                next_scene = scene.next_active();
            }
        }
        levels
    }

    /// Gives every active scene General x 0.01 (the engine's own factor,
    /// 0x59B11) times its share: the music's bus all of it, every other
    /// scene (the game's: its shots, steps, effects and interface sounds)
    /// `game`. A scene whose factor changes gets its submix's volume at
    /// once, its fade's volume times the factor, as the engine's pass does.
    pub fn mix(self, music: Option<BusScene>, game: Volume) {
        let general = f32::from(self.general) * 0.01;
        // SAFETY: on the sound thread, after the scenes' ticks: the active
        // list is the engine's, walked and written only on this thread (its
        // orders come before), each scene alive while in it. The submix (an
        // XAudio2 voice, patch 100's proxy) is set as the engine's pass sets
        // it (SetVolume, operation set 0: at once), on the same thread.
        unsafe {
            *self.world.general() = self.general;
            let mut next = self.world.first_active();
            while let Some(scene) = next {
                let share = if music.is_some_and(|bus| bus.0 == scene) { Volume::FULL } else { game };
                let factor = general * share.get();
                if (*scene.general()).to_bits() != factor.to_bits() {
                    *scene.general() = factor;
                    if let Some(submix) = scene.submix() {
                        raw::engine_voice_set_volume(Some(submix), *scene.volume() * factor, 0);
                    }
                }
                next = scene.next_active();
            }
        }
    }
}

/// A track's resource path (`music/level_01_loading`): lower-case letters,
/// digits, `_` and `/`, at most 63 bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackPath {
    bytes: [u8; PATH_ROOM],
    len: u8,
}

impl TrackPath {
    /// `text` as a track path, None when it is not one.
    pub fn new(text: &CStr) -> Option<TrackPath> {
        let text = text.to_bytes();
        let fine = |b: &u8| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_' || *b == b'/';
        if text.is_empty() || text.len() >= PATH_ROOM || !text.iter().all(fine) {
            return None;
        }
        let mut bytes = [0; PATH_ROOM];
        bytes[..text.len()].copy_from_slice(text);
        Some(TrackPath { bytes, len: text.len() as u8 })
    }

    pub fn as_c_str(&self) -> &CStr {
        // the bytes are the text's (no zero inside, new) and a zero after
        CStr::from_bytes_with_nul(&self.bytes[..=usize::from(self.len)]).unwrap_or(c"")
    }
}

/// A mode's theme, read at `level_loading.ui` (switch_to_level_loading with
/// the mode's `ui` table): its `loading_music`, as retail's mode files have it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadingMusic {
    /// The mode names one.
    Track(TrackPath),
    /// The mode has no `loading_music` (or one that is not a track path).
    None,
}

impl LoadingMusic {
    pub fn at_level_loading(ctx: &Context<'_>) -> LoadingMusic {
        // SAFETY: the site's ESI is the mode's ui table, a node of its
        // config, which the map's descriptor holds loaded for the call.
        let table = unsafe {
            match raw::site::level_loading_ui::ui(ctx).map(|node| ConfigValue::read(node)) {
                Some(Ok(value)) => value.table(),
                _ => return LoadingMusic::None,
            }
        };
        let text = table.ok().and_then(|t| t.get(c"loading_music").ok().flatten()).and_then(|v| v.text().ok());
        text.and_then(TrackPath::new).map_or(LoadingMusic::None, LoadingMusic::Track)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_paths_are_parsed_once() {
        let path = TrackPath::new(c"music/level_01_loading").expect("a track path");
        assert_eq!(path.as_c_str(), c"music/level_01_loading");
        assert_eq!(TrackPath::new(c""), None);
        assert_eq!(TrackPath::new(c"Music/x"), None);
        assert_eq!(TrackPath::new(c"music/a b"), None);
        let long = [b'a'; 64];
        let long = CStr::from_bytes_until_nul(&[&long[..], &[0]].concat()).map(TrackPath::new).ok().flatten();
        assert_eq!(long, None);
    }

    #[test]
    fn volumes_stay_within_their_range() {
        assert_eq!(Volume::new(2.0), Volume::FULL);
        assert_eq!(Volume::new(-1.0), Volume::SILENT);
        assert_eq!(Volume::new(f32::NAN), Volume::SILENT);
        assert_eq!(Volume::new(0.25).get(), 0.25);
    }
}
