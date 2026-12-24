// SPDX-License-Identifier: GPL-3.0-or-later
//! Everything on the card is made here, and counted.

use std::fmt;

use wgpu::util::{DeviceExt, TextureDataOrder, align_to};
use wgpu::{BufferUsages, TextureFormat, TextureUsages};

use crate::Card;

/// What memory on the card is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Textures,
    /// Vertices and indices.
    Geometry,
    /// What is known of placed models and materials.
    Tables,
    /// What each picture is told anew, with the buffers that bring it there.
    Pictures,
    Targets,
    /// For the way back from the card.
    ReadBack,
}

impl Kind {
    pub const ALL: [Self; 6] = [
        Self::Textures,
        Self::Geometry,
        Self::Tables,
        Self::Pictures,
        Self::Targets,
        Self::ReadBack,
    ];
}

/// How many bytes of each kind were asked for. What a card adds between things is not in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Budget([u64; Kind::ALL.len()]);

impl Budget {
    pub fn of(&self, kind: Kind) -> u64 {
        self.0[kind as usize]
    }

    pub fn sum(&self) -> u64 {
        self.0.iter().sum()
    }

    fn add(&mut self, kind: Kind, bytes: u64) {
        self.0[kind as usize] += bytes;
    }

    pub(crate) fn nothing_of(&mut self, kind: Kind) {
        self.0[kind as usize] = 0;
    }
}

impl fmt::Display for Budget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mebibytes = |bytes: u64| bytes as f64 / f64::from(1 << 20);
        for kind in Kind::ALL {
            writeln!(f, "{:>9.2} MiB  {kind:?}", mebibytes(self.of(kind)))?;
        }
        write!(f, "{:>9.2} MiB  in all", mebibytes(self.sum()))
    }
}

/// Makes buffers and textures. Only loading and a change of the picture's size have one, so nothing else can.
pub(crate) struct Maker<'card, 'budget> {
    pub card: &'card Card,
    pub budget: &'budget mut Budget,
}

impl Maker<'_, '_> {
    pub fn buffer(
        &mut self,
        kind: Kind,
        label: &str,
        usage: BufferUsages,
        size: u64,
    ) -> wgpu::Buffer {
        self.budget.add(kind, size);
        self.card.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage,
            mapped_at_creation: false,
        })
    }

    /// A buffer with `parts` in it, one after another.
    pub fn filled(
        &mut self,
        kind: Kind,
        label: &str,
        usage: BufferUsages,
        parts: &[&[u8]],
    ) -> wgpu::Buffer {
        let filled = parts.iter().map(|part| part.len()).sum::<usize>();
        // A copy is of whole words, and a binding is not empty.
        let size = align_to(filled as u64, wgpu::COPY_BUFFER_ALIGNMENT).max(16);
        self.budget.add(kind, size);
        let buffer = self.card.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage,
            mapped_at_creation: true,
        });
        let mut mapped = (buffer.get_mapped_range_mut(..)).expect("a new buffer is mapped");
        let mut from = 0;
        for part in parts {
            mapped.slice(from..from + part.len()).copy_from_slice(part);
            from += part.len();
        }
        drop(mapped);
        buffer.unmap();
        buffer
    }

    /// A flat one, or several of one size, with all mips empty.
    pub fn texture(
        &mut self,
        kind: Kind,
        label: &str,
        format: TextureFormat,
        [width, height, layers]: [u32; 3],
        mips: u32,
        usage: TextureUsages,
    ) -> wgpu::Texture {
        let texture = self.card.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: layers,
            },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let bytes: u64 = (0..mips).map(|mip| mip_bytes(&texture, mip)).sum();
        self.budget.add(kind, bytes * u64::from(layers));
        texture
    }

    /// `texels` are all of it: `side` of them along each axis, in rows of x, then y, then z.
    pub fn volume(
        &mut self,
        kind: Kind,
        label: &str,
        format: TextureFormat,
        side: u32,
        texels: &[u8],
    ) -> wgpu::Texture {
        self.budget.add(kind, texels.len() as u64);
        let texture = wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: side,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format,
            usage: TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        };
        let Card { device, queue, .. } = self.card;
        device.create_texture_with_data(queue, &texture, TextureDataOrder::LayerMajor, texels)
    }
}

/// Of one layer.
fn mip_bytes(texture: &wgpu::Texture, mip: u32) -> u64 {
    let format = texture.format();
    let mip = (texture.size())
        .mip_level_size(mip, wgpu::TextureDimension::D2)
        .physical_size(format);
    let (across, down) = format.block_dimensions();
    let block = format.block_copy_size(None).unwrap_or(0);
    u64::from(mip.width / across) * u64::from(mip.height / down) * u64::from(block)
}
