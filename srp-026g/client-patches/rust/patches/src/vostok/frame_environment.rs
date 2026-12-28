//! The frame's environment on its way to the renderer (`environment_properties`, patch 628's site) and the strength
//! of a light that is added on top of the rest (patch 629's site).

use core::marker::PhantomData;

use crate::vostok::{Context, Reg};

/// The size of `environment_properties`.
const SIZE: usize = 0x26C;
/// The render ambient light's intensity: over 1, what is over is added on top.
const INTENSITY: usize = 0x5C;

/// The place of a float in `environment_properties`, inside it by construction: a `const` one that is not stops the
/// build.
#[derive(Clone, Copy)]
pub struct FloatAt(usize);

impl FloatAt {
    pub const fn new(at: usize) -> Self {
        assert!(at + 4 <= SIZE);
        Self(at)
    }
}

/// The place of a switch (a `bool`) in `environment_properties`.
#[derive(Clone, Copy)]
pub struct ByteAt(usize);

impl ByteAt {
    pub const fn new(at: usize) -> Self {
        assert!(at < SIZE);
        Self(at)
    }
}

/// The presenter's own `environment_properties` of this frame, built and not yet handed on.
pub struct FrameEnvironment<'a> {
    base: *mut u8,
    _call: PhantomData<&'a mut u8>,
}

impl<'a> FrameEnvironment<'a> {
    /// At `light.environment` only: EBP holds the properties.
    pub fn at(ctx: &'a Context<'_>) -> Option<Self> {
        let base = ctx.reg(Reg::Ebp) as *mut u8;
        (!base.is_null()).then_some(Self { base, _call: PhantomData })
    }

    pub fn set(&mut self, at: FloatAt, value: f32) {
        // SAFETY: `base` is the frame's properties (see `at`), `SIZE` bytes, and a `FloatAt` lies inside them.
        unsafe { self.base.add(at.0).cast::<f32>().write_unaligned(value) }
    }

    pub fn get(&self, at: FloatAt) -> f32 {
        // SAFETY: as in `set`.
        unsafe { self.base.add(at.0).cast::<f32>().read_unaligned() }
    }

    pub fn switch(&mut self, at: ByteAt, on: bool) {
        // SAFETY: as in `set`; a `ByteAt` lies inside the properties.
        unsafe { self.base.add(at.0).write(u8::from(on)) }
    }
}

/// At `light.ambient` only: the intensity of the render ambient light that is being drawn (EBP).
pub fn ambient_intensity(ctx: &Context<'_>) -> Option<f32> {
    let light = ctx.reg(Reg::Ebp) as *const u8;
    // SAFETY: at this site EBP is the render ambient light; its intensity is a float at `INTENSITY`.
    (!light.is_null()).then(|| unsafe { light.add(INTENSITY).cast::<f32>().read_unaligned() })
}

/// The colour of the mist volume that is being drawn, on its way to its shader.
pub struct MistColour<'a> {
    base: *mut f32,
    _call: PhantomData<&'a mut f32>,
}

impl<'a> MistColour<'a> {
    /// At `light.mist` only: ECX points to the volume's first fog parameters on the stack, four floats of which the
    /// first three are its colour.
    pub fn at(ctx: &'a Context<'_>) -> Option<Self> {
        let base = ctx.reg(Reg::Ecx) as *mut f32;
        (!base.is_null()).then_some(Self { base, _call: PhantomData })
    }

    pub fn get(&self) -> [f32; 3] {
        // SAFETY: `base` is the four floats of `at`; the array is read from their first three.
        unsafe { self.base.cast::<[f32; 3]>().read_unaligned() }
    }

    pub fn set(&mut self, colour: [f32; 3]) {
        // SAFETY: as in `get`.
        unsafe { self.base.cast::<[f32; 3]>().write_unaligned(colour) }
    }
}
