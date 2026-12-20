//! Drawing an unregistered copy of a real gun. A weapon's bind-pose box is in the
//! renderer's axes (pickup::GunBox): width across X, height along Y, barrel along Z.
#![forbid(unsafe_code)]

use crate::vostok::pickup::{GunBox, GunPose};
use crate::weapon_balance::Shape;

use crate::weapon_bench::Rotation;
use crate::vostok::desk_menu::BenchMove;
use ragdoll::math::{atan2, sin_cos, sqrt};
use weapon_modules::Affine;

/// The lobby camera's wheel moves its target in metres. Only its virtual
/// distance changes here. The match camera continues to follow the player.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lens {
    distance: f32,
    target: f32,
    far: f32,
}

impl Lens {
    fn framed(distance: f32) -> Self {
        let distance = distance.max(0.3);
        Self { distance, target: distance, far: (distance + 0.5).max(1.25 * distance).min(4.6) }
    }

    fn advance(&mut self, ms: u32) {
        let step = ms.min(100) as f32 * 0.003;
        // Variable f32::clamp bounds pull float panic formatting into the
        // freestanding i686 client. Both bounds here are finite by construction.
        self.distance += (self.target - self.distance).max(-step).min(step);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    centre: f32,
    rotation: Rotation,
    lens: Option<Lens>,
}

impl View {
    pub const DEFAULT: Self = Self { centre: 0.26, rotation: Rotation::HOME, lens: None };

    pub fn position(&mut self, centre: u32) {
        if (100..=500).contains(&centre) {
            self.centre = centre as f32 * 0.001;
        }
    }

    pub fn drag(&mut self, movement: &BenchMove) {
        self.rotation = self.rotation.drag(movement.yaw, movement.pitch);
        if let Some(lens) = &mut self.lens {
            lens.target = (lens.target + movement.wheel).max(0.3).min(lens.far);
        }
    }

    pub fn advance(&mut self, ms: u32) {
        if let Some(lens) = &mut self.lens { lens.advance(ms); }
    }

    pub fn reframe(&mut self) {
        self.lens = None;
    }

