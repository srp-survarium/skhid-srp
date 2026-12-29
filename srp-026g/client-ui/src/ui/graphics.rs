//! Runtime paths used by the HUD, plates, progress bars, buttons and
//! repeating backgrounds. Freeze an outline only once it is painted.
//! Subsequent frames submit the same registered path and bitmap handles.
use super::*;
use geometry::Rect;
use ruffle_render::{
    backend::{RenderBackend, ShapeHandle},
    bitmap::{BitmapHandle, BitmapSize, BitmapSource},
    commands::{CommandHandler, CommandList},
    matrix::Matrix,
    shape_utils::{DistilledShape, DrawCommand, DrawPath, FillRule},
    transform::Transform,
};
use std::cell::OnceCell;
use swf::{Color, FillStyle, LineStyle, Point, Twips};

mod filters;
mod pixels;
pub(super) use pixels::Image;

type Position = Point<Twips>;

#[derive(Clone)]
enum Fill {
    Paint(FillStyle),
    Texture(FillStyle, BitmapHandle, BitmapSize),
}

impl Fill {
    fn style(&self) -> &FillStyle {
        match self {
            Self::Paint(s) | Self::Texture(s, ..) => s,
        }
    }
}

/// How a gradient's colours run over its box.
#[derive(Clone, Copy)]
pub(super) enum Gradient {
    /// From side to side.
    Linear,
    /// From the middle out.
    Radial,
}

/// A colour of a gradient, at 0 (its start) to 255.
pub(super) fn gradient_stop(at: f64, rgb: i32, alpha: f64) -> swf::GradientRecord {
    swf::GradientRecord {
        ratio: at as u8,
        color: color(rgb, alpha),
    }
}

impl Gradient {
    fn fill(self, matrix: Matrix, records: Vec<swf::GradientRecord>) -> Fill {
        let gradient = swf::Gradient {
            records,
            matrix: matrix.into(),
            spread: swf::GradientSpread::Pad,
            interpolation: swf::GradientInterpolation::Rgb,
        };
        Fill::Paint(match self {
            Self::Linear => FillStyle::LinearGradient(gradient),
            Self::Radial => FillStyle::RadialGradient(gradient),
        })
    }
}

struct Path {
    fill: Option<Fill>,
    line: Option<LineStyle>,
    points: Vec<DrawCommand>,
    bounds: Option<Rect>,
    handle: OnceCell<ShapeHandle>,
}

impl BitmapSource for Path {
    fn bitmap_size(&self, _: u16) -> Option<BitmapSize> {
        if let Some(Fill::Texture(_, _, size)) = &self.fill {
            Some(*size)
        } else {
            None
        }
    }

    fn bitmap_handle(&self, _: u16, _: &mut dyn RenderBackend) -> Option<BitmapHandle> {
        if let Some(Fill::Texture(_, handle, _)) = &self.fill {
            Some(handle.clone())
        } else {
            None
        }
    }
}

impl Path {
    fn extend(&mut self, point: Position) {
        let half = self
            .line
            .as_ref()
            .map_or(0., |s| s.width().to_pixels() * 0.5);
        let r = Rect {
            x: point.x.to_pixels(),
            y: point.y.to_pixels(),
            width: 0.,
            height: 0.,
        }
        .expand(half, half);
        self.bounds = Some(self.bounds.map_or(r, |prev| prev.union(r)));
    }

    fn register(&self, renderer: &mut dyn RenderBackend, bounds: Rect) -> ShapeHandle {
        let mut paths = Vec::with_capacity(2);
        if let Some(fill) = &self.fill {
            paths.push(DrawPath::Fill {
                style: fill.style(),
                commands: self.points.clone(),
                winding_rule: FillRule::EvenOdd,
            });
        }
        if let Some(line) = &self.line {
            paths.push(DrawPath::Stroke {
                style: line,
                commands: self.points.clone(),
                is_closed: self.points.first().map(DrawCommand::end_point)
                    == self.points.last().map(DrawCommand::end_point),
            });
        }
        let bounds = swf::Rectangle {
            x_min: Twips::from_pixels(bounds.x),
            y_min: Twips::from_pixels(bounds.y),
            x_max: Twips::from_pixels(bounds.right()),
            y_max: Twips::from_pixels(bounds.bottom()),
        };
        renderer.register_shape(
            DistilledShape {
                paths,
                shape_bounds: bounds,
                edge_bounds: bounds,
                id: 0,
            },
            self,
        )
    }
}

