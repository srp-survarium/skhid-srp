// SPDX-License-Identifier: GPL-3.0-or-later
//! All pipelines that a map can need, made while it loads.

use frame::plan::Step;
use frame::{PassId, Plan, Read};
use scene::Map;
use scene::draws::Group;
use scene::ids::{Column, MaterialId};
use scene::space::Facing;
use shaders::show::{self, Show};
use shaders::surface::{self, Pass, Program, Sides, SurfaceKey};
use shaders::target::Target;
use wgpu::{CompareFunction, Face, FrontFace};

use crate::Card;
use crate::budget::Maker;
use crate::decals::Decals;
use crate::layout;
use crate::still::Textures;

/// What the still models are drawn with in one of the passes.
pub(crate) struct Stills {
    /// Each is of another key or facing.
    pipelines: Vec<wgpu::RenderPipeline>,
    /// Which of them each group of the map takes. `None`: the pass does not draw it.
    by_group: Vec<Option<u16>>,
}

impl Stills {
    pub fn of_group(&self, group: usize) -> Option<(u16, &wgpu::RenderPipeline)> {
        self.by_group[group].map(|number| (number, &self.pipelines[usize::from(number)]))
    }

    pub fn count(&self) -> usize {
        self.pipelines.len()
    }
}

/// The bind groups' layouts of the still models' programs: the frame's, the pass's, the material's.
pub(crate) struct Layouts {
    pub groups: [wgpu::BindGroupLayout; 3],
    pipeline: wgpu::PipelineLayout,
    module: wgpu::ShaderModule,
}

impl Layouts {
    pub fn new(card: &Card) -> Self {
        let device = &card.device;
        let names = ["frame", "pass", "material"];
        let of = surface::groups();
        let groups: [_; 3] =
            std::array::from_fn(|number| layout::group(device, names[number], &of[number]));
        let pipeline = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("still models"),
            bind_group_layouts: &groups.each_ref().map(Some),
            immediate_size: 0,
        });
        Self {
            groups,
            pipeline,
            module: module(device, "surface", surface::source()),
        }
    }

    /// The pipelines of a step for all groups of the map that `draws`.
    pub fn stills(
        &self,
        card: &Card,
        map: &Map,
        pass: Pass,
        step: &Step,
        draws: impl Fn(&Group) -> bool,
    ) -> Stills {
        let mut kinds = Vec::<(SurfaceKey, Facing)>::new();
        let mut pipelines = Vec::new();
        let by_group = (map.draws().groups().iter())
            .map(|group| {
                if !draws(group) {
                    return None;
                }
                let kind = (map.materials().keys[group.material], group.facing);
                let known = kinds.iter().position(|known| *known == kind);
                let number = known.unwrap_or_else(|| {
                    kinds.push(kind);
                    pipelines.push(self.still(card, pass, step, kind));
                    kinds.len() - 1
                });
                Some(u16::try_from(number).expect("there are 28 kinds"))
            })
            .collect();
        Stills {
            pipelines,
            by_group,
        }
    }

    fn still(
        &self,
        card: &Card,
        pass: Pass,
        step: &Step,
        (key, facing): (SurfaceKey, Facing),
    ) -> wgpu::RenderPipeline {
        let program = Program::of(pass, key.form);
        let options = wgpu::PipelineCompilationOptions {
            constants: &program.overrides,
            ..Default::default()
        };
        let attributes = layout::attributes(program.streams);
        let buffers: Vec<_> = (program.streams.iter().zip(&attributes))
            .map(|(stream, attributes)| {
                Some(wgpu::VertexBufferLayout {
                    array_stride: stream.stride() as u64,
                    step_mode: layout::step(*stream),
                    attributes,
                })
            })
            .collect();
        card.device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(&format!("{pass:?} {key:?} {facing:?}")),
                layout: Some(&self.pipeline),
                vertex: wgpu::VertexState {
                    module: &self.module,
                    entry_point: Some(program.vertex),
                    compilation_options: options.clone(),
                    buffers: &buffers,
                },
                primitive: wgpu::PrimitiveState {
                    // As the game's: the corners of a front run clockwise (0x3E2DFD).
                    front_face: match facing {
                        Facing::AsMade => FrontFace::Cw,
                        Facing::Mirrored => FrontFace::Ccw,
                    },
                    cull_mode: match key.sides {
                        Sides::One => Some(Face::Back),
                        Sides::Two => None,
                    },
                    ..Default::default()
                },
                depth_stencil: Some(depth(step)),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &self.module,
                    entry_point: Some(program.pixel),
                    compilation_options: options,
                    targets: &colours(program.targets, step),
                }),
                multiview_mask: None,
                cache: None,
            })
    }
}

