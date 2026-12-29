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

    fn rectangle(&mut self, r: Rect, rx: f64, ry: f64) {
        use DrawCommand::{CubicCurveTo, LineTo, MoveTo};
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
        // Standard cubic approximation to a quarter of an ellipse.
        let (ca, cb) = (a * 0.44771525, b * 0.44771525);
        self.add(MoveTo(p(x + a, y)));
        for (start, control_a, control_b, anchor) in [
            (
                p(right - a, y),
                p(right - ca, y),
                p(right, y + cb),
                p(right, y + b),
            ),
            (
                p(right, bottom - b),
                p(right, bottom - cb),
                p(right - ca, bottom),
                p(right - a, bottom),
            ),
            (
                p(x + a, bottom),
                p(x + ca, bottom),
                p(x, bottom - cb),
                p(x, bottom - b),
            ),
            (p(x, y + b), p(x, y + cb), p(x + ca, y), p(x + a, y)),
        ] {
            if start != self.pen {
                self.add(LineTo(start));
            }
            self.add(CubicCurveTo {
                control_a,
                control_b,
                anchor,
            });
        }
    }
}

fn color(rgb: i32, alpha: f64) -> Color {
    Color::from_rgb(rgb as u32, (alpha.clamp(0., 1.) * 255.).round() as u8)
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
                let m = self.matrix(arg(args, 1)) * Matrix::scale(20., 20.);
                Ok(Some(Fill::Texture(
                    FillStyle::Bitmap {
                        id: 1,
                        matrix: m.into(),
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
                    records.push(swf::GradientRecord {
                        ratio: self.number(ratio) as u8,
                        color: color(self.int(rgb), self.number(alpha)),
                    });
                }
                if records.is_empty() {
                    return Ok(None);
                }
                let g = swf::Gradient {
                    records,
                    matrix: self.matrix(arg(args, 4)).into(),
                    spread: swf::GradientSpread::Pad,
                    interpolation: swf::GradientInterpolation::Rgb,
                };
                Ok(Some(Fill::Paint(
                    if self.describe(first).as_ref() == "radial" {
                        FillStyle::RadialGradient(g)
                    } else {
                        FillStyle::LinearGradient(g)
                    },
                )))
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
        let p = |i| Position::from_pixels(n(i), n(i + 1));
        let update = |op: &mut dyn FnMut(&mut Drawing)| {
            self.update(owner, |d| {
                op(d.drawing.get_or_insert_with(Default::default))
            })
        };
        match method {
            "clear" => self.update(owner, |d| d.drawing = None)?,
            "beginBitmapFill" | "beginFill" | "beginGradientFill" | "endFill" => {
                let fill = self.fill(method, args)?;
                update(&mut |d| {
                    d.current = None;
                    d.fill = fill.clone();
                })?;
            }
            "lineStyle" => {
                let width = n(0);
                let line = width.is_finite().then(|| {
                    LineStyle::new()
                        .with_width(Twips::from_pixels(width.clamp(0., 255.)))
                        .with_color(color(
                            self.int(arg(args, 1)),
                            args.get(2).map_or(1., |&v| self.number(v)),
                        ))
                });
                update(&mut |d| {
                    d.current = None;
                    d.line = line.clone();
                })?;
            }
            "moveTo" | "lineTo" | "curveTo" => {
                let command = match method {
                    "moveTo" => DrawCommand::MoveTo(p(0)),
                    "lineTo" => DrawCommand::LineTo(p(0)),
                    _ => DrawCommand::QuadraticCurveTo {
                        control: p(0),
                        anchor: p(2),
                    },
                };
                update(&mut |d| d.add(command.clone()))?;
            }
            "drawRect" | "drawRoundRect" | "drawEllipse" | "drawCircle" => {
                let (x, y, w, h) = (n(0), n(1), n(2), n(3));
                let mut rect = Rect {
                    x,
                    y,
                    width: w,
                    height: h,
                };
                let (a, b) = match method {
                    "drawRoundRect" => {
                        (n(4) / 2., if n(5).is_nan() { n(4) / 2. } else { n(5) / 2. })
                    }
                    "drawCircle" => {
                        rect = Rect {
                            x: x - w,
                            y: y - w,
                            width: 2. * w,
                            height: 2. * w,
                        };
                        (w, w)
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