#[derive(Default)]
pub(super) struct Drawing {
    paths: Vec<Path>,
    fill: Option<Fill>,
    line: Option<LineStyle>,
    pen: Position,
    current: Option<usize>,
}

impl Drawing {
    pub(in crate::ui) fn bounds(&self) -> Option<Rect> {
        self.paths
            .iter()
            .filter_map(|path| path.bounds)
            .reduce(Rect::union)
    }

    pub(in crate::ui) fn hit(&self, x: f64, y: f64, matrix: Matrix) -> bool {
        use ruffle_render::shape_utils::{
            draw_command_fill_hit_test, draw_command_stroke_hit_test,
        };
        let point = Position::from_pixels(x, y);
        self.paths.iter().any(|path| {
            path.bounds.is_some_and(|bounds| bounds.contains(x, y))
                && ((path.fill.is_some()
                    && draw_command_fill_hit_test(&path.points, FillRule::EvenOdd, point))
                    || path.line.as_ref().is_some_and(|s| {
                        draw_command_stroke_hit_test(&path.points, s.width(), point, &matrix)
                    }))
        })
    }

    pub(in crate::ui) fn draw(
        &self,
        renderer: &mut dyn RenderBackend,
        list: &mut CommandList,
        transform: &Transform,
    ) {
        for path in &self.paths {
            if let Some(bounds) = path.bounds {
                let handle = path.handle.get_or_init(|| path.register(renderer, bounds));
                list.render_shape(handle.clone(), transform.clone());
            }
        }
    }

    pub(in crate::ui) fn begin_fill(&mut self, rgb: u32, alpha: f64) {
        self.paint(Some(Fill::Paint(FillStyle::Color(color(
            rgb as i32, alpha,
        )))));
    }

    /// `matrix` maps the gradient's own square to the drawing
    /// (`geometry::gradient_box`).
    pub(in crate::ui) fn begin_gradient(
        &mut self,
        gradient: Gradient,
        matrix: Matrix,
        stops: Vec<swf::GradientRecord>,
    ) {
        self.paint(Some(gradient.fill(matrix, stops)));
    }

    pub(in crate::ui) fn end_fill(&mut self) {
        self.paint(None);
    }

    fn paint(&mut self, fill: Option<Fill>) {
        self.current = None;
        self.fill = fill;
    }

    /// No stroke without a finite width.
    pub(in crate::ui) fn stroke(&mut self, width: f64, rgb: u32, alpha: f64) {
        self.current = None;
        self.line = width.is_finite().then(|| {
            LineStyle::new()
                .with_width(Twips::from_pixels(width.clamp(0., 255.)))
                .with_color(color(rgb as i32, alpha))
        });
    }

    pub(in crate::ui) fn move_to(&mut self, x: f64, y: f64) {
        self.add(DrawCommand::MoveTo(Position::from_pixels(x, y)));
    }

    pub(in crate::ui) fn line_to(&mut self, x: f64, y: f64) {
        self.add(DrawCommand::LineTo(Position::from_pixels(x, y)));
    }

    pub(in crate::ui) fn curve_to(&mut self, cx: f64, cy: f64, x: f64, y: f64) {
        self.add(DrawCommand::QuadraticCurveTo {
            control: Position::from_pixels(cx, cy),
            anchor: Position::from_pixels(x, y),
        });
    }

    pub(in crate::ui) fn circle(&mut self, x: f64, y: f64, radius: f64) {
        let side = 2. * radius;
        self.rectangle(
            Rect {
                x: x - radius,
                y: y - radius,
                width: side,
                height: side,
            },
            radius,
            radius,
        );
    }

    fn add(&mut self, cmd: DrawCommand) {
        let start = std::mem::replace(&mut self.pen, cmd.end_point());
        if self.fill.is_none() && self.line.is_none() {
            return;
        }
        let path = if let Some(index) = self.current {
            &mut self.paths[index]
        } else {
            if matches!(cmd, DrawCommand::MoveTo(_)) {
                return;
            }
            self.current = Some(self.paths.len());
            self.paths.push(Path {
                fill: self.fill.clone(),
                line: self.line.clone(),
                points: vec![DrawCommand::MoveTo(start)],
                bounds: None,
                handle: OnceCell::new(),
            });
            self.paths.last_mut().unwrap()
        };
        path.handle.take();
        if !matches!(cmd, DrawCommand::MoveTo(_)) {
            path.extend(start);
            path.extend(self.pen);
            if let DrawCommand::QuadraticCurveTo { control, .. } = cmd {
                path.extend(control);
            }
        }
        path.points.push(cmd);
    }

