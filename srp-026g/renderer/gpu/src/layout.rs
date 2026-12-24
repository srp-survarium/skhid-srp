// SPDX-License-Identifier: GPL-3.0-or-later
//! What `shaders` declares, in wgpu's words. Nothing here is decided twice.

use game_files::texture::{Encoding, Format};
use shaders::bind::{Bound, Filter, Group, Reads, Stages, Steps, Stream, VertexFormat};
use shaders::target::{Target, TargetFormat};
use wgpu::{
    BindingType, BufferBindingType, ShaderStages, TextureFormat, TextureSampleType,
    TextureViewDimension,
};

use crate::Card;

pub(crate) fn group(device: &wgpu::Device, label: &str, group: &Group) -> wgpu::BindGroupLayout {
    let entries: Vec<_> = (group.bindings.iter().enumerate())
        .map(|(number, binding)| wgpu::BindGroupLayoutEntry {
            binding: number as u32,
            visibility: match binding.seen_by {
                Stages::Vertex => ShaderStages::VERTEX,
                Stages::Pixel => ShaderStages::FRAGMENT,
                Stages::Both => ShaderStages::VERTEX_FRAGMENT,
            },
            ty: bound(binding.bound),
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &entries,
    })
}

/// A bind group of `all`, which are in the layout's order.
pub(crate) fn fill<'all>(
    card: &Card,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    all: impl IntoIterator<Item = wgpu::BindingResource<'all>>,
) -> wgpu::BindGroup {
    let entries: Vec<_> = (0..)
        .zip(all)
        .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
        .collect();
    card.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &entries,
    })
}

fn bound(bound: Bound) -> BindingType {
    let buffer = |ty, size: usize| BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: wgpu::BufferSize::new(size as u64),
    };
    let texture = |view_dimension, sample_type| BindingType::Texture {
        sample_type,
        view_dimension,
        multisampled: false,
    };
    let filtered = TextureSampleType::Float { filterable: true };
    match bound {
        Bound::Value(of) => buffer(BufferBindingType::Uniform, of.size),
        Bound::Rows { size, .. } => buffer(BufferBindingType::Storage { read_only: true }, size),
        Bound::Texture => texture(TextureViewDimension::D2, filtered),
        Bound::Volume => texture(TextureViewDimension::D3, filtered),
        Bound::Cubes => texture(TextureViewDimension::CubeArray, filtered),
        Bound::Written(Reads::Own(target) | Reads::Whole(target)) => texture(
            TextureViewDimension::D2,
            match target.format() {
                TargetFormat::Depth32Float => TextureSampleType::Depth,
                TargetFormat::R32Uint => TextureSampleType::Uint,
                TargetFormat::R32Float
                | TargetFormat::Rg8Unorm
                | TargetFormat::Rg16Float
                | TargetFormat::Rgba8Unorm
                | TargetFormat::Rgb10a2Unorm
                | TargetFormat::Rgba16Float => TextureSampleType::Float { filterable: false },
            },
        ),
        Bound::Sampler(_) => BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
    }
}

pub(crate) fn sampler(device: &wgpu::Device, filter: Filter) -> wgpu::Sampler {
    use wgpu::AddressMode::{ClampToEdge, Repeat};
    let ([across, along], anisotropy_clamp) = match filter {
        Filter::Anisotropic => ([Repeat; 2], 8),
        Filter::Linear => ([Repeat; 2], 1),
        Filter::AnisotropicToEdge => ([ClampToEdge; 2], 8),
        Filter::LinearToEdge => ([ClampToEdge; 2], 1),
        Filter::AnisotropicAround => ([Repeat, ClampToEdge], 8),
        Filter::LinearAround => ([Repeat, ClampToEdge], 1),
    };
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(filter.name()),
        address_mode_u: across,
        address_mode_v: along,
        // Of a volume, as the way along.
        address_mode_w: along,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp,
        ..Default::default()
    })
}

/// The attributes of `streams`, each with its place in all of them.
pub(crate) fn attributes(streams: &[Stream]) -> Vec<Vec<wgpu::VertexAttribute>> {
    let mut location = 0..;
    let of = |stream: &Stream| {
        let mut offset = 0;
        let one = |(attribute, shader_location): (&shaders::bind::Attribute, u32)| {
            let here = wgpu::VertexAttribute {
                format: match attribute.format {
                    VertexFormat::Float32x3 => wgpu::VertexFormat::Float32x3,
                    VertexFormat::Float16x2 => wgpu::VertexFormat::Float16x2,
                    VertexFormat::Unorm8x4 => wgpu::VertexFormat::Unorm8x4,
                    VertexFormat::Uint32 => wgpu::VertexFormat::Uint32,
                },
                offset,
                shader_location,
            };
            offset += attribute.format.bytes() as u64;
            here
        };
        stream
            .attributes()
            .iter()
            .zip(&mut location)
            .map(one)
            .collect()
    };
    streams.iter().map(of).collect()
}

pub(crate) fn step(stream: Stream) -> wgpu::VertexStepMode {
    match stream.steps() {
        Steps::ByVertex => wgpu::VertexStepMode::Vertex,
        Steps::ByInstance => wgpu::VertexStepMode::Instance,
    }
}

pub(crate) fn target(target: Target) -> TextureFormat {
    match target.format() {
        TargetFormat::Depth32Float => TextureFormat::Depth32Float,
        TargetFormat::R32Uint => TextureFormat::R32Uint,
        TargetFormat::R32Float => TextureFormat::R32Float,
        TargetFormat::Rg8Unorm => TextureFormat::Rg8Unorm,
        TargetFormat::Rg16Float => TextureFormat::Rg16Float,
        TargetFormat::Rgba8Unorm => TextureFormat::Rgba8Unorm,
        TargetFormat::Rgb10a2Unorm => TextureFormat::Rgb10a2Unorm,
        TargetFormat::Rgba16Float => TextureFormat::Rgba16Float,
    }
}

/// `None`: WebGPU has no such format.
pub(crate) fn texture(format: Format, encoding: Encoding) -> Option<TextureFormat> {
    Some(match (format, encoding) {
        (Format::Bc1, Encoding::Linear) => TextureFormat::Bc1RgbaUnorm,
        (Format::Bc1, Encoding::Srgb) => TextureFormat::Bc1RgbaUnormSrgb,
        (Format::Bc3, Encoding::Linear) => TextureFormat::Bc3RgbaUnorm,
        (Format::Bc3, Encoding::Srgb) => TextureFormat::Bc3RgbaUnormSrgb,
        (Format::Bgra8, Encoding::Linear) => TextureFormat::Bgra8Unorm,
        (Format::Bgra8, Encoding::Srgb) => TextureFormat::Bgra8UnormSrgb,
        (Format::R8, Encoding::Linear) => TextureFormat::R8Unorm,
        (Format::R8, Encoding::Srgb) => return None,
    })
}
