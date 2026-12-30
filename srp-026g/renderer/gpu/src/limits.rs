// SPDX-License-Identifier: GPL-3.0-or-later
//! Whether a map fits what every card is asked for, asked before anything is made. The machine it is asked on does not matter.

use frame::Size;
use game_files::texture::{Encoding, Format};
use scene::Map;
use scene::ids::{Column, TextureId};
use scene::texture::Class;
use shaders::ambient::{AmbientLightRow, ProbeRow};
use shaders::bind::Stream;
use shaders::cells::CellRow;
use shaders::decal::{DecalRow, LookRow};
use shaders::shared::Rows3;
use shaders::surface::SurfaceRow;
use thiserror::Error;
use wgpu::TextureFormat;

use crate::card::LIMITS;
use crate::layout;

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum OverLimit {
    #[error("{what}: {needed}, where a card is asked for {most}")]
    TooMuch {
        what: String,
        needed: u64,
        most: u64,
    },
    /// WebGPU has whole blocks only.
    #[error("{what}: {width} x {height} texels are no whole blocks of 4 x 4")]
    BrokenBlocks {
        what: String,
        width: u32,
        height: u32,
    },
    #[error("{what}: one number a texel, encoded for a screen, which no format of WebGPU is")]
    NoFormat { what: String },
}

/// How much of everything a map has.
#[derive(Clone, Copy, Debug)]
struct Counts {
    vertices: usize,
    indices: usize,
    stills: usize,
    placed_surfaces: usize,
    materials: usize,
    decals: usize,
    looks: usize,
    probes: usize,
    cubes: usize,
    ambient_lights: usize,
    cells: usize,
    entries: usize,
}

/// A material's place in the buffer of all their numbers.
pub(crate) const MATERIAL_STEP: u64 = LIMITS.min_uniform_buffer_offset_alignment as u64;

/// The format of each texture, if all of the map fits.
pub(crate) fn check(map: &Map) -> Result<Column<TextureId, TextureFormat>, OverLimit> {
    check_counts(Counts {
        vertices: map.geometry().positions.len(),
        indices: map.geometry().indices.len(),
        stills: map.stills().world.rows().len(),
        placed_surfaces: map.draws().rows().len(),
        materials: map.materials().keys.rows().len(),
        decals: map.decals().rows.rows().len(),
        looks: map.looks().numbers.rows().len(),
        probes: map.ambient().probes.rows().len(),
        cubes: map.ambient().cubes.files.rows().len(),
        ambient_lights: map.ambient().ambient_lights.rows().len(),
        cells: map.ambient().cells.rows.len(),
        entries: map.ambient().cells.entries.len(),
    })?;
    map.textures().try_map(|id, texture| {
        let name = || map.names().textures[id].to_string();
        check_texture(&map.classes()[texture.class], texture.encoding, name)
    })
}

fn check_counts(counts: Counts) -> Result<(), OverLimit> {
    let most_bound = LIMITS.max_storage_buffer_binding_size;
    for (what, count, size, most) in [
        // The largest of the streams by vertex.
        (
            "bytes of normals and uvs",
            counts.vertices,
            Stream::Directions.stride() as u64,
            LIMITS.max_buffer_size,
        ),
        // A draw's first vertex is a signed number.
        ("vertices", counts.vertices, 1, i32::MAX as u64),
        (
            "bytes of indices",
            counts.indices,
            2,
            LIMITS.max_buffer_size,
        ),
        (
            "bytes of placements",
            counts.stills,
            size_of::<Rows3>() as u64,
            most_bound,
        ),
        (
            "bytes of placed surfaces",
            counts.placed_surfaces,
            Stream::Stills.stride() as u64,
            LIMITS.max_buffer_size,
        ),
        (
            "bytes of materials",
            counts.materials,
            MATERIAL_STEP,
            LIMITS.max_buffer_size,
        ),
        (
            "bytes of decals",
            counts.decals,
            size_of::<DecalRow>() as u64,
            most_bound,
        ),
        (
            "bytes of looks",
            counts.looks,
            MATERIAL_STEP,
            LIMITS.max_buffer_size,
        ),
        (
            "bytes of probes",
            counts.probes,
            size_of::<ProbeRow>() as u64,
            most_bound,
        ),
        (
            "faces of probes' cubes",
            counts.cubes,
            6,
            LIMITS.max_texture_array_layers.into(),
        ),
        (
            "bytes of ambient lights",
            counts.ambient_lights,
            size_of::<AmbientLightRow>() as u64,
            most_bound,
        ),
        (
            "bytes of cells",
            counts.cells,
            size_of::<CellRow>() as u64,
            most_bound,
        ),
        ("bytes of lights in cells", counts.entries, 4, most_bound),
    ] {
        at_most(|| what.to_owned(), count as u64 * size, most)?;
    }
    Ok(())
}

