//! Diagnostic render pass. Use the same target format, background and
//! device. Leave the live target untouched until the original game draws
//! this view. Only a numerical summary of the difference can leave here.
use super::*;
use crate::{Movie, trace};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM_SRGB,
    DXGI_FORMAT_B8G8R8X8_UNORM, DXGI_FORMAT_B8G8R8X8_UNORM_SRGB, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
};

/// No device, borrowed data or pointer into game memory survives a draw.
pub(crate) struct Reference {
    movie: Movie,
    area: D3D11_BOX,
    viewport: Viewport,
    format: DXGI_FORMAT,
    background: Vec<[u8; 4]>,
    pixels: Vec<[u8; 4]>,
}

fn region(layer: &Layer, size: Viewport) -> Option<D3D11_BOX> {
    let (width, height) = size.dimensions();
    let (w, h) = layer.frame.dimensions();
    let (x, y) = layer.origin;
    let left = x.max(0) as u32;
    let top = y.max(0) as u32;
    let right = ((x + w as i32).max(0) as u32).min(width);
    let bottom = ((y + h as i32).max(0) as u32).min(height);
    (left < right && top < bottom && (right - left) * (bottom - top) <= 3840 * 2160).then_some(
        D3D11_BOX {
            left,
            top,
            right,
            bottom,
            front: 0,
            back: 1,
        },
    )
}

pub(super) fn render(
    ctx: &ID3D11DeviceContext,
    gpu: &mut Compositor,
    output: &Target,
    layer: &Layer,
    viewport: Viewport,
) -> Option<Reference> {
    let area = region(layer, viewport)?;
    let mut view = D3D11_RENDER_TARGET_VIEW_DESC::default();
    // SAFETY: this live view owns its descriptor, copied into view.
    unsafe { output.target.GetDesc(&mut view) };
    // These are all four bytes per texel with alpha last. Average channel
    // error is invariant to the R/B order. Skip HDR and multisampled views.
    if !matches!(
        view.Format,
        DXGI_FORMAT_R8G8B8A8_UNORM
            | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB
            | DXGI_FORMAT_B8G8R8A8_UNORM
            | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB
            | DXGI_FORMAT_B8G8R8X8_UNORM
            | DXGI_FORMAT_B8G8R8X8_UNORM_SRGB
    ) || output.desc.SampleDesc.Count != 1
        || output.desc.ArraySize != 1
        || output.desc.MipLevels != 1
    {
        return None;
    }
    let desc = D3D11_TEXTURE2D_DESC {
        BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
        Usage: D3D11_USAGE_DEFAULT,
        MiscFlags: 0,
        CPUAccessFlags: 0,
        ..output.desc
    };
    let mut texture = None;
    // SAFETY: duplicate the live output's single 2D subresource.
    unsafe { gpu.device.CreateTexture2D(&desc, None, Some(&mut texture)) }.ok()?;
    let texture = texture?;
    let mut shadow = None;
    // SAFETY: same format and view as the caller, on our own texture.
    unsafe {
        gpu.device
            .CreateRenderTargetView(&texture, Some(&view), Some(&mut shadow))
    }
    .ok()?;
    // SAFETY: matching device, dimensions, format and sample count.
    unsafe { ctx.CopyResource(&texture, &output.texture) };
    let background = read(ctx, &gpu.device, &texture, view.Format, &area)?;
    gpu.draw(ctx, shadow?, &layer.frame, layer.origin)?;
    let pixels = read(ctx, &gpu.device, &texture, view.Format, &area)?;
    Some(Reference {
        movie: layer.kind,
        area,
        viewport,
        format: view.Format,
        background,
        pixels,
    })
}

/// Read only our layer texture and compare it to its immutable CPU
/// image. A correct upload also preserves *all* pixels outside the box.
pub(super) fn check_upload(
    ctx: &ID3D11DeviceContext,
    texture: &ID3D11Texture2D,
    frame: &Plane,
) -> Option<bool> {
    let (width, height) = frame.dimensions();
    let area = D3D11_BOX {
        right: width,
        bottom: height,
        back: 1,
        ..Default::default()
    };
    // SAFETY: this live immediate context has a device reference.
    let device = unsafe { ctx.GetDevice() }.ok()?;
    let pixels = read(ctx, &device, texture, DXGI_FORMAT_R8G8B8A8_UNORM, &area)?;
    Some(pixels.as_flattened() == frame.rgba())
}

fn read(
    ctx: &ID3D11DeviceContext,
    device: &ID3D11Device,
    texture: &ID3D11Texture2D,
    format: DXGI_FORMAT,
    area: &D3D11_BOX,
) -> Option<Vec<[u8; 4]>> {
    let width = area.right - area.left;
    let height = area.bottom - area.top;
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_STAGING,
        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
        ..Default::default()
    };
    let mut staging = None;
    // SAFETY: new read-only staging resource on the same device.
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut staging)) }.ok()?;
    let staging = staging?;
    // SAFETY: area is inside the source, with one matching destination.
    unsafe { ctx.CopySubresourceRegion(&staging, 0, 0, 0, 0, texture, 0, Some(area)) };
    let mut pixels = Vec::new();
    pixels.try_reserve_exact((width * height) as usize).ok()?;
    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    // SAFETY: subresource zero was just initialized by the copy.
    unsafe { ctx.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)) }.ok()?;
    for y in 0..height {
        // SAFETY: the supported format has four bytes per pixel, and
        // Map guarantees the entire pitched row until Unmap.
        let row = unsafe {
            std::slice::from_raw_parts(
                mapped
                    .pData
                    .cast::<u8>()
                    .add((y * mapped.RowPitch) as usize)
                    .cast::<[u8; 4]>(),
                width as usize,
            )
        };
        pixels.extend_from_slice(row);
    }
    // SAFETY: a successful Map above, with no row borrow outstanding.
    unsafe { ctx.Unmap(&staging, 0) };
    Some(pixels)
}

impl Reference {
    /// # Safety
    /// The caller borrows the immediate context of the same view until
    /// after the original renderer has finished its pass.
    pub(crate) unsafe fn compare(self, context: *mut c_void) -> Option<bool> {
        // SAFETY: immediate context exclusively held for the comparison.
        let ctx = unsafe { ID3D11DeviceContext::from_raw_borrowed(&context) }?;
        let output = Target::bound(ctx, self.viewport)?;
        let mut view = D3D11_RENDER_TARGET_VIEW_DESC::default();
        // SAFETY: descriptor output is writable.
        unsafe { output.target.GetDesc(&mut view) };
        if view.Format != self.format
            || output.desc.SampleDesc.Count != 1
            || output.desc.MipLevels != 1
            || output.desc.ArraySize != 1
        {
            return None;
        }
        // SAFETY: the live context supplies a device reference.
        let device = unsafe { ctx.GetDevice() }.ok()?;
        let actual = read(ctx, &device, &output.texture, self.format, &self.area)?;
        let stats =
            crate::difference::Difference::measure(&self.background, &actual, &self.pixels)?;
        trace::difference(self.movie, &stats);
        if stats.large >= 32 && trace::align() {
            let width = (self.area.right - self.area.left) as usize;
            let offsets = crate::difference::alignment::measure(
                &self.background,
                &actual,
                &self.pixels,
                width,
            );
            trace::offsets(self.movie, &offsets);
        }
        Some(stats.peak == 0)
    }
}
