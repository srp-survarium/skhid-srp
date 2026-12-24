// SPDX-License-Identifier: GPL-3.0-or-later
//! The map on the card. Nothing of it changes after loading.

use game_files::{Files, Path, Texture};
use scene::Map;
use scene::ambient::Cubes;
use scene::ids::{Column, Id, TextureId};
use shaders::ambient::{DIFFUSE_MIPS, DIFFUSE_SIDE};
use shaders::bind::{Filter, Stream};
use shaders::shared::{Shared, words};
use shaders::slots::Neutral;
use wgpu::{BufferUsages, TextureFormat, TextureUsages};

use crate::PrepareError;
use crate::budget::{Kind, Maker};
use crate::layout;
use crate::limits::MATERIAL_STEP;

pub(crate) struct Geometry {
    positions: wgpu::Buffer,
    directions: wgpu::Buffer,
    /// White for each vertex that the author gave none.
    colours: wgpu::Buffer,
    pub indices: wgpu::Buffer,
}

impl Geometry {
    pub fn new(map: &Map, maker: &mut Maker<'_, '_>) -> Self {
        let geometry = map.geometry();
        let white = vec![[u8::MAX; 4]; geometry.positions.len() - geometry.colours.len()];
        let mut filled =
            |label, usage, parts: &[&[u8]]| maker.filled(Kind::Geometry, label, usage, parts);
        Self {
            positions: filled(
                "positions",
                BufferUsages::VERTEX,
                &[bytemuck::cast_slice(&geometry.positions)],
            ),
            directions: filled(
                "directions and uvs",
                BufferUsages::VERTEX,
                &[geometry.rest.as_flattened()],
            ),
            colours: filled(
                "vertex colours",
                BufferUsages::VERTEX,
                &[geometry.colours.as_flattened(), white.as_flattened()],
            ),
            indices: filled(
                "indices",
                BufferUsages::INDEX,
                &[bytemuck::cast_slice(&geometry.indices)],
            ),
        }
    }

    /// `stills` are the instances of the picture.
    pub fn stream<'here>(
        &'here self,
        stream: Stream,
        stills: &'here wgpu::Buffer,
    ) -> &'here wgpu::Buffer {
        match stream {
            Stream::Positions => &self.positions,
            Stream::Directions => &self.directions,
            Stream::Colours => &self.colours,
            Stream::Stills => stills,
        }
    }
}

/// Where each placed model stands: `stills` in the shaders.
pub(crate) fn placements(map: &Map, maker: &mut Maker<'_, '_>) -> wgpu::Buffer {
    let rows: Vec<_> = (map.stills().world.rows().iter())
        .map(|world| *world.rows())
        .collect();
    let bytes = bytemuck::cast_slice(rows.as_flattened());
    maker.filled(Kind::Tables, "stills", BufferUsages::STORAGE, &[bytes])
}

/// All textures of the map with all of their mips.
pub(crate) fn textures(
    map: &Map,
    formats: &Column<TextureId, TextureFormat>,
    files: &mut impl Files,
    maker: &mut Maker<'_, '_>,
) -> Result<Column<TextureId, wgpu::TextureView>, PrepareError> {
    let mut file = Vec::new();
    let mut sent = 0;
    let views = map.textures().try_map(|id, texture| {
        let path = &map.names().textures[id];
        let read = Texture::parse(path, files.read(path, &mut file)?)?;
        let class = map.classes()[texture.class];
        let made = maker.texture(
            Kind::Textures,
            path.as_str(),
            formats[id],
            [class.width, class.height, 1],
            class.mips,
            TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        );
        for number in 0..class.mips {
            let Some(mip) = read.mip(0, number).filter(|_| read.mips() == class.mips) else {
                return Err(PrepareError::Changed(path.clone()));
            };
            write_mip(maker, &made, [number, 0], mip.texels);
            sent += mip.texels.len();
        }
        maker.card.settle_after(&mut sent)?;
        Ok(made.create_view(&Default::default()))
    });
    maker.card.settle()?;
    views
}

