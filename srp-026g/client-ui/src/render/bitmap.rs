//! The image and rectangular bitmap-fill paths share the same source
//! coordinates. The vector rasterizer antialiases the outer edge. Inside
//! the rectangle reuse the horizontal samples on every destination row.
#![forbid(unsafe_code)]

use super::{Region, grid, target::Target};
use tiny_skia as sk;

#[derive(Clone)]
pub(super) enum Brush<'a> {
    Shader(sk::Shader<'a>),
    Bitmap {
        image: &'a sk::Pixmap,
        opacity: f32,
        quality: sk::FilterQuality,
        spread: sk::SpreadMode,
        transform: sk::Transform,
    },
}

impl<'a> Brush<'a> {
    pub fn center(&self, grid: sk::Rect) -> Option<sk::Color> {
        match self {
            Self::Bitmap {
                image,
                opacity,
                transform,
                ..
            } if transform.is_identity() => grid::uniform_center(image, grid, *opacity),
            _ => None,
        }
    }

    pub fn paint(self) -> sk::Paint<'a> {
        let shader = match self {
            Self::Shader(shader) => shader,
            Self::Bitmap {
                image,
                opacity,
                quality,
                spread,
                transform,
            } => sk::Pattern::new(image.as_ref(), spread, quality, opacity, transform),
        };
        sk::Paint {
            shader,
            ..Default::default()
        }
    }

    /// The picture at its full strength, and the strength it is wanted in,
    /// when that is less.
    pub fn faded(&self) -> Option<(Self, f32)> {
        match self {
            Self::Bitmap { opacity, .. } if *opacity < 1. => {
                let mut full = self.clone();
                if let Self::Bitmap { opacity, .. } = &mut full {
                    *opacity = 1.;
                }
                Some((full, *opacity))
            }
            _ => None,
        }
    }

    pub fn try_rect(&self, target: &mut Target<'_>, rect: sk::Rect, matrix: sk::Transform) -> bool {
        let Self::Bitmap {
            image,
            opacity,
            quality: sk::FilterQuality::Bilinear,
            spread: sk::SpreadMode::Pad,
            transform,
        } = self
        else {
            return false;
        };
        let m = matrix.pre_concat(*transform);
        if *opacity != 1.
            || m.has_skew()
            || m.sx <= 0.
            || m.sy <= 0.
            || (m.sx == 1. && m.sy == 1.)
            || matrix.has_skew()
            || matrix.sx <= 0.
            || matrix.sy <= 0.
        {
            return false;
        }
        let Some(inverse) = m.invert() else {
            return false;
        };
        let Some(bounds) = visible(rect, matrix, target.image.width(), target.image.height())
        else {
            return false;
        };
        let interior = Region {
            left: bounds.left().ceil() as usize,
            top: bounds.top().ceil() as usize,
            right: bounds.right().floor() as usize,
            bottom: bounds.bottom().floor() as usize,
        };
        // Choose a path using the complete draw, independent of damage.
        if interior.empty()
            || (interior.right - interior.left) * (interior.bottom - interior.top) < 2048
        {
            return false;
        }
        let area = target.damage.map_or(interior, |clip| interior.within(clip));
        // A whole-pixel hole keeps the edge and interior disjoint even
        // for masks and translucent textures. A repaint entirely inside
        // the hole can skip the outside pass.
        if target.damage != Some(area) {
            let Some(inner) = sk::Rect::from_ltrb(
                interior.left as f32,
                interior.top as f32,
                interior.right as f32,
                interior.bottom as f32,
            ) else {
                return false;
            };
            if inner != bounds {
                let mut edge = sk::PathBuilder::new();
                edge.push_rect(bounds);
                edge.push_rect(inner);
                let Some(edge) = edge.finish() else {
                    return false;
                };
                let mut paint = self.clone().paint();
                paint.shader.transform(matrix);
                target.image.fill_path(
                    &edge,
                    &paint,
                    sk::FillRule::EvenOdd,
                    sk::Transform::identity(),
                    target.mask,
                );
            }
        }
        if !area.empty() {
            #[cfg(windows)]
            let _time = crate::trace::Work::Resample.begin();
            draw(target, image, area, inverse);
        }
        true
    }
}

fn visible(rect: sk::Rect, matrix: sk::Transform, w: u32, h: u32) -> Option<sk::Rect> {
    let area = sk::Rect::from_ltrb(
        rect.left() * matrix.sx + matrix.tx,
        rect.top() * matrix.sy + matrix.ty,
        rect.right() * matrix.sx + matrix.tx,
        rect.bottom() * matrix.sy + matrix.ty,
    )?;
    area.intersect(&sk::Rect::from_xywh(0., 0., w as f32, h as f32)?)
}

#[derive(Clone, Copy)]
struct Sample {
    a: usize,
    b: usize,
    t: f32,
}

impl Sample {
    // Map pixel centres and pad by extending the outer texel.
    fn new(position: usize, scale: f32, offset: f32, size: usize) -> Self {
        let p = ((position as f32 + 0.5) * scale + offset - 0.5).clamp(0., (size - 1) as f32);
        let a = p as usize;
        Self {
            a,
            b: (a + 1).min(size - 1),
            t: p - a as f32,
        }
    }
}

type Pixel = [u8; 4];

#[inline(always)]
fn mix(left: Pixel, right: Pixel, t: f32) -> [f32; 4] {
    std::array::from_fn(|i| f32::from(left[i]) * (1. - t) + f32::from(right[i]) * t)
}

