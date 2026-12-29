//! Composite one movie in the game's already sorted display list. A deferred
//! context records only our bindings. ExecuteCommandList restores the immediate
//! pipeline, and no reference to a game's back buffer survives this call.

mod comparison;
mod effects;
use crate::render::Plane;
use crate::{Frame, Layer, Viewport};
pub(crate) use comparison::Reference;
use std::{
    ffi::c_void,
    sync::{
        Mutex, Weak,
        atomic::{AtomicU32, Ordering},
    },
};
use tiny_skia::Pixmap;
use ui_abi::RenderMode;
use windows::{
    Win32::Graphics::{
        Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
        Direct3D11::*,
        Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC},
    },
    core::Interface,
};

const VERTEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vertex.dxbc"));
const PIXEL: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pixel.dxbc"));

struct Upload {
    texture: ID3D11Texture2D,
    resource: ID3D11ShaderResourceView,
    dimensions: (u32, u32),
    previous: Weak<Pixmap>,
    transfers: crate::trace::timing::Transfers,
}

impl Upload {
    fn new(device: &ID3D11Device, frame: &Plane) -> Option<Self> {
        let (width, height) = frame.dimensions();
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            ..Default::default()
        };
        let mut texture = None;
        // SAFETY: single mip, no initial data, writable COM output.
        unsafe { device.CreateTexture2D(&desc, None, Some(&mut texture)) }.ok()?;
        let texture = texture?;
        let mut resource = None;
        // SAFETY: the device owns this typed, shader-readable texture.
        unsafe { device.CreateShaderResourceView(&texture, None, Some(&mut resource)) }.ok()?;
        Some(Self {
            texture,
            resource: resource?,
            dimensions: (width, height),
            previous: Weak::new(),
            transfers: Default::default(),
        })
    }

    fn update(&mut self, ctx: &ID3D11DeviceContext, frame: &Plane) {
        let Some(area) = frame.changes_since(&self.previous) else {
            return;
        };
        let pitch = frame.dimensions().0 * 4;
        let start = area.top * pitch as usize + area.left * 4;
        let region = D3D11_BOX {
            left: area.left as u32,
            top: area.top as u32,
            front: 0,
            right: area.right as u32,
            bottom: area.bottom as u32,
            back: 1,
        };
        // SAFETY: changes_since returns a nonempty subrectangle of this
        // RGBA8 frame. The first pixel is offset once and rows keep the
        // full pitch. The immediate context copies it before returning.
        unsafe {
            ctx.UpdateSubresource(
                &self.texture,
                0,
                Some(&region),
                frame.rgba()[start..].as_ptr().cast(),
                pitch,
                0,
            )
        };
        self.transfers.record(self.dimensions, area);
        if crate::trace::verify_draw() && area != crate::render::Region::screen(self.dimensions) {
            match comparison::check_upload(ctx, &self.texture, frame) {
                Some(true) => crate::trace::UPLOADS.record(),
                Some(false) => {
                    crate::trace::UPLOAD_MISMATCH.record();
                    // SAFETY: restore the entire texture from this live
                    // packed frame before making the draw visible.
                    unsafe {
                        ctx.UpdateSubresource(
                            &self.texture,
                            0,
                            None,
                            frame.rgba().as_ptr().cast(),
                            pitch,
                            0,
                        )
                    };
                }
                None => crate::trace::UPLOAD_UNAVAILABLE.record(),
            }
        }
        self.previous = frame.identity();
    }
}

struct Compositor {
    device: ID3D11Device,
    deferred: ID3D11DeviceContext,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    blend: ID3D11BlendState,
    upload: Option<Upload>,
    effects: Option<effects::Effects>,
}

