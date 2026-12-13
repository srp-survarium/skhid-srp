//! Patch 297: the particles' turbulence (particle_action_turbulence::update
//! 0x36B5D0) in Rust, giving the game's floats.
//!
//! The emitter's tick calls the update for every live particle of an
//! emitter with a turbulence, every frame, on the render thread: about a
//! third of the particle world's tick in a Fire Station replay. The game's
//! update calls a gradient noise (noise1 0x3678F0) three times an octave,
//! each through an x87 floor call (0x1E800) and a fractal sum (0x3679A0 or
//! 0x367A40), then three x87 `fsin`s, an x87 normalize (0x38830) and
//! sqrt, fabs and get_linear_lifetime calls.
//!
//! Here: the same steps in the same order, as SSE floats where the game's
//! are SSE (its floor's bit trick as integers), the sine times its ratio
//! from vostok::trig (the x87's float, or refused), the normalize's x87
//! inverse root as SSE floats, which round as the x87 does at the render
//! thread's precision 24 (its control word is 007Fh, its MXCSR has FTZ and
//! DAZ: SSE here as in the game) while every value is a normal float. Anything else is the game's own
//! update: a domain the particle can be outside of (the game's box or
//! sphere test and transform), a refused sine, other float modes, a noise
//! whose gradients the game has not made yet, over 65535 octaves, a NaN
//! position (whose payload would depend on the operands' order).
//!
//! SKHID_TURBULENCE_CHECK=1 (read once) runs both on every particle, ours
//! first without writing, and logs every 16384 how many matched the game's
//! to the bit and the cycles each took.
//!
//! Rendering only: nothing a match computes reads a particle.

#![forbid(unsafe_code)]

use crate::vostok::clock::cycles;
use crate::vostok::log::{Piece::*, line};
use crate::vostok::memory_profile::environment;
use crate::vostok::particle::{self, EmitterInstance, Lattice, Noise, NoiseKind, Particle, ParticleState, Turbulence,
                              TurbulenceDomain, TurbulenceSettings, float_modes_default};
use crate::vostok::{Context, Flow, GameCell, NoExit, OrigTurbulenceUpdate, particle_turbulence_methods_vtable_handle,
                    trig};

/// Under this a size, a ratio or a duration counts as none (0x91A764).
const NONE: f32 = 1e-7;
/// An axis's noise sum times this is its sine's argument (0xA2DB5C, 6.28).
const TURN: f32 = 628.0 / 100.0;
/// An octave's frequency over the one before (0xA2DA4C, 2.375).
const OCTAVE: f32 = 2.375;
/// noise1's gradient scale (0xA2D770, 2.12).
const GRADIENT: f32 = 2.12;
/// get_linear_lifetime's least duration (0x91A8F0, 0.001).
const LEAST: f32 = 0.001;

/// What the update does to a particle.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Push {
    /// Nothing (a domain type that does not act).
    Untouched,
    /// Its position becomes this.
    Moved([f32; 3]),
    /// The game's own update decides.
    Native,
}

/// A float through `fld` / `fstp`: the same, a signalling NaN quiet.
fn x87_load(x: f32) -> f32 {
    if x.is_nan() { f32::from_bits(x.to_bits() | 1 << 22) } else { x }
}

/// vostok::math::floor 0x1E800 on a float's bits, instruction for
/// instruction (x86 shifts take their count mod 32).
fn floor_bits(x: u32) -> i32 {
    let esi = !(!x.wrapping_sub(1) & 1 << 31) & x;
    let exponent = ((esi as i32) >> 23) as u32 & 0xFF;
    let ecx = 0x9E_u32.wrapping_sub(exponent);
    let mut eax = ((esi | !0 << 23) << 8) >> (ecx & 31);
    let ecx = ecx.wrapping_sub(0x60);
    let edx = ((1_u32 << (ecx & 31)).wrapping_sub(1) as i32 >> 8) as u32 & esi;
    let sign = ((esi as i32) >> 31) as u32;
    let edx = u32::from(edx == 0) & sign;
    eax = eax.wrapping_sub(edx);
    eax &= ((ecx.wrapping_add(0x40) as i32) >> 31) as u32;
    (eax ^ sign) as i32
}

