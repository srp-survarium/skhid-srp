// SPDX-License-Identifier: GPL-3.0-or-later
use frame::plan::{Begins, Ends, Step, Written};
use frame::{Frame, Plan, Size, Stripes};
use game_files::{Files, ParseError, Path, ReadError};
use scene::Map;
use scene::ids::{Column, MaterialId};
use shaders::bind::Stream;
use shaders::present;
use shaders::surface::{Form, Pass, Program};
use shaders::target::Target;
use shaders::view::Depth;
use thiserror::Error;
use wgpu::{ErrorFilter, LoadOp, MapMode, PollType, StoreOp};

use crate::budget::{Budget, Kind, Maker};
use crate::card::Card;
use crate::layout;
use crate::limits::{self, OverLimit};
use crate::pipelines::{Layouts, StepPipelines, Stills, Views};
use crate::screen::{Read, Screen};
use crate::still::{self, Geometry};
use crate::uploads::Uploads;

/// A map on a card, ready to be drawn.
pub struct Renderer<'here> {
    pub(crate) card: &'here Card,
    map: &'here Map,
    plan: Plan,
    /// Which targets the host reads.
    back: Vec<Target>,
    budget: Budget,
    geometry: Geometry,
    pub(crate) layouts: Layouts,
    pub(crate) materials: Column<MaterialId, wgpu::BindGroup>,
    /// Of each step of the plan.
    pipelines: Vec<StepPipelines>,
    uploads: Uploads,
    /// The first two groups of the still models' programs.
    of_frame: wgpu::BindGroup,
    of_pass: wgpu::BindGroup,
    screen: Screen,
    screen_groups: ScreenGroups,
}