    pub(in crate::ui) fn rectangle(&mut self, r: Rect, rx: f64, ry: f64) {
        use DrawCommand::{LineTo, MoveTo, QuadraticCurveTo};
        let p = Position::from_pixels;
        let (x, y, right, bottom) = (r.x, r.y, r.right(), r.bottom());
        let (a, b) = (rx.min(r.width.abs() / 2.), ry.min(r.height.abs() / 2.));
        if a <= 0. || b <= 0. {
            self.add(MoveTo(p(x, y)));
            for end in [p(right, y), p(right, bottom), p(x, bottom), p(x, y)] {
                self.add(LineTo(end));
            }
            return;
        }
        // A rounded corner is two 45-degree quadratic arcs. Join the
        // diagonals in authored order, starting at the bottom right.
        // Quantize only the final points so hit testing sees the same
        // 1/20 pixel outline as paint.
        use std::f64::consts::{FRAC_1_SQRT_2 as D, SQRT_2};
        const T: f64 = SQRT_2 - 1.; // tangent of half the arc angle
        let (l, t, r, btm) = (x + a, y + b, right - a, bottom - b);
        self.add(MoveTo(p(r + a * D, btm + b * D)));
        for (start, end, outward, tangent) in [
            ((r, btm), (l, btm), (0., b), (-a, 0.)),
            ((l, btm), (l, t), (-a, 0.), (0., -b)),
            ((l, t), (r, t), (0., -b), (a, 0.)),
            ((r, t), (r, btm), (a, 0.), (0., b)),
        ] {
            let on_edge = |(x, y): (f64, f64), u: f64| {
                p(x + outward.0 + u * tangent.0, y + outward.1 + u * tangent.1)
            };
            self.add(QuadraticCurveTo {
                control: on_edge(start, -T),
                anchor: on_edge(start, 0.),
            });
            self.add(LineTo(on_edge(end, 0.)));
            self.add(QuadraticCurveTo {
                control: on_edge(end, T),
                anchor: p(
                    end.0 + (outward.0 + tangent.0) * D,
                    end.1 + (outward.1 + tangent.1) * D,
                ),
            });
        }
    }
}

fn bitmap_mapping(matrix: Matrix) -> swf::Matrix {
    let factor = swf::Fixed16::from(Twips::TWIPS_PER_PIXEL as i16);
    swf::Matrix::from(matrix) * swf::Matrix::scale(factor, factor)
}

fn color(rgb: i32, alpha: f64) -> Color {
    Color::from_rgb(rgb as u32, (alpha * 255.) as u8)
}

impl View {
    fn fill(&self, method: Name, args: &[V]) -> Reply<Option<Fill>> {
        let first = arg(args, 0);
        let flag = |i, default| args.get(i).map_or(default, |&v| self.truth(v));
        match method {
            "beginBitmapFill" => {
                let Some((handle, size)) = self.resolve_image(first)? else {
                    return Ok(None);
                };
                // Quantize in pixel space before converting the texture
                // mapping to twips. Doing this after scaling changes UVs.
                let m = bitmap_mapping(self.matrix(arg(args, 1)));
                Ok(Some(Fill::Texture(
                    FillStyle::Bitmap {
                        id: 1,
                        matrix: m,
                        is_repeating: flag(2, true),
                        is_smoothed: flag(3, false),
                    },
                    handle,
                    size,
                )))
            }
            "beginGradientFill" => {
                let mut records = Vec::new();
                let colors = self.items(arg(args, 1)).unwrap_or_default();
                let alphas = self.items(arg(args, 2)).unwrap_or_default();
                let ratios = self.items(arg(args, 3)).unwrap_or_default();
                for ((rgb, alpha), ratio) in colors.into_iter().zip(alphas).zip(ratios).take(15) {
                    records.push(gradient_stop(
                        self.number(ratio),
                        self.int(rgb),
                        self.number(alpha),
                    ));
                }
                if records.is_empty() {
                    return Ok(None);
                }
                let gradient = if self.describe(first).as_ref() == "radial" {
                    Gradient::Radial
                } else {
                    Gradient::Linear
                };
                Ok(Some(gradient.fill(self.matrix(arg(args, 4)), records)))
            }
            "beginFill" => Ok(Some(Fill::Paint(FillStyle::Color(color(
                self.int(first),
                args.get(1).map_or(1., |&v| self.number(v)),
            ))))),
            _ => Ok(None),
        }
    }

