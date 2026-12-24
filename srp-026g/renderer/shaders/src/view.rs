// SPDX-License-Identifier: GPL-3.0-or-later
//! Where a picture is taken from, and when.

use std::fmt::Write;

use crate::shared;
use crate::shared::{Rows3, Rows4, Shared};

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(transparent)]
pub struct Seconds(pub f32);

impl Shared for Seconds {
    const WGSL: &'static str = f32::WGSL;
    const ALIGN: usize = f32::ALIGN;

    fn put(&self, words: &mut [u32]) {
        self.0.put(words);
    }
}

shared! {
    /// The same for all passes of a frame.
    pub struct Moment: 16 {
        pub time: Seconds,
        unused: f32,
        unused_too: [f32; 2],
    }
}

impl Moment {
    pub fn at(time: Seconds) -> Self {
        Self {
            time,
            unused: 0.0,
            unused_too: [0.0; 2],
        }
    }
}

shared! {
    /// What one pass draws through, and what the last picture was drawn through. View space is the eye's: x right, y up,
    /// z ahead, in metres. Neither view scales or mirrors.
    pub struct View: 224 {
        pub view_from_world: Rows3,
        pub clip_from_view: Projection,
        pub was_view_from_world: Rows3,
        pub was_clip_from_view: Projection,
    }
}

/// From view space into clip space. Clip's w is view's z: the depth ahead of the eye.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(transparent)]
pub struct Projection(Rows4);

impl Projection {
    /// `scale` and `shift` are of the picture's x and y; a shift of 2 is its whole width. A depth of `z` metres is kept
    /// as `at_infinity + of_near / z`.
    pub fn new(scale: [f32; 2], shift: [f32; 2], at_infinity: f32, of_near: f32) -> Self {
        Self(Rows4([
            [scale[0], 0.0, shift[0], 0.0],
            [0.0, scale[1], shift[1], 0.0],
            [0.0, 0.0, at_infinity, of_near],
            [0.0, 0.0, 1.0, 0.0],
        ]))
    }

    pub fn rows(&self) -> &[[f32; 4]; 4] {
        &self.0.0
    }
}

impl Shared for Projection {
    const WGSL: &'static str = Rows4::WGSL;
    const ALIGN: usize = Rows4::ALIGN;

    fn put(&self, words: &mut [u32]) {
        self.0.put(words);
    }
}

/// A number of the target `Depth`: nearest is 1, nothing is 0. Every surface of the world has less than any of the
/// first person.
///
/// Reversed, a float keeps the same share of the distance everywhere, so nothing far away flickers against what is
/// behind it, and there is no distance at which the map ends.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
#[repr(transparent)]
pub struct Depth(pub f32);

impl Depth {
    pub const NOTHING: Self = Self(0.0);
    /// What is nearer to the eye than this is cut off, in metres (0x9CC878).
    pub const NEAR: f32 = 0.05;
    /// The world's part of the numbers, from 0. A viewport halves what [`Self::projection`] gives: that loses nothing.
    pub const WORLD: f32 = 0.5;

    /// Of the world, before the viewport: 1 at [`Self::NEAR`], 0 at infinity.
    pub fn projection(scale: [f32; 2], shift: [f32; 2]) -> Projection {
        Projection::new(scale, shift, 0.0, Self::NEAR)
    }

    /// How far ahead of the eye the world is that has this depth, in metres. `None` where nothing is.
    pub fn ahead(self) -> Option<f64> {
        let near = f64::from(Self::NEAR) * f64::from(Self::WORLD);
        (self != Self::NOTHING).then(|| near / f64::from(self.0))
    }

    pub(crate) fn declare(into: &mut String) {
        _ = writeln!(into, "const DEPTH_NEAR: f32 = {:?};", Self::NEAR);
        _ = writeln!(into, "const DEPTH_WORLD: f32 = {:?};\n", Self::WORLD);
    }
}
