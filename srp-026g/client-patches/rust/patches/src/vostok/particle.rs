//! Particles: the turbulence action (patch 297), as its update
//! (particle_action_turbulence::update 0x36B5D0, the action's vtable slot 4)
//! is given it: the action's settings and the particle's state read once,
//! the particle's new position written, and the noise's gradients
//! (initNoise 0x367890's table, read as noise1 0x3678F0 reads it).
//!
//! Rendering only: the particle world ticks on the render thread and nothing
//! a match computes reads a particle.

use core::marker::PhantomData;

use super::context::Context;
use super::hook::{Handle, Thread};
use super::project::NativeVtable;
use super::world::{floats, read, write_floats};
use crate::raw;

/// The x87 and SSE modes the game's render thread runs with (measured in a
/// replay: control word 007Fh, MXCSR 9FC0h plus flags): x87 precision 24
/// bits, both rounding to nearest, every exception masked; SSE's FTZ and DAZ
/// either way (the patch's SSE runs under the same MXCSR as the game's). The
/// turbulence's x87 steps are worked out as SSE floats only under these.
pub fn float_modes_default() -> bool {
    let (mut control, mut csr) = (0u16, 0u32);
    // SAFETY: stores the x87 control word and MXCSR into two locals; changes no mode and no flag.
    unsafe {
        core::arch::asm!("fnstcw word ptr [{c}]", "stmxcsr dword ptr [{m}]", c = in(reg) &mut control,
                         m = in(reg) &mut csr, options(nostack, preserves_flags));
    }
    control & 0x0F3F == 0x003F && csr & 0x7F80 == 0x1F80
}

/// A turbulence action (its vtable slot is the hook's).
pub struct Turbulence<'t> {
    native: raw::ParticleActionTurbulence,
    _thread: &'t Thread,
}

impl<'t> Handle<'t> for Turbulence<'t> {
    type Raw = raw::ParticleActionTurbulence;

    unsafe fn from_raw(thread: &'t Thread, native: Option<raw::ParticleActionTurbulence>) -> Option<Self> {
        Some(Turbulence { native: native?, _thread: thread })
    }
}

/// A turbulence action its constructor has just made: it takes `methods`
/// (our copy of its vtable, update ours) when its vtable is still the
/// game's.
fn adopt(native: Option<raw::ParticleActionTurbulence>, methods: NativeVtable<raw::ParticleActionTurbulenceMethods>) {
    let Some(native) = native else { return };
    // SAFETY: the action its constructor just built (the sites' register), alive; its vtable
    // word is particle_action_turbulence's (checked), and the copy has that layout and RTTI.
    unsafe {
        let vtable = native.vtable();
        if *vtable == raw::image::turbulence_methods().address() {
            *vtable = methods.address();
        }
    }
}

/// `particle.turbulence_made_config`: construct_action's new turbulence takes `methods`.
pub fn adopt_made_by_config(ctx: &Context<'_>, methods: NativeVtable<raw::ParticleActionTurbulenceMethods>) {
    // SAFETY: at the site EBX is the action construct_action just built (0 when its room failed).
    adopt(unsafe { raw::site::particle_turbulence_made_config::action(ctx) }, methods)
}

/// `particle.turbulence_made_binary`: create_action_by_index's new turbulence takes `methods`.
pub fn adopt_made_by_binary(ctx: &Context<'_>, methods: NativeVtable<raw::ParticleActionTurbulenceMethods>) {
    // SAFETY: at the site EAX is the action create_action_by_index just built in its buffer.
    adopt(unsafe { raw::site::particle_turbulence_made_binary::action(ctx) }, methods)
}

/// How a turbulence's noise sums its octaves (its Noise, +120h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoiseKind {
    /// "Perlin" (0): each octave divided by its frequency (fractalsum1 0x3679A0).
    Perlin,
    /// "Smooth Perlin" (1, and any other value): undivided (0x367A40).
    Smooth,
}

/// Where a turbulence acts (its domain's type, +E6h of the domain at +38h).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TurbulenceDomain {
    /// Type 4: a box of width, height and depth.
    Box { size: [f32; 3] },
    /// Type 5: a sphere.
    Sphere { radius: f32 },
    /// Any other type: the update leaves every particle alone.
    Inert,
}