    pub(in crate::ui) fn graphics_method(&self, obj: V, method: Name, args: &[V]) -> Reply {
        let Body::Graphics(owner) = self
            .store
            .borrow()
            .node(obj.id().ok_or(Fault::Argument)?)
            .body
        else {
            return Err(Fault::Target);
        };
        let n = |i| self.number(arg(args, i));
        let update = |op: &mut dyn FnMut(&mut Drawing)| {
            self.update(owner, |d| {
                op(d.drawing.get_or_insert_with(Default::default))
            })
        };
        match method {
            "clear" => self.update(owner, |d| d.drawing = None)?,
            "beginBitmapFill" | "beginFill" | "beginGradientFill" | "endFill" => {
                let fill = self.fill(method, args)?;
                update(&mut |d| d.paint(fill.clone()))?;
            }
            "lineStyle" => {
                let rgb = self.int(arg(args, 1)) as u32;
                let alpha = args.get(2).map_or(1., |&v| self.number(v));
                update(&mut |d| d.stroke(n(0), rgb, alpha))?;
            }
            "moveTo" => update(&mut |d| d.move_to(n(0), n(1)))?,
            "lineTo" => update(&mut |d| d.line_to(n(0), n(1)))?,
            "curveTo" => update(&mut |d| d.curve_to(n(0), n(1), n(2), n(3)))?,
            "drawCircle" => update(&mut |d| d.circle(n(0), n(1), n(2)))?,
            "drawRect" | "drawRoundRect" | "drawEllipse" => {
                let (w, h) = (n(2), n(3));
                let rect = Rect {
                    x: n(0),
                    y: n(1),
                    width: w,
                    height: h,
                };
                let (a, b) = match method {
                    "drawRoundRect" => {
                        (n(4) / 2., if n(5).is_nan() { n(4) / 2. } else { n(5) / 2. })
                    }
                    "drawEllipse" => (w / 2., h / 2.),
                    _ => (0., 0.),
                };
                update(&mut |d| d.rectangle(rect, a, b))?;
            }
            _ => return Err(Fault::Argument),
        }
        Ok(Undefined)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_icon_is_a_pair_of_quadratics_per_corner() {
        let mut drawing = Drawing {
            fill: Some(Fill::Paint(FillStyle::Color(color(0xffffff, 0.5)))),
            ..Drawing::default()
        };
        drawing.rectangle(
            Rect {
                x: 5.,
                y: -1.,
                width: 8.,
                height: 8.,
            },
            4.,
            4.,
        );
        let path = &drawing.paths[0];
        let Some(Fill::Paint(FillStyle::Color(fill))) = &path.fill else {
            panic!("missing icon fill");
        };
        assert_eq!(fill.a, 127);
        assert_eq!(path.points.len(), 13);
        assert_eq!(path.points[0].end_point(), Position::from_pixels(11.8, 5.8));
        assert_eq!(
            path.points[0].end_point(),
            path.points.last().unwrap().end_point()
        );
        let DrawCommand::QuadraticCurveTo { control, anchor } = path.points[1] else {
            panic!("expected the lower right arc");
        };
        assert_eq!(control, Position::from_pixels(10.65, 7.));
        assert_eq!(anchor, Position::from_pixels(9., 7.));
    }

    #[test]
    fn moving_to_the_rooms_sidebar_leaves_no_stroke_at_the_window_origin() {
        let mut drawing = Drawing {
            line: Some(LineStyle::new().with_width(Twips::from_pixels(1.))),
            fill: Some(Fill::Paint(FillStyle::Color(Color::BLACK))),
            ..Drawing::default()
        };
        drawing.rectangle(
            Rect {
                x: 793.,
                y: 52.,
                width: 330.,
                height: 494.,
            },
            0.,
            0.,
        );
        let bounds = drawing.bounds().unwrap();
        assert_eq!((bounds.x, bounds.y), (792.5, 51.5));
        assert_eq!(drawing.paths.len(), 1);
        assert!(drawing.hit(800., 56., Matrix::IDENTITY));
        assert!(!drawing.hit(0., 0., Matrix::IDENTITY));
    }

    #[test]
    fn texture_scale_has_sixteen_fractional_bits_before_twip_conversion() {
        let mapping = bitmap_mapping(Matrix::scale(0.5434782, 0.6097561));
        assert_eq!(mapping.a.get(), 712_340);
        assert_eq!(mapping.d.get(), 799_200);
    }
}
