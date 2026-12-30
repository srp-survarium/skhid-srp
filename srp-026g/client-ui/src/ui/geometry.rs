//! Widget coordinates and measurements are pixels. Authored transforms
//! round their translations to twips only at the display-list boundary.
use super::*;
use ruffle_render::matrix::Matrix;
use swf::{ColorTransform, Fixed8, Twips};

/// The displayed cursor and a control's mouseX/mouseY share the same
/// integer device point. Keep raw pointer movement for drag and hit tests.
pub(crate) struct PointerPixel(swf::Point<Twips>);

impl PointerPixel {
    pub(crate) fn at(x: f64, y: f64) -> Self {
        Self(Matrix::TWIPS_TO_PIXELS * swf::Point::from_pixels(x, y))
    }

    pub(crate) fn coordinates(self) -> (i32, i32) {
        (self.0.x.get(), self.0.y.get())
    }

    pub(super) fn local(self, world: Matrix) -> (f64, f64) {
        let Some(inverse) = (Matrix::TWIPS_TO_PIXELS * world).inverse() else {
            return (0., 0.);
        };
        let local = inverse * self.0;
        (local.x.to_pixels(), local.y.to_pixels())
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub(super) struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub(super) fn project(m: Matrix, x: f64, y: f64) -> (f64, f64) {
    (
        f64::from(m.a) * x + f64::from(m.c) * y + m.tx.to_pixels(),
        f64::from(m.b) * x + f64::from(m.d) * y + m.ty.to_pixels(),
    )
}

/// A forwarded mouse event carries a point relative to the dispatch
/// target. The target's transform already includes every outer holder.
pub(super) fn stage_position(world: Option<Matrix>, x: f64, y: f64) -> (f64, f64) {
    if x.is_nan() || y.is_nan() {
        return (x, y);
    }
    let Some(world) = world else {
        return (0., 0.);
    };
    let p = world * swf::Point::from_pixels(x, y);
    (p.x.to_pixels(), p.y.to_pixels())
}

pub(super) fn translate(x: f64, y: f64) -> Matrix {
    Matrix::translate(Twips::from_pixels(x), Twips::from_pixels(y))
}

/// Maps the square a gradient is defined in to a box, turned clockwise
/// around the box's middle by so many radians.
pub(super) fn gradient_box(area: Rect, turn: f64) -> Matrix {
    Matrix::create_gradient_box(
        area.width as f32,
        area.height as f32,
        turn as f32,
        Twips::from_pixels(area.x),
        Twips::from_pixels(area.y),
    )
}

// A measured position is already on the twip grid. Preserve the
// endpoint if addition in pixel units puts it just below a whole twip.
// User-assigned values at the boundary still use truncation.
pub(in crate::ui) fn grid(pixels: f64) -> Twips {
    Twips::new((pixels * f64::from(Twips::TWIPS_PER_PIXEL)).round_ties_even() as i32)
}

impl Rect {
    pub(in crate::ui) fn from_swf(rect: &swf::Rectangle<Twips>) -> Self {
        Self {
            x: rect.x_min.to_pixels(),
            y: rect.y_min.to_pixels(),
            width: rect.width().to_pixels(),
            height: rect.height().to_pixels(),
        }
    }

    pub(in crate::ui) fn size(width: f64, height: f64) -> Self {
        Self {
            x: 0.,
            y: 0.,
            width,
            height,
        }
    }

    pub(in crate::ui) fn right(self) -> f64 {
        self.x + self.width
    }
    pub(in crate::ui) fn bottom(self) -> f64 {
        self.y + self.height
    }

    pub(in crate::ui) fn contains(self, x: f64, y: f64) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }

    // Compare the actual edges. Reconstructing the inner width and
    // height by subtraction loses precision on fractional text bounds.
    fn contains_rect(self, inner: Self) -> bool {
        self.contains(inner.x, inner.y)
            && inner.right() > self.x
            && inner.bottom() > self.y
            && inner.right() <= self.right()
            && inner.bottom() <= self.bottom()
    }

    fn is_empty(self) -> bool {
        self.width <= 0. || self.height <= 0.
    }

    // A control starts with an empty rectangle and unions each visible
    // child's area into it. Empty symbols have no location to include.
    // The path builder still uses union below to enclose individual points.
    pub(in crate::ui) fn union_area(self, other: Self) -> Self {
        if self.is_empty() {
            other
        } else if other.is_empty() {
            self
        } else {
            self.union(other)
        }
    }

    pub(in crate::ui) fn union(self, b: Self) -> Self {
        let x = self.x.min(b.x);
        let y = self.y.min(b.y);
        Self {
            x,
            y,
            width: self.right().max(b.right()) - x,
            height: self.bottom().max(b.bottom()) - y,
        }
    }

    pub(in crate::ui) fn intersection(self, b: Self) -> Option<Self> {
        let x = self.x.max(b.x);
        let y = self.y.max(b.y);
        let width = self.right().min(b.right()) - x;
        let height = self.bottom().min(b.bottom()) - y;
        (width > 0. && height > 0.).then_some(Self {
            x,
            y,
            width,
            height,
        })
    }

    pub(in crate::ui) fn twips(self) -> swf::Rectangle<Twips> {
        swf::Rectangle {
            x_min: grid(self.x),
            y_min: grid(self.y),
            x_max: grid(self.right()),
            y_max: grid(self.bottom()),
        }
    }

    pub(in crate::ui) fn transformed(self, m: Matrix) -> Self {
        Self::from_swf(&(m * self.twips()))
    }

    pub(in crate::ui) fn expand(self, dx: f64, dy: f64) -> Self {
        Self {
            x: self.x - dx,
            y: self.y - dy,
            width: self.width + 2. * dx,
            height: self.height + 2. * dy,
        }
    }
}

impl View {
    pub(in crate::ui) fn point(&self, x: f64, y: f64) -> V {
        self.row("Point", &[("x", Number(x)), ("y", Number(y))])
    }

