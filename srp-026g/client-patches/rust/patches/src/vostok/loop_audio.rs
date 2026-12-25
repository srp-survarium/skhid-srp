//! Patch 423 native boundary: pitch-modulated mono loop audio (Flamethrower pilot
//! & jet stream, Tikhar overpressure hiss, Railgun capacitor hum, Clockwork Gatling
//! spin loop, and active fire-pool crackle) with 5-point teardown cleanup.
//!
//! - Sound thread (`sound.tick_pitch`, `sound.detach_voice`): reads the quantized
//!   pitch byte at `sound_instance_proxy + 0x8F` (0 = 1.0f, 1..=255 -> 0.85..=1.15f)
//!   and drives `IXAudio2SourceVoice::SetFrequencyRatio`, unconditionally resetting
//!   to `1.0f` on `detach_voice` before returning voices to the shared pool.
//! - Game thread (`game_world.after_move`): manages 1P HUD (`emit_hud_sound`) and
//!   3P spatialized (`emit_point_sound` + `set_position`) voices across all 20
//!   roster places and up to 4 closest active fire pools.

use core::ffi::CStr;
use core::ptr::null;

use super::context::Context;
use super::hook::Thread;
use super::input::ActionMask;
use super::mechanism::{self, MechanismKind};
use super::resources::{self, Arrived, QueryCallback, QueryResults, QueryTag, Serial};
use super::roster::Roster;
use super::sound::{Emitter, Voice};
use super::world::{GameWorld, Player, floats, read};
use super::Lock;
use crate::raw;

const LOOPED: u32 = 1;
const ONCE: u32 = 0;
const PLACES: usize = 20;
const MAX_POOL_VOICES: usize = 4;

/// Single-sound paths queried once on first match frame (under `sounds/single/`).
pub const LOOP_SOUNDS: [&CStr; 9] = [
    c"weapons/metro/flamethrower_pilot_loop",
    c"weapons/metro/flamethrower_jet_start_0",
    c"weapons/metro/flamethrower_jet_loop",
    c"weapons/metro/flamethrower_jet_end_0",
    c"weapons/metro/tikhar_hiss_loop",
    c"weapons/metro/railgun_hum_loop",
    c"weapons/metro/gatling_step_0",
    c"weapons/metro/fire_pool_loop",
    c"weapons/metro/flamethrower_dry",
];

const SND_PILOT: usize = 0;
const SND_JET_START: usize = 1;
const SND_JET_LOOP: usize = 2;
const SND_JET_END: usize = 3;
const SND_HISS: usize = 4;
const SND_HUM: usize = 5;
const SND_GATLING: usize = 6;
const SND_FIRE_POOL: usize = 7;
const SND_FLAME_DRY: usize = 8;

enum AssetSlot {
    Unasked,
    Asked,
    Ready(Emitter),
    Missing,
}

static ASSETS: Lock<[AssetSlot; LOOP_SOUNDS.len()]> =
    Lock::new([const { AssetSlot::Unasked }; LOOP_SOUNDS.len()]);

fn serial_of(k: usize) -> Serial {
    (0..k).fold(Serial::FIRST, |s, _| s.next())
}

/// Encodes a pitch ratio in `[0.85, 1.15]` into proxy `+0x8F` (`1..=255`; `0` = default 1.0).
pub fn encode_pitch(ratio: f32) -> u8 {
    let clamped = ratio.clamp(0.85, 1.15);
    let norm = (clamped - 0.85) / 0.30;
    let q = (norm * 254.0 + 0.5) as u32;
    (q.min(254) as u8).saturating_add(1)
}

/// Decodes proxy `+0x8F` byte into an XAudio2 frequency ratio (`1.0` for `0`).
pub fn decode_pitch(byte: u8) -> f32 {
    if byte == 0 {
        1.0
    } else {
        0.85 + 0.30 * (f32::from(byte - 1) / 254.0)
    }
}