impl Compositor {
    fn new(device: ID3D11Device) -> Option<Self> {
        let mut deferred = None;
        // SAFETY: the device is live, flags must be zero and the output is fresh.
        unsafe { device.CreateDeferredContext(0, Some(&mut deferred)) }.ok()?;
        let mut vs = None;
        // SAFETY: embedded vs_4_0 from composite.hlsl, no class linkage.
        unsafe { device.CreateVertexShader(VERTEX, None, Some(&mut vs)) }.ok()?;
        let mut ps = None;
        // SAFETY: corresponding ps_4_0 with the same input signature.
        unsafe { device.CreatePixelShader(PIXEL, None, Some(&mut ps)) }.ok()?;
        let mut desc = D3D11_BLEND_DESC::default();
        desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
            BlendEnable: true.into(),
            SrcBlend: D3D11_BLEND_ONE,
            DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D11_BLEND_OP_ADD,
            SrcBlendAlpha: D3D11_BLEND_ONE,
            DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
            BlendOpAlpha: D3D11_BLEND_OP_ADD,
            RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
        };
        let mut blend = None;
        // SAFETY: one premultiplied-alpha target and a writable output.
        unsafe { device.CreateBlendState(&desc, Some(&mut blend)) }.ok()?;
        Some(Self {
            device,
            deferred: deferred?,
            vs: vs?,
            ps: ps?,
            blend: blend?,
            upload: None,
            effects: None,
        })
    }

    fn draw(
        &mut self,
        ctx: &ID3D11DeviceContext,
        target: ID3D11RenderTargetView,
        frame: &Frame,
        origin: (i32, i32),
    ) -> Option<()> {
        if self
            .upload
            .as_ref()
            .is_none_or(|u| u.dimensions != frame.dimensions())
        {
            self.upload = Some(Upload::new(&self.device, &frame.ui)?);
        }
        let upload = self.upload.as_mut()?;
        upload.update(ctx, &frame.ui);
        if frame.effects().is_empty() {
            self.effects = None;
        } else {
            if self.effects.is_none() {
                self.effects = Some(effects::Effects::new(&self.device)?);
            }
            self.effects
                .as_mut()?
                .prepare(&self.device, ctx, frame.effects())?;
        }
        let viewport = D3D11_VIEWPORT {
            TopLeftX: origin.0 as f32,
            TopLeftY: origin.1 as f32,
            Width: upload.dimensions.0 as f32,
            Height: upload.dimensions.1 as f32,
            MinDepth: 0.,
            MaxDepth: 1.,
        };
        let list = &self.deferred;
        // SAFETY: target came from the same device, no depth surface needed.
        unsafe { list.OMSetRenderTargets(Some(&[Some(target)]), None) };
        // SAFETY: the vertex shader generates a triangle from SV_VertexID.
        unsafe { list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST) };
        // SAFETY: compatible device and compiled shader, no class instances.
        unsafe { list.VSSetShader(&self.vs, None) };
        if let Some(effects) = &self.effects {
            effects.draw(list);
        }
        // SAFETY: state and list belong to self.device.
        unsafe { list.OMSetBlendState(&self.blend, None, u32::MAX) };
        // SAFETY: one finite nonzero viewport, copied during the call.
        unsafe { list.RSSetViewports(Some(&[viewport])) };
        // SAFETY: compatible device and compiled shader, no class instances.
        unsafe { list.PSSetShader(&self.ps, None) };
        // SAFETY: t0 is a live texture owned by this compositor.
        unsafe { list.PSSetShaderResources(0, Some(&[Some(upload.resource.clone())])) };
        // SAFETY: the three generated vertices require no vertex buffer.
        unsafe { list.Draw(3, 0) };
        let mut commands = None;
        // SAFETY: only called on our deferred context. Reset all bindings,
        // including references to the output, even across a window resize.
        unsafe { list.FinishCommandList(false, Some(&mut commands)) }.ok()?;
        // SAFETY: the caller holds the immediate context of the same device.
        unsafe { ctx.ExecuteCommandList(&commands?, true) };
        Some(())
    }
}

/// Owned by one movie, retained by draws already in flight. A TLS
/// destructor could otherwise release COM resources under DLL detach.
#[derive(Default)]
pub(crate) struct Pipeline {
    gpu: Mutex<Option<Compositor>>,
    comparisons: AtomicU32,
}

pub(crate) enum Presentation {
    Displayed,
    Reference(Reference),
    Original,
}

struct Target {
    target: ID3D11RenderTargetView,
    texture: ID3D11Texture2D,
    desc: D3D11_TEXTURE2D_DESC,
}

impl Target {
    fn bound(ctx: &ID3D11DeviceContext, viewport: Viewport) -> Option<Self> {
        let mut slot = [None];
        // SAFETY: a single output slot, no depth output requested.
        unsafe { ctx.OMGetRenderTargets(Some(&mut slot), None) };
        let [Some(target)] = slot else { return None };
        // SAFETY: the live target returns an owned resource reference.
        let resource = unsafe { target.GetResource() }.ok()?;
        let texture = resource.cast::<ID3D11Texture2D>().ok()?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: the output is a writable texture descriptor.
        unsafe { texture.GetDesc(&mut desc) };
        ((desc.Width, desc.Height) == viewport.dimensions()).then_some(Self {
            target,
            texture,
            desc,
        })
    }
}

/// # Safety
/// `context` is the render thread's live immediate context, exclusively
/// available to this call while the game has the movie target bound.
pub(crate) unsafe fn present(
    context: *mut c_void,
    viewport: Viewport,
    layer: &Layer,
    mode: RenderMode,
) -> Option<Presentation> {
    if mode == RenderMode::Compare {
        // The extra readbacks synchronize the GPU. Use a short sampling
        // window and leave all other frames entirely to the game.
        let n = layer.pipeline().comparisons.fetch_add(1, Ordering::Relaxed);
        if n > 900 || !n.is_multiple_of(60) {
            return Some(Presentation::Original);
        }
    }
    // SAFETY: borrow for this call only. The caller retains its COM reference.
    let ctx = unsafe { ID3D11DeviceContext::from_raw_borrowed(&context) }?;
    // SAFETY: the live context supplies a new owned device reference.
    let device = unsafe { ctx.GetDevice() }.ok()?;
    // SAFETY: query this live device before retaining its objects. The
    // movie can be released by a resource worker, so require a device
    // which permits concurrent COM calls.
    if unsafe { device.GetCreationFlags() } & D3D11_CREATE_DEVICE_SINGLETHREADED.0 != 0 {
        return None;
    }
    let output = Target::bound(ctx, viewport)?;
    let mut current = layer.pipeline().gpu.try_lock().ok()?;
    if current.as_ref().is_none_or(|p| p.device != device) {
        *current = Some(Compositor::new(device)?);
    }
    let gpu = current.as_mut()?;
    let result = match mode {
        RenderMode::Replace => gpu
            .draw(ctx, output.target, &layer.frame, layer.origin)
            .map(|_| Presentation::Displayed),
        RenderMode::Compare => {
            comparison::render(ctx, gpu, &output, layer, viewport).map(Presentation::Reference)
        }
    };
    if result.is_none() {
        // A failed FinishCommandList can retain bindings on the context.
        *current = None;
    }
    result
}
