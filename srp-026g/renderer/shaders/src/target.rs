// SPDX-License-Identifier: GPL-3.0-or-later
//! The pictures that passes write for one another (frame.md, 3.2).

use std::fmt::Write;

/// Each has one meaning and one format, whoever writes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Target {
    /// Nearest is 1 and nothing is 0 ([`Depth`](crate::view::Depth)).
    Depth,
    /// What the pixel shows: a word of [`Seen`](crate::seen::Seen).
    Surface,
    /// Where this point was in the last picture less where it is, in parts of the picture, y down.
    Motion,
    /// The depth ahead of the eye that it had there, in metres. Not above 0: it was not in the picture.
    WasDepth,
    /// Starts with what the surface emits. The fog goes over it, and the sky where nothing is.
    Light,
    /// Encoded for a screen.
    Albedo,
    /// In the world, on the octahedron.
    Normal,
    /// Reflectance straight on, smoothness.
    ParamsA,
    /// Translucency, scale of the specular light.
    ParamsB,
    /// As [`Self::Surface`], of a sample where samples are not the pixels.
    SampleSurface,
    /// Encoded for a screen.
    Picture,
    /// What a host without a window gets of it: sharpened, with the player's gamma.
    Shown,
}

/// By WebGPU's names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TargetFormat {
    Depth32Float,
    R32Uint,
    R32Float,
    Rg8Unorm,
    Rg16Float,
    Rgba8Unorm,
    Rgb10a2Unorm,
    Rgba16Float,
}

impl Target {
    /// In WGSL and in messages.
    pub fn name(self) -> &'static str {
        match self {
            Self::Depth => "depth",
            Self::Surface => "surface",
            Self::Motion => "motion",
            Self::WasDepth => "was_depth",
            Self::Light => "light",
            Self::Albedo => "albedo",
            Self::Normal => "normal",
            Self::ParamsA => "params_a",
            Self::ParamsB => "params_b",
            Self::SampleSurface => "sample_surface",
            Self::Picture => "picture",
            Self::Shown => "shown",
        }
    }

    pub fn format(self) -> TargetFormat {
        match self {
            Self::Depth => TargetFormat::Depth32Float,
            Self::Surface | Self::SampleSurface => TargetFormat::R32Uint,
            Self::WasDepth => TargetFormat::R32Float,
            Self::Motion | Self::Normal => TargetFormat::Rg16Float,
            Self::Light => TargetFormat::Rgba16Float,
            Self::Albedo | Self::Shown => TargetFormat::Rgba8Unorm,
            Self::Picture => TargetFormat::Rgb10a2Unorm,
            Self::ParamsA | Self::ParamsB => TargetFormat::Rg8Unorm,
        }
    }

    /// The texture `name` and the function that reads it at a pixel.
    pub(crate) fn declare_own(self, name: &str, into: &mut String) -> std::fmt::Result {
        let (texture, parts) = self.format().texture();
        writeln!(into, "var {name}: {texture};")?;
        writeln!(
            into,
            "fn own_{name}(pixel: vec2u) -> {} {{ return textureLoad({name}, pixel, 0){parts}; }}",
            self.format().wgsl()
        )
    }

    /// The same at any pixel, with 0 where there is none.
    pub(crate) fn declare_whole(self, name: &str, into: &mut String) -> std::fmt::Result {
        let (texture, parts) = self.format().texture();
        let wgsl = self.format().wgsl();
        writeln!(into, "var {name}: {texture};")?;
        writeln!(
            into,
            "fn whole_{name}(pixel: vec2i) -> {wgsl} {{\n\
             \x20   if any(pixel < vec2i(0)) || any(pixel >= vec2i(textureDimensions({name}))) {{\n\
             \x20       return {wgsl}();\n\
             \x20   }}\n\
             \x20   return textureLoad({name}, pixel, 0){parts};\n\
             }}"
        )
    }
}

impl TargetFormat {
    /// Of one pixel.
    pub const fn bytes(self) -> usize {
        match self {
            Self::Rg8Unorm => 2,
            Self::Depth32Float
            | Self::R32Uint
            | Self::R32Float
            | Self::Rg16Float
            | Self::Rgba8Unorm
            | Self::Rgb10a2Unorm => 4,
            Self::Rgba16Float => 8,
        }
    }

    /// In WGSL: the texture's type, and which of the numbers that it gives are the target's.
    fn texture(self) -> (&'static str, &'static str) {
        match self {
            Self::Depth32Float => ("texture_depth_2d", ""),
            Self::R32Uint => ("texture_2d<u32>", ".r"),
            Self::R32Float => ("texture_2d<f32>", ".r"),
            Self::Rg8Unorm | Self::Rg16Float => ("texture_2d<f32>", ".rg"),
            Self::Rgba8Unorm | Self::Rgb10a2Unorm | Self::Rgba16Float => ("texture_2d<f32>", ""),
        }
    }

    pub(crate) fn wgsl(self) -> &'static str {
        match self {
            Self::R32Uint => "u32",
            Self::Depth32Float | Self::R32Float => "f32",
            Self::Rg8Unorm | Self::Rg16Float => "vec2f",
            Self::Rgba8Unorm | Self::Rgb10a2Unorm | Self::Rgba16Float => "vec4f",
        }
    }
}