/// Of two surfaces at the same depth the later one in the map's list is seen, in the thin pass as in those after it.
fn depth(step: &Step) -> wgpu::DepthStencilState {
    let only_same = step.reads.contains(&Read::SameDepth);
    wgpu::DepthStencilState {
        format: layout::target(Target::Depth),
        depth_write_enabled: Some(!only_same),
        depth_compare: Some(if only_same {
            CompareFunction::Equal
        } else {
            CompareFunction::GreaterEqual
        }),
        stencil: Default::default(),
        bias: Default::default(),
    }
}

/// What the step keeps of a program's `targets`.
fn colours(targets: &[Target], step: &Step) -> Vec<Option<wgpu::ColorTargetState>> {
    let state = |target: &Target| {
        let kept = step.writes.iter().any(|written| written.target == *target);
        kept.then(|| layout::target(*target).into())
    };
    targets.iter().map(state).collect()
}

/// The programs of [`Show`].
pub(crate) struct Views {
    pub layout: wgpu::BindGroupLayout,
    /// By their numbers.
    pipelines: [wgpu::RenderPipeline; Show::ALL.len()],
}

impl Views {
    pub fn new(card: &Card, step: &Step) -> Self {
        let device = &card.device;
        let reads = step.by_program();
        let layout = layout::group(device, "show", &show::group(&reads));
        let module = module(device, "show", show::source(&reads));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("show"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipelines = Show::ALL.map(|show| {
            let options = wgpu::PipelineCompilationOptions {
                constants: &[(Show::CHOICE.list, f64::from(show as u32))],
                ..Default::default()
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(&format!("show {show:?}")),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(show::VERTEX),
                    compilation_options: options.clone(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(show::PIXEL),
                    compilation_options: options,
                    targets: &colours(&[Target::Picture], step),
                }),
                multiview_mask: None,
                cache: None,
            })
        });
        Self { layout, pipelines }
    }

    pub fn of(&self, show: Show) -> &wgpu::RenderPipeline {
        &self.pipelines[show as usize]
    }
}

pub(crate) fn module(device: &wgpu::Device, name: &str, source: String) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(name),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

/// The pipelines of all steps of a plan.
pub(crate) enum StepPipelines {
    Stills(Pass, Stills),
    Decals(Decals),
    Show(Views),
}

impl StepPipelines {
    /// In the plan's order. `lacking`: those materials that have something no program draws.
    pub fn of(
        layouts: &Layouts,
        map: &Map,
        lacking: &Column<MaterialId, bool>,
        plan: &Plan,
        textures: &Textures,
        view: &wgpu::Buffer,
        maker: &mut Maker<'_, '_>,
    ) -> Vec<Self> {
        let card = maker.card;
        let mut of = |step: &Step| {
            let stills = |pass, draws: &dyn Fn(&Group) -> bool| {
                Self::Stills(pass, layouts.stills(card, map, pass, step, draws))
            };
            match step.pass {
                PassId::Thin => stills(Pass::Thin, &|_| true),
                PassId::Materials => stills(Pass::Materials, &|_| true),
                PassId::Lacking => stills(Pass::Lacking, &|group| lacking[group.material]),
                PassId::Decals => Self::Decals(Decals::new(map, step, textures, view, maker)),
                PassId::Show => Self::Show(Views::new(card, step)),
            }
        };
        plan.steps().iter().map(&mut of).collect()
    }
}