/// Sound-thread hook (`sound.tick_pitch`, `0x05C34A`): applies quantized mono pitch.
pub fn on_sound_tick_pitch(ctx: &Context<'_>) {
    // SAFETY: `sound.tick_pitch` EDI is live `new_sound_propagator` with active `sound_voice`.
    unsafe {
        let Some(prop) = raw::site::sound_tick_pitch::propagator(ctx) else { return };
        let Some(proxy) = prop.proxy() else { return };
        let byte = read(proxy.pitch_byte());
        if byte == 0 {
            return;
        }
        let Some(voice) = prop.voice_ptr() else { return };
        let Some(bridge) = voice.bridge() else { return };
        let Some(src) = bridge.source_voice() else { return };
        let ratio = decode_pitch(byte);
        raw::engine_source_voice_set_frequency_ratio(Some(src), ratio, 0);
    }
}

/// Sound-thread hook (`sound.detach_voice`, `0x05CB92`): resets pitch to `1.0f` before pool return.
pub fn on_sound_detach_voice(ctx: &Context<'_>) {
    // SAFETY: `sound.detach_voice` EDI is live `voice_bridge` with `IXAudio2SourceVoice` at +10h.
    unsafe {
        let Some(bridge) = raw::site::sound_detach_voice::bridge(ctx) else { return };
        let Some(src) = bridge.source_voice() else { return };
        raw::engine_source_voice_set_frequency_ratio(Some(src), 1.0, 0);
    }
}

/// Emits a spatialized mono loop/oneshot voice positioned at the weapon muzzle/origin
/// (even in 1P: mono `pan_3d: true` pitch-safe loops must use `emit_point_sound` +
/// `engine_proxy_set_position`, because `emit_hud_sound` leaves 3D loops at `(0, 0, 0)`!).
unsafe fn emit_voice(
    world: raw::GameWorld,
    emitter: &Emitter,
    _hud: bool,
    looped: bool,
    pos: [f32; 3],
    pitch: u8,
) -> Option<Voice> {
    unsafe {
        let mut scene = Some(world.sound_scene()?);
        let user = world.game()?.sound_world()?.logic_user()?;
        let mut out = None;
        raw::engine_emit_point_sound(Some(emitter.handle()), &mut scene, &mut out, Some(user));
        let proxy = out?;
        *proxy.pitch_byte() = pitch;
        raw::engine_proxy_set_position(Some(proxy), pos.as_ptr());
        raw::engine_play_voice(Some(proxy), if looped { LOOPED } else { ONCE }, null(), null());
        Some(Voice::from_raw(proxy))
    }
}

impl super::world::GameWorld<'_> {
    /// `emitter`'s loop, heard from `at` until the voice is let go. None while the world has no sound.
    pub fn loop_sound_at(&self, emitter: &Emitter, at: super::geometry::WorldPoint) -> Option<Voice> {
        // SAFETY: the live game world, on the game's thread; an emitter kept by the caller.
        unsafe { emit_voice(self.this, emitter, false, true, at.coordinates(), 0) }
    }
}

