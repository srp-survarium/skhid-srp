//! What the picture's own pass is given for a frame that is drawn from a scene's camera: the numbers of its
//! shaders (docs/notes/client_patch.md, patch 634).
//!
//! The game draws a frame a little after its camera was set, on another thread. So each camera that is given to the
//! game is kept here with what is to be seen through it, and the pass finds its own by the view that the frame is
//! drawn with. A frame of any other camera finds none and is left as it is.

use mission_rule::ShotRow;
use ragdoll::math::Vec3;

use crate::optics::{Light, Optics};

/// How far a circle of blur goes at the most, in picture heights: what stands further off the focus is no softer.
pub const MAX_BLUR: f32 = 0.018;
/// So many cameras are kept: the game is never further behind.
const KEPT: usize = 4;

/// A camera and what is seen through it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Framed {
    /// The shot it is of: where it is another one than the last frame's, the picture has been cut.
    pub shot: ShotRow,
    pub eye: Vec3,
    pub forward: Vec3,
    pub optics: Option<Optics>,
    pub light: Option<Light>,
}

/// The last cameras that were given to the game, the newest first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frames([Option<Framed>; KEPT]);

impl Frames {
    pub const NONE: Frames = Frames([None; KEPT]);

    pub fn push(&mut self, framed: Framed) {
        self.0.rotate_right(1);
        self.0[0] = Some(framed);
    }

    /// The camera that the frame drawn with `view` is taken by: `view` takes a place of the world to the camera's
    /// own (row vectors, as the game's renderer has it). None for a camera that no scene set.
    pub fn of_view(&self, view: &[f32; 16]) -> Option<Framed> {
        let eye = eye_of(view);
        let forward = Vec3::new(view[2], view[6], view[10]);
        self.0.iter().flatten().copied().find(|framed| {
            framed.forward.dot(forward) > 0.999_99 && (framed.eye - eye).length() < 0.02
        })
    }
}

fn eye_of(view: &[f32; 16]) -> Vec3 {
    let axis = |column: usize| Vec3::new(view[column], view[4 + column], view[8 + column]);
    -(axis(0) * view[12] + axis(1) * view[13] + axis(2) * view[14])
}

/// Where `at` is as the camera of `view` has it: x right, y up, z ahead.
fn seen(view: &[f32; 16], at: Vec3) -> [f32; 3] {
    [0, 1, 2].map(|c| at.x * view[c] + at.y * view[4 + c] + at.z * view[8 + c] + view[12 + c])
}

/// The numbers of the pass's shaders, four rows of four, and which of its parts have anything to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pass {
    /// The focus (metres), the aperture and the tangents of half the picture's width and height; the picture's
    /// size in pixels and the largest circle's radius in them; the lamp as the camera has it and how far it
    /// reaches; its colour.
    pub numbers: [f32; 16],
    pub lamp: bool,
    pub blur: bool,
}

/// What the pass does for a frame of `framed`, drawn with `view` and `projection` into a picture of `width` by
/// `height` pixels. None where it has nothing to do.
pub fn pass(framed: &Framed, view: &[f32; 16], projection: &[f32; 16], width: u32, height: u32) -> Option<Pass> {
    let (wide, high) = (projection[0], projection[5]);
    if !(wide > 0.0 && high > 0.0 && width > 0 && height > 0) {
        return None;
    }
    let (focus, aperture) = framed.optics.map_or((1.0, 0.0), |optics| (optics.focus, optics.aperture));
    // the most that any thing of the picture can be off the focus, from the nearest to the furthest
    let most = aperture * (1.0 / 0.35 - 1.0 / focus).max(1.0 / focus);
    let blur = most * height as f32 >= 1.0;
    let lamp = framed.light.map(|light| (seen(view, light.position), light.radius, light.colour));
    if !blur && lamp.is_none() {
        return None;
    }
    let (at, radius, colour) = lamp.unwrap_or(([0.0; 3], 0.0, [0.0; 3]));
    let numbers = [
        focus,
        aperture,
        1.0 / wide,
        1.0 / high,
        width as f32,
        height as f32,
        MAX_BLUR * height as f32,
        0.0,
        at[0],
        at[1],
        at[2],
        radius,
        colour[0],
        colour[1],
        colour[2],
        0.0,
    ];
    Some(Pass { numbers, lamp: lamp.is_some(), blur })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The view of a camera at `eye` looking along `forward`: the inverse of its transform.
    fn view_of(eye: Vec3, forward: Vec3) -> [f32; 16] {
        let at = crate::view(eye, forward);
        let axis = |row: usize| Vec3::new(at[4 * row], at[4 * row + 1], at[4 * row + 2]);
        let [r, u, f] = [axis(0), axis(1), axis(2)];
        [
            r.x, u.x, f.x, 0.0, //
            r.y, u.y, f.y, 0.0, //
            r.z, u.z, f.z, 0.0, //
            -eye.dot(r), -eye.dot(u), -eye.dot(f), 1.0,
        ]
    }

    fn framed(eye: Vec3, forward: Vec3) -> Framed {
        let optics = Some(Optics { focus: 2.0, aperture: 0.0188 });
        let light = Some(Light { position: eye + forward * 3.0, colour: [1.0; 3], radius: 2.0 });
        Framed { shot: ShotRow::new(0).expect("a row"), eye, forward, optics, light }
    }

    #[test]
    fn a_frame_finds_its_own_camera() {
        let (eye, forward) = (Vec3::new(10.0, 2.0, -5.0), Vec3::new(0.6, -0.1, 0.8).direction_or(Vec3::Z));
        let mut frames = Frames::NONE;
        frames.push(framed(eye, forward));
        for step in 1..KEPT {
            frames.push(framed(eye + Vec3::X * step as f32, forward));
        }
        assert_eq!(frames.of_view(&view_of(eye, forward)).map(|one| one.eye), Some(eye));
        assert_eq!(frames.of_view(&view_of(eye + Vec3::Y, forward)), None);
        assert_eq!(frames.of_view(&view_of(eye, Vec3::Z)), None);
        frames.push(framed(Vec3::ZERO, forward));
        assert_eq!(frames.of_view(&view_of(eye, forward)), None, "the oldest is forgotten");
    }

    #[test]
    fn the_lamp_is_where_the_camera_has_it() {
        let (eye, forward) = (Vec3::new(1.0, 2.0, 3.0), Vec3::X);
        let view = view_of(eye, forward);
        let lens = crate::lens([1.0; 16], 40.0);
        let pass = pass(&framed(eye, forward), &view, &lens, 1920, 1080).expect("a lamp and a blur");
        assert!(pass.lamp && pass.blur);
        let at = &pass.numbers[8..11];
        assert!(at[0].abs() < 1e-4 && at[1].abs() < 1e-4 && (at[2] - 3.0).abs() < 1e-4, "{at:?}");
    }

    #[test]
    fn a_sharp_shot_without_a_lamp_is_left_as_it_is() {
        let plain = Framed { optics: None, light: None, ..framed(Vec3::ZERO, Vec3::Z) };
        let lens = crate::lens([1.0; 16], 40.0);
        assert_eq!(pass(&plain, &view_of(Vec3::ZERO, Vec3::Z), &lens, 1920, 1080), None);
    }
}
