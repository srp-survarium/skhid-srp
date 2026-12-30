// SPDX-License-Identifier: GPL-3.0-or-later
//! From where a picture is taken, and what of the world can be in it.

use std::num::NonZeroU32;

use scene::space::{World, WorldBox};
use shaders::shared::Rows3;
use shaders::surface::Radians;
use shaders::view::{Depth, Projection, View};

/// An eye in the world and the way it looks. Its own axes are x right, y up and z ahead; it never leans to a side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub at: World,
    /// About the world's y. 0 looks along z, a quarter turn along x.
    pub yaw: Radians,
    /// Upwards from level.
    pub pitch: Radians,
}

/// In pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub width: NonZeroU32,
    pub height: NonZeroU32,
}

/// What a picture of some size shows from one eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    size: Size,
    /// How far up the picture's upper edge is, a metre ahead of the eye.
    up: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub eye: Eye,
    pub lens: Lens,
}

impl Eye {
    /// The one that looks from `at` along `ahead`. `None`: that is no direction.
    pub fn looking(at: World, ahead: [f64; 3]) -> Option<Self> {
        let [x, y, z] = ahead;
        let long = x.hypot(y).hypot(z);
        (long.is_finite() && long > 0.0).then(|| Self {
            at,
            yaw: Radians(x.atan2(z)),
            pitch: Radians(y.atan2(x.hypot(z))),
        })
    }

    /// Its own axes in the world, each of length 1.
    pub fn axes(&self) -> [[f64; 3]; 3] {
        let ((ys, yc), (ps, pc)) = (self.yaw.0.sin_cos(), self.pitch.0.sin_cos());
        [
            [yc, 0.0, -ys],
            [-ys * ps, pc, -yc * ps],
            [ys * pc, ps, yc * pc],
        ]
    }
}

impl Size {
    pub fn new(width: u32, height: u32) -> Option<Self> {
        Some(Self {
            width: NonZeroU32::new(width)?,
            height: NonZeroU32::new(height)?,
        })
    }

    pub fn pixels(self) -> u64 {
        u64::from(self.width.get()) * u64::from(self.height.get())
    }
}

impl Lens {
    /// `angle` is the picture's from its lower to its upper edge. `None`: it is not between nothing and half a turn.
    pub fn new(size: Size, Radians(angle): Radians) -> Option<Self> {
        let up = (angle / 2.0).tan();
        (angle > 0.0 && angle < std::f64::consts::PI).then_some(Self { size, up })
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn resized(self, size: Size) -> Self {
        Self { size, ..self }
    }

    /// How far to the right and up the picture's edges are, a metre ahead of the eye.
    pub fn reach(&self) -> [f64; 2] {
        let Size { width, height } = self.size;
        [
            self.up * f64::from(width.get()) / f64::from(height.get()),
            self.up,
        ]
    }

    fn projection(&self) -> Projection {
        Depth::projection(self.reach().map(|reach| (1.0 / reach) as f32), [0.0; 2])
    }
}

impl Camera {
    fn view_from_world(&self) -> Rows3 {
        let at = self.eye.at.0.map(f64::from);
        Rows3(self.eye.axes().map(|[x, y, z]| {
            let from_eye = -(x * at[0] + y * at[1] + z * at[2]);
            [x, y, z, from_eye].map(|number| number as f32)
        }))
    }

    /// What the shaders are told of this camera and of the last picture's.
    pub fn view(&self, was: &Self) -> View {
        View {
            view_from_world: self.view_from_world(),
            clip_from_view: self.lens.projection(),
            was_view_from_world: was.view_from_world(),
            was_clip_from_view: was.lens.projection(),
        }
    }

