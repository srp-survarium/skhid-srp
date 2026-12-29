//! Display object caches and BitmapData use the same filter operations.
//! Work in associated alpha except for ColorMatrix, which is straight RGBA.

use ruffle_core::swf::{BlurFilter, GlowFilter};
use ruffle_render::{bitmap::PixelRegion, error::Error, filters::Filter};
use tiny_skia::{ColorU8, Pixmap};

use super::surface;

pub(super) fn supported(filter: &Filter) -> bool {
    matches!(
        filter,
        Filter::BlurFilter(_)
            | Filter::GlowFilter(_)
            | Filter::DropShadowFilter(_)
            | Filter::ColorMatrixFilter(_)
    )
}

pub(super) fn copy(
    source: &Pixmap,
    source_point: (u32, u32),
    size: (u32, u32),
    destination: &mut Pixmap,
    dest_point: (i32, i32),
    filter: &Filter,
) -> Option<PixelRegion> {
    // The VM marks the whole target dirty for applyFilter, even when only
    // part is copied. A subsequent readback has to start at (0, 0).
    let whole = PixelRegion::for_whole_size(destination.width(), destination.height());
    let mut dst = whole;
    let mut src = PixelRegion::for_whole_size(source.width(), source.height());
    dst.clamp_with_intersection(
        dest_point,
        (source_point.0 as i32, source_point.1 as i32),
        (size.0 as i32, size.1 as i32),
        &mut src,
    );
    if src.width() == 0 || src.height() == 0 {
        return Some(whole);
    }
    let rect = tiny_skia::IntRect::from_xywh(
        src.x_min as i32,
        src.y_min as i32,
        src.width(),
        src.height(),
    )?;
    let mut part = source.clone_rect(rect)?;
    apply(&mut part, filter).ok()?;
    let stride = destination.width() as usize;
    for (row, data) in part.pixels().chunks_exact(src.width() as usize).enumerate() {
        let start = (dst.y_min as usize + row) * stride + dst.x_min as usize;
        destination.pixels_mut()[start..start + data.len()].copy_from_slice(data);
    }
    Some(whole)
}

pub(super) fn apply(image: &mut Pixmap, filter: &Filter) -> Result<(), Error> {
    match filter {
        Filter::BlurFilter(settings) => blur(image, settings)?,
        Filter::GlowFilter(settings) => glow(image, settings, (0, 0))?,
        Filter::DropShadowFilter(shadow) => {
            let (sin, cos) = shadow.angle.to_f32().sin_cos();
            let distance = shadow.distance.to_f32();
            glow(
                image,
                &shadow.inner_glow_filter(),
                (
                    (distance * cos).round() as i32,
                    (distance * sin).round() as i32,
                ),
            )?;
        }
        Filter::ColorMatrixFilter(settings) => {
            let m = &settings.matrix;
            for pixel in image.pixels_mut() {
                let v = pixel.demultiply();
                let channel = |k: usize| {
                    (m[k] * v.red() as f32
                        + m[k + 1] * v.green() as f32
                        + m[k + 2] * v.blue() as f32
                        + m[k + 3] * v.alpha() as f32
                        + m[k + 4])
                        .round()
                        .clamp(0., 255.) as u8
                };
                *pixel = ColorU8::from_rgba(channel(0), channel(5), channel(10), channel(15))
                    .premultiply();
            }
        }
        _ => return Err(Error::Unimplemented("movie filter".into())),
    }
    Ok(())
}

fn glow(image: &mut Pixmap, settings: &GlowFilter, (dx, dy): (i32, i32)) -> Result<(), Error> {
    let mut halo = image.clone();
    blur(&mut halo, &settings.inner_blur_filter())?;
    let color = settings.color;
    let strength = settings.strength.to_f32();
    let composite = settings.composite_source() && !settings.is_knockout();
    let width = image.width() as i32;
    for (i, pixel) in image
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let x = i as i32 % width - dx;
        let y = i as i32 / width - dy;
        let mask = halo
            .pixel(x as u32, y as u32)
            .map_or(0., |p| p.alpha() as f32 / 255.);
        let a = pixel[3] as f32 / 255.;
        let inner = settings.is_inner();
        let coverage = if inner { 1. - mask } else { mask };
        let alpha = (coverage * strength).clamp(0., 1.) * (color.a as f32 / 255.);
        let amount = if inner {
            alpha * a
        } else if settings.is_knockout() || composite {
            alpha * (1. - a)
        } else {
            alpha
        };
        let keep = if !composite {
            0.
        } else if inner {
            1. - alpha
        } else {
            1.
        };
        for (dst, src) in pixel.iter_mut().zip([color.r, color.g, color.b, 255]) {
            *dst = (src as f32 * amount + *dst as f32 * keep).round() as u8;
        }
    }
    Ok(())
}

fn blur(image: &mut Pixmap, settings: &BlurFilter) -> Result<(), Error> {
    if settings.impotent() {
        return Ok(());
    }
    let mut scratch = surface(image.width(), image.height())?;
    for _ in 0..settings.num_passes() {
        for (size, vertical) in [
            (settings.blur_x.to_f32(), false),
            (settings.blur_y.to_f32(), true),
        ] {
            if size > 1. {
                pass(image, &mut scratch, size.min(255.), vertical);
                std::mem::swap(image, &mut scratch);
            }
        }
    }
    Ok(())
}

// A separable box blur with fractional edge texels. The running sum makes
// each pass linear in surface area, independent of the width of the glow.
fn pass(source: &Pixmap, destination: &mut Pixmap, size: f32, vertical: bool) {
    let width = source.width() as usize;
    let height = source.height() as usize;
    let radius = (size - 1.) * 0.5;
    let r = radius.floor() as usize;
    let edge = (radius.fract() * 256.).round() as u32;
    let weight = (2 * r as u32 + 1) * 256 + edge * 2;
    let (lines, count, step, line_step) = if vertical {
        (width, height, width, 1)
    } else {
        (height, width, 1, width)
    };
    let src = source.data();
    let dest = destination.data_mut();
    for line in 0..lines {
        let start = line * line_step;
        let mut sums = [0u32; 4];
        for i in 0..r.min(count) {
            for c in 0..4 {
                sums[c] += u32::from(src[(start + i * step) * 4 + c]);
            }
        }
        for i in 0..count {
            let index = (start + i * step) * 4;
            for c in 0..4 {
                let sample = |j| {
                    if j < count {
                        u32::from(src[(start + j * step) * 4 + c])
                    } else {
                        0
                    }
                };
                sums[c] += sample(i + r);
                let sides = sample(i.wrapping_sub(r + 1)) + sample(i + r + 1);
                dest[index + c] = ((256 * sums[c] + edge * sides + weight / 2) / weight) as u8;
                sums[c] -= sample(i.wrapping_sub(r));
            }
        }
    }
}