/// The three fractal sums (0x3679A0 Perlin, 0x367A40 Smooth). Each lane
/// uses the same coordinate, but a different seed. Repeat the last lane
/// so the spare lane can raise no new floating-point exceptions.
fn fractal_sums(noise: &Noise<'_>, kind: NoiseKind, x: f32, mut frequency: f32, seed: u32, octaves: u16) -> [f32; 3] {
    use core::simd::f32x4;
    let mut sums = f32x4::splat(0.0);
    let mut at = x * frequency;
    for octave in 0..octaves {
        let x = x87_load(at);
        let i0 = floor_bits(x.to_bits());
        let i1 = i0.wrapping_add(1);
        let t0 = f32x4::splat(x - i0 as f32);
        let t1 = f32x4::splat(x - i1 as f32);
        let seed = seed.wrapping_add(u32::from(octave));
        let gradients = |i: i32| {
            let at = |offset| {
                let salt = seed.wrapping_add(offset).wrapping_mul(0x751) as i32;
                noise.gradient(Lattice::of(i.wrapping_mul(0x907).wrapping_add(salt)))
            };
            let last = at(5);
            f32x4::from_array([at(0), at(3), last, last])
        };
        let a = gradients(i0) * t0 * f32x4::splat(GRADIENT);
        let b = t1 * gradients(i1) * f32x4::splat(GRADIENT);
        let n = (b - a) * t0 + a;
        sums += match kind {
            NoiseKind::Perlin => n / f32x4::splat(frequency),
            NoiseKind::Smooth => n,
        };
        frequency *= OCTAVE;
        at *= frequency;
    }
    [sums[0], sums[1], sums[2]]
}

/// get_linear_lifetime 0x1640C0.
fn linear_lifetime(p: &ParticleState) -> f32 {
    if p.duration > LEAST {
        p.lifetime / p.duration
    } else if p.lifetime_cycle > LEAST {
        let q = p.lifetime / p.lifetime_cycle;
        q - floor_bits(x87_load(q).to_bits()) as f32
    } else {
        p.lifetime
    }
}

/// A float in a normal float's range or zero (none of SSE's DAZ / FTZ
/// flushes, none of the x87's stores of a subnormal).
fn normal_or_zero(x: f32) -> bool {
    x.to_bits() << 1 == 0 || x.to_bits() << 1 >= 2 << 24
}

/// normalize 0x38830 with the x87 at precision 24 (the render thread's
/// control word, 007Fh): its fsqrt, fld1 / fdivrp and fmul each round to a
/// float as sqrtss, divss and mulss do, and the x87's wider exponent does
/// not matter while every value is a normal float (each input, the length,
/// each output: None otherwise, the game's then).
fn normalize(v: [f32; 3]) -> Option<[f32; 3]> {
    let length = (v[0] * v[0] + v[1] * v[1]) + v[2] * v[2];
    if length.is_nan() || length < f32::MIN_POSITIVE || !v.iter().all(|&c| normal_or_zero(c)) {
        return None;
    }
    let inverse = 1.0 / core::f32::math::sqrt(length);
    let n = [v[0] * inverse, inverse * v[1], inverse * v[2]];
    (0..3).all(|i| v[i].to_bits() << 1 == 0 || n[i].to_bits() << 1 >= 2 << 24).then_some(n)
}