/// What the map's probes saw: all their cubes in one array, and in another the light from all sides that comes of each.
pub(crate) fn cubes(
    map: &Map,
    files: &mut impl Files,
    maker: &mut Maker<'_, '_>,
) -> Result<[wgpu::TextureView; 2], PrepareError> {
    let cubes = &map.ambient().cubes;
    // A map without a probe has an empty one, for a binding is not empty.
    let layers = 6 * cubes.files.rows().len().max(1) as u32;
    let mut array = |label, side, mips| {
        maker.texture(
            Kind::Textures,
            label,
            TextureFormat::Bc3RgbaUnorm,
            [side, side, layers],
            mips,
            TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        )
    };
    let sharp = array("probes", cubes.side, Cubes::mips(cubes.side));
    let diffuse = array("probes, from all sides", DIFFUSE_SIDE, DIFFUSE_MIPS);
    let mut file = Vec::new();
    let mut sent = 0;
    for (id, cube) in cubes.files.iter() {
        let first_layer = 6 * id.row() as u32;
        for (path, side, first_mip, into) in [
            (&cube.sharp, cube.side, cubes.first_mip(cube), &sharp),
            (&cube.diffuse, DIFFUSE_SIDE, 0, &diffuse),
        ] {
            let read = Texture::parse(path, files.read(path, &mut file)?)?;
            let mips = into.mip_level_count() - first_mip;
            for (face, number) in (0..6).flat_map(|face| (0..mips).map(move |mip| (face, mip))) {
                let mip = (read.mip(face, number)).filter(|_| read.mips() == mips);
                let Some(mip) = mip.filter(|mip| mip.width == side >> number) else {
                    return Err(PrepareError::Changed(path.clone()));
                };
                write_mip(
                    maker,
                    into,
                    [first_mip + number, first_layer + face],
                    mip.texels,
                );
                sent += mip.texels.len();
            }
        }
        maker.card.settle_after(&mut sent)?;
    }
    maker.card.settle()?;
    Ok([sharp, diffuse].map(|array| {
        array.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::CubeArray),
            ..Default::default()
        })
    }))
}

/// `texels` are the whole mip, in rows without gaps.
fn write_mip(
    maker: &Maker<'_, '_>,
    texture: &wgpu::Texture,
    [mip_level, layer]: [u32; 2],
    texels: &[u8],
) {
    let format = texture.format();
    let (across, _) = format.block_dimensions();
    let block = (format.block_copy_size(None)).expect("a format of colours has one size of block");
    let size = wgpu::Extent3d {
        depth_or_array_layers: 1,
        ..(texture.size())
            .mip_level_size(mip_level, texture.dimension())
            .physical_size(format)
    };
    maker.card.queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level,
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: layer,
            },
            aspect: wgpu::TextureAspect::All,
        },
        texels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.width / across * block),
            rows_per_image: None,
        },
        size,
    );
}

/// The map's textures, and one of each value for the slots without one.
pub(crate) struct Textures {
    pub of_map: Column<TextureId, wgpu::TextureView>,
    /// As [`cubes`] gives them.
    pub of_probes: [wgpu::TextureView; 2],
    neutral: [wgpu::TextureView; Neutral::ALL.len()],
}

impl Textures {
    pub fn new(
        of_map: Column<TextureId, wgpu::TextureView>,
        of_probes: [wgpu::TextureView; 2],
        maker: &mut Maker<'_, '_>,
    ) -> Self {
        Self {
            of_map,
            of_probes,
            neutral: Neutral::ALL.map(|neutral| one_texel(maker, neutral)),
        }
    }

    /// `None`: the neutral one.
    pub fn view(&self, neutral: Neutral, texture: Option<TextureId>) -> &wgpu::TextureView {
        match texture {
            Some(texture) => &self.of_map[texture],
            None => &self.neutral[neutral as usize],
        }
    }

    /// The bind group of each material of a table, for `layout`: its row of `numbers`, the `filters`, and what is in its
    /// `slots`.
    pub fn groups<I: Id, R: Shared, S: Iterator<Item = (Neutral, Option<TextureId>)>>(
        &self,
        names: &Column<I, Path>,
        numbers: &Column<I, R>,
        filters: [Filter; 2],
        slots: impl Fn(I) -> S,
        layout: &wgpu::BindGroupLayout,
        maker: &mut Maker<'_, '_>,
    ) -> Column<I, wgpu::BindGroup> {
        let mut rows = Vec::new();
        for row in numbers.rows() {
            rows.extend_from_slice(bytemuck::cast_slice(&words(row)));
            rows.resize(rows.len().next_multiple_of(MATERIAL_STEP as usize), 0);
        }
        let rows = maker.filled(Kind::Tables, I::TABLE, BufferUsages::UNIFORM, &[&rows]);
        let samplers = filters.map(|filter| layout::sampler(&maker.card.device, filter));
        names.map(|id, name| {
            let row = wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &rows,
                offset: id.row() as u64 * MATERIAL_STEP,
                size: wgpu::BufferSize::new(size_of::<R>() as u64),
            });
            let samplers = samplers.iter().map(wgpu::BindingResource::Sampler);
            let textures = slots(id).map(|(neutral, texture)| {
                wgpu::BindingResource::TextureView(self.view(neutral, texture))
            });
            let all = [row].into_iter().chain(samplers).chain(textures);
            layout::fill(maker.card, name.as_str(), layout, all)
        })
    }
}

fn one_texel(maker: &mut Maker<'_, '_>, neutral: Neutral) -> wgpu::TextureView {
    let texture = maker.texture(
        Kind::Textures,
        "neutral",
        TextureFormat::Rgba16Float,
        [1, 1, 1],
        1,
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
    );
    let half: u16 = match neutral {
        Neutral::Black => 0,
        Neutral::Half => 0x3800,
        Neutral::White => 0x3C00,
    };
    write_mip(maker, &texture, [0, 0], bytemuck::cast_slice(&[half; 4]));
    texture.create_view(&Default::default())
}