/// A turbulence action's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurbulenceSettings {
    pub magnitude: f32,
    pub min_magnitude: f32,
    pub attenuation: f32,
    pub frequency: f32,
    pub octaves: u32,
    pub ratio: [f32; 3],
    pub domain: TurbulenceDomain,
    pub noise: NoiseKind,
}

impl<'t> Turbulence<'t> {
    pub(in crate::vostok) fn raw(&self) -> raw::ParticleActionTurbulence {
        self.native
    }

    /// Its settings, read once.
    pub fn settings(&self) -> TurbulenceSettings {
        let a = self.native;
        // SAFETY: from_raw's: the action is alive while its update runs; each read is one field of it.
        unsafe {
            let domain = a.domain();
            TurbulenceSettings {
                magnitude: read(a.magnitude()),
                min_magnitude: read(a.min_magnitude()),
                attenuation: read(a.attenuation()),
                frequency: read(a.frequency()),
                octaves: read(a.octaves()),
                ratio: floats::<3>(a.ratio()),
                domain: match read(domain.domain_type()) {
                    4 => TurbulenceDomain::Box {
                        size: [read(domain.box_width()), read(domain.box_height()), read(domain.box_depth())],
                    },
                    5 => TurbulenceDomain::Sphere { radius: read(domain.outer_radius()) },
                    _ => TurbulenceDomain::Inert,
                },
                noise: if read(a.noise()) == 0 { NoiseKind::Perlin } else { NoiseKind::Smooth },
            }
        }
    }

    /// The noise's gradients for `kind`, once the game has made them for its
    /// fractal sum (each sum calls initNoise once, at its first call, the
    /// second refilling the gradients): None before.
    pub fn noise(&self, kind: NoiseKind) -> Option<Noise<'t>> {
        let guard = match kind {
            NoiseKind::Perlin => raw::image::PERLIN_NOISE_MADE,
            NoiseKind::Smooth => raw::image::SMOOTH_NOISE_MADE,
        };
        // SAFETY: an image dword (the sum's static guard), written only by that sum on this thread.
        let made = unsafe { read(guard as usize as *mut u32) } & 1 != 0;
        made.then_some(Noise { _thread: PhantomData })
    }
}

/// A lattice point's place among the gradients: noise1's hash of it, c ^ (c
/// >> 8) (arithmetic), its signed remainder by 256, so -255..=255.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lattice(i32);

impl Lattice {
    /// The place of the lattice point whose noise1 sum (i x 907h + seed x 751h) is `c`.
    pub fn of(c: i32) -> Lattice {
        Lattice(((c >> 8) ^ c) % 256)
    }
}

/// The gradients the game's noise reads.
pub struct Noise<'t> {
    _thread: PhantomData<&'t Thread>,
}

impl Noise<'_> {
    /// The float noise1 reads for `at`: the gradients' `at`th, 255 before
    /// them to 255 after their first.
    #[inline(always)]
    pub fn gradient(&self, at: Lattice) -> f32 {
        // SAFETY: Lattice is within -255..=255 by its construction, so the float is inside
        // noise_lattice (255 floats before the gradients, then their 256): image .data, mapped
        // for the process's life; initNoise writes it only on this thread.
        unsafe { read(raw::image::noise_lattice().gradients().offset(at.0 as isize)) }
    }
}

/// The emitter instance a turbulence's update is given (only handed back to
/// the game's own update).
pub struct EmitterInstance<'t> {
    native: raw::ParticleEmitterInstance,
    _thread: &'t Thread,
}

impl<'t> Handle<'t> for EmitterInstance<'t> {
    type Raw = raw::ParticleEmitterInstance;

    unsafe fn from_raw(thread: &'t Thread, native: Option<raw::ParticleEmitterInstance>) -> Option<Self> {
        Some(EmitterInstance { native: native?, _thread: thread })
    }
}

impl EmitterInstance<'_> {
    pub(in crate::vostok) fn raw(&self) -> raw::ParticleEmitterInstance {
        self.native
    }
}

/// A live particle.
pub struct Particle<'t> {
    native: raw::BaseParticle,
    thread: &'t Thread,
}