/// The update of one particle (`noise` the gradients of the settings' kind).
fn push(s: &TurbulenceSettings, p: &ParticleState, time_delta: f32, noise: &Noise<'_>) -> Push {
    let share = match s.domain {
        TurbulenceDomain::Inert => return Push::Untouched,
        TurbulenceDomain::Box { size } if size.iter().any(|e| NONE > e.abs()) => 1.0f32,
        TurbulenceDomain::Sphere { radius } if NONE > radius.abs() => 1.0f32,
        TurbulenceDomain::Box { .. } | TurbulenceDomain::Sphere { .. } => return Push::Native,
    };
    let Ok(octaves) = u16::try_from(s.octaves) else { return Push::Native };
    let (lifetime, frequency) = (x87_load(p.lifetime), x87_load(s.frequency));
    let sums = fractal_sums(noise, s.noise, lifetime, frequency, p.seed, octaves);
    let mut wave = [0.0f32; 3];
    for axis in 0..3 {
        let ratio = x87_load(s.ratio[axis]);
        if NONE > ratio.abs() {
            continue;
        }
        match trig::sin_times(sums[axis] * TURN, ratio) {
            Some(w) => wave[axis] = w,
            None => return Push::Native,
        }
    }
    let fade = if NONE > p.duration.abs() { 1.0 } else { 1.0 - linear_lifetime(p) * s.attenuation };
    let length = (wave[2] * wave[2] + wave[1] * wave[1]) + wave[0] * wave[0];
    let force = if length > 0.0 {
        let size = ((s.magnitude - s.min_magnitude) * share + s.min_magnitude) * fade;
        let Some(n) = normalize(wave) else { return Push::Native };
        [size * n[0], n[1] * size, n[2] * size]
    } else {
        [0.0; 3]
    };
    let moved = [0, 1, 2].map(|i| p.position[i] + force[i] * time_delta);
    // a NaN's payload depends on its operands' order, which the compiler may swap: the game's
    if moved.iter().any(|v| v.is_nan()) {
        return Push::Native;
    }
    Push::Moved(moved)
}

/// The check's state (SKHID_TURBULENCE_CHECK, read at the first update).
#[derive(Clone, Copy)]
enum Check {
    Unread,
    Off,
    On(Tally),
}

/// The check's sums since its last line.
#[derive(Clone, Copy, Default)]
struct Tally {
    calls: u32,
    ours: u32,
    differ: u32,
    native: u32,
    cycles_ours: u64,
    cycles_game: u64,
}

/// Particles a check line sums: 2^SHIFT (a mean by a shift: no 64-bit division in the arena).
const SHIFT: u32 = 14;
const TALLIED: u32 = 1 << SHIFT;

static CHECK: GameCell<Check> = GameCell::new(Check::Unread);

/// Ours where it applies, else the game's.
fn decide(action: &Turbulence<'_>, particle: &Particle<'_>, time_delta: f32) -> Push {
    let settings = action.settings();
    match action.noise(settings.noise) {
        Some(noise) if float_modes_default() => push(&settings, &particle.state(), time_delta, &noise),
        _ => Push::Native,
    }
}

/// `particle.turbulence_made_config`: a turbulence made from a particle
/// system's config takes our methods.
pub fn on_made_config(ctx: &mut Context<'_>) -> Flow<NoExit> {
    particle::adopt_made_by_config(ctx, particle_turbulence_methods_vtable_handle());
    Flow::Continue
}

/// `particle.turbulence_made_binary`: one made from its binary form, the same.
pub fn on_made_binary(ctx: &mut Context<'_>) -> Flow<NoExit> {
    particle::adopt_made_by_binary(ctx, particle_turbulence_methods_vtable_handle());
    Flow::Continue
}

