// SPDX-License-Identifier: GPL-3.0-or-later
//! The map on the card. Nothing of it changes after loading.

use game_files::{Files, Texture};
use scene::Map;
use scene::ids::{Column, Id, MaterialId, TextureId};
use shaders::bind::{Filter, Stream};
use shaders::shared::words;
use shaders::surface::{Neutral, SurfaceRow};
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
    /// The card takes a copy of what it is sent and lets go of it only after a submission.
    const ON_THE_WAY: usize = 32 << 20;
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
            [class.width, class.height],
            class.mips,
            TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        );
        for number in 0..class.mips {
            let Some(mip) = read.mip(0, number).filter(|_| read.mips() == class.mips) else {
                return Err(PrepareError::Changed(path.clone()));
            };
            write_mip(maker, &made, number, mip.texels);
            sent += mip.texels.len();
        }
        if sent > ON_THE_WAY {
            maker.card.settle()?;
            sent = 0;
        }
        Ok(made.create_view(&Default::default()))
    });
    maker.card.settle()?;
    views
}

/// `texels` are the whole mip, in rows without gaps.
fn write_mip(maker: &Maker<'_, '_>, texture: &wgpu::Texture, mip_level: u32, texels: &[u8]) {
    let format = texture.format();
    let (across, _) = format.block_dimensions();
    let block = (format.block_copy_size(None)).expect("a format of colours has one size of block");
    let size = (texture.size())
        .mip_level_size(mip_level, texture.dimension())
        .physical_size(format);
    maker.card.queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level,
            origin: wgpu::Origin3d::ZERO,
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

/// The bind group of each material, for `layout`.
pub(crate) fn materials(
    map: &Map,
    textures: &Column<TextureId, wgpu::TextureView>,
    layout: &wgpu::BindGroupLayout,
    maker: &mut Maker<'_, '_>,
) -> Column<MaterialId, wgpu::BindGroup> {
    let mut rows = Vec::new();
    for row in map.materials().numbers.rows() {
        rows.extend_from_slice(bytemuck::cast_slice(&words(row)));
        rows.resize(rows.len().next_multiple_of(MATERIAL_STEP as usize), 0);
    }
    let rows = maker.filled(Kind::Tables, "materials", BufferUsages::UNIFORM, &[&rows]);
    let neutral = Neutral::ALL.map(|neutral| one_texel(maker, neutral));
    let device = &maker.card.device;
    let samplers =
        [Filter::Anisotropic, Filter::Linear].map(|filter| layout::sampler(device, filter));

    map.materials().textures.map(|id, slots| {
        let row = wgpu::BufferBinding {
            buffer: &rows,
            offset: id.row() as u64 * MATERIAL_STEP,
            size: wgpu::BufferSize::new(size_of::<SurfaceRow>() as u64),
        };
        // In the order of `surface::groups`.
        let mut resources = vec![wgpu::BindingResource::Buffer(row)];
        resources.extend(samplers.iter().map(wgpu::BindingResource::Sampler));
        resources.extend(slots.iter().map(|(slot, texture)| {
            wgpu::BindingResource::TextureView(match texture {
                Some(texture) => &textures[*texture],
                None => &neutral[slot.neutral() as usize],
            })
        }));
        let entries: Vec<_> = (0..)
            .zip(resources)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(map.names().materials[id].as_str()),
            layout,
            entries: &entries,
        })
    })
}

fn one_texel(maker: &mut Maker<'_, '_>, neutral: Neutral) -> wgpu::TextureView {
    let texture = maker.texture(
        Kind::Textures,
        "neutral",
        TextureFormat::Rgba16Float,
        [1, 1],
        1,
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
    );
    let half: u16 = match neutral {
        Neutral::Black => 0,
        Neutral::Half => 0x3800,
        Neutral::White => 0x3C00,
    };
    write_mip(maker, &texture, 0, bytemuck::cast_slice(&[half; 4]));
    texture.create_view(&Default::default())
}