unsafe fn update_voice(voice: &Voice, _hud: bool, pos: [f32; 3], pitch: u8) {
    unsafe {
        let proxy = voice.proxy();
        *proxy.pitch_byte() = pitch;
        raw::engine_proxy_set_position(Some(proxy), pos.as_ptr());
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveKind {
    None,
    Jet,
    Hiss,
    Hum,
    Gatling,
}

struct PlaceAudio {
    weapon: u32,
    hud: bool,
    pilot: Option<Voice>,
    main_kind: ActiveKind,
    main: Option<Voice>,
    oneshot: Option<Voice>,
    was_jet: bool,
    was_dry: bool,
}

impl PlaceAudio {
    const EMPTY: Self = Self {
        weapon: 0,
        hud: false,
        pilot: None,
        main_kind: ActiveKind::None,
        main: None,
        oneshot: None,
        was_jet: false,
        was_dry: false,
    };

    fn clear(&mut self) {
        self.weapon = 0;
        self.pilot = None;
        self.main = None;
        self.oneshot = None;
        self.main_kind = ActiveKind::None;
        self.was_jet = false;
        self.was_dry = false;
    }
}

struct PoolAudio {
    voice: Option<Voice>,
    pos: [f32; 3],
}

impl PoolAudio {
    const EMPTY: Self = Self { voice: None, pos: [0.0; 3] };
}

struct Manager {
    places: [PlaceAudio; PLACES],
    pools: [PoolAudio; MAX_POOL_VOICES],
}

impl Manager {
    const NEW: Self = Self {
        places: [const { PlaceAudio::EMPTY }; PLACES],
        pools: [const { PoolAudio::EMPTY }; MAX_POOL_VOICES],
    };

    fn clear_weapon(&mut self, weapon_addr: u32) {
        for slot in &mut self.places {
            if slot.weapon == weapon_addr {
                slot.clear();
            }
        }
    }

    fn clear_all(&mut self) {
        for slot in &mut self.places {
            slot.clear();
        }
        for p in &mut self.pools {
            p.voice = None;
        }
    }
}

static MANAGER: Lock<Manager> = Lock::new(Manager::NEW);

/// Requests all loop sound assets once and handles arrivals.
pub fn ensure_assets(thread: &Thread, callback: QueryCallback) {
    let ask = ASSETS.with(thread, |slots| match slots[0] {
        AssetSlot::Unasked => {
            for s in slots.iter_mut() {
                *s = AssetSlot::Asked;
            }
            true
        }
        _ => false,
    });
    if ask {
        for (k, path) in LOOP_SOUNDS.iter().enumerate() {
            resources::query_track(thread, path, serial_of(k), callback);
        }
    }
}

pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let Arrived::Track(serial, emitter) = results.arrived(tag) else { return };
    let Some(k) = (0..LOOP_SOUNDS.len()).find(|&k| serial_of(k) == serial) else { return };
    ASSETS.with(results.thread(), |slots| {
        slots[k] = emitter.map_or(AssetSlot::Missing, AssetSlot::Ready);
    });
}

/// Per-frame game-thread update (`game_world.after_move`).
pub fn on_after_move(ctx: &Context<'_>, callback: QueryCallback) {
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return };
    let raw_world = world.this;
    // SAFETY: live game world on game thread.
    let Some(pvp) = (unsafe { raw_world.pvp_match() }) else { return };
    ensure_assets(thread, callback);
    let local_place = world.network_client().and_then(|c| c.local_player()).map(|p| p.place());
    let core = Some(unsafe { pvp.core() });
    let mut seen = [false; PLACES];

    ASSETS.with(thread, |assets| {
        let emitter_at = |idx: usize| match &assets[idx] {
            AssetSlot::Ready(e) => Some(e),
            _ => None,
        };
        MANAGER.with(thread, |mgr| {
            for player in Roster::of(thread, core).iter() {
                let p = player.get();
                // SAFETY: active roster player on game thread.
                let (place, alive, held) = unsafe { (read(p.place()) as usize, read(p.alive()) != 0, p.held_item()) };
                if place >= PLACES || !alive {
                    continue;
                }
                let Some(held) = held else { continue };
                let is_weapon = unsafe {
                    let vt = read(held.vtable());
                    vt == raw::image::WEAPON_VTABLE || vt == raw::image::WEAPON_CORE_VTABLE
                };
                if !is_weapon {
                    continue;
                }
                let w = unsafe { held.weapon() };
                let Some(snap) = mechanism::snapshot(thread, w.address()) else { continue };
                seen[place] = true;
                let hud = local_place == Some(place as u8);
                let pos = if hud {
                    // For 1P local player, anchor mono pitch-safe voices close to the camera eye
                    // (+0.25 m forward) so they stay centered and loud without muzzle-tip rolloff.
                    let shooter = Player { this: p, thread };
                    let (eye, fwd) = shooter.carry_eye();
                    if eye.iter().all(|v| v.is_finite()) && fwd.iter().all(|v| v.is_finite()) {
                        [eye[0] + fwd[0] * 0.25, eye[1] + fwd[1] * 0.25, eye[2] + fwd[2] * 0.25]
                    } else {
                        let f: [f32; 3] = unsafe { floats(p.feet()) };
                        [f[0], f[1] + 1.5, f[2]]
                    }
                } else {
                    unsafe {
                        let m: [f32; 16] = floats(w.muzzle());
                        let p_muzzle = [m[12], m[13], m[14]];
                        if p_muzzle[0].is_finite()
                            && (p_muzzle[0] != 0.0 || p_muzzle[1] != 0.0 || p_muzzle[2] != 0.0)
                        {
                            p_muzzle
                        } else {
                            let f: [f32; 3] = floats(p.feet());
                            [f[0], f[1] + 1.3, f[2]]
                        }
                    }
                };
                let actions = unsafe { ActionMask::from_bits(read(p.actions())) };
                let fire_held = actions.intersection(ActionMask::FIRE) != ActionMask::NONE;
                let w_loaded = unsafe { read(w.loaded()) };
                let w_state_id = unsafe { w.state().map_or(0, |s| read(s.id())) };
                const STATE_RELOAD: u32 = 4;

                let slot = &mut mgr.places[place];
                if slot.weapon != w.address() || slot.hud != hud {
                    slot.clear();
                    slot.weapon = w.address();
                    slot.hud = hud;
                }

                // 1. Flamethrower pilot flame loop (muted during tank swap / reload)
                if snap.spec.is_flamethrower && w_state_id != STATE_RELOAD {
                    if slot.pilot.is_none()
                        && let Some(em) = emitter_at(SND_PILOT)
                    {
                        slot.pilot = unsafe { emit_voice(raw_world, em, hud, true, pos, 0) };
                    } else if let Some(ref v) = slot.pilot {
                        unsafe { update_voice(v, hud, pos, 0) };
                    }
                } else {
                    slot.pilot = None;
                }

                // 2. Primary mechanism loop voice + pitch modulation
                let (want_kind, snd_idx, pitch) = match snap.spec.kind {
                    MechanismKind::Pneumatic if snap.spec.is_flamethrower => {
                        let jet_on = fire_held
                            && snap.state.pressure >= 8
                            && w_loaded > 0
                            && w_state_id != STATE_RELOAD;
                        let ratio = 0.90 + 0.22 * (f32::from(snap.state.pressure) / 255.0);
                        if jet_on {
                            (ActiveKind::Jet, SND_JET_LOOP, encode_pitch(ratio))
                        } else {
                            (ActiveKind::None, SND_JET_LOOP, 0)
                        }
                    }
                    MechanismKind::Pneumatic => {
                        if snap.state.pressure > 204 {
                            let ratio = 1.0 + 0.14 * (f32::from(snap.state.pressure - 204) / 51.0);
                            (ActiveKind::Hiss, SND_HISS, encode_pitch(ratio))
                        } else {
                            (ActiveKind::None, SND_HISS, 0)
                        }
                    }
                    MechanismKind::Capacitor => {
                        if snap.state.pressure != 204 {
                            let ratio = 0.85 + 0.30 * (f32::from(snap.state.pressure) / 255.0);
                            (ActiveKind::Hum, SND_HUM, encode_pitch(ratio))
                        } else {
                            (ActiveKind::None, SND_HUM, 0)
                        }
                    }
                    MechanismKind::Clockwork => {
                        if snap.state.spin > 12 {
                            let ratio = 0.85 + 0.30 * (f32::from(snap.state.spin) / 255.0);
                            (ActiveKind::Gatling, SND_GATLING, encode_pitch(ratio))
                        } else {
                            (ActiveKind::None, SND_GATLING, 0)
                        }
                    }
                };

                // Edge one-shots for Flamethrower jet ignition / cut-off / no-pressure dry hiss
                // (retain Voice in slot so `Voice::drop` does not free proxy before XAudio2 plays).
                let is_jet = want_kind == ActiveKind::Jet;
                let is_flame_dry = snap.spec.is_flamethrower
                    && fire_held
                    && snap.state.pressure < 8
                    && w_loaded > 0
                    && w_state_id != STATE_RELOAD;
                if is_jet && !slot.was_jet {
                    if let Some(em) = emitter_at(SND_JET_START) {
                        slot.oneshot = unsafe { emit_voice(raw_world, em, hud, false, pos, pitch) };
                    }
                } else if !is_jet
                    && slot.was_jet
                    && snap.spec.is_flamethrower
                    && let Some(em) = emitter_at(SND_JET_END)
                {
                    slot.oneshot = unsafe { emit_voice(raw_world, em, hud, false, pos, 0) };
                } else if is_flame_dry
                    && !slot.was_dry
                    && let Some(em) = emitter_at(SND_FLAME_DRY)
                {
                    slot.oneshot = unsafe { emit_voice(raw_world, em, hud, false, pos, 0) };
                }
                if let Some(ref v) = slot.oneshot {
                    unsafe { update_voice(v, hud, pos, 0) };
                }
                slot.was_jet = is_jet;
                slot.was_dry = is_flame_dry;

                if want_kind != slot.main_kind {
                    slot.main = None;
                    slot.main_kind = want_kind;
                }
                if want_kind != ActiveKind::None {
                    if slot.main.is_none()
                        && let Some(em) = emitter_at(snd_idx)
                    {
                        slot.main = unsafe { emit_voice(raw_world, em, hud, true, pos, pitch) };
                    } else if let Some(ref v) = slot.main {
                        unsafe { update_voice(v, hud, pos, pitch) };
                    }
                }
            }

            // Clear any place no longer holding an active mechanism weapon.
            for (idx, slot) in mgr.places.iter_mut().enumerate() {
                if !seen[idx] && (slot.weapon != 0 || slot.pilot.is_some() || slot.main.is_some()) {
                    slot.clear();
                }
            }

            // 3. Up to 4 active fire-pool crackle loops from Flamethrower's FLM1 pools.
            let pool_positions = super::flamethrower::nearest_pool_positions(thread, raw_world);
            for (i, slot) in mgr.pools.iter_mut().enumerate() {
                if let Some(pos) = pool_positions[i] {
                    slot.pos = pos;
                    if slot.voice.is_none()
                        && let Some(em) = emitter_at(SND_FIRE_POOL)
                    {
                        slot.voice = unsafe { emit_voice(raw_world, em, false, true, pos, 0) };
                    } else if let Some(ref v) = slot.voice {
                        unsafe { update_voice(v, false, pos, 0) };
                    }
                } else {
                    slot.voice = None;
                }
            }
        });
    });
}

