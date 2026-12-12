/// The bearing of `from` seen from the spot `at`, degrees in [0, 360).
pub fn bearing(at: Vec3, from: Vec3) -> f32 {
    let deg = (from.z - at.z).atan2(from.x - at.x).to_degrees();
    if deg < 0.0 { deg + 360.0 } else { deg }
}

/// The bearing of `to` seen from `from` on the ground, radians.
fn bearing(from: Vec3, to: Vec3) -> f32 {
    (to.z - from.z).atan2(to.x - from.x)
}

/// The yaw from `from` to `to` on the ground plane.
fn bearing(from: Vec3, to: Vec3) -> f32 {
    (to.x - from.x).atan2(to.z - from.z)
}

/// The bearing of `to` from `from`, radians.
fn bearing(from: Vec3, to: Vec3) -> f32 {
    yaw_of([to.x - from.x, to.z - from.z])
}

/// A point `m` metres from `from` along the yaw `bearing`.
fn along(from: Vec3, bearing: f32, m: f32) -> Vec3 {
    let [fx, fz] = forward(bearing);
    Vec3::new(from.x + fx * m, from.y, from.z + fz * m)
}

/// The ground point `m` from `from` along `yaw`.
fn along(from: Vec3, yaw: f32, m: f32) -> Vec3 {
    let f = kin::forward(yaw);
    Vec3::new(from.x + f[0] * m, from.y, from.z + f[1] * m)
}

/// The ground point `m` from `from` along `yaw`.
fn along(from: Vec3, yaw: f32, m: f32) -> Vec3 {
    let f = kin::forward(yaw);
    Vec3::new(from.x + f[0] * m, from.y, from.z + f[1] * m)
}

/// A direction of the view `(yaw, pitch)`.
pub fn along(yaw: f32, pitch: f32) -> Vec3 {
    let [fx, fz] = forward(yaw);
    let (c, s) = (pitch.cos(), pitch.sin());
    Vec3::new(fx * c, s, fz * c)
}

/// How far `p` is from the segment `a`-`b`, flat, m.
fn flat_to_segment(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let (dx, dz) = (b.x - a.x, b.z - a.z);
    let length2 = dx * dx + dz * dz;
    let t = if length2 < 1e-6 { 0.0 } else { (((p.x - a.x) * dx + (p.z - a.z) * dz) / length2).clamp(0.0, 1.0) };
    (p.x - (a.x + t * dx)).hypot(p.z - (a.z + t * dz))
}

/// The flat distance from `point` to the segment `a` -> `b`, m.
fn flat_to_segment(point: Vec3, a: Vec3, b: Vec3) -> f32 {
    let (dx, dz) = (b.x - a.x, b.z - a.z);
    let len2 = dx * dx + dz * dz;
    let t = if len2 > 0.0 { (((point.x - a.x) * dx + (point.z - a.z) * dz) / len2).clamp(0.0, 1.0) } else { 0.0 };
    ((a.x + dx * t - point.x).powi(2) + (a.z + dz * t - point.z).powi(2)).sqrt()
}
