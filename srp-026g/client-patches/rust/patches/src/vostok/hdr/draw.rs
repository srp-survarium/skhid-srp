//! Record two full-screen passes when the swap chain acquires buffers.
//! Each command list owns the back buffer references it uses. Dropping
//! Passes before ResizeBuffers releases both lists and their resources.

use core::ptr::{null, null_mut};

use super::{Com, Device, compiler::Programs, ok};
use crate::raw;
use crate::vostok::back_buffer::{Desc, TEXTURE2D_IID};

pub(in crate::vostok) struct Texture(pub(in crate::vostok) raw::HwResource);

impl Drop for Texture {
    fn drop(&mut self) {
        // SAFETY: one reference from GetBuffer or CreateTexture2D.
        unsafe { raw::engine_d3d_resource_release(Some(self.0)) };
    }
}

pub(in crate::vostok) struct Recorder(pub(in crate::vostok) raw::ImmediateContext);

impl Drop for Recorder {
    fn drop(&mut self) {
        // SAFETY: our deferred ID3D11DeviceContext, with its one reference.
        unsafe { raw::engine_hdr_release_context(Some(self.0)) };
    }
}

struct Targets {
    back: Texture,
    target: Com,
    copy: Texture,
    input: Com,
    viewport: [f32; 6],
}

impl Targets {
    fn new(device: Device, chain: raw::SwapChain) -> Option<Self> {
        let mut texture = None;
        // SAFETY: this live chain on its render thread. Buffer 0 as
        // ID3D11Texture2D, a reference added on success.
        let result = unsafe {
            raw::engine_swap_chain_get_buffer(Some(chain), 0, TEXTURE2D_IID.as_ptr().cast(), &mut texture)
        };
        let back = Texture(texture.filter(|_| ok(result))?);
        let mut desc = Desc::default();
        // SAFETY: the retained texture and one D3D11_TEXTURE2D_DESC.
        unsafe { raw::engine_texture2d_get_desc(Some(back.0), (&raw mut desc).cast()) };
        if desc.format != super::FP16 || desc.samples != 1 || desc.mip_levels != 1 || desc.array_size != 1
            || !(1..=16384).contains(&desc.width) || !(1..=16384).contains(&desc.height)
        {
            return None;
        }
        let viewport = [0., 0., desc.width as f32, desc.height as f32, 0., 1.];
        let mut view = null_mut();
        // SAFETY: a retained FP16 render target, default whole-texture view.
        let made = unsafe { raw::engine_hdr_make_rtv(device.ptr(), Some(back.0), null(), &mut view) };
        // SAFETY: the successful call above transfers exactly one reference.
        let target = unsafe { Com::take(made, view) }?;

        texture = None;
        // D3D11_USAGE_DEFAULT and D3D11_BIND_SHADER_RESOURCE. No swap chain
        // flags on the private copy.
        let scratch = Desc { usage: 0, bind: 8, cpu_access: 0, misc: 0, ..desc };
        // SAFETY: the same device, the full texture description above,
        // initialized by CopyResource before each read.
        let made = unsafe {
            raw::engine_device_create_texture2d(device.ptr(), (&raw const scratch).cast(), null(), &mut texture)
        };
        let copy = Texture(texture.filter(|_| ok(made))?);
        view = null_mut();
        // SAFETY: the default SRV of this live, typed shader resource.
        let made = unsafe { raw::engine_hdr_make_srv(device.ptr(), Some(copy.0), null(), &mut view) };
        // SAFETY: the successful call above transfers exactly one reference.
        let input = unsafe { Com::take(made, view) }?;
        Some(Self { back, target, copy, input, viewport })
    }