impl<'t> Handle<'t> for Particle<'t> {
    type Raw = raw::BaseParticle;

    unsafe fn from_raw(thread: &'t Thread, native: Option<raw::BaseParticle>) -> Option<Self> {
        Some(Particle { native: native?, thread })
    }
}

/// What the turbulence reads of a particle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticleState {
    pub position: [f32; 3],
    pub lifetime: f32,
    pub duration: f32,
    pub lifetime_cycle: f32,
    pub seed: u32,
}

impl<'t> Particle<'t> {
    pub(in crate::vostok) fn raw(&self) -> raw::BaseParticle {
        self.native
    }

    /// The thread its update runs on.
    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    /// Its state, read once.
    pub fn state(&self) -> ParticleState {
        let p = self.native;
        // SAFETY: from_raw's: the particle is alive while the update runs; each read is one field.
        unsafe {
            ParticleState {
                position: floats::<3>(p.position()),
                lifetime: read(p.lifetime()),
                duration: read(p.duration()),
                lifetime_cycle: read(p.lifetime_cycle()),
                seed: read(p.seed()),
            }
        }
    }

    /// Its new position.
    pub fn set_position(&mut self, position: [f32; 3]) {
        // SAFETY: from_raw's; the update owns the particle while it runs (the emitter's tick
        // calls it on this thread, nothing else touches the particle meanwhile).
        unsafe { write_floats::<3>(self.native.position(), position) }
    }
}

/// The game's own instructions, run on this CPU for the patch's tests.
#[cfg(test)]
pub(crate) mod native {
    use core::arch::asm;

    /// vostok::math::floor 0x1E800 (its bytes' instructions, the argument in EAX; EDI for its ESI,
    /// which LLVM keeps).
    pub fn floor(bits: u32) -> i32 {
        let out: u32;
        // SAFETY: register arithmetic only.
        unsafe {
            asm!("lea edi, [eax - 1]", "not edi", "and edi, 0x80000000", "not edi", "and edi, eax",
                 "mov eax, edi", "sar eax, 0x17", "and eax, 0xff", "mov ecx, 0x9e", "sub ecx, eax",
                 "mov eax, edi", "or eax, 0xff800000", "shl eax, 8", "shr eax, cl", "sub ecx, 0x60",
                 "mov edx, 1", "shl edx, cl", "dec edx", "sar edx, 8", "and edx, edi", "neg edx",
                 "sbb edx, edx", "sar edi, 0x1f", "inc edx", "and edx, edi", "add ecx, 0x40", "sub eax, edx",
                 "sar ecx, 0x1f", "and eax, ecx", "xor eax, edi",
                 inout("eax") bits => out, out("ecx") _, out("edx") _, out("edi") _);
        }
        out as i32
    }

    /// normalize 0x38830's x87 part under the control word `control`: x times the inverse
    /// root stored as a float (fst, mulss), y and z times it in the x87 (fmul, fstp).
    pub fn normalize(v: [f32; 3], control: u16) -> [f32; 3] {
        let length = (v[0] * v[0] + v[1] * v[1]) + v[2] * v[2];
        let (mut out, mut inverse, mut saved) = ([0f32; 3], 0f32, 0u16);
        // SAFETY: reads `length` and `v`, writes `out`, `inverse` and `saved`; the control word
        // is put back and the x87 stack left empty.
        unsafe {
            asm!("fnstcw word ptr [{s}]", "fldcw word ptr [{c}]", "fld dword ptr [{l}]", "fsqrt", "fld1",
                 "fdivrp st(1), st", "fst dword ptr [{i}]", "fld st(0)", "fmul dword ptr [{v} + 4]",
                 "fstp dword ptr [{o} + 4]", "fmul dword ptr [{v} + 8]", "fstp dword ptr [{o} + 8]",
                 "fldcw word ptr [{s}]",
                 s = in(reg) &mut saved, c = in(reg) &control, l = in(reg) &length, i = in(reg) &mut inverse,
                 v = in(reg) &v, o = in(reg) &mut out,
                 out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
                 out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _);
        }
        out[0] = v[0] * inverse;
        out
    }
}