    pub fn frustum(&self) -> Frustum {
        let [right, up, ahead] = self.eye.axes();
        let [reach_right, reach_up] = self.lens.reach();
        let at = self.eye.at.0.map(f64::from);
        let plane = |normal: [f64; 3], from_eye: f64| {
            let at_origin = -(0..3).map(|i| normal[i] * at[i]).sum::<f64>() - from_eye;
            let [x, y, z] = normal;
            [x, y, z, at_origin].map(|number| number as f32)
        };
        let side = |axis: [f64; 3], reach: f64| {
            plane(std::array::from_fn(|i| ahead[i] * reach + axis[i]), 0.0)
        };
        let back = |axis: [f64; 3]| axis.map(|number| -number);
        Frustum([
            side(right, reach_right),
            side(back(right), reach_right),
            side(up, reach_up),
            side(back(up), reach_up),
            plane(ahead, f64::from(Depth::NEAR)),
        ])
    }

    /// How large the outline of `placed` is in the picture: half its longer side, where the picture's own half is 1.
    /// `None` where a corner of it is not ahead of the eye: it is all round one.
    pub fn outline(&self, placed: &WorldBox) -> Option<f64> {
        let axes = self.eye.axes();
        let reach = self.lens.reach();
        let at = self.eye.at.0;
        let (mut least, mut most) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for corner in 0..8 {
            let from_eye: [f64; 3] = std::array::from_fn(|i| {
                let half = if corner >> i & 1 == 0 {
                    -placed.half[i]
                } else {
                    placed.half[i]
                };
                f64::from(placed.middle[i]) + f64::from(half) - f64::from(at[i])
            });
            let [x, y, z] = axes.map(|axis| (0..3).map(|i| axis[i] * from_eye[i]).sum::<f64>());
            if z < f64::from(Depth::NEAR) {
                return None;
            }
            for (i, place) in [x / z / reach[0], y / z / reach[1]].into_iter().enumerate() {
                least[i] = least[i].min(place);
                most[i] = most[i].max(place);
            }
        }
        Some((most[0] - least[0]).max(most[1] - least[1]) / 2.0)
    }
}

/// The part of the world that can be in a picture: where all five of `x a + y b + z c + d` are at least 0. The fifth
/// cuts off what is too near; there is no farthest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frustum([[f32; 4]; 5]);

impl Frustum {
    /// Calls `seen` with the number of each box that has a part in it, given the numbers of all along x, y and z. One that is only near may be called too: a box
    /// is left out if it lies outside of one of the planes, and by more than what the sums round away.
    pub fn touch(&self, middle: [&[f32]; 3], half: [&[f32]; 3], mut seen: impl FnMut(usize)) {
        // Of eight roundings, each of half the last bit of the largest number.
        const ROUNDING: f32 = 8.0 / (1u32 << 24) as f32;
        for number in 0..middle[0].len() {
            let middle = middle.map(|along| along[number]);
            let half = half.map(|along| along[number]);
            let touches = |[a, b, c, d]: [f32; 4]| {
                let at = a * middle[0] + b * middle[1] + c * middle[2] + d;
                let [a, b, c] = [a, b, c].map(f32::abs);
                let reach = a * half[0] + b * half[1] + c * half[2];
                let largest = a * middle[0].abs() + b * middle[1].abs() + c * middle[2].abs();
                at + reach + (largest + reach + d.abs()) * ROUNDING >= 0.0
            };
            if self.0.into_iter().all(touches) {
                seen(number);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use proptest::array::uniform3;
    use proptest::prelude::*;
    use scene::space::World;
    use shaders::surface::Radians;
    use shaders::view::Depth;

    use super::{Camera, Eye, Lens, Size};

    fn camera() -> impl Strategy<Value = Camera> {
        let turn = -3.2..3.2f64;
        (
            uniform3(-900.0..900.0f32),
            turn,
            -1.57..1.57f64,
            0.2..2.5f64,
        )
            .prop_map(|(at, yaw, pitch, angle)| Camera {
                eye: Eye {
                    at: World(at),
                    yaw: Radians(yaw),
                    pitch: Radians(pitch),
                },
                lens: Lens::new(Size::new(1600, 900).expect("a size"), Radians(angle))
                    .expect("an angle"),
            })
    }

    /// Where a camera sees a place: right and up in parts of the picture's half, and metres ahead.
    fn seen(camera: &Camera, place: [f64; 3]) -> [f64; 3] {
        let from_eye: [f64; 3] = std::array::from_fn(|i| place[i] - f64::from(camera.eye.at.0[i]));
        let [x, y, z] =
            (camera.eye.axes()).map(|axis| (0..3).map(|i| axis[i] * from_eye[i]).sum::<f64>());
        let [right, up] = camera.lens.reach();
        [x / z / right, y / z / up, z]
    }

    proptest! {
        /// The shader's sums, done here, end where the camera sees the place.
        #[test]
        fn the_matrices_are_the_camera(camera in camera(), place in uniform3(-900.0..900.0f64)) {
            let view = camera.view(&camera);
            let rows = |rows: &[[f32; 4]], [x, y, z]: [f64; 3]| -> Vec<f64> {
                (rows.iter())
                    .map(|row| row.map(f64::from))
                    .map(|[a, b, c, d]| a * x + b * y + c * z + d)
                    .collect()
            };
            let in_view = rows(&view.view_from_world.0, place);
            let clip = rows(view.clip_from_view.rows(), in_view.try_into().expect("three rows"));
            let [right, up, ahead] = seen(&camera, place);
            prop_assume!(ahead > 1.0);
            let near = 1e-3 * (1.0 + right.abs() + up.abs());
            prop_assert!((clip[3] - ahead).abs() < 1e-3);
            prop_assert!((clip[0] / clip[3] - right).abs() < near);
            prop_assert!((clip[1] / clip[3] - up).abs() < near);
            let depth = Depth((clip[2] / clip[3]) as f32 * Depth::WORLD);
            let back = depth.ahead().expect("something is there");
            prop_assert!((back / ahead - 1.0).abs() < 1e-3);
        }

        /// A box with one place in the picture is never left out, and one that is far outside of an edge is.
        #[test]
        fn no_box_in_the_picture_is_left_out(
            camera in camera(),
            // A place in the picture, as `seen` gives it, and where in the box it is.
            (right, up, ahead) in (-1.0..1.0f64, -1.0..1.0f64, 0.05..700.0f64),
            within in uniform3(-1.0..1.0f64),
            half in uniform3(0.0..20.0f32),
        ) {
            let [reach_right, reach_up] = camera.lens.reach();
            let [x, y, z] = camera.eye.axes();
            let place: [f64; 3] = std::array::from_fn(|i| {
                f64::from(camera.eye.at.0[i])
                    + ahead * (x[i] * right * reach_right + y[i] * up * reach_up + z[i])
            });
            let middle: [f32; 3] =
                std::array::from_fn(|i| (place[i] - within[i] * f64::from(half[i])) as f32);
            // The middle is rounded once more here than the map's.
            let half = half.map(|half| half + 1e-4);
            prop_assert!(touches(&camera, middle, half));

            let beside = (ahead + 40.0) * reach_right * 2.0 + 60.0;
            let outside = std::array::from_fn(|i| (f64::from(middle[i]) + x[i] * beside) as f32);
            prop_assert!(!touches(&camera, outside, half));
            let behind = std::array::from_fn(|i| {
                (f64::from(middle[i]) - z[i] * (ahead + 60.0)) as f32
            });
            prop_assert!(!touches(&camera, behind, half));
        }
    }

    fn touches(camera: &Camera, middle: [f32; 3], half: [f32; 3]) -> bool {
        let mut touched = false;
        let lists = |numbers: [f32; 3]| numbers.map(|number| [number]);
        let (middle, half) = (lists(middle), lists(half));
        camera.frustum().touch(
            middle.each_ref().map(|list| &list[..]),
            half.each_ref().map(|list| &list[..]),
            |_| touched = true,
        );
        touched
    }
}