    pub(in crate::ui) fn rectangle(&self, rect: Rect) -> V {
        self.row(
            "Rectangle",
            &[
                ("x", Number(rect.x)),
                ("y", Number(rect.y)),
                ("width", Number(rect.width)),
                ("height", Number(rect.height)),
            ],
        )
    }

    pub(in crate::ui) fn num(&self, target: V, key: &str) -> f64 {
        self.field(target, key).map_or(0., |v| self.number(v))
    }

    pub(in crate::ui) fn xy(&self, point: V) -> (f64, f64) {
        (self.num(point, "x"), self.num(point, "y"))
    }

    pub(in crate::ui) fn rect(&self, value: V) -> Rect {
        let (x, y) = self.xy(value);
        Rect {
            x,
            y,
            width: self.num(value, "width"),
            height: self.num(value, "height"),
        }
    }

    pub(in crate::ui) fn matrix(&self, obj: V) -> Matrix {
        if obj.missing() {
            return Matrix::IDENTITY;
        }
        Matrix {
            a: self.num(obj, "a") as f32,
            b: self.num(obj, "b") as f32,
            c: self.num(obj, "c") as f32,
            d: self.num(obj, "d") as f32,
            tx: Twips::from_pixels(self.num(obj, "tx")),
            ty: Twips::from_pixels(self.num(obj, "ty")),
        }
    }

    pub(in crate::ui) fn matrix_value(&self, m: Matrix) -> V {
        self.row(
            "Matrix",
            &[
                ("a", Number(m.a.into())),
                ("b", Number(m.b.into())),
                ("c", Number(m.c.into())),
                ("d", Number(m.d.into())),
                ("tx", Number(m.tx.to_pixels())),
                ("ty", Number(m.ty.to_pixels())),
            ],
        )
    }

    pub(in crate::ui) fn color(&self, obj: V) -> ColorTransform {
        let mult = |name| Fixed8::from_f64(self.field(obj, name).map_or(1., |v| self.number(v)));
        ColorTransform {
            r_multiply: mult("redMultiplier"),
            g_multiply: mult("greenMultiplier"),
            b_multiply: mult("blueMultiplier"),
            a_multiply: mult("alphaMultiplier"),
            r_add: self.num(obj, "redOffset") as i16,
            g_add: self.num(obj, "greenOffset") as i16,
            b_add: self.num(obj, "blueOffset") as i16,
            a_add: self.num(obj, "alphaOffset") as i16,
        }
    }

    pub(in crate::ui) fn color_value(&self, c: ColorTransform) -> V {
        self.row(
            "ColorTransform",
            &[
                ("redMultiplier", Number(c.r_multiply.to_f64())),
                ("greenMultiplier", Number(c.g_multiply.to_f64())),
                ("blueMultiplier", Number(c.b_multiply.to_f64())),
                ("alphaMultiplier", Number(c.a_multiply.to_f64())),
                ("redOffset", Number(c.r_add.into())),
                ("greenOffset", Number(c.g_add.into())),
                ("blueOffset", Number(c.b_add.into())),
                ("alphaOffset", Number(c.a_add.into())),
            ],
        )
    }