fn draw(target: &mut Target<'_>, image: &sk::Pixmap, area: Region, inverse: sk::Transform) {
    let w = image.width() as usize;
    let h = image.height() as usize;
    let stride = target.image.width() as usize;
    let input = image.data().as_chunks::<4>().0;
    let pixels = target.image.data_mut().as_chunks_mut::<4>().0;
    let columns: Vec<_> = (area.left..area.right)
        .map(|x| Sample::new(x, inverse.sx, inverse.tx, w))
        .collect();
    for y in area.top..area.bottom {
        let v = Sample::new(y, inverse.sy, inverse.ty, h);
        let upper = &input[v.a * w..(v.a + 1) * w];
        let lower = &input[v.b * w..(v.b + 1) * w];
        let span = y * stride + area.left..y * stride + area.right;
        let mask = target.mask.map(|m| &m.data()[span.clone()]);
        for (index, (dest, x)) in pixels[span].iter_mut().zip(&columns).enumerate() {
            let weight = mask.map_or(1., |row| f32::from(row[index]) * (1. / 255.));
            if weight == 0. {
                continue;
            }
            let top = mix(upper[x.a], upper[x.b], x.t);
            let bottom = mix(lower[x.a], lower[x.b], x.t);
            let src: [f32; 4] =
                std::array::from_fn(|i| (top[i] * (1. - v.t) + bottom[i] * v.t) * weight);
            let remaining = 1. - src[3] * (1. / 255.);
            *dest = std::array::from_fn(|i| (src[i] + f32::from(dest[i]) * remaining + 0.5) as u8);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sk::{ColorU8, FilterQuality, Mask, Pixmap, Rect, SpreadMode, Transform};

    fn image(w: u32, h: u32, seed: u32) -> Pixmap {
        let mut pixels = Pixmap::new(w, h).unwrap();
        let mut state = seed;
        for pixel in pixels.pixels_mut() {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let [r, g, b, a] = state.to_le_bytes();
            *pixel = ColorU8::from_rgba(r, g, b, a).premultiply();
        }
        pixels
    }

    fn bitmap(image: &Pixmap, transform: Transform) -> Brush<'_> {
        Brush::Bitmap {
            image,
            opacity: 1.,
            quality: FilterQuality::Bilinear,
            spread: SpreadMode::Pad,
            transform,
        }
    }

    #[test]
    fn bilinear_rects_follow_reference_pixel_centres_masks_and_damage() {
        let size = (173, 137);
        let source = image(96, 80, 71);
        let background = image(size.0, size.1, 47);
        let mut mask = Mask::new(size.0, size.1).unwrap();
        for (i, p) in mask.data_mut().iter_mut().enumerate() {
            *p = (i * 17) as u8;
        }
        let rect = Rect::from_xywh(0., 0., 96., 80.).unwrap();
        let repaint = Region {
            left: 32,
            top: 32,
            right: 128,
            bottom: 112,
        };
        for matrix in [
            Transform::from_row(2., 0., 0., 1.5, -5., 7.),
            Transform::from_row(0.75, 0., 0., 0.625, 37., 19.),
            Transform::from_row(1.5, 0., 0., 1., 0., 0.),
            Transform::from_row(4., 0., 0., 3., -72., -61.),
            Transform::from_row(1.25, 0., 0., 1.5, 0.25, 0.),
            Transform::from_row(0.7, 0., 0., 1.36, 16.8, 24.11),
            Transform::from_row(1.05, 0., 0., 1.25, -5.33, 50.03),
            Transform::from_row(1.55, 0., 0., 0.94, 12.02, 0.76),
        ] {
            for uv in [
                Transform::identity(),
                Transform::from_row(1.25, 0., 0., 1., -3.5, 2.1),
            ] {
                for clip in [None, Some(&mask)] {
                    let mut reference = background.clone();
                    reference.fill_rect(rect, &bitmap(&source, uv).paint(), matrix, clip);
                    let render = |damage| {
                        let mut pixels = background.clone();
                        let mut target = Target {
                            image: &mut pixels,
                            mask: clip,
                            damage,
                        };
                        assert!(bitmap(&source, uv).try_rect(&mut target, rect, matrix));
                        pixels
                    };
                    let full = render(None);
                    let partial = render(Some(repaint));
                    let largest = full
                        .data()
                        .iter()
                        .zip(reference.data())
                        .map(|(a, b)| a.abs_diff(*b))
                        .max()
                        .unwrap();
                    assert!(
                        largest <= 1,
                        "channel difference {largest} at {matrix:?} {uv:?}, masked {}",
                        clip.is_some()
                    );
                    for (i, (a, b)) in full.pixels().iter().zip(partial.pixels()).enumerate() {
                        let (x, y) = (i % size.0 as usize, i / size.0 as usize);
                        let inside = (repaint.left..repaint.right).contains(&x)
                            && (repaint.top..repaint.bottom).contains(&y);
                        if inside {
                            assert_eq!(a, b);
                        }
                        assert!(
                            a.red() <= a.alpha() && a.green() <= a.alpha() && a.blue() <= a.alpha()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn skewed_and_unscaled_images_stay_with_the_vector_rasterizer() {
        let source = image(96, 80, 5);
        let mut pixels = image(192, 160, 1);
        let before = pixels.clone();
        let rect = Rect::from_xywh(0., 0., 96., 80.).unwrap();
        for matrix in [
            Transform::identity(),
            Transform::from_translate(0.25, 0.),
            Transform::from_row(1.25, 0., 0.1, 1.5, 2., 0.),
            Transform::from_scale(-2., 2.),
        ] {
            let mut target = Target {
                image: &mut pixels,
                mask: None,
                damage: None,
            };
            assert!(!bitmap(&source, Transform::identity()).try_rect(&mut target, rect, matrix));
        }
        assert!(pixels.data() == before.data());
    }
}