/// `particle.turbulence_update`: one particle's push.
pub fn on_update(orig: &OrigTurbulenceUpdate, action: &Turbulence<'_>, instance: &EmitterInstance<'_>,
                 particle: &mut Particle<'_>, time_delta: f32) {
    let thread = particle.thread();
    let check = match CHECK.get(thread) {
        Check::Unread => {
            let mut value = [0; 4];
            let on = environment(thread, b"SKHID_TURBULENCE_CHECK\0", &mut value) == Some(b"1");
            let check = if on { Check::On(Tally::default()) } else { Check::Off };
            CHECK.set(thread, check);
            if on {
                line(&[Text("particle_turbulence: the check is on")]);
            }
            check
        }
        check => check,
    };
    match check {
        Check::On(tally) => {
            let before = particle.state();
            let t0 = cycles(thread);
            let ours = decide(action, particle, time_delta);
            let t1 = cycles(thread);
            orig.call(action, instance, particle, time_delta);
            let t2 = cycles(thread);
            let game = particle.state().position.map(f32::to_bits);
            let same = match ours {
                Push::Moved(p) => Some(p.map(f32::to_bits) == game),
                Push::Untouched => Some(before.position.map(f32::to_bits) == game),
                Push::Native => None,
            };
            let tally = Tally {
                calls: tally.calls + 1,
                ours: tally.ours + u32::from(same.is_some()),
                differ: tally.differ + u32::from(same == Some(false)),
                native: tally.native + u32::from(same.is_none()),
                cycles_ours: tally.cycles_ours + (t1 - t0),
                cycles_game: tally.cycles_game + (t2 - t1),
            };
            if tally.calls == TALLIED {
                line(&[Text("particle_turbulence: check: "), Dec(tally.calls), Text(" particles, ours "),
                       Dec(tally.ours), Text(" (differ "), Dec(tally.differ), Text("), the game's own "),
                       Dec(tally.native), Text("; cycles ours "), Dec((tally.cycles_ours >> SHIFT) as u32),
                       Text(" a particle, the game's "), Dec((tally.cycles_game >> SHIFT) as u32)]);
                CHECK.set(thread, Check::On(Tally::default()));
            } else {
                CHECK.set(thread, Check::On(tally));
            }
        }
        _ => match decide(action, particle, time_delta) {
            Push::Moved(position) => particle.set_position(position),
            Push::Untouched => {}
            Push::Native => orig.call(action, instance, particle, time_delta),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The constants are the image's floats (0x91A764, 0xA2DB5C, 0xA2DA4C, 0xA2D770, 0x91A8F0).
    #[test]
    fn the_constants_are_the_games() {
        assert_eq!([NONE, TURN, OCTAVE, GRADIENT, LEAST].map(f32::to_bits),
                   [869_711_765, 1_086_911_939, 1_075_314_688, 1_074_245_140, 981_668_463]);
    }

    #[test]
    fn the_floor_of_some_floats() {
        for (x, f) in [(0.0f32, 0), (-0.0, 0), (0.5, 0), (1.0, 1), (1.5, 1), (-0.5, -1), (-1.0, -1), (-1.5, -2),
                       (123456.7, 123456), (-123456.7, -123457), (8388607.5, 8388607), (1e-30, 0), (-1e-30, -1)] {
            assert_eq!(floor_bits(x.to_bits()), f, "{x}");
        }
    }

    use crate::vostok::particle::native;

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 16) as u32
        }
        fn unit(&mut self) -> f32 {
            (self.next() >> 8) as f32 / 16_777_216.0
        }
    }

    /// floor_bits against the game's floor's instructions on a stride of every float.
    #[test]
    fn floor_is_the_games() {
        let mut bits = 0u64;
        while bits <= u64::from(u32::MAX) {
            assert_eq!(floor_bits(bits as u32), native::floor(bits as u32), "{bits:#x}");
            bits += 97;
        }
    }

    /// Every float (a minute or so).
    #[test]
    #[ignore]
    fn floor_is_the_games_everywhere() {
        for bits in 0..=u32::MAX {
            assert_eq!(floor_bits(bits), native::floor(bits), "{bits:#x}");
        }
    }

    /// normalize against the x87's instructions at precision 24 (the render thread's).
    #[test]
    fn normalize_is_the_x87s_at_precision_24() {
        let mut rng = Rng(0x1234_5678_9ABC_DEF1);
        for i in 0..2_000_000u32 {
            let v = match i % 3 {
                0 => [rng.unit() * 2.0 - 1.0, rng.unit() * 2.0 - 1.0, rng.unit() * 2.0 - 1.0],
                1 => [(rng.unit() - 0.5) * 1e-3, (rng.unit() - 0.5) * 7.0, 0.0],
                _ => [f32::from_bits(rng.next()), f32::from_bits(rng.next()), f32::from_bits(rng.next())],
            };
            let length = (v[2] * v[2] + v[1] * v[1]) + v[0] * v[0];
            if length.is_nan() || length <= 0.0 {
                continue;
            }
            if let Some(n) = normalize(v) {
                assert_eq!(n.map(f32::to_bits), native::normalize(v, 0x07F).map(f32::to_bits), "{v:?}");
            }
        }
    }
}