    fn record(&self, device: Device, vertex: &Com, pixel: &Com, constants: &Com) -> Option<Com> {
        let mut recorded = None;
        // SAFETY: a live device. Flags must be zero. The recorder owns the
        // returned ID3D11DeviceContext exclusively until FinishCommandList.
        let made = unsafe { raw::engine_hdr_deferred(device.ptr(), 0, &mut recorded) };
        let recorder = Recorder(recorded.filter(|_| ok(made))?);
        let context = Some(recorder.0);
        // SAFETY: two live, distinct FP16 textures of the same size, with
        // nothing bound yet on this new context.
        unsafe { raw::engine_context_copy_resource(context, Some(self.copy.0), Some(self.back.0)) };
        // SAFETY: one retained RTV, no depth target.
        unsafe { raw::engine_hdr_target(context, 1, &self.target.ptr(), null_mut()) };
        // SAFETY: six floats in D3D11_VIEWPORT order.
        unsafe { raw::engine_hdr_viewport(context, 1, self.viewport.as_ptr().cast()) };
        // SAFETY: triangle list on this recorder. The VS uses SV_VertexID.
        unsafe { raw::engine_hdr_topology(context, 4) };
        // SAFETY: the screen vertex shader with no class instances.
        unsafe { raw::engine_hdr_vs(context, vertex.ptr(), null_mut(), 0) };
        // SAFETY: the matching pixel shader with no class instances.
        unsafe { raw::engine_hdr_ps(context, pixel.ptr(), null_mut(), 0) };
        // SAFETY: one ID3D11Buffer with 16 bytes, held through this draw.
        unsafe { raw::engine_hdr_inputs(context, 0, 1, &constants.ptr()) };
        // SAFETY: one live SRV of the copy, distinct from the RTV.
        unsafe { raw::engine_context_ps_set_shader_resources(context, 0, 1, &self.input.ptr()) };
        // SAFETY: the triangle above uses no vertex or index buffer.
        unsafe { raw::engine_hdr_draw(context, 3, 0) };
        let mut list = null_mut();
        // SAFETY: close this recorder. The list retains all its referenced objects.
        let made = unsafe { raw::engine_hdr_finish(context, 0, &mut list) };
        // SAFETY: the successful call above transfers exactly one reference.
        unsafe { Com::take(made, list) }
    }
}

/// A pair belongs to just one generation of one output's buffers.
pub(crate) struct Passes {
    scene: Com,
    output: Com,
    constants: Com,
}

impl Passes {
    pub(super) fn record(device: Device, chain: raw::SwapChain) -> Option<Self> {
        let targets = Targets::new(device, chain)?;
        let shaders = Programs::build(device)?;
        // D3D11_BUFFER_DESC for one default-usage constant register.
        let desc = [16u32, 0, 4, 0, 0, 0];
        let mut buffer = null_mut();
        // SAFETY: a valid constant buffer description. The immediate
        // context uploads all four floats before the first list runs.
        let made = unsafe {
            raw::engine_hdr_constants(device.ptr(), desc.as_ptr().cast(), null(), &mut buffer)
        };
        // SAFETY: the successful call above transfers exactly one reference.
        let constants = unsafe { Com::take(made, buffer) }?;
        let scene = targets.record(device, &shaders.vertex, &shaders.scene, &constants)?;
        let output = targets.record(device, &shaders.vertex, &shaders.output, &constants)?;
        Some(Self { scene, output, constants })
    }

    pub(super) fn scene(&self, context: raw::ImmediateContext, levels: [f32; 4]) {
        self.update(context, levels);
        // SAFETY: the render thread, the current generation's list. Restore
        // all immediate state so the engine's cached bindings remain valid.
        unsafe { raw::engine_hdr_execute(Some(context), self.scene.ptr(), 1) };
    }

    fn update(&self, context: raw::ImmediateContext, levels: [f32; 4]) {
        // SAFETY: the list's 16-byte constant buffer. A whole-buffer update
        // reads exactly the four floats given here.
        unsafe {
            raw::engine_hdr_update(Some(context), self.constants.ptr(), 0, null(), levels.as_ptr().cast(), 0, 0)
        };
    }

    pub(super) fn output(&self, context: raw::ImmediateContext, levels: Option<[f32; 4]>) {
        if let Some(levels) = levels {
            self.update(context, levels);
        }
        // SAFETY: the render thread and current output as for the scene.
        unsafe { raw::engine_hdr_execute(Some(context), self.output.ptr(), 1) };
    }
}
