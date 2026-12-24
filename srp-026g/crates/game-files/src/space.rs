// SPDX-License-Identifier: GPL-3.0-or-later
//! Numbers as the files have them, each with the frame or unit it is in. No axis is turned and no unit converted
//! here: what a host makes of them, it makes itself and in its own types.

use std::marker::PhantomData;

use crate::config::Fields;
use crate::fault::Parsed;

/// The frame of a map's project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Map;

/// The frame of one model, or of one object of a project whose parts are placed in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Own;

/// A point in the frame `Frame` as the file has it, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point<Frame> {
    pub xyz: [f32; 3],
    frame: PhantomData<Frame>,
}

impl<Frame> Point<Frame> {
    pub(crate) fn new(xyz: [f32; 3]) -> Self {
        Self {
            xyz,
            frame: PhantomData,
        }
    }
}

/// A way in the frame `Frame`, of any length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Direction<Frame> {
    pub xyz: [f32; 3],
    frame: PhantomData<Frame>,
}

impl<Frame> Direction<Frame> {
    pub(crate) fn new(xyz: [f32; 3]) -> Self {
        Self {
            xyz,
            frame: PhantomData,
        }
    }
}

/// Three angles in radians, as the game's `create_rotation` (0x725E0) takes them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Angles(pub [f32; 3]);

/// A factor along each axis. Negative ones mirror.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale(pub [f32; 3]);

/// Where a thing stands in `Frame`: scaled, then turned, then moved (0x2F8770).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement<Frame> {
    pub position: Point<Frame>,
    pub rotation: Angles,
    pub scale: Scale,
}

impl<Frame> Placement<Frame> {
    /// The game has no default for any of the three (0x2F8770).
    pub(crate) fn parse(fields: &mut Fields<'_>) -> Parsed<Self> {
        Ok(Self {
            position: Point::new(fields.three("position")?),
            rotation: Angles(fields.three("rotation")?),
            scale: Scale(fields.three("scale")?),
        })
    }
}

/// The least and the greatest corner. A mesh without extent along an axis has them equal there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corners<Frame> {
    pub min: Point<Frame>,
    pub max: Point<Frame>,
}

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Metres(pub f32);

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Seconds(pub f32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Milliseconds(pub i32);

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Degrees(pub f32);

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Hertz(pub f32);

/// How far a texture's coordinates move in a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UvPerSecond(pub [f32; 2]);

/// A colour as the author saw it on the screen. The game raises it to 2.2 for its light (0x1BFCB0); the fourth number
/// is no colour and stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Authored(pub [f32; 4]);