    pub(in crate::ui) fn geometry_read(&self, object: V, class: Name, key: &str) -> Option<V> {
        match (class, key) {
            ("Rectangle", "left") => Some(Number(self.rect(object).x)),
            ("Rectangle", "right") => Some(Number(self.rect(object).right())),
            ("Rectangle", "top") => Some(Number(self.rect(object).y)),
            ("Rectangle", "bottom") => Some(Number(self.rect(object).bottom())),
            ("Rectangle", "topLeft") => Some(self.point(self.rect(object).x, self.rect(object).y)),
            ("Rectangle", "bottomRight") => {
                Some(self.point(self.rect(object).right(), self.rect(object).bottom()))
            }
            ("Rectangle", "size") => {
                Some(self.point(self.rect(object).width, self.rect(object).height))
            }
            ("Point", "length") => Some(Number(self.num(object, "x").hypot(self.num(object, "y")))),
            ("ColorTransform", "color") => {
                let c = self.color(object);
                Some(Number(
                    ((i32::from(c.r_add) << 16) | (i32::from(c.g_add) << 8) | i32::from(c.b_add))
                        .into(),
                ))
            }
            _ => None,
        }
    }

    pub(in crate::ui) fn geometry_write(
        &self,
        object: V,
        class: Name,
        key: &str,
        value: V,
    ) -> Reply<bool> {
        match (class, key) {
            ("Rectangle", "left") => {
                self.write_field(
                    object,
                    "width",
                    Number(self.rect(object).right() - self.number(value)),
                )?;
                self.write_field(object, "x", value)?;
            }
            ("Rectangle", "top") => {
                self.write_field(
                    object,
                    "height",
                    Number(self.rect(object).bottom() - self.number(value)),
                )?;
                self.write_field(object, "y", value)?;
            }
            ("Rectangle", "right") => {
                self.write_field(
                    object,
                    "width",
                    Number(self.number(value) - self.rect(object).x),
                )?;
            }
            ("Rectangle", "bottom") => {
                self.write_field(
                    object,
                    "height",
                    Number(self.number(value) - self.rect(object).y),
                )?;
            }
            ("ColorTransform", "color") => {
                let rgb = self.int(value);
                for (offset, multiplier, shift) in [
                    ("redOffset", "redMultiplier", 16),
                    ("greenOffset", "greenMultiplier", 8),
                    ("blueOffset", "blueMultiplier", 0),
                ] {
                    self.write_field(object, offset, Number(((rgb >> shift) & 255).into()))?;
                    self.write_field(object, multiplier, Number(0.))?;
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub(in crate::ui) fn geometry_method(
        &self,
        object: V,
        class: Name,
        method: Name,
        args: &[V],
    ) -> Reply {
        let a = arg(args, 0);
        let x = self.number(a);
        let y = self.number(arg(args, 1));
        match class {
            "Rectangle" => {
                let r = self.rect(object);
                let b = self.rect(a);
                let new = match method {
                    "contains" => return Ok(Flag(r.contains(x, y))),
                    "containsPoint" => return Ok(Flag(r.contains(b.x, b.y))),
                    "containsRect" => return Ok(Flag(r.contains_rect(b))),
                    "intersects" => return Ok(Flag(r.intersection(b).is_some())),
                    "intersection" => {
                        return Ok(self.rectangle(r.intersection(b).unwrap_or_default()));
                    }
                    "union" => return Ok(self.rectangle(r.union_area(b))),
                    "isEmpty" => return Ok(Flag(r.is_empty())),
                    "clone" => return Ok(self.rectangle(r)),
                    "inflate" => r.expand(x, y),
                    "offset" => Rect {
                        x: r.x + x,
                        y: r.y + y,
                        ..r
                    },
                    "setEmpty" => Rect::default(),
                    _ => return Err(Fault::UnknownMethod),
                };
                for (name, value) in [
                    ("x", new.x),
                    ("y", new.y),
                    ("width", new.width),
                    ("height", new.height),
                ] {
                    self.write_field(object, name, Number(value))?;
                }
            }
            "Point" => {
                let (x, y) = self.xy(object);
                let (u, v) = self.xy(a);
                return Ok(match method {
                    "clone" => self.point(x, y),
                    "add" => self.point(x + u, y + v),
                    "subtract" => self.point(x - u, y - v),
                    "equals" => Flag(x == u && y == v),
                    _ => return Err(Fault::UnknownMethod),
                });
            }
            "Matrix" => {
                let m = self.matrix(object);
                let n = |i| self.number(args.get(i).copied().unwrap_or(Number(0.)));
                let updated = match method {
                    "clone" => return Ok(self.matrix_value(m)),
                    "identity" => Matrix::IDENTITY,
                    "invert" => m.inverse().unwrap_or(Matrix::IDENTITY),
                    "scale" => Matrix::scale(x as f32, y as f32) * m,
                    "rotate" => Matrix::rotate(x as f32) * m,
                    "translate" => translate(x, y) * m,
                    "concat" => self.matrix(a) * m,
                    "createGradientBox" => gradient_box(
                        Rect {
                            x: n(3),
                            y: n(4),
                            width: x,
                            height: y,
                        },
                        n(2),
                    ),
                    "createBox" => Matrix::create_box_with_rotation(
                        x as f32,
                        y as f32,
                        n(2) as f32,
                        Twips::from_pixels(n(3)),
                        Twips::from_pixels(n(4)),
                    ),
                    "transformPoint" => {
                        let (u, v) = self.xy(a);
                        let (x, y) = project(m, u, v);
                        return Ok(self.point(x, y));
                    }
                    _ => return Err(Fault::UnknownMethod),
                };
                let source = self.matrix_value(updated);
                for key in ["a", "b", "c", "d", "tx", "ty"] {
                    self.write_field(object, key, self.get(source, key)?)?;
                }
            }
            _ => return Err(Fault::UnknownMethod),
        }
        Ok(Undefined)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forwarded_presses_follow_the_targets_transform() {
        let holder = translate(680., 90.) * Matrix::scale(0.75, 0.75);
        let panel = translate(5., 5.);
        assert_eq!(
            stage_position(Some(holder * panel), 40., 15.),
            (713.75, 105.)
        );
        assert_eq!(
            stage_position(Some(Matrix::rotate(std::f32::consts::FRAC_PI_2)), 40., 15.),
            (-15., 40.)
        );
        assert_eq!(stage_position(None, 40., 15.), (0., 0.));
        let (x, y) = stage_position(Some(holder), f64::NAN, 2.);
        assert!(x.is_nan());
        assert_eq!(y, 2.);
    }

    #[test]
    fn empty_map_symbols_do_not_move_a_revealed_mark_to_the_origin() {
        let mark = Rect {
            x: 756.35,
            y: 436.7,
            width: 9.,
            height: 9.,
        };
        let empty = Rect::default();
        for r in [
            empty,
            Rect {
                x: 10.,
                y: 100.,
                width: 0.,
                height: 23.,
            },
            Rect {
                width: 3.,
                height: -4.,
                ..empty
            },
        ] {
            assert_eq!(r.union_area(mark), mark);
            assert_eq!(mark.union_area(r), mark);
        }
        let other = Rect {
            x: 800.,
            y: 400.,
            width: 8.,
            height: 3.,
        };
        assert_eq!(mark.union_area(other), mark.union(other));
        assert_eq!(mark.union_area(other).right(), 808.);
        assert_eq!(
            empty.union(mark).x,
            0.,
            "the path encloses its starting point"
        );
    }

    #[test]
    fn shortcut_label_has_fractional_edges_inside_the_key() {
        let key = Rect::size(31., 31.).expand(2., 2.);
        let label = Rect {
            x: 3.,
            y: 23.9,
            width: 24.8,
            height: 7.1,
        };
        assert!(key.contains_rect(label));
        assert!(key.contains_rect(key));
        assert!(!key.contains_rect(Rect {
            height: 9.15,
            ..label
        }));
        assert!(!key.contains_rect(Rect { x: 8.25, ..label }));
        assert!(!key.contains_rect(Rect {
            x: f64::NAN,
            ..label
        }));
    }

    #[test]
    fn flipped_and_rotated_bounds_use_all_corners() {
        let r = Rect::size(50., 25.).transformed(translate(70., 2.) * Matrix::scale(-1., 2.));
        assert_eq!(
            r,
            Rect {
                x: 20.,
                y: 2.,
                width: 50.,
                height: 50.
            }
        );
        assert!(r.contains(20., 2.));
        assert!(!r.contains(70., 52.));
        let rotated = r.transformed(Matrix::rotate(std::f32::consts::FRAC_PI_2));
        assert!((rotated.x + 52.).abs() < 1e-4);
        assert!((rotated.y - 20.).abs() < 1e-4);
    }
}
