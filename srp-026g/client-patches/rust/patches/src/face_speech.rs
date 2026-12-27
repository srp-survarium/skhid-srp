//! Real-time audio-driven jaw lip-sync and brow stress for moving faces (exe patch 620).
//!
//! Zero data races across the game, sound, and draw threads:
//! - The game thread (`mission_voices.rs`) publishes each speaking place's active
//!   `sound_instance_proxy` address into [`SPEAKING_PROXY`].
//! - The sound thread (`vostok::sound::GeneralPass::sample_proxies`) reads the engine's
//!   already-decoded `.high.rms` envelope (`new_sound_propagator.level`, `+0x44`) and writes
//!   the smoothed amplitude into [`SPEECH_LEVEL`].
//! - The draw thread (`face_motion.rs`) maps [`SPEECH_LEVEL`] to jaw opening and brow stress.
#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicU32, Ordering};

use crate::vostok::{PLACES, Thread};

const PLACES_COUNT: usize = PLACES as usize;

/// Active `sound_instance_proxy` address per place (0 = silent).
static SPEAKING_PROXY: [AtomicU32; PLACES_COUNT] = [const { AtomicU32::new(0) }; PLACES_COUNT];

/// Current live `.high.rms` amplitude per place, stored as `f32::to_bits()`.
static SPEECH_LEVEL: [AtomicU32; PLACES_COUNT] = [const { AtomicU32::new(0) }; PLACES_COUNT];

/// Slower smoothed envelope for brow stress, stored as `f32::to_bits()`.
static BROW_LEVEL: [AtomicU32; PLACES_COUNT] = [const { AtomicU32::new(0) }; PLACES_COUNT];

/// Noise floor below which the jaw stays shut.
const FLOOR: f32 = 0.03;
/// Envelope level producing full jaw opening.
const PEAK: f32 = 0.42;
/// Maximum jaw opening in degrees (clamped so teeth/chin never over-extend).
const MAX_JAW_DEG: f32 = 11.5;
/// Maximum brow lift from vocal stress (0..1 scale).
const MAX_BROW: f32 = 0.55;

/// What the mouth and brows do.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Said {
    /// Jaw opening in radians.
    pub jaw: f32,
    /// Brow lift: positive up, 1.0 full way.
    pub brow: f32,
}

/// Game thread: updates the active voice proxy addresses for every place (`0` clears).
pub fn publish_proxies(proxies: &[u32; PLACES_COUNT]) {
    for (slot, &addr) in SPEAKING_PROXY.iter().zip(proxies) {
        slot.store(addr, Ordering::Relaxed);
    }
}

/// Sound thread: fills `out` with the currently registered proxy address per place.
pub fn read_proxies(out: &mut [u32; PLACES_COUNT]) {
    for (dst, slot) in out.iter_mut().zip(&SPEAKING_PROXY) {
        *dst = slot.load(Ordering::Relaxed);
    }
}

/// Sound thread: smooths and publishes the sampled `.high.rms` level for each place.
pub fn publish_levels(levels: &[f32; PLACES_COUNT]) {
    for (i, &raw) in levels.iter().enumerate() {
        let clamped = if raw.is_finite() { raw.clamp(0.0, 1.0) } else { 0.0 };
        let prev = f32::from_bits(SPEECH_LEVEL[i].load(Ordering::Relaxed));
        // Fast attack so plosives pop crisply, softer release so speech stays fluid.
        let alpha = if clamped > prev { 0.60 } else { 0.25 };
        let smoothed = if clamped <= 0.0 && prev < 0.005 { 0.0 } else { prev + alpha * (clamped - prev) };
        SPEECH_LEVEL[i].store(smoothed.to_bits(), Ordering::Relaxed);

        let prev_b = f32::from_bits(BROW_LEVEL[i].load(Ordering::Relaxed));
        let brow_smooth = if smoothed <= 0.0 && prev_b < 0.005 { 0.0 } else { prev_b + 0.08 * (smoothed - prev_b) };
        BROW_LEVEL[i].store(brow_smooth.to_bits(), Ordering::Relaxed);
    }
}

/// Pure mapping from `(rms_level, brow_env)` to jaw radians and brow lift.
pub fn map_level(rms: f32, brow_env: f32) -> Said {
    let norm = ((rms - FLOOR) / (PEAK - FLOOR)).clamp(0.0, 1.0);
    // Slight concave curve opens the mouth naturally on quiet vowels without chatter on noise.
    let jaw_deg = norm * (0.65 + 0.35 * norm) * MAX_JAW_DEG;
    let brow_norm = ((brow_env - FLOOR) / (PEAK - FLOOR)).clamp(0.0, 1.0);
    Said { jaw: jaw_deg.to_radians(), brow: brow_norm * MAX_BROW }
}

/// Draw thread: what the man at `place` says right now.
pub fn said(_thread: &Thread, place: u32, _ms: u32, _seen: Option<[f32; 3]>) -> Said {
    let Ok(idx) = usize::try_from(place) else { return Said::default() };
    let (Some(s_slot), Some(b_slot)) = (SPEECH_LEVEL.get(idx), BROW_LEVEL.get(idx)) else {
        return Said::default();
    };
    map_level(f32::from_bits(s_slot.load(Ordering::Relaxed)), f32::from_bits(b_slot.load(Ordering::Relaxed)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_keeps_jaw_closed() {
        assert_eq!(map_level(0.0, 0.0), Said::default());
        assert_eq!(map_level(0.03, 0.02), Said::default());
    }

    #[test]
    fn speech_maps_smoothly_and_clamps() {
        let low = map_level(0.15, 0.10);
        let mid = map_level(0.28, 0.25);
        let peak = map_level(1.0, 1.0);
        assert!(low.jaw.to_degrees() > 1.5 && low.jaw.to_degrees() < 5.0, "low={}", low.jaw.to_degrees());
        assert!(mid.jaw > low.jaw && mid.jaw.to_degrees() < MAX_JAW_DEG);
        assert!((peak.jaw.to_degrees() - MAX_JAW_DEG).abs() < 1e-4);
        assert!(peak.brow > mid.brow && mid.brow > low.brow);
        assert!((peak.brow - MAX_BROW).abs() < 1e-4);
    }
}