// --- 5-point teardown hooks ---

pub fn on_weapon_deactivate(ctx: &Context<'_>) {
    let Some(w) = (unsafe { raw::site::sights_deactivate::weapon(ctx) }) else { return };
    MANAGER.with(ctx.thread(), |m| m.clear_weapon(w.address()));
}

pub fn on_weapon_hide(ctx: &Context<'_>) {
    let Some(w) = (unsafe { raw::site::carry_weapon_hide::weapon(ctx) }) else { return };
    MANAGER.with(ctx.thread(), |m| m.clear_weapon(w.address()));
}

pub fn on_holder_death(ctx: &Context<'_>) {
    let Some(item) = (unsafe { raw::site::weapon_holder_death::item(ctx) }) else { return };
    let weapon_addr = item.address().wrapping_sub(0x10);
    MANAGER.with(ctx.thread(), |m| m.clear_weapon(weapon_addr));
}

pub fn on_weapon_release(ctx: &Context<'_>) {
    // SAFETY: `attachments.release` frame holds weapon resource whose weapon is being released.
    let Some(weapon_addr) = (unsafe {
        raw::site::attachments_release::frame(ctx)
            .and_then(|f| f.resource())
            .map(|r| r.weapon().address())
    }) else {
        return;
    };
    if weapon_addr != 0 {
        MANAGER.with(ctx.thread(), |m| m.clear_weapon(weapon_addr));
    }
}

pub fn on_match_unload(ctx: &Context<'_>) {
    MANAGER.with(ctx.thread(), Manager::clear_all);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitch_encoding_is_monotonic_and_bounded() {
        assert_eq!(decode_pitch(0), 1.0);
        let lo = encode_pitch(0.5);
        let mid = encode_pitch(1.0);
        let hi = encode_pitch(1.5);
        assert_eq!(lo, 1);
        assert_eq!(hi, 255);
        assert!((decode_pitch(lo) - 0.85).abs() < 1e-4);
        assert!((decode_pitch(mid) - 1.0).abs() < 2e-3);
        assert!((decode_pitch(hi) - 1.15).abs() < 1e-4);
    }
}
