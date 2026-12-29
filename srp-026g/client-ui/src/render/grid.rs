//! Scale9Grid on a bitmap skin or a vector frame. The outer strips retain
//! their authored size in the root's UI units. Only the centre stretches.
//! Round shared boundaries once to avoid cracks or blending a pixel twice.
#![forbid(unsafe_code)]

use super::target::Target;
use tiny_skia as sk;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Units(f32);

impl Units {
    pub const PIXELS: Self = Self(1.0);

    pub fn from_root(scale: f64) -> Self {
        if (0.01..=64.0).contains(&scale) {
            Self(scale as f32)
        } else {
            Self::PIXELS
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Band {
    lo: f32,
    hi: f32,
    scale: f32,
    offset: f32,
}

#[derive(Clone, Copy)]
struct Axis {
    source: [f32; 4],
    out: [f32; 4],
}

impl Axis {
    fn new(source: [f32; 4], scale: f32, offset: f32, units: Units) -> Self {
        let [a, b, c, d] = source;
        let lo = a * scale + offset;
        let hi = d * scale + offset;
        // A very small button may be narrower than both end caps. In
        // this case collapse the centre and shrink both ends equally.
        let cap = units.0.min((hi - lo) / ((b - a) + (d - c)));
        let out = [lo, lo + (b - a) * cap, hi - (d - c) * cap, hi];
        Self { source, out }
    }

    fn bands(self) -> [Option<Band>; 3] {
        let Self { source, out } = self;
        std::array::from_fn(|i| {
            let start = out[i].round();
            let end = out[i + 1].round();
            if start >= end {
                return None;
            }
            let stretch = (out[i + 1] - out[i]) / (source[i + 1] - source[i]);
            Some(Band {
                lo: start,
                hi: end,
                scale: stretch,
                offset: out[i] - source[i] * stretch,
            })
        })
    }
    fn map(self, value: f32) -> f32 {
        let i = if value <= self.source[1] {
            0
        } else if value >= self.source[2] {
            2
        } else {
            1
        };
        let fraction = (value - self.source[i]) / (self.source[i + 1] - self.source[i]);
        self.out[i] + fraction * (self.out[i + 1] - self.out[i])
    }
}

fn axes(
    bounds: sk::Rect,
    grid: sk::Rect,
    matrix: sk::Transform,
    units: Units,
) -> Option<(Axis, Axis)> {
    if matrix.has_skew()
        || matrix.sx <= 0.
        || matrix.sy <= 0.
        || ((matrix.sx - units.0).abs() < 0.001 && (matrix.sy - units.0).abs() < 0.001)
    {
        return None;
    }
    Some((
        Axis::new(
            [bounds.left(), grid.left(), grid.right(), bounds.right()],
            matrix.sx,
            matrix.tx,
            units,
        ),
        Axis::new(
            [bounds.top(), grid.top(), grid.bottom(), bounds.bottom()],
            matrix.sy,
            matrix.ty,
            units,
        ),
    ))
}

/// Every horizontal or vertical edge stays straight across the stretch
/// bands. Map its endpoints, keeping all contours in one path so the
/// original fill rule still cuts out holes. Decline diagonals and curves.
pub(super) fn project(
    path: &sk::Path,
    grid: sk::Rect,
    matrix: sk::Transform,
    units: Units,
) -> Option<sk::Path> {
    use sk::PathSegment::*;
    let (x, y) = axes(path.bounds(), grid, matrix, units)?;
    let mut output = sk::PathBuilder::new();
    let mut first = None;
    let mut previous = None;
    let edge = |a: sk::Point, b: sk::Point| a.x == b.x || a.y == b.y;
    for segment in path.segments() {
        match segment {
            MoveTo(p) => {
                if let (Some(a), Some(b)) = (previous, first)
                    && !edge(a, b)
                {
                    return None;
                }
                output.move_to(x.map(p.x), y.map(p.y));
                first = Some(p);
                previous = Some(p);
            }
            LineTo(p) if edge(previous?, p) => {
                output.line_to(x.map(p.x), y.map(p.y));
                previous = Some(p);
            }
            Close if edge(previous?, first?) => {
                output.close();
                previous = first;
            }
            _ => return None,
        }
    }
    edge(previous?, first?).then(|| output.finish())?
}

// A bitmap in local pixel units can have a constant centre. Include
// the neighbouring texels on every side because a bilinear sample can
// straddle the grid. Check the current tinted pixels on each draw,
// including after a BitmapData mutation.
pub(super) fn uniform_center(
    image: &sk::Pixmap,
    grid: sk::Rect,
    opacity: f32,
) -> Option<sk::Color> {
    let (left, top) = (grid.left().floor() - 1., grid.top().floor() - 1.);
    let (right, bottom) = (grid.right().ceil() + 1., grid.bottom().ceil() + 1.);
    if left < 0. || top < 0. || right > image.width() as f32 || bottom > image.height() as f32 {
        return None;
    }
    let stride = image.width() as usize;
    let first = top as usize * stride + left as usize;
    let pixel = image.pixels()[first];
    for y in top as usize..bottom as usize {
        let start = y * stride + left as usize;
        let end = y * stride + right as usize;
        if image.pixels()[start..end].iter().any(|&p| p != pixel) {
            return None;
        }
    }
    // Invert premultiplication in floating point. Rounding to an
    // intermediate straight RGBA8 colour can change translucent fills.
    let a = f32::from(pixel.alpha());
    if a == 0. {
        return Some(sk::Color::TRANSPARENT);
    }
    sk::Color::from_rgba(
        f32::from(pixel.red()) / a,
        f32::from(pixel.green()) / a,
        f32::from(pixel.blue()) / a,
        opacity * a / 255.,
    )
}

pub(super) fn paint(
    target: &mut Target<'_>,
    bounds: sk::Rect,
    grid: sk::Rect,
    matrix: sk::Transform,
    units: Units,
    paint: &sk::Paint<'_>,
    center: Option<sk::Color>,
) -> bool {
    let Some((x_axis, y_axis)) = axes(bounds, grid, matrix, units) else {
        return false;
    };
    let xs = x_axis.bands();
    for (row, y) in y_axis.bands().into_iter().enumerate() {
        let Some(y) = y else {
            continue;
        };
        for (col, x) in xs.into_iter().enumerate() {
            let Some(x) = x else {
                continue;
            };
            let Some(rect) = sk::Rect::from_ltrb(x.lo, y.lo, x.hi, y.hi) else {
                continue;
            };
            let mut paint = paint.clone();
            paint.anti_alias = false;
            if row == 1
                && col == 1
                && let Some(solid) = center
            {
                paint.set_color(solid);
                paint.force_hq_pipeline = true;
            } else {
                paint.shader.transform(sk::Transform::from_row(
                    x.scale, 0., 0., y.scale, x.offset, y.offset,
                ));
            }
            target.rect(rect, &paint, sk::Transform::identity());
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use sk::{
        ColorU8, FilterQuality, Paint, PathBuilder, Pattern, Pixmap, Rect, SpreadMode, Transform,
    };

    #[test]
    fn only_a_flat_centre_with_a_filter_margin_can_use_one_colour() {
        let grid = Rect::from_ltrb(2., 2., 5., 5.).unwrap();
        let bounds = Rect::from_ltrb(0., 0., 7., 7.).unwrap();
        let mut pixels = Pixmap::new(7, 7).unwrap();
        for row in 1..=5 {
            pixels.pixels_mut()[7 * row + 1..7 * row + 6]
                .fill(sk::PremultipliedColorU8::from_rgba(16, 17, 20, 243).unwrap());
        }
        let matrix = Transform::from_row(36.73, 0., 0., 11.84, 0.3, 0.87);
        for alpha in [1., 0.5078125, 0.] {
            let draw = Paint {
                shader: Pattern::new(
                    pixels.as_ref(),
                    SpreadMode::Pad,
                    FilterQuality::Bilinear,
                    alpha,
                    Transform::identity(),
                ),
                ..Default::default()
            };
            let render = |center| {
                let mut image = Pixmap::new(267, 87).unwrap();
                for (i, p) in image.pixels_mut().iter_mut().enumerate() {
                    *p = ColorU8::from_rgba(42, (i >> 4) as u8, 193, i as u8).premultiply();
                }
                assert!(paint(
                    &mut Target {
                        image: &mut image,
                        mask: None,
                        damage: None
                    },
                    bounds,
                    grid,
                    matrix,
                    Units::from_root(2.),
                    &draw,
                    center
                ));
                image
            };
            let constant = uniform_center(&pixels, grid, alpha).unwrap();
            let slow = render(None);
            let fast = render(Some(constant));
            let maximum = fast
                .data()
                .iter()
                .zip(slow.data())
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap();
            assert!(maximum <= 1, "flat fill changed a channel by {maximum}");
        }
        pixels.pixels_mut()[8] = sk::PremultipliedColorU8::TRANSPARENT;
        assert!(uniform_center(&pixels, grid, 1.).is_none());
        assert!(uniform_center(&pixels, Rect::from_ltrb(0.5, 2., 5., 5.).unwrap(), 1.).is_none());
    }

    #[test]
    fn coverage_of_every_band_is_disjoint_and_borders_survive_scaling() {
        let c = |v| ColorU8::from_rgba(v, 0, 0, 140).premultiply();
        let mut pattern = Pixmap::new(6, 6).unwrap();
        for (i, p) in pattern.pixels_mut().iter_mut().enumerate() {
            let v = if i % 6 == 0 || i / 6 == 0 {
                80
            } else if i % 6 == 5 || i / 6 == 5 {
                240
            } else {
                160
            };
            *p = c(v);
        }
        let bounds = Rect::from_xywh(0., 0., 6., 6.).unwrap();
        let grid = Rect::from_xywh(1., 1., 4., 4.).unwrap();
        let draw = Paint {
            shader: Pattern::new(
                pattern.as_ref(),
                SpreadMode::Pad,
                FilterQuality::Nearest,
                1.,
                Transform::identity(),
            ),
            ..Default::default()
        };
        let mut image = Pixmap::new(18, 18).unwrap();
        let matrix = Transform::from_row(3., 0., 0., 2.5, 0., 0.);
        assert!(paint(
            &mut Target {
                image: &mut image,
                mask: None,
                damage: None
            },
            bounds,
            grid,
            matrix,
            Units::from_root(2.),
            &draw,
            None
        ));
        for (i, p) in image.pixels().iter().enumerate() {
            let (x, y) = (i % 18, i / 18);
            let v = if y >= 15 {
                assert_eq!(p.alpha(), 0);
                continue;
            } else if x < 2 || y < 2 {
                80
            } else if x >= 16 || y >= 13 {
                240
            } else {
                160
            };
            assert_eq!(*p, c(v), "x {x}, y {y}");
        }
        let mut clipped = Pixmap::new(18, 18).unwrap();
        let mut mask = sk::Mask::new(18, 18).unwrap();
        mask.fill_path(
            &PathBuilder::from_rect(Rect::from_xywh(0., 0., 7., 6.).unwrap()),
            sk::FillRule::Winding,
            false,
            Transform::identity(),
        );
        assert!(paint(
            &mut Target {
                image: &mut clipped,
                mask: Some(&mask),
                damage: None
            },
            bounds,
            grid,
            matrix,
            Units::from_root(2.),
            &draw,
            None
        ));
        for (i, p) in clipped.pixels().iter().enumerate() {
            assert_eq!(p.alpha(), if i % 18 < 7 && i / 18 < 6 { 140 } else { 0 });
        }
    }

    #[test]
    fn stretched_frame_preserves_cutout_and_wont_warp_diagonals() {
        let mut frame = PathBuilder::new();
        frame.push_rect(Rect::from_xywh(0., 0., 60., 60.).unwrap());
        frame.push_rect(Rect::from_xywh(4., 3., 52., 53.).unwrap());
        let grid = Rect::from_xywh(15., 15., 30., 30.).unwrap();
        let matrix = Transform::from_scale(6., 10.);
        let path = project(&frame.finish().unwrap(), grid, matrix, Units::PIXELS).unwrap();
        let mut mask = sk::Mask::new(360, 600).unwrap();
        mask.fill_path(&path, sk::FillRule::EvenOdd, false, Transform::identity());
        for (i, &v) in mask.data().iter().enumerate() {
            let (x, y) = (i % 360, i / 360);
            assert_eq!(
                v,
                if (4..356).contains(&x) && (3..596).contains(&y) {
                    0
                } else {
                    255
                }
            );
        }
        let mut triangle = PathBuilder::new();
        triangle.move_to(0., 0.);
        triangle.line_to(0., 60.);
        triangle.line_to(60., 60.);
        triangle.close();
        assert!(project(&triangle.finish().unwrap(), grid, matrix, Units::PIXELS).is_none());
    }

    #[test]
    fn narrow_and_fractional_widths_share_edges() {
        for n in 1..=200 {
            let scale = n as f32 / 100.0;
            let [a, b, c] = Axis::new([0., 6., 112., 120.], scale, 0.25, Units::PIXELS).bands();
            let mut end = 0.;
            for piece in [a, b, c].into_iter().flatten() {
                assert_eq!(piece.lo, end);
                assert!(piece.scale > 0.);
                end = piece.hi;
            }
            assert_eq!(end, (scale * 120. + 0.25).round());
        }
    }
}