#[derive(Debug, Error)]
pub enum PrepareError {
    #[error(transparent)]
    OverLimit(#[from] OverLimit),
    #[error(transparent)]
    Read(#[from] ReadError),
    #[error(transparent)]
    Parse(#[from] ParseError),
    #[error("{0} is another texture than when the map was built")]
    Changed(Path),
    #[error("the card ran out of memory or refused something: {0}")]
    Refused(wgpu::Error),
    #[error("the card no longer answers: {0}")]
    Lost(#[from] wgpu::PollError),
}

impl<'here> Renderer<'here> {
    /// Uploads `map`, whose textures it reads from `files`, and makes everything that `plan` needs to draw it at `size`.
    ///
    /// `lacking` are the materials that get stripes. The host may [read](Self::read) the targets `back`, which the plan
    /// has.
    pub async fn prepare(
        card: &'here Card,
        map: &'here Map,
        files: &mut impl Files,
        lacking: &Column<MaterialId, bool>,
        plan: Plan,
        back: &[Target],
        size: Size,
    ) -> Result<Self, PrepareError> {
        let formats = limits::check(map)?;
        limits::check_size(size)?;
        let device = &card.device;
        let memory = device.push_error_scope(ErrorFilter::OutOfMemory);
        let faults = device.push_error_scope(ErrorFilter::Validation);

        let mut budget = Budget::default();
        let mut maker = Maker {
            card,
            budget: &mut budget,
        };
        let layouts = Layouts::new(card);
        let geometry = Geometry::new(map, &mut maker);
        let placements = still::placements(map, &mut maker);
        let textures = still::textures(map, &formats, files, &mut maker)?;
        let [frame_layout, pass_layout, material_layout] = &layouts.groups;
        let materials = still::materials(map, &textures, material_layout, &mut maker);
        let uploads = Uploads::new(map, &mut maker);
        let whole = wgpu::Buffer::as_entire_binding;
        let of_frame = [&uploads.moment, &placements].map(whole);
        let of_frame = group(card, "frame", frame_layout, of_frame);
        let of_pass = group(card, "pass", pass_layout, [whole(&uploads.view)]);
        let pipelines = StepPipelines::of(card, &layouts, map, lacking, &plan);
        let screen = Screen::new(&plan, back, size, &mut maker)?;
        let screen_groups = ScreenGroups::new(card, &plan, &pipelines, &screen, &uploads);

        for scope in [faults, memory] {
            if let Some(error) = scope.pop().await {
                return Err(PrepareError::Refused(error));
            }
        }
        Ok(Self {
            card,
            map,
            plan,
            back: back.to_vec(),
            budget,
            geometry,
            layouts,
            materials,
            pipelines,
            uploads,
            of_frame,
            of_pass,
            screen,
            screen_groups,
        })
    }

    /// Makes the targets anew.
    pub fn resize(&mut self, size: Size) -> Result<(), PrepareError> {
        limits::check_size(size)?;
        for kind in [Kind::Targets, Kind::ReadBack] {
            self.budget.nothing_of(kind);
        }
        let mut maker = Maker {
            card: self.card,
            budget: &mut self.budget,
        };
        self.screen = Screen::new(&self.plan, &self.back, size, &mut maker)?;
        self.screen_groups = ScreenGroups::new(
            self.card,
            &self.plan,
            &self.pipelines,
            &self.screen,
            &self.uploads,
        );
        Ok(())
    }

    /// For [`present`](shaders::present).
    pub(crate) fn picture(&self) -> Option<&wgpu::BindGroup> {
        self.screen_groups.picture.as_ref()
    }

    pub fn budget(&self) -> &Budget {
        &self.budget
    }

    pub fn size(&self) -> Size {
        self.screen.size
    }

    /// How many pipelines were made.
    pub fn pipelines(&self) -> usize {
        let of = |step: &StepPipelines| match step {
            StepPipelines::Stills(_, stills) => stills.count(),
            StepPipelines::Show(_) => shaders::show::Show::ALL.len(),
        };
        self.pipelines.iter().map(of).sum()
    }

    /// Draws `frame`, which is of this renderer's map.
    pub fn draw(&self, frame: &Frame) {
        let mut commands = self.card.device.create_command_encoder(&Default::default());
        let written = self.uploads.write(self.card, frame, &mut commands);
        for (step, pipelines) in self.plan.steps().iter().zip(&self.pipelines) {
            match pipelines {
                StepPipelines::Stills(Pass::Lacking, _) if frame.shot().stripes == Stripes::Off => {
                }
                StepPipelines::Stills(pass, stills) => {
                    // All forms of a pass give back the same.
                    let targets = Program::of(*pass, Form::Whole).targets;
                    let mut drawn = self.begin(&mut commands, step, targets);
                    self.draw_stills(&mut drawn, *pass, stills, frame);
                }
                StepPipelines::Show(views) => {
                    let mut drawn = self.begin(&mut commands, step, &[Target::Picture]);
                    drawn.set_pipeline(views.of(frame.shot().show));
                    drawn.set_bind_group(0, &self.screen_groups.shown, &[]);
                    drawn.draw(0..3, 0..1);
                }
            }
        }
        self.card.queue.submit([commands.finish()]);
        self.uploads.give_back(written);
    }

    /// Begins a step whose programs give back `targets`.
    fn begin<'pass>(
        &self,
        commands: &'pass mut wgpu::CommandEncoder,
        step: &Step,
        targets: &[Target],
    ) -> wgpu::RenderPass<'pass> {
        let written = |target| step.writes.iter().find(|written| written.target == target);
        const MOST: usize = 8;
        let mut colours = [const { None }; MOST];
        for (colour, target) in colours.iter_mut().zip(targets) {
            *colour = written(*target).map(|written| wgpu::RenderPassColorAttachment {
                view: self.screen.view(*target),
                depth_slice: None,
                resolve_target: None,
                // 0 is the sky, and nothing, in each of them.
                ops: operations(written, wgpu::Color::TRANSPARENT),
            });
        }
        let depth_ops = written(Target::Depth).map(|written| operations(written, Depth::NOTHING.0));
        let reads_depth = step.reads.contains(&frame::Read::SameDepth);
        let depth =
            (depth_ops.is_some() || reads_depth).then(|| wgpu::RenderPassDepthStencilAttachment {
                view: self.screen.view(Target::Depth),
                depth_ops,
                stencil_ops: None,
            });
        commands.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &colours[..targets.len()],
            depth_stencil_attachment: depth,
            ..Default::default()
        })
    }

