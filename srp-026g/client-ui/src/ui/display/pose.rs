//! Controls set independent, sometimes negative, scales. Once a scale
//! passes through zero its orientation cannot be recovered from a matrix.
//! Retain the requested components until a placement replaces the matrix.
use super::{Matrix, Rect};
use swf::Twips;

#[derive(Clone, Copy)]
struct Axes {
    x: f64,
    y: f64,
    rotation: f64,
    skew: f64,
}

impl From<Matrix> for Axes {
    fn from(m: Matrix) -> Self {
        let [a, b, c, d] = [m.a, m.b, m.c, m.d].map(f64::from);
        let rotation = b.atan2(a);
        Self {
            x: a.hypot(b),
            y: c.hypot(d),
            rotation,
            skew: (-c).atan2(d) - rotation,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Pose {
    matrix: Matrix,
    components: Option<Axes>,
}

impl From<Matrix> for Pose {
    fn from(matrix: Matrix) -> Self {
        Self {
            matrix,
            components: None,
        }
    }
}

impl Pose {
    pub fn matrix(self) -> Matrix {
        self.matrix
    }
    fn axes(self) -> Axes {
        self.components.unwrap_or_else(|| self.matrix.into())
    }
    pub fn scale(self) -> (f64, f64) {
        let a = self.axes();
        (a.x, a.y)
    }
    pub fn degrees(self) -> f64 {
        self.axes().rotation.to_degrees()
    }
    pub fn set_x(&mut self, x: Twips) {
        self.matrix.tx = x;
    }
    pub fn set_y(&mut self, y: Twips) {
        self.matrix.ty = y;
    }
    fn apply(&mut self, a: Axes) {
        let (s, c) = a.rotation.sin_cos();
        let (sy, cy) = (a.rotation + a.skew).sin_cos();
        self.matrix.a = (c * a.x) as f32;
        self.matrix.b = (s * a.x) as f32;
        self.matrix.c = (-sy * a.y) as f32;
        self.matrix.d = (cy * a.y) as f32;
        self.components = Some(a);
    }
    pub fn rotate(&mut self, degrees: f64) {
        self.apply(Axes {
            rotation: degrees.to_radians(),
            ..self.axes()
        });
    }
    pub fn rescale(&mut self, horizontal: bool, value: f64) {
        let mut a = self.axes();
        if horizontal {
            a.x = value;
        } else {
            a.y = value;
        }
        self.apply(a);
    }
    pub fn resize(&mut self, horizontal: bool, bounds: Rect, value: f64) {
        let mut a = self.axes();
        let (sin, cos) = a.rotation.sin_cos();
        let (w, h) = (bounds.width, bounds.height);
        let (sin, cos) = (sin.abs(), cos.abs());
        let (width, height) = (w * cos + h * sin, w * sin + h * cos);
        if width <= 0. || height <= 0. {
            return;
        }
        // Preserve the projection onto the other axis when resizing
        // a rotated symbol, including authored mirrored instances.
        if horizontal {
            a.y = (a.x * w * sin + a.y * h * cos) / height;
            a.x = value / width;
        } else {
            a.x = (a.x * w * cos + a.y * h * sin) / width;
            a.y = value / height;
        }
        self.apply(a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scaling_an_authored_mirror_keeps_its_other_axis() {
        let mut p = Pose::from(Matrix::scale(-1., 1.));
        p.resize(false, Rect::size(10., 20.), 50.);
        assert_eq!((p.matrix().a, p.matrix().d), (-1., 2.5));
        p.rescale(true, 0.);
        p.rescale(true, -1.);
        assert_eq!(p.matrix().a, 1.);
        assert_eq!(p.scale().0, -1.);
    }

    #[test]
    fn resize_retains_requested_precision_before_paint() {
        let mut p = Pose::from(Matrix::IDENTITY);
        p.rescale(true, 2. / 3.);
        p.set_x(Twips::new(73));
        assert_eq!(p.scale().0, 2. / 3.);
        assert_eq!(p.matrix().tx, Twips::new(73));
        assert_eq!(p.matrix().a, 2.0_f32 / 3.);
    }
}
