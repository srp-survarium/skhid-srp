// SPDX-License-Identifier: GPL-3.0-or-later
//! What the map paints over its still models.

use frame::Frame;
use frame::plan::Step;
use scene::Map;
use scene::ids::{Column, LookId};
use shaders::decal;
use shaders::shared::words;
use wgpu::{BlendComponent, BlendFactor, BlendOperation, BlendState, BufferUsages, ColorWrites};

use crate::Card;
use crate::budget::{Kind, Maker};
use crate::layout::{self, fill};
use crate::pipelines::module;
use crate::screen::Screen;
use crate::still::Textures;

pub(crate) struct Decals {
    pipeline: wgpu::RenderPipeline,
    /// The view and the map's decals.
    of_frame: wgpu::BindGroup,
    pass_layout: wgpu::BindGroupLayout,
    looks: Column<LookId, wgpu::BindGroup>,
}

impl Decals {
    pub fn new(
        map: &Map,
        step: &Step,
        textures: &Textures,
        view: &wgpu::Buffer,
        maker: &mut Maker<'_, '_>,
    ) -> Self {
        let reads = step.by_program();
        let device = &maker.card.device;
        let groups = decal::groups(&reads);
        let layouts: [_; 3] =
            std::array::from_fn(|number| layout::group(device, "decals", &groups[number]));
        let pipeline = pipeline(device, &layouts, decal::source(&reads));

        let rows: Vec<_> = map.decals().rows.rows().iter().flat_map(words).collect();
        let bytes = bytemuck::cast_slice(&rows);
        let rows = maker.filled(Kind::Tables, "decals", BufferUsages::STORAGE, &[bytes]);
        let [of_frame, pass_layout, look] = layouts;
        let looks = map.looks();
        Self {
            pipeline,
            of_frame: fill(
                maker.card,
                "decals",
                &of_frame,
                [view, &rows].map(wgpu::Buffer::as_entire_binding),
            ),
            pass_layout,
            looks: textures.groups(
                &map.names().looks,
                &looks.numbers,
                decal::FILTERS,
                |look| {
                    looks.textures[look]
                        .iter()
                        .map(|(slot, of)| (slot.neutral(), *of))
                },
                &look,
                maker,
            ),
        }
    }

    /// The bind group with what `step` reads of `screen`.
    pub fn of_pass(&self, card: &Card, step: &Step, screen: &Screen) -> wgpu::BindGroup {
        fill(card, "decals", &self.pass_layout, screen.read_by(step))
    }

    pub fn draw(
        &self,
        drawn: &mut wgpu::RenderPass<'_>,
        of_pass: &Option<wgpu::BindGroup>,
        frame: &Frame,
    ) {
        drawn.set_pipeline(&self.pipeline);
        drawn.set_bind_group(0, &self.of_frame, &[]);
        drawn.set_bind_group(1, of_pass, &[]);
        for paint in frame.paints() {
            drawn.set_bind_group(2, &self.looks[paint.look], &[]);
            drawn.draw(0..decal::CORNERS, paint.decals.clone());
        }
    }
}

fn pipeline(
    device: &wgpu::Device,
    groups: &[wgpu::BindGroupLayout; 3],
    source: String,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("decals"),
        bind_group_layouts: &groups.each_ref().map(Some),
        immediate_size: 0,
    });
    let module = module(device, "decal", source);
    // The program says with the fourth number how much covers what is there (0x1E3644). Of a target with four numbers
    // the fourth stays (0x1E37B0).
    let over = BlendComponent {
        src_factor: BlendFactor::SrcAlpha,
        dst_factor: BlendFactor::OneMinusSrcAlpha,
        operation: BlendOperation::Add,
    };
    let targets = decal::TARGETS.map(|target| {
        Some(wgpu::ColorTargetState {
            format: layout::target(target),
            blend: Some(BlendState {
                color: over,
                alpha: over,
            }),
            write_mask: ColorWrites::COLOR,
        })
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("decals"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some(decal::VERTEX),
            compilation_options: Default::default(),
            buffers: &[],
        },
        // The far sides of the boxes, that the eye may be in one: each pixel then has one of them. No depth: the program
        // looks where the surface lies.
        primitive: wgpu::PrimitiveState {
            front_face: wgpu::FrontFace::Cw,
            cull_mode: Some(wgpu::Face::Front),
            ..Default::default()
        },
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some(decal::PIXEL),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}
