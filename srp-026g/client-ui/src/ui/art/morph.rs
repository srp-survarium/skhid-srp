//! Interpolate the paired paths from DefineMorphShape at the ratio of
//! the placement. Straight segments may become curves and vice versa.
use super::Rect;
use swf::{
    Color, DefineMorphShape, FillStyle, Fixed16, Matrix, Point, PointDelta, Shape, ShapeRecord,
    Twips,
};

struct Position(f64);

impl Position {
    fn new(ratio: u16) -> Self {
        Self(f64::from(ratio) / 65535.)
    }
    fn between(&self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.0
    }
    fn twips(&self, a: Twips, b: Twips) -> Twips {
        Twips::new(self.between(a.get().into(), b.get().into()).round() as i32)
    }
    fn delta(&self, a: PointDelta<Twips>, b: PointDelta<Twips>) -> PointDelta<Twips> {
        PointDelta {
            dx: self.twips(a.dx, b.dx),
            dy: self.twips(a.dy, b.dy),
        }
    }
    fn color(&self, a: Color, b: Color) -> Color {
        let c = |x: u8, y: u8| self.between(x.into(), y.into()).round() as u8;
        Color {
            r: c(a.r, b.r),
            g: c(a.g, b.g),
            b: c(a.b, b.b),
            a: c(a.a, b.a),
        }
    }
    fn matrix(&self, a: Matrix, b: Matrix) -> Matrix {
        let f = |x: Fixed16, y: Fixed16| Fixed16::from_f64(self.between(x.to_f64(), y.to_f64()));
        Matrix {
            a: f(a.a, b.a),
            b: f(a.b, b.b),
            c: f(a.c, b.c),
            d: f(a.d, b.d),
            tx: self.twips(a.tx, b.tx),
            ty: self.twips(a.ty, b.ty),
        }
    }

    fn fill(&self, a: &FillStyle, b: &FillStyle) -> FillStyle {
        use FillStyle::*;
        let mut fill = a.clone();
        match (&mut fill, b) {
            (Color(x), Color(y)) => *x = self.color(*x, *y),
            (LinearGradient(x), LinearGradient(y))
            | (RadialGradient(x), RadialGradient(y))
            | (FocalGradient { gradient: x, .. }, FocalGradient { gradient: y, .. }) => {
                x.matrix = self.matrix(x.matrix, y.matrix);
                for (p, q) in x.records.iter_mut().zip(&y.records) {
                    p.color = self.color(p.color, q.color);
                    p.ratio = self.between(p.ratio.into(), q.ratio.into()).round() as u8;
                }
            }
            (Bitmap { matrix: x, .. }, Bitmap { matrix: y, .. }) => *x = self.matrix(*x, *y),
            _ => {}
        }
        fill
    }

    fn bounds(
        &self,
        a: &swf::Rectangle<Twips>,
        b: &swf::Rectangle<Twips>,
    ) -> swf::Rectangle<Twips> {
        swf::Rectangle {
            x_min: self.twips(a.x_min, b.x_min),
            y_min: self.twips(a.y_min, b.y_min),
            x_max: self.twips(a.x_max, b.x_max),
            y_max: self.twips(a.y_max, b.y_max),
        }
    }
}

fn curve(edge: &ShapeRecord) -> Option<(PointDelta<Twips>, PointDelta<Twips>)> {
    match edge {
        ShapeRecord::StraightEdge { delta } => {
            let first = PointDelta {
                dx: Twips::new(delta.dx.get() / 2),
                dy: Twips::new(delta.dy.get() / 2),
            };
            Some((
                first,
                PointDelta {
                    dx: delta.dx - first.dx,
                    dy: delta.dy - first.dy,
                },
            ))
        }
        ShapeRecord::CurvedEdge {
            control_delta,
            anchor_delta,
        } => Some((*control_delta, *anchor_delta)),
        ShapeRecord::StyleChange(_) => None,
    }
}

pub(super) fn bounds(m: &DefineMorphShape, ratio: u16) -> Rect {
    Rect::from_swf(&Position::new(ratio).bounds(&m.start.shape_bounds, &m.end.shape_bounds))
}

pub(super) fn at(m: &DefineMorphShape, ratio: u16) -> Shape {
    use ShapeRecord::*;
    let (a, b) = (&m.start, &m.end);
    let at = Position::new(ratio);
    let mut path = Vec::with_capacity(a.shape.len());
    let mut other = b.shape.iter().peekable();
    for edge in &a.shape {
        match edge {
            StyleChange(start) => {
                let mut data = start.clone();
                if let Some(from) = start.move_to
                    && let Some(StyleChange(end)) = other.peek()
                    && let Some(to) = end.move_to
                {
                    data.move_to = Some(Point::new(at.twips(from.x, to.x), at.twips(from.y, to.y)));
                    other.next();
                }
                path.push(StyleChange(data));
            }
            _ => {
                let Some(end) = other.find(|e| !matches!(e, StyleChange(_))) else {
                    break;
                };
                if let (StraightEdge { delta: x }, StraightEdge { delta: y }) = (edge, end) {
                    path.push(StraightEdge {
                        delta: at.delta(*x, *y),
                    });
                } else if let (Some((x, y)), Some((u, v))) = (curve(edge), curve(end)) {
                    path.push(CurvedEdge {
                        control_delta: at.delta(x, u),
                        anchor_delta: at.delta(y, v),
                    });
                }
            }
        }
    }
    let fill_styles = a
        .fill_styles
        .iter()
        .zip(&b.fill_styles)
        .map(|(x, y)| at.fill(x, y))
        .collect();
    let line_styles = a
        .line_styles
        .iter()
        .zip(&b.line_styles)
        .map(|(x, y)| {
            x.clone()
                .with_width(at.twips(x.width(), y.width()))
                .with_fill_style(at.fill(x.fill_style(), y.fill_style()))
        })
        .collect();
    Shape {
        version: 4,
        id: m.id,
        shape_bounds: at.bounds(&a.shape_bounds, &b.shape_bounds),
        edge_bounds: at.bounds(&a.edge_bounds, &b.edge_bounds),
        flags: swf::ShapeFlag::from_bits_truncate(m.flags.bits()),
        styles: swf::ShapeStyles {
            fill_styles,
            line_styles,
        },
        shape: path,
    }
}
