// SPDX-License-Identifier: GPL-3.0-or-later
//! The passes that are one triangle over the whole picture.

use frame::plan::Step;
use scene::Map;
use shaders::bind::{Group, Reads};
use shaders::finish::{self, CUBE_SIDE};
use shaders::shared::words;
use shaders::show::Show;
use shaders::sky;
use shaders::target::Target;
use shaders::{present, show};
use wgpu::{
    BindingResource, BlendComponent, BlendFactor, BlendOperation, BlendState, BufferUsages,
    ColorWrites, TextureFormat,
};

use crate::Card;
use crate::budget::{Kind, Maker};
use crate::layout::{self, fill};
use crate::pipelines::module;
use crate::still::Textures;
use crate::uploads::Uploads;

/// One of them, with what it is told besides what other passes have written.
pub(crate) struct FullScreen {
    name: &'static str,
    /// What it draws into, as the plan knows it.
    pub target: Target,
    /// One, or one for each [`Show`].
    pipelines: Vec<wgpu::RenderPipeline>,
    told: wgpu::BindGroup,
    reads: wgpu::BindGroupLayout,
}

/// A program of `shaders`.
struct Program {
    name: &'static str,
    groups: [Group; 2],
    source: String,
    vertex: &'static str,
    pixel: &'static str,
    target: Target,
}

/// The programs give what they add, and with the fourth number the share that they take of what was there.
const OVER: BlendState = {
    let over = BlendComponent {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::OneMinusSrcAlpha,
        operation: BlendOperation::Add,
    };
    BlendState {
        color: over,
        alpha: over,
    }
};

impl FullScreen {
    pub fn sky(
        map: &Map,
        step: &Step,
        textures: &Textures,
        uploads: &Uploads,
        maker: &mut Maker<'_, '_>,
    ) -> Self {
        let weather = map.weather();
        let row = words(&weather.row);
        let row = maker.filled(
            Kind::Tables,
            "weather",
            BufferUsages::UNIFORM,
            &[bytemuck::cast_slice(&row)],
        );
        let air: Vec<_> = weather.air.iter().flat_map(words).collect();
        let air = maker.filled(
            Kind::Tables,
            "air",
            BufferUsages::STORAGE,
            &[bytemuck::cast_slice(&air)],
        );
        let samplers = sky::FILTERS.map(|filter| layout::sampler(&maker.card.device, filter));
        let clouds = (weather.textures.iter())
            .map(|(slot, of)| BindingResource::TextureView(textures.view(slot.neutral(), *of)));
        let told = [&uploads.view, &uploads.moment, &row, &air]
            .map(wgpu::Buffer::as_entire_binding)
            .into_iter()
            .chain(samplers.iter().map(BindingResource::Sampler))
            .chain(clouds);
        let reads = step.by_program();
        let program = Program {
            name: "sky",
            groups: sky::groups(&reads),
            source: sky::source(&reads),
            vertex: sky::VERTEX,
            pixel: sky::PIXEL,
            target: sky::TARGET,
        };
        let target = wgpu::ColorTargetState {
            format: layout::target(sky::TARGET),
            blend: Some(OVER),
            write_mask: ColorWrites::COLOR,
        };
        Self::new(maker.card, program, target, &[&[]], told)
    }

    pub fn finish(map: &Map, step: &Step, maker: &mut Maker<'_, '_>) -> Self {
        let weather = map.weather();
        let row = words(&weather.finish);
        let row = maker.filled(
            Kind::Tables,
            "finish",
            BufferUsages::UNIFORM,
            &[bytemuck::cast_slice(&row)],
        );
        let cube = maker
            .volume(
                Kind::Textures,
                "grading",
                TextureFormat::Bgra8Unorm,
                CUBE_SIDE,
                weather.cube.texels(),
            )
            .create_view(&Default::default());
        let sampler = layout::sampler(&maker.card.device, finish::FILTER);
        let told = [
            row.as_entire_binding(),
            BindingResource::Sampler(&sampler),
            BindingResource::TextureView(&cube),
        ];
        let reads = step.by_program();
        let program = Program {
            name: "finish",
            groups: finish::groups(&reads),
            source: finish::source(&reads),
            vertex: finish::VERTEX,
            pixel: finish::PIXEL,
            target: finish::TARGET,
        };
        let target = layout::target(finish::TARGET).into();
        Self::new(maker.card, program, target, &[&[]], told)
    }

    /// A pipeline for each [`Show`], by their numbers.
    pub fn show(card: &Card, step: &Step, uploads: &Uploads) -> Self {
        let reads = step.by_program();
        let program = Program {
            name: "show",
            groups: show::groups(&reads),
            source: show::source(&reads),
            vertex: show::VERTEX,
            pixel: show::PIXEL,
            target: show::TARGET,
        };
        let target = layout::target(show::TARGET).into();
        let all = Show::ALL.map(|show| [(Show::CHOICE.list, f64::from(show as u32))]);
        let all = all.each_ref().map(|one| one.as_slice());
        let told = [uploads.colours.as_entire_binding()];
        Self::new(card, program, target, &all, told)
    }

    /// Into a target of `format`: the plan's, or a window's.
    pub fn present(card: &Card, reads: &[Reads], format: TextureFormat, uploads: &Uploads) -> Self {
        let program = Program {
            name: "present",
            groups: present::groups(reads),
            source: present::source(reads),
            vertex: present::VERTEX,
            pixel: present::PIXEL,
            target: present::TARGET,
        };
        let told = [uploads.present.as_entire_binding()];
        Self::new(card, program, format.into(), &[&[]], told)
    }

    /// `overrides`: of each pipeline.
    fn new<'told>(
        card: &Card,
        program: Program,
        target: wgpu::ColorTargetState,
        overrides: &[&[(&str, f64)]],
        told: impl IntoIterator<Item = BindingResource<'told>>,
    ) -> Self {
        let device = &card.device;
        let name = program.name;
        let layouts = (program.groups.each_ref()).map(|group| layout::group(device, name, group));
        let module = module(device, name, program.source);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(name),
            bind_group_layouts: &layouts.each_ref().map(Some),
            immediate_size: 0,
        });
        let pipeline = |constants: &&[(&str, f64)]| {
            let options = wgpu::PipelineCompilationOptions {
                constants,
                ..Default::default()
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(program.vertex),
                    compilation_options: options.clone(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(program.pixel),
                    compilation_options: options,
                    targets: &[Some(target.clone())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipelines = overrides.iter().map(pipeline).collect();
        let [of_told, reads] = layouts;
        Self {
            name,
            target: program.target,
            pipelines,
            told: fill(card, name, &of_told, told),
            reads,
        }
    }

    pub fn count(&self) -> usize {
        self.pipelines.len()
    }

    /// The bind group with what it reads of the screen, in the order of its bindings.
    pub fn of_pass<'screen>(
        &self,
        card: &Card,
        reads: impl IntoIterator<Item = BindingResource<'screen>>,
    ) -> wgpu::BindGroup {
        fill(card, self.name, &self.reads, reads)
    }

    /// `number`: of its pipeline.
    pub fn draw(
        &self,
        drawn: &mut wgpu::RenderPass<'_>,
        reads: &Option<wgpu::BindGroup>,
        number: usize,
    ) {
        drawn.set_pipeline(&self.pipelines[number]);
        drawn.set_bind_group(0, &self.told, &[]);
        drawn.set_bind_group(1, reads, &[]);
        drawn.draw(0..3, 0..1);
    }
}