    fn draw_stills(
        &self,
        drawn: &mut wgpu::RenderPass<'_>,
        pass: Pass,
        stills: &Stills,
        frame: &Frame,
    ) {
        let Size { width, height } = self.screen.size;
        let (width, height) = (width.get() as f32, height.get() as f32);
        drawn.set_viewport(0.0, 0.0, width, height, 0.0, Depth::WORLD);
        drawn.set_bind_group(0, &self.of_frame, &[]);
        drawn.set_bind_group(1, &self.of_pass, &[]);
        drawn.set_index_buffer(self.geometry.indices.slice(..), wgpu::IndexFormat::Uint16);
        let (mut pipeline, mut material) = (None, None);
        for (number, group, instances) in frame.draws(self.map) {
            let Some((of, set)) = stills.of_group(number) else {
                continue;
            };
            if pipeline != Some(of) {
                pipeline = Some(of);
                drawn.set_pipeline(set);
                let form = self.map.materials().keys[group.material].form;
                for (slot, stream) in Program::of(pass, form).streams.iter().enumerate() {
                    let buffer = self.stream(*stream);
                    drawn.set_vertex_buffer(slot as u32, buffer.slice(..));
                }
            }
            if material != Some(group.material) {
                material = Some(group.material);
                drawn.set_bind_group(2, &self.materials[group.material], &[]);
            }
            let mesh = &self.map.geometry().meshes[group.mesh];
            let indices = mesh.first_index..mesh.first_index + mesh.index_count;
            // Fits: `limits` has checked it.
            drawn.draw_indexed(indices, mesh.first_vertex as i32, instances);
        }
    }

    fn stream(&self, stream: Stream) -> &wgpu::Buffer {
        self.geometry.stream(stream, &self.uploads.instances)
    }

    /// One of the targets that the host asked for, as the last picture left it. It waits for the card.
    pub fn read(&self, target: Target) -> Result<Read, wgpu::PollError> {
        let mut commands = self.card.device.create_command_encoder(&Default::default());
        let buffer = self.screen.copy_back(target, &mut commands);
        self.card.queue.submit([commands.finish()]);
        buffer.map_async(MapMode::Read, .., |mapped| {
            mapped.expect("the buffer was made to be read");
        });
        self.card.device.poll(PollType::wait_indefinitely())?;
        let mapped = (buffer.get_mapped_range(..)).expect("the wait was for this");
        let read = self.screen.read(target, &mapped);
        drop(mapped);
        buffer.unmap();
        Ok(read)
    }
}

fn operations<V>(written: &Written, nothing: V) -> wgpu::Operations<V> {
    wgpu::Operations {
        load: match written.begins {
            Begins::Cleared => LoadOp::Clear(nothing),
            Begins::Kept => LoadOp::Load,
        },
        store: match written.ends {
            Ends::Needed => StoreOp::Store,
            Ends::Dropped => StoreOp::Discard,
        },
    }
}

/// `all` are in the order of the layout.
fn group<'all>(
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

/// The bind groups that name the screen's targets. `None`: the plan has no such step.
struct ScreenGroups {
    /// What [`Views`] reads.
    shown: Option<wgpu::BindGroup>,
    /// What a window reads.
    picture: Option<wgpu::BindGroup>,
}

impl ScreenGroups {
    fn new(
        card: &Card,
        plan: &Plan,
        pipelines: &[StepPipelines],
        screen: &Screen,
        uploads: &Uploads,
    ) -> Self {
        let view = |target| wgpu::BindingResource::TextureView(screen.view(target));
        let of = |(step, pipelines): (&Step, &StepPipelines)| match pipelines {
            StepPipelines::Show(Views { layout, .. }) => {
                // In the order of `show::group`.
                let views = step.own().into_iter().map(view);
                let all = views.chain([uploads.colours.as_entire_binding()]);
                Some(group(card, "show", layout, all))
            }
            StepPipelines::Stills(..) => None,
        };
        let has_picture = (plan.lives().iter()).any(|life| life.target == Target::Picture);
        Self {
            shown: plan.steps().iter().zip(pipelines).find_map(of),
            picture: has_picture.then(|| {
                let layout = layout::group(&card.device, "present", &present::group());
                group(card, "present", &layout, [view(Target::Picture)])
            }),
        }
    }
}
