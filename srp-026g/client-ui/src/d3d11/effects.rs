//! The scene is already in the render target. Use fixed-function
//! blending in the HUD's draw order. No scene
//! texture, back-buffer read or per-frame CPU image of the groups is needed.

use super::*;
use crate::{Effect, SceneBlend};

const SHADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/effect.dxbc"));

struct Pass {
    texture: Upload,
    blend: SceneBlend,
    parameters: ID3D11Buffer,
    viewport: D3D11_VIEWPORT,
}

impl Pass {
    fn new(device: &ID3D11Device, effect: &Effect) -> Option<Self> {
        let desc = D3D11_BUFFER_DESC {
            ByteWidth: 16,
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            ..Default::default()
        };
        let mut parameters = None;
        // SAFETY: one constant register, no initial data, writable COM output.
        unsafe { device.CreateBuffer(&desc, None, Some(&mut parameters)) }.ok()?;
        Some(Self {
            texture: Upload::new(device, &effect.source)?,
            blend: effect.blend(),
            parameters: parameters?,
            viewport: D3D11_VIEWPORT::default(),
        })
    }

    fn update(&mut self, ctx: &ID3D11DeviceContext, effect: &Effect) {
        self.texture.update(ctx, &effect.source);
        self.blend = effect.blend();
        let (x, y, w, h) = effect.rect();
        self.viewport = D3D11_VIEWPORT {
            TopLeftX: x,
            TopLeftY: y,
            Width: w,
            Height: h,
            MinDepth: 0.,
            MaxDepth: 1.,
        };
        let constants = [effect.opacity(), 0., 0., 0.];
        // SAFETY: parameters is exactly four floats. UpdateSubresource
        // copies them before returning. Buffers have no row or slice pitch.
        unsafe {
            ctx.UpdateSubresource(&self.parameters, 0, None, constants.as_ptr().cast(), 0, 0)
        };
    }
}

pub(super) struct Effects {
    sampler: ID3D11SamplerState,
    shader: ID3D11PixelShader,
    multiply: ID3D11BlendState,
    add: ID3D11BlendState,
    passes: Vec<Pass>,
}

impl Effects {
    pub fn new(device: &ID3D11Device) -> Option<Self> {
        let mut shader = None;
        // SAFETY: embedded ps_4_0 from composite.hlsl with no class linkage.
        unsafe { device.CreatePixelShader(SHADER, None, Some(&mut shader)) }.ok()?;
        let desc = D3D11_SAMPLER_DESC {
            Filter: D3D11_FILTER_MIN_MAG_LINEAR_MIP_POINT,
            AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
            MaxAnisotropy: 1,
            ComparisonFunc: D3D11_COMPARISON_NEVER,
            ..Default::default()
        };
        let mut sampler = None;
        // SAFETY: one mip, clamped normalized coordinates, writable output.
        unsafe { device.CreateSamplerState(&desc, Some(&mut sampler)) }.ok()?;
        Some(Self {
            shader: shader?,
            sampler: sampler?,
            multiply: Self::blend(device, SceneBlend::Multiply)?,
            add: Self::blend(device, SceneBlend::Add)?,
            passes: Vec::new(),
        })
    }

    fn blend(device: &ID3D11Device, mode: SceneBlend) -> Option<ID3D11BlendState> {
        let (source, destination) = match mode {
            SceneBlend::Multiply => (D3D11_BLEND_DEST_COLOR, D3D11_BLEND_INV_SRC_ALPHA),
            SceneBlend::Add => (D3D11_BLEND_ONE, D3D11_BLEND_ONE),
        };
        let mut desc = D3D11_BLEND_DESC::default();
        desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
            BlendEnable: true.into(),
            SrcBlend: source,
            DestBlend: destination,
            BlendOp: D3D11_BLEND_OP_ADD,
            SrcBlendAlpha: D3D11_BLEND_ZERO,
            DestBlendAlpha: D3D11_BLEND_ONE,
            BlendOpAlpha: D3D11_BLEND_OP_ADD,
            RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
        };
        let mut blend = None;
        // SAFETY: valid single-target factors, writable COM output.
        unsafe { device.CreateBlendState(&desc, Some(&mut blend)) }.ok()?;
        blend
    }

    pub fn prepare(
        &mut self,
        device: &ID3D11Device,
        ctx: &ID3D11DeviceContext,
        effects: &[Effect],
    ) -> Option<()> {
        self.passes.truncate(effects.len());
        for (i, effect) in effects.iter().enumerate() {
            if self
                .passes
                .get(i)
                .is_some_and(|p| p.texture.dimensions != effect.dimensions())
            {
                self.passes[i] = Pass::new(device, effect)?;
            } else if i == self.passes.len() {
                self.passes.push(Pass::new(device, effect)?);
            }
            self.passes[i].update(ctx, effect);
        }
        Some(())
    }

    /// The compositor has bound the output and full triangle vertex shader.
    pub fn draw(&self, list: &ID3D11DeviceContext) {
        // SAFETY: shader signature matches the same full triangle vertices.
        unsafe { list.PSSetShader(&self.shader, None) };
        // SAFETY: the sampler matches s0, copied for this list.
        unsafe { list.PSSetSamplers(0, Some(&[Some(self.sampler.clone())])) };
        for pass in &self.passes {
            let blend = match pass.blend {
                SceneBlend::Multiply => &self.multiply,
                SceneBlend::Add => &self.add,
            };
            // SAFETY: both immutable states belong to the list's device.
            unsafe { list.OMSetBlendState(blend, None, u32::MAX) };
            // SAFETY: the stage checked finite positive viewport bounds.
            unsafe { list.RSSetViewports(Some(&[pass.viewport])) };
            // SAFETY: the copied parameter buffer holds one whole register at b0.
            unsafe { list.PSSetConstantBuffers(0, Some(&[Some(pass.parameters.clone())])) };
            // SAFETY: t0 contains the pass's immutable source texture.
            unsafe { list.PSSetShaderResources(0, Some(&[Some(pass.texture.resource.clone())])) };
            // SAFETY: SV_VertexID supplies the positions of all three vertices.
            unsafe { list.Draw(3, 0) };
        }
    }
}
