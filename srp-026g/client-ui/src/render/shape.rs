//! Resolve paths, styles and bitmap references once at shape registration.
//! Flash geometry uses twips. Paths here use pixels, as do bitmap UVs.
use super::{Texture, bitmap::Brush};
use ruffle_core::swf::{
    self, ColorTransform, FillStyle, GradientSpread, LineCapStyle, LineJoinStyle, Twips,
};
use ruffle_render::{
    backend::{RenderBackend, ShapeHandleImpl},
    bitmap::BitmapSource,
    matrix::Matrix,
    shape_utils::{DistilledShape, DrawCommand, DrawPath, FillRule},
};
use tiny_skia as sk;

#[derive(Debug)]
pub(super) struct Shape {
    pub parts: Vec<Part>,
    pub grid: Option<Skin>,
    pub glyph: bool,
}
impl ShapeHandleImpl for Shape {}

#[derive(Debug, Clone, Copy)]
pub(super) enum Skin {
    Bitmap(sk::Rect),
    Frame(sk::Rect),
}

#[derive(Debug)]
pub(super) struct Part {
    pub path: sk::Path,
    pub geometry: Geometry,
    pub fill: Fill,
}

/// Rectangular bitmap fills can be drawn without a vector mask. Check
/// the actual closed perimeter, including holes and self-intersections.
pub(super) fn rectangle(path: &sk::Path) -> Option<sk::Rect> {
    use sk::PathSegment::*;
    let bounds = path.bounds();
    let mut segments = path.segments();
    let MoveTo(first) = segments.next()? else {
        return None;
    };
    let mut previous = first;
    let mut edges = 0;
    let mut corners = 0u8;
    for segment in segments.by_ref() {
        let next = match segment {
            LineTo(p) => p,
            Close => first,
            _ => return None,
        };
        if next == previous {
            continue;
        }
        if next.x != previous.x && next.y != previous.y {
            return None;
        }
        let right = next.x == bounds.right();
        let bottom = next.y == bounds.bottom();
        if (!right && next.x != bounds.left()) || (!bottom && next.y != bounds.top()) {
            return None;
        }
        corners |= 1 << (u8::from(right) + 2 * u8::from(bottom));
        edges += 1;
        previous = next;
    }
    (previous == first && edges == 4 && corners == 15).then_some(bounds)
}

#[derive(Debug)]
pub(super) enum Geometry {
    Area(sk::FillRule),
    Stroke(sk::Stroke),
}

#[derive(Debug)]
pub(super) enum Fill {
    Solid(swf::Color),
    Linear(swf::Gradient),
    Radial(swf::Gradient, f32),
    Bitmap {
        image: Texture,
        repeat: sk::SpreadMode,
        quality: sk::FilterQuality,
        transform: sk::Transform,
    },
}

pub(super) fn color(c: swf::Color) -> sk::Color {
    sk::Color::from_rgba8(c.r, c.g, c.b, c.a)
}

fn px(value: Twips) -> f32 {
    value.to_pixels() as f32
}

pub(super) fn matrix(m: Matrix) -> sk::Transform {
    sk::Transform::from_row(m.a, m.b, m.c, m.d, px(m.tx), px(m.ty))
}

pub(super) fn quality(smooth: bool) -> sk::FilterQuality {
    if smooth {
        sk::FilterQuality::Bilinear
    } else {
        sk::FilterQuality::Nearest
    }
}