    /// The lobby always uses the original 65 degree vertical field of view.
    /// Place the pivot in the desk's free space. Reproduce the lobby's rays
    /// either side of this point even if the player uses a different FOV.
    pub fn preview(&mut self, shape: Shape, eye: [f32; 16], projection: [f32; 16]) -> Option<[f32; 16]> {
        const DEPTH: f32 = 0.52;
        let (sx, sy) = (projection[0], projection[5]);
        if !(sx > 0.0 && sy > 0.0 && sx.is_finite() && sy.is_finite()) { return None; }
        let aspect = sy / sx;
        let fy = 1. / 0.63707026;
        let fx = fy / aspect;
        let camera = bench_view(aspect, fx);
        let x = 2. * self.centre - 1.;
        let y = 0.12;
        let [cx, cy, cz] = camera.t;
        let (dx, dy) = (fx * cx / cz, fy * cy / cz);
        let lens = match self.lens {
            Some(lens) => lens,
            None => {
                let extent = |i: usize| {
                    (shape.centre[i] - shape.bounds.lo[i]).max(shape.bounds.hi[i] - shape.centre[i])
                };
                let (w, h, l) = (extent(0), extent(1), extent(2));
                if !(w > 0. && h > 0. && l > 0.) { return None; }
                // A sphere about the fitted pivot bounds every spin and tilt.
                // Keep both projected edges clear of the list and the controls.
                let radius = sqrt(w*w + h*h + l*l);
                let bound = |f: f32, origin: f32, room: f32| {
                    let edge = origin.abs() + room;
                    radius * sqrt(f*f + edge*edge) / room
                };
                let depth = bound(fx, dx, 1.82 * self.centre).max(bound(fy, dy, 0.55)).max(radius / 0.49);
                if !(depth > 0. && depth.is_finite()) { return None; }
                *self.lens.insert(Lens::framed(depth / cz))
            }
        };
        let axes = self.rotation.axes(1., 0.).then(&camera);
        let project = |[a,b,c]: [f32; 3]| [(fx*a + (x-dx)*c) / sx, (fy*b + (y-dy)*c) / sy, c];
        centred(shape.centre, eye, [project(axes.x), project(axes.y), project(axes.z)],
                [x * DEPTH / sx, y * DEPTH / sy, DEPTH], DEPTH / (lens.distance * cz))
    }
}

/// The classic table seen from above at pitch -0.25, with the camera's
/// side angle from patch 45 frame_view. Translation is the pivot's ray for
/// unit distance. The rows are the lobby camera's axes transposed.
fn bench_view(aspect: f32, fx: f32) -> Affine {
    let layout = if aspect >= 1.85 { aspect * 1080. } else { 1920. };
    let t = 2. * 365. / (layout * fx);
    let (sp, cp) = sin_cos(-0.25);
    let tc = t * cp;
    let (ss, cs) = sin_cos(atan2(tc, 1.) + t * sp * sp / (cp * sqrt(1. + tc*tc)));
    Affine {
        x: [-ss, -cs*sp, cs*cp], y: [0., cp, sp], z: [-cs, sp*ss, -cp*ss],
        t: [-cp*ss, cp*sp*(1.-cs), cp*cp*cs + sp*sp],
    }
}

/// Opposite directions on the front and back halves of the desk. Use the actual gun's
/// thickness to set its lowest point on the top, independent of its model's pivot.
pub fn across(desk: GunPose, model: GunBox, front: bool) -> Option<[f32; 16]> {
    let sign = if front { 1.0 } else { -1.0 };
    let top = desk.model.hi[1] + (model.hi[0] - model.lo[0]) * 0.5 + 0.002;
    centred(Shape::from_box(model).centre, desk.transform, [[0., sign, 0.], [-1., 0., 0.], [0., 0., sign]],
            [sign * desk.model.hi[0] * 0.5, top, -sign * 0.08], 1.0)
}

/// Row vectors: rotate and scale about the selected pivot, then place in the parent frame.
fn centred(pivot: [f32; 3], parent: [f32; 16], axes: [[f32; 3]; 3], at: [f32; 3], scale: f32) -> Option<[f32; 16]> {
    let mut m = [0.0; 16];
    for c in 0..3 {
        let project = |v: [f32; 3]| v[0] * parent[c] + v[1] * parent[4 + c] + v[2] * parent[8 + c];
        m[12 + c] = parent[12 + c] + project(at);
        for (r, axis) in axes.iter().enumerate() {
            m[4 * r + c] = scale * project(*axis);
            m[12 + c] -= pivot[r] * m[4 * r + c];
        }
    }
    m[15] = 1.0;
    (scale > 0.0 && m.iter().all(|v| v.is_finite())).then_some(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: [f32; 16] = [1.,0.,0.,0., 0.,1.,0.,0., 0.,0.,1.,0., 0.,0.,0.,1.];
    const RIFLE: GunBox = GunBox { lo: [-0.04,-0.23,-0.28], hi: [0.06,0.06,0.68] };
    const PISTOL: GunBox = GunBox { lo: [-0.02,-0.16,-0.08], hi: [0.03,0.03,0.12] };

    fn corners(model: GunBox, m: [f32; 16]) -> [[f32; 3]; 8] {
        core::array::from_fn(|bits| core::array::from_fn(|c| {
            (0..3).fold(m[12 + c], |v, r| {
                let p = if bits & (1 << r) == 0 { model.lo[r] } else { model.hi[r] };
                v + p * m[4*r + c]
            })
        }))
    }

    #[test]
    fn home_view_matches_the_lobby_camera_at_2560_by_1440() {
        let aspect = 16. / 9.;
        let cam = bench_view(aspect, 1. / (0.63707026 * aspect));
        // The inverse of the three basis rows from 0x283EF0 with an AK
        // settled on the classic bench, captured with check_weapon_table.
        for (row, want) in [
            (cam.x, [-0.408101, 0.225864, 0.884556]),
            (cam.y, [0., 0.968912, -0.247404]),
            (cam.z, [-0.912937, -0.100966, -0.395414]),
        ] {
            for (value, axis) in row.into_iter().zip(want) {
                assert!((value - axis).abs() < 0.00001, "{value} vs {axis}");
            }
        }
    }

    #[test]
    fn wheel_moves_the_lens_without_resetting_the_drag() {
        let mut view = View::DEFAULT;
        view.preview(Shape::from_box(RIFLE), ID, ID).unwrap();
        let start = view.lens.unwrap().distance;
        view.drag(&BenchMove { yaw: 0.4, pitch: 0.3, wheel: -0.12, taken: true });
        view.advance(16);
        assert!((view.lens.unwrap().distance - (start - 0.048)).abs() < 0.00001);
        view.advance(100);
        assert!((view.lens.unwrap().distance - (start - 0.12)).abs() < 0.00001);
        view.reframe();
        assert!(view.lens.is_none());
        assert_eq!(view.rotation, Rotation { spin: 0.4, tilt: 0.3 });
    }

    #[test]
    fn drag_stays_inside_the_viewport_and_clear_of_the_list() {
        for (sx, sy, centre) in [(0.8, 1.5, 260), (1.4, 1.9, 190), (0.53, 1.7, 365)] {
            let mut projection = ID;
            projection[0] = sx;
            projection[5] = sy;
            for (angle, pitch) in (0..360).flat_map(|a| [-1.2, 0., 1.2].map(|p| (a, p))) {
                let mut view = View::DEFAULT;
                view.position(centre);
                view.rotation = Rotation::HOME.drag((angle as f32).to_radians(), pitch);
                for model in [RIFLE, PISTOL] {
                    view.reframe();
                    let m = view.preview(Shape::from_box(model), ID, projection).unwrap();
                    for [x, y, z] in corners(model, m) {
                        assert!(z > 0.2 && z < 0.8);
                        let screen = (sx * x / z + 1.) * 0.5;
                        assert!(screen > 0. && screen < 2. * view.centre);
                        assert!((-0.44..0.68).contains(&(sy * y / z)));
                    }
                }
            }
        }
        let mut view = View::DEFAULT;
        view.position(0);
        view.position(501);
        assert_eq!(view, View::DEFAULT);
        assert!(view.preview(Shape::from_box(RIFLE), ID, [0.; 16]).is_none());
    }

    #[test]
    fn a_fitted_rifle_keeps_its_balance_point_and_scale_for_an_entire_turn() {
        let fit = Shape { bounds: RIFLE, centre: [0.026, 0.019, 0.086] };
        let mut projection = ID;
        projection[0] = 0.85;
        projection[5] = 1.6;
        let mut view = View::DEFAULT;
        let first = view.preview(fit, ID, projection).unwrap();
        for angle in 0..360 {
            view.rotation.spin = (angle as f32).to_radians();
            let m = view.preview(fit, ID, projection).unwrap();
            let [x, y, z] = weapon_modules::Affine { t: fit.centre, ..weapon_modules::Affine::IDENTITY }
                .then(&weapon_modules::Affine::from_matrix(&m)).t;
            assert!((projection[0] * x / z + 0.48).abs() < 0.00001);
            assert!((projection[5] * y / z - 0.12).abs() < 0.00001);
            assert!((z - 0.52).abs() < 0.00001);
            assert_eq!(m[5], first[5]);
            for [x, _, z] in corners(fit.bounds, m) {
                assert!((-1.0..0.04).contains(&(projection[0] * x / z)));
            }
        }
    }

    #[test]
    fn both_copies_rest_on_separate_halves_of_the_top() {
        let mut frame = ID;
        frame[12..15].copy_from_slice(&[-42.489, 1.5395, -0.296]);
        let desk = GunPose { transform: frame, model: GunBox { lo: [-0.4875,-0.4265,-0.8125], hi: [0.4875,0.4265,0.8125] } };
        for front in [true, false] {
            let mut bottom = f32::INFINITY;
            for [x, y, z] in corners(RIFLE, across(desk, RIFLE, front).unwrap()) {
                assert!((x - frame[12]).abs() < 0.4875 && (z - frame[14]).abs() < 0.8125);
                assert_eq!(front, x > frame[12]);
                bottom = bottom.min(y);
            }
            assert!((bottom - 1.968).abs() < 0.0001);
        }
    }
}
