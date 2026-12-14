//! Ground geometry the bots share, each helper under a name that says its convention (refactor S7: before, four
//! `bearing`s, four `along`s and two `flat_to_segment`s of different meanings lived in the files that used them).

use mapdata::Vec3;

use super::kin::{self, forward, yaw_of};

/// The bearing of `from` seen from the spot `at`, degrees in [0, 360). Note the order: the spot first.
pub(super) fn compass_deg(at: Vec3, from: Vec3) -> f32 {
    let deg = (from.z - at.z).atan2(from.x - at.x).to_degrees();
    if deg < 0.0 { deg + 360.0 } else { deg }
}

/// The bearing of `to` seen from `from` on the ground, radians: `atan2(dz, dx)`, from the x axis.
pub(super) fn angle_zx(from: Vec3, to: Vec3) -> f32 {
    (to.z - from.z).atan2(to.x - from.x)
}

/// The yaw from `from` to `to` on the ground plane: `atan2(dx, dz)`, from the z axis.
pub(super) fn angle_xz(from: Vec3, to: Vec3) -> f32 {
    (to.x - from.x).atan2(to.z - from.z)
}

/// The bearing of `to` from `from`, radians, as the view's yaw ([`kin::yaw_of`]: `atan2(-dx, dz)`).
pub(super) fn yaw_to(from: Vec3, to: Vec3) -> f32 {
    yaw_of([to.x - from.x, to.z - from.z])
}

/// The ground point `m` from `from` along `yaw` (the view's: [`kin::forward`]). One function for what plays/buddy,
/// plays/cover_human and reflex each had: the same operations in the same order.
pub(super) fn step_along(from: Vec3, yaw: f32, m: f32) -> Vec3 {
    let f = kin::forward(yaw);
    Vec3::new(from.x + f[0] * m, from.y, from.z + f[1] * m)
}

/// A direction of the view `(yaw, pitch)`, a unit vector.
pub(super) fn view_dir(yaw: f32, pitch: f32) -> Vec3 {
    let [fx, fz] = forward(yaw);
    let (c, s) = (pitch.cos(), pitch.sin());
    Vec3::new(fx * c, s, fz * c)
}

/// How far `p` is from the segment `a`-`b`, flat, m: a segment shorter than 1 mm counts as its point `a`, and the
/// distance is a `hypot`. Its twin [`flat_to_segment_sqrt`] rounds otherwise, so each keeps its callers (nav_log).
pub(super) fn flat_to_segment_hypot(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let (dx, dz) = (b.x - a.x, b.z - a.z);
    let length2 = dx * dx + dz * dz;
    let t = if length2 < 1e-6 { 0.0 } else { (((p.x - a.x) * dx + (p.z - a.z) * dz) / length2).clamp(0.0, 1.0) };
    (p.x - (a.x + t * dx)).hypot(p.z - (a.z + t * dz))
}

/// The flat distance from `point` to the segment `a` -> `b`, m: only a segment of length 0 counts as its point, and
/// the distance is the `sqrt` of the squared sum. Its twin [`flat_to_segment_hypot`] rounds otherwise, so each keeps
/// its callers (stuck).
pub(super) fn flat_to_segment_sqrt(point: Vec3, a: Vec3, b: Vec3) -> f32 {
    let (dx, dz) = (b.x - a.x, b.z - a.z);
    let len2 = dx * dx + dz * dz;
    let t = if len2 > 0.0 { (((point.x - a.x) * dx + (point.z - a.z) * dz) / len2).clamp(0.0, 1.0) } else { 0.0 };
    ((a.x + dx * t - point.x).powi(2) + (a.z + dz * t - point.z).powi(2)).sqrt()
}
