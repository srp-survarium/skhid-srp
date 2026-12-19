//! The picture's turn: the matrix the warp shader (`present.ps`,
//! `srp_frame_warp`) maps each output pixel through to the frame's pixel it
//! shows (docs/notes/frame-warp.md, "Turn and picture maths").
//!
//! The game's conventions, from the exe: view space is left-handed, x right,
//! y up, z ahead (`create_perspective_projection` 0xEEE30 is
//! PerspectiveFovLH: m00 = m11 / aspect, m11 = 1 / tan(vertical / 2), w = z),
//! and a texture's v runs down. A player's body is `create_rotation_y` of its
//! yaw (0x15AE50: rows (cos, 0, sin), (0, 1, 0), (-sin, 0, cos)), so less yaw
//! turns the view to the right, as a move of the mouse to the right does
//! (on_mouse_move subtracts it); the eye is the body's transform times the
//! look clip's turn about its x axis, and the view the eye's inverse
//! (`update_inverted_view` 0x2422B0 in modes 0 and 4). A view's rotation,
//! world to view, is so Rx(pitch) Ry(yaw): the yaw about the world's up, the
//! pitch about the view's right.
//!
//! **The assumption, here alone:** the eye turns about itself by the look
//! angles alone. The game's eye is the head bone of an animation clip: its
//! pitch is the clip's (60 degrees a unit up, 67.5 down; the posed stock
//! clips 0.24 degrees off at the middle), and the bone also moves with it,
//! so a turned picture of near things differs from the frame the game would
//! draw at the shown look. The measure piece reports the difference.
//!
//! The output's uv is the picture shown (the logic's projection); the
//! frame's uv is the frame drawn, its middle that picture with a margin
//! (`margin::Crop`: the frame's projection the shown one widened), in
//! texture coordinates (uv 0 to 1): the matrix is the same at any render
//! scale, whatever the frame's and the output's sizes in pixels. The
//! projection's jitter (patch 347's sub-pixel offsets in its third row) is
//! not in it.
#![forbid(unsafe_code)]

use super::look::ViewAngles;
use super::margin::Crop;

/// A symmetric perspective projection by its two scales (the
/// PerspectiveFovLH matrix's m00 and m11).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projection {
    x_scale: f64,
    y_scale: f64,
}

impl Projection {
    /// As `create_perspective_projection` makes it from the vertical angle
    /// (radians) and the aspect (width over height). None for an angle or an
    /// aspect no picture has.
    pub fn of_fov(vertical: f32, aspect: f32) -> Option<Projection> {
        let (vertical, aspect) = (f64::from(vertical), f64::from(aspect));
        let in_range = vertical > 0.0 && vertical < core::f64::consts::PI && aspect > 0.0 && aspect.is_finite();
        in_range.then(|| {
            let (sin, cos) = sin_cos(vertical / 2.0);
            let y_scale = cos / sin;
            Projection { x_scale: y_scale / aspect, y_scale }
        })
    }

    /// From a projection matrix's m00 and m11 (the renderer context's
    /// +4F58h; its other terms are not read).
    pub fn of_scales(m00: f32, m11: f32) -> Option<Projection> {
        let (x_scale, y_scale) = (f64::from(m00), f64::from(m11));
        let in_range = x_scale > 0.0 && y_scale > 0.0 && x_scale.is_finite() && y_scale.is_finite();
        in_range.then_some(Projection { x_scale, y_scale })
    }

    /// The same projection with its tangents `by` times wider on each axis
    /// (the margin's frame: `margin::Crop::frame_projection`).
    pub(super) fn widened(self, by: [f64; 2]) -> Projection {
        Projection { x_scale: self.x_scale / by[0], y_scale: self.y_scale / by[1] }
    }

    #[cfg(test)]
    pub(super) fn scales(self) -> (f64, f64) {
        (self.x_scale, self.y_scale)
    }
}

