// SPDX-License-Identifier: GPL-3.0-or-later
//! What a map's textures are, without their texels.

use game_files::texture::{Encoding, Format};

use crate::ids::ClassId;

/// A flat picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Texture {
    pub class: ClassId,
    /// Of the file, whatever the texture is used for. Two ways to read the same texels, and so no part of the class.
    pub encoding: Encoding,
}

/// What textures have in common that could lie in one array.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Class {
    pub format: Format,
    pub width: u32,
    pub height: u32,
    pub mips: u32,
}
