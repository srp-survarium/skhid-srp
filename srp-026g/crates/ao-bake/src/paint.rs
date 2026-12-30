//! What a face gives back of the light that falls on it: a brightness, and a tint beside that.

use bytemuck::{Pod, Zeroable};
use surface_data::Leaves;

use crate::math::Vec3;

/// The shares of the light that falls on a face's one side which leave it: from that side, and from the other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub struct Gives {
    pub back: f32,
    pub through: f32,
    /// The red, green and blue of what leaves, for a brightness of 1.
    pub tint: Vec3,
}

impl Gives {
    pub fn of(leaves: &Leaves) -> Self {
        Self {
            back: leaves.back,
            through: leaves.through,
            tint: Vec3::from_array(leaves.tint),
        }
    }
}

/// A colour's brightness.
pub fn brightness([r, g, b]: [f32; 3]) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}