impl Shape {
    pub fn new(
        shape: DistilledShape<'_>,
        source: &dyn BitmapSource,
        renderer: &mut dyn RenderBackend,
        guides: Option<sk::Rect>,
    ) -> Self {
        let mut parts = Vec::new();
        for path in shape.paths {
            let (commands, style, geometry, close) = match path {
                DrawPath::Fill {
                    style,
                    commands,
                    winding_rule,
                } => {
                    let rule = match winding_rule {
                        FillRule::EvenOdd => sk::FillRule::EvenOdd,
                        FillRule::NonZero => sk::FillRule::Winding,
                    };
                    (commands, style, Geometry::Area(rule), true)
                }
                DrawPath::Stroke {
                    style,
                    commands,
                    is_closed,
                } => {
                    let mut line = sk::Stroke {
                        width: px(style.width()),
                        line_cap: match style.start_cap() {
                            LineCapStyle::None => sk::LineCap::Butt,
                            LineCapStyle::Square => sk::LineCap::Square,
                            LineCapStyle::Round => sk::LineCap::Round,
                        },
                        ..Default::default()
                    };
                    line.line_join = match style.join_style() {
                        LineJoinStyle::Round => sk::LineJoin::Round,
                        LineJoinStyle::Bevel => sk::LineJoin::Bevel,
                        LineJoinStyle::Miter(limit) => {
                            line.miter_limit = limit.to_f32();
                            sk::LineJoin::Miter
                        }
                    };
                    (
                        commands,
                        style.fill_style(),
                        Geometry::Stroke(line),
                        is_closed,
                    )
                }
            };
            let mut builder = sk::PathBuilder::new();
            for cmd in commands {
                match cmd {
                    DrawCommand::MoveTo(p) => builder.move_to(px(p.x), px(p.y)),
                    DrawCommand::LineTo(p) => builder.line_to(px(p.x), px(p.y)),
                    DrawCommand::QuadraticCurveTo {
                        control: c,
                        anchor: p,
                    } => builder.quad_to(px(c.x), px(c.y), px(p.x), px(p.y)),
                    DrawCommand::CubicCurveTo {
                        control_a: a,
                        control_b: b,
                        anchor: p,
                    } => builder.cubic_to(px(a.x), px(a.y), px(b.x), px(b.y), px(p.x), px(p.y)),
                }
            }
            if close {
                builder.close();
            }
            let Some(path) = builder.finish() else {
                continue;
            };
            let fill = match style {
                FillStyle::Color(c) => Fill::Solid(*c),
                FillStyle::LinearGradient(g) => Fill::Linear(g.clone()),
                FillStyle::RadialGradient(g) => Fill::Radial(g.clone(), 0.),
                FillStyle::FocalGradient {
                    gradient,
                    focal_point,
                } => Fill::Radial(gradient.clone(), focal_point.to_f32()),
                FillStyle::Bitmap {
                    id,
                    matrix: m,
                    is_smoothed,
                    is_repeating,
                } => {
                    let Some(handle) = source.bitmap_handle(*id, renderer) else {
                        continue;
                    };
                    let Some(image) = Texture::from(&handle).cloned() else {
                        continue;
                    };
                    Fill::Bitmap {
                        image,
                        repeat: if *is_repeating {
                            sk::SpreadMode::Repeat
                        } else {
                            sk::SpreadMode::Pad
                        },
                        quality: quality(*is_smoothed),
                        transform: matrix((*m).into()).pre_scale(1. / 20., 1. / 20.),
                    }
                }
            };
            parts.push(Part {
                path,
                geometry,
                fill,
            });
        }
        let grid = guides.and_then(|g| {
            let [
                Part {
                    path,
                    geometry: Geometry::Area(_),
                    fill,
                },
            ] = parts.as_slice()
            else {
                return None;
            };
            let r = path.bounds();
            if r.left() >= g.left()
                || r.top() >= g.top()
                || r.right() <= g.right()
                || r.bottom() <= g.bottom()
            {
                return None;
            }
            match fill {
                Fill::Bitmap { .. } if rectangle(path).is_some() => Some(Skin::Bitmap(g)),
                Fill::Solid(_) if rectangle(path).is_none() => Some(Skin::Frame(g)),
                _ => None,
            }
        });
        // The AVM's swf_glyph_to_shape uses an anonymous, white,
        // non-zero winding shape. Drawing API shapes also use id 0.
        let glyph = shape.id == 0
            && matches!(
                parts.as_slice(),
                [Part {
                    fill: Fill::Solid(swf::Color::WHITE),
                    geometry: Geometry::Area(sk::FillRule::Winding),
                    ..
                }]
            );
        Self { parts, grid, glyph }
    }
}

/// A plain alpha change is common (fades) and needs no copy. Other colour
/// transforms act on straight channels before premultiplication.
pub(super) fn tinted<'a>(
    pixels: &'a sk::Pixmap,
    cx: &ColorTransform,
) -> (std::borrow::Cow<'a, sk::Pixmap>, f32) {
    if *cx
        == (ColorTransform {
            a_multiply: cx.a_multiply,
            ..ColorTransform::IDENTITY
        })
        && cx.a_multiply <= swf::Fixed8::ONE
    {
        return (
            std::borrow::Cow::Borrowed(pixels),
            cx.a_multiply.to_f32().max(0.),
        );
    }
    #[cfg(windows)]
    let _time = crate::trace::Work::Tint.begin();
    let mut copy = pixels.clone();
    for p in copy.pixels_mut() {
        let src = p.demultiply();
        let dst = cx
            * swf::Color {
                r: src.red(),
                g: src.green(),
                b: src.blue(),
                a: src.alpha(),
            };
        *p = sk::ColorU8::from_rgba(dst.r, dst.g, dst.b, dst.a).premultiply();
    }
    (std::borrow::Cow::Owned(copy), 1.)
}

impl Fill {
    pub fn paint(&self, cx: &ColorTransform, paint: impl FnOnce(Brush<'_>)) {
        match self {
            Self::Solid(c) => paint(Brush::Shader(sk::Shader::SolidColor(color(cx * *c)))),
            Self::Bitmap {
                image,
                repeat,
                quality,
                transform,
            } => {
                let pixels = image.snapshot();
                let (pixels, opacity) = tinted(&pixels, cx);
                paint(Brush::Bitmap {
                    image: &pixels,
                    opacity,
                    quality: *quality,
                    spread: *repeat,
                    transform: *transform,
                });
            }
            Self::Linear(g) | Self::Radial(g, _) => {
                let stops = g
                    .records
                    .iter()
                    .map(|record| {
                        sk::GradientStop::new(
                            f32::from(record.ratio) / 255.,
                            color(cx * record.color),
                        )
                    })
                    .collect();
                let spread = match g.spread {
                    GradientSpread::Pad => sk::SpreadMode::Pad,
                    GradientSpread::Repeat => sk::SpreadMode::Repeat,
                    GradientSpread::Reflect => sk::SpreadMode::Reflect,
                };
                let transform = matrix(g.matrix.into());
                // The authored gradient runs from -16384 to 16384 twips.
                const R: f32 = 16384. / 20.;
                let shader = if let Self::Radial(_, focal) = self {
                    sk::RadialGradient::new(
                        sk::Point::from_xy(*focal * R, 0.),
                        sk::Point::zero(),
                        R,
                        stops,
                        spread,
                        transform,
                    )
                } else {
                    sk::LinearGradient::new(
                        sk::Point::from_xy(-R, 0.),
                        sk::Point::from_xy(R, 0.),
                        stops,
                        spread,
                        transform,
                    )
                };
                if let Some(shader) = shader {
                    paint(Brush::Shader(shader));
                }
            }
        }
    }
}