const _: () = assert!(size_of::<SurfaceRow>() as u64 <= MATERIAL_STEP);
const _: () = assert!(size_of::<LookRow>() as u64 <= MATERIAL_STEP);

fn check_texture(
    class: &Class,
    encoding: Encoding,
    name: impl Fn() -> String,
) -> Result<TextureFormat, OverLimit> {
    let Class {
        format,
        width,
        height,
        ..
    } = *class;
    let most = u64::from(LIMITS.max_texture_dimension_2d);
    at_most(&name, u64::from(width.max(height)), most)?;
    let in_blocks = matches!(format, Format::Bc1 | Format::Bc3);
    if in_blocks && (width % 4 != 0 || height % 4 != 0) {
        return Err(OverLimit::BrokenBlocks {
            what: name(),
            width,
            height,
        });
    }
    layout::texture(format, encoding).ok_or_else(|| OverLimit::NoFormat { what: name() })
}

pub(crate) fn check_size(size: Size) -> Result<(), OverLimit> {
    let side = size.width.max(size.height).get();
    let most = u64::from(LIMITS.max_texture_dimension_2d);
    at_most(|| "a picture's side".to_owned(), side.into(), most)
}

fn at_most(what: impl Fn() -> String, needed: u64, most: u64) -> Result<(), OverLimit> {
    if needed <= most {
        return Ok(());
    }
    let what = what();
    Err(OverLimit::TooMuch { what, needed, most })
}

#[cfg(test)]
mod tests {
    use wgpu::TextureFormat;

    use super::{Class, Counts, Encoding, Format, OverLimit, check_counts, check_texture};

    #[test]
    fn a_map_over_a_limit_is_refused_by_what_there_is_too_much_of() {
        // Each at the most that fits.
        let full = Counts {
            vertices: 1 << 24,
            indices: 1 << 27,
            stills: (128 << 20) / 48,
            placed_surfaces: 1 << 26,
            materials: 1 << 20,
            decals: 1 << 21,
            looks: 1 << 20,
            probes: 1 << 20,
            cubes: 170,
            ambient_lights: 1 << 20,
            cells: 1 << 24,
            entries: 1 << 25,
        };
        assert_eq!(check_counts(full), Ok(()));
        for (number, of) in [
            "normals",
            "indices",
            "placements",
            "placed surfaces",
            "materials",
            "decals",
            "looks",
            "bytes of probes",
            "cubes",
            "ambient lights",
            "bytes of cells",
            "lights in cells",
        ]
        .into_iter()
        .enumerate()
        {
            let mut counts = full;
            let each = [
                &mut counts.vertices,
                &mut counts.indices,
                &mut counts.stills,
                &mut counts.placed_surfaces,
                &mut counts.materials,
                &mut counts.decals,
                &mut counts.looks,
                &mut counts.probes,
                &mut counts.cubes,
                &mut counts.ambient_lights,
                &mut counts.cells,
                &mut counts.entries,
            ];
            *each[number] += 1;
            let why = check_counts(counts).expect_err("one more than fits");
            assert!(why.to_string().contains(of), "{why}");
        }
    }

    #[test]
    fn a_texture_that_webgpu_does_not_have_is_refused_by_name() {
        let check = |format, width, encoding| {
            let class = Class {
                format,
                width,
                height: 4,
                mips: 1,
            };
            check_texture(&class, encoding, || "wall".into())
        };
        assert_eq!(
            check(Format::Bc1, 8192, Encoding::Srgb),
            Ok(TextureFormat::Bc1RgbaUnormSrgb)
        );
        assert_eq!(
            check(Format::R8, 3, Encoding::Linear),
            Ok(TextureFormat::R8Unorm)
        );
        let what = "wall".to_owned();
        assert_eq!(
            check(Format::Bc3, 8196, Encoding::Linear),
            Err(OverLimit::TooMuch {
                what: what.clone(),
                needed: 8196,
                most: 8192
            })
        );
        assert_eq!(
            check(Format::Bc3, 6, Encoding::Linear),
            Err(OverLimit::BrokenBlocks {
                what: what.clone(),
                width: 6,
                height: 4
            })
        );
        assert_eq!(
            check(Format::R8, 4, Encoding::Srgb),
            Err(OverLimit::NoFormat { what })
        );
    }
}
