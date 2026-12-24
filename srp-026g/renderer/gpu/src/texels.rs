// SPDX-License-Identifier: GPL-3.0-or-later
//! What a program finds in a material's textures. For tools that hold the upload to the files; no picture needs it.

use scene::ids::MaterialId;
use shaders::surface::Slot;
use shaders::texels::{self, SIDE, Square};
use wgpu::{BufferUsages, MapMode, PollType, TextureFormat, TextureUsages};

use crate::pipelines::module;
use crate::renderer::Renderer;

/// Reads squares of [`SIDE`] texels through the bind groups that the materials are drawn with.
pub struct Texels<'here> {
    renderer: &'here Renderer<'here>,
    /// By slot.
    pipelines: [wgpu::RenderPipeline; Slot::ALL.len()],
    target: wgpu::Texture,
    back: wgpu::Buffer,
}

const FORMAT: TextureFormat = TextureFormat::Rgba32Float;
const TEXEL: u32 = 16;
const _: () = assert!((SIDE * TEXEL).is_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT));

impl<'here> Texels<'here> {
    pub fn new(renderer: &'here Renderer<'here>) -> Self {
        let device = &renderer.card.device;
        let module = module(device, "texels", texels::source());
        let [.., material] = &renderer.layouts.groups;
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("texels"),
            bind_group_layouts: &[None, None, Some(material)],
            immediate_size: 0,
        });
        let pipelines = Slot::ALL.map(|slot| {
            let options = wgpu::PipelineCompilationOptions {
                constants: &[(texels::SLOT, f64::from(slot as u32))],
                ..Default::default()
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(slot.name()),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(texels::VERTEX),
                    compilation_options: options.clone(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(texels::PIXEL),
                    compilation_options: options,
                    targets: &[Some(FORMAT.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        });
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("texels"),
            size: wgpu::Extent3d {
                width: SIDE,
                height: SIDE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let back = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("texels"),
            size: u64::from(SIDE * SIDE * TEXEL),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            renderer,
            pipelines,
            target,
            back,
        }
    }

    /// In rows of [`SIDE`]. Past the mip's edges they mean nothing.
    pub fn read(
        &self,
        material: MaterialId,
        slot: Slot,
        square: Square,
    ) -> Result<Vec<[f32; 4]>, wgpu::PollError> {
        let card = self.renderer.card;
        let mut commands = card.device.create_command_encoder(&Default::default());
        let view = self.target.create_view(&Default::default());
        let mut pass = commands.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("texels"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: Default::default(),
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipelines[slot as usize]);
        pass.set_bind_group(2, &self.renderer.materials[material], &[]);
        let instance = square.instance();
        pass.draw(0..3, instance..instance + 1);
        drop(pass);
        commands.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.back,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIDE * TEXEL),
                    rows_per_image: None,
                },
            },
            self.target.size(),
        );
        card.queue.submit([commands.finish()]);
        self.back.map_async(MapMode::Read, .., |mapped| {
            mapped.expect("the buffer was made to be read");
        });
        card.device.poll(PollType::wait_indefinitely())?;
        let mapped = (self.back.get_mapped_range(..)).expect("the wait was for this");
        let texels = bytemuck::cast_slice(&mapped).to_vec();
        drop(mapped);
        self.back.unmap();
        Ok(texels)
    }
}