/// sin and cos to double precision, by the angle's reduction to within an
/// eighth of a turn and their Taylor series to degree 21 (the arena has no
/// libm: `core::f64` has neither).
fn sin_cos(angle: f64) -> (f64, f64) {
    use core::f64::consts::FRAC_PI_2;
    let turns = angle / FRAC_PI_2;
    let quarter = (turns + if turns < 0.0 { -0.5 } else { 0.5 }) as i64;
    let r = angle - quarter as f64 * FRAC_PI_2;
    let r2 = r * r;
    let (mut s, mut c) = (0.0, 0.0);
    let (mut term_s, mut term_c) = (r, 1.0);
    for n in 0..11 {
        s += term_s;
        c += term_c;
        let k = (2 * n + 2) as f64;
        term_s *= -r2 / (k * (k + 1.0));
        term_c *= -r2 / ((k - 1.0) * k);
    }
    match quarter.rem_euclid(4) {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

type Matrix = [[f64; 3]; 3];

fn product(a: &Matrix, b: &Matrix) -> Matrix {
    core::array::from_fn(|i| core::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

fn transposed(m: &Matrix) -> Matrix {
    core::array::from_fn(|i| core::array::from_fn(|j| m[j][i]))
}

/// The rotation about the view's right by `pitch`: it raises the view's
/// ahead to (0, sin, cos).
fn pitch_rotation(pitch: f64) -> Matrix {
    let (s, c) = sin_cos(pitch);
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

/// The rotation about the world's up by `yaw`, whose rows are the body's
/// right (cos, 0, sin), up and ahead (-sin, 0, cos).
fn yaw_rotation(yaw: f64) -> Matrix {
    let (s, c) = sin_cos(yaw);
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}

/// A view's rotation, world to view: Rx(pitch) Ry(yaw).
#[cfg(test)]
fn rotation(view: ViewAngles) -> Matrix {
    product(&pitch_rotation(view.pitch), &yaw_rotation(view.yaw))
}

/// A 3x3 matrix of homogeneous texture coordinates: an output pixel's
/// (u, v, 1) to the frame's (u w, v w, w).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Homography([[f32; 3]; 3]);

/// How an output pixel is fetched from its frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Warp {
    /// No turn: the picture as drawn, the frame's middle with a margin (the
    /// shader's crop, the output pixel's own texel at 100 %: exact).
    Unturned,
    /// Turned: an output pixel's uv through the matrix to the frame's, the
    /// crop in it.
    Turned(Homography),
}

/// The identity's rows: the shader's "no turn".
const IDENTITY: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

impl Warp {
    /// The constant `srp_frame_warp` as the shader takes it: a row_major
    /// float3x4, its rows' xyz the matrix's (the identity: no turn), the
    /// first two rows' w the crop's origin in the frame's texels, the third's
    /// 0 (48 bytes, what `set_ps_constant` writes for the host of a
    /// float3x4).
    pub fn constant(&self, crop: Crop) -> [f32; 12] {
        let m = match self {
            Warp::Unturned => &IDENTITY,
            Warp::Turned(Homography(m)) => m,
        };
        let [x, y] = crop.origin().map(|o| o as f32);
        [m[0][0], m[0][1], m[0][2], x, m[1][0], m[1][1], m[1][2], y, m[2][0], m[2][1], m[2][2], 0.0]
    }

    /// The frame's texture coordinates an output pixel's `uv` shows; None
    /// for a direction behind the frame's eye.
    pub fn map(&self, crop: Crop, uv: [f64; 2]) -> Option<[f64; 2]> {
        let Warp::Turned(Homography(m)) = self else { return Some(crop.to_frame(uv)) };
        let row = |i: usize| f64::from(m[i][0]) * uv[0] + f64::from(m[i][1]) * uv[1] + f64::from(m[i][2]);
        let w = row(2);
        (w > 0.0).then(|| [row(0) / w, row(1) / w])
    }
}

/// The projection's texture coordinates of a view direction, as a matrix:
/// u = (1 + m00 x / z) / 2, v = (1 - m11 y / z) / 2.
fn to_texture(p: Projection) -> Matrix {
    [[0.5 * p.x_scale, 0.0, 0.5], [0.0, -0.5 * p.y_scale, 0.5], [0.0, 0.0, 1.0]]
}

fn from_texture(p: Projection) -> Matrix {
    [[2.0 / p.x_scale, 0.0, -1.0 / p.x_scale], [0.0, -2.0 / p.y_scale, 1.0 / p.y_scale], [0.0, 0.0, 1.0]]
}

/// The warp that shows the frame, drawn towards `frame`, as seen towards
/// `shown`: an output pixel's direction in the shown view (the picture's
/// `projection`, the logic's), turned into the frame's view and projected by
/// the frame's (the crop's widened one): K_frame Rframe Rshown^T K^-1. The
/// same two views are `Unturned`; with no margin the matrix is the one
/// before the margin, bit for bit.
pub fn warp(projection: Projection, crop: Crop, frame: ViewAngles, shown: ViewAngles) -> Warp {
    if frame == shown {
        return Warp::Unturned;
    }
    // Rx(frame) Ry(frame) (Rx(shown) Ry(shown))^T: the yaws by their difference alone
    let turn = product(
        &product(&pitch_rotation(frame.pitch), &yaw_rotation(frame.yaw - shown.yaw)),
        &transposed(&pitch_rotation(shown.pitch)),
    );
    let m = product(&product(&to_texture(crop.frame_projection(projection)), &turn), &from_texture(projection));
    Warp::Turned(Homography(core::array::from_fn(|i| core::array::from_fn(|j| m[i][j] as f32))))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEGREE: f64 = core::f64::consts::PI / 180.0;

    fn view(yaw: f64, pitch: f64) -> ViewAngles {
        ViewAngles { yaw: yaw * DEGREE, pitch: pitch * DEGREE }
    }

    /// The game's projection at 65 degrees and 16:9.
    fn projection() -> Projection {
        Projection::of_fov(65f32.to_radians(), 16.0 / 9.0).unwrap()
    }

    fn near(a: [f64; 2], b: [f64; 2], within: f64) -> bool {
        (a[0] - b[0]).abs() < within && (a[1] - b[1]).abs() < within
    }

    #[test]
    fn the_series_are_sin_and_cos() {
        for i in -720..=720 {
            let angle = f64::from(i) * 0.5 * DEGREE;
            let (s, c) = sin_cos(angle);
            assert!((s - angle.sin()).abs() < 1e-15 && (c - angle.cos()).abs() < 1e-15, "{i}");
        }
    }

    #[test]
    fn the_same_view_is_the_identity_exactly() {
        for v in [view(0.0, 0.0), view(123.0, -40.0), view(-3.5, 59.0)] {
            assert_eq!(warp(projection(), Crop::Whole, v, v), Warp::Unturned);
        }
        assert_eq!(Warp::Unturned.constant(Crop::Whole), [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    }

    /// Turned right by an angle, the screen's centre shows the frame's pixel
    /// focal x tan(angle) to the right of its centre (focal m00 / 2 in u).
    #[test]
    fn a_yaw_moves_the_centre_by_the_focal_length_times_its_tangent() {
        let p = projection();
        for angle in [0.5, 2.0, 10.0, -7.0] {
            let w = warp(p, Crop::Whole, view(30.0, 0.0), view(30.0 - angle, 0.0));
            let centre = w.map(Crop::Whole, [0.5, 0.5]).unwrap();
            let want = 0.5 + 0.5 * p.x_scale * (angle * DEGREE).tan();
            assert!(near(centre, [want, 0.5], 1e-6), "{angle}: {centre:?} against {want}");
        }
        // looking up by an angle shows the frame's pixel above its centre (v less)
        let w = warp(p, Crop::Whole, view(0.0, 0.0), view(0.0, 5.0));
        let centre = w.map(Crop::Whole, [0.5, 0.5]).unwrap();
        assert!(near(centre, [0.5, 0.5 - 0.5 * p.y_scale * (5.0 * DEGREE).tan()], 1e-6), "{centre:?}");
    }

    #[test]
    fn two_turns_are_the_turn_of_both() {
        let p = projection();
        let (a, b, c) = (view(10.0, -20.0), view(14.0, -16.5), view(7.0, -25.0));
        let (ab, bc, ac) = (warp(p, Crop::Whole, a, b), warp(p, Crop::Whole, b, c), warp(p, Crop::Whole, a, c));
        for uv in [[0.5, 0.5], [0.1, 0.9], [0.95, 0.05], [0.3, 0.6]] {
            let twice = bc.map(Crop::Whole, uv).and_then(|m| ab.map(Crop::Whole, m)).unwrap();
            assert!(near(twice, ac.map(Crop::Whole, uv).unwrap(), 1e-5), "{uv:?}");
        }
    }

    /// A direction of the world lands, through the warp, on the frame pixel
    /// the frame's projection puts it at, from the pixel the shown view's does.
    #[test]
    fn a_direction_lands_where_the_projection_puts_it() {
        let p = projection();
        let (frame, shown) = (view(-50.0, 12.0), view(-46.0, 9.0));
        let direction = {
            let (yaw, pitch) = (-48.0 * DEGREE, 10.0 * DEGREE);
            [-yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()]
        };
        let pixel = |v: ViewAngles| {
            let r = rotation(v);
            let d: [f64; 3] = core::array::from_fn(|i| (0..3).map(|k| r[i][k] * direction[k]).sum());
            [0.5 + 0.5 * p.x_scale * d[0] / d[2], 0.5 - 0.5 * p.y_scale * d[1] / d[2]]
        };
        let landed = warp(p, Crop::Whole, frame, shown).map(Crop::Whole, pixel(shown)).unwrap();
        assert!(near(landed, pixel(frame), 1e-6), "{landed:?} against {:?}", pixel(frame));
    }

    #[test]
    fn behind_the_eye_is_nowhere() {
        let w = warp(projection(), Crop::Whole, view(0.0, 0.0), view(180.0, 0.0));
        assert_eq!(w.map(Crop::Whole, [0.5, 0.5]), None);
    }

    fn margin() -> Crop {
        use crate::vostok::render_size::Size;
        super::super::margin::Margin::DEFAULT.around(Size { width: 2560, height: 1440 }).unwrap()
    }

    /// No turn with a margin: the identity's rows and the crop's origin (the
    /// shader's exact crop), the frame's middle.
    #[test]
    fn unturned_with_a_margin_is_the_crop() {
        let crop = margin();
        assert_eq!(warp(projection(), crop, view(4.0, 2.0), view(4.0, 2.0)), Warp::Unturned);
        assert_eq!(Warp::Unturned.constant(crop), [1.0, 0.0, 0.0, 312.0, 0.0, 1.0, 0.0, 192.0, 0.0, 0.0, 1.0, 0.0]);
        assert_eq!(Warp::Unturned.map(crop, [0.0, 0.0]), Some([312.0 / 3184.0, 192.0 / 1824.0]));
    }

    /// A direction lands where the frame's (widened) projection puts it in
    /// the frame, from the pixel the shown projection puts it at on screen;
    /// a turn of almost nothing is the crop.
    #[test]
    fn with_a_margin_a_direction_lands_where_the_frame_puts_it() {
        let (p, crop) = (projection(), margin());
        let f = crop.frame_projection(p);
        let (frame, shown) = (view(-50.0, 12.0), view(-46.0, 9.0));
        let direction = {
            let (yaw, pitch) = (-49.0 * DEGREE, 10.5 * DEGREE);
            [-yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()]
        };
        let pixel = |v: ViewAngles, q: Projection| {
            let r = rotation(v);
            let d: [f64; 3] = core::array::from_fn(|i| (0..3).map(|k| r[i][k] * direction[k]).sum());
            [0.5 + 0.5 * q.x_scale * d[0] / d[2], 0.5 - 0.5 * q.y_scale * d[1] / d[2]]
        };
        let landed = warp(p, crop, frame, shown).map(crop, pixel(shown, p)).unwrap();
        assert!(near(landed, pixel(frame, f), 1e-6), "{landed:?} against {:?}", pixel(frame, f));
        let tiny = warp(p, crop, view(10.0, 0.0), view(10.0 + 1e-6, 0.0));
        for uv in [[0.0, 0.0], [0.5, 0.5], [1.0, 0.3]] {
            assert!(near(tiny.map(crop, uv).unwrap(), crop.to_frame(uv), 1e-6), "{uv:?}");
        }
        // the shown picture's edge, turned right by 5.7 degrees, is inside the frame: drawn, not stretched
        let turned = warp(p, crop, view(0.0, 0.0), view(-5.7, 0.0)).map(crop, [1.0, 0.5]).unwrap();
        assert!(turned[0] < 1.0 - 0.5 / 3184.0, "{turned:?}");
    }
}
