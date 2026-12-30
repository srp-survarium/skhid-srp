// SPDX-License-Identifier: GPL-3.0-or-later
use frame::plan::{Begins, Ends, Step, Written};
use frame::{Frame, PassId, Plan, Size, Stripes};
use game_files::{Files, ParseError, Path, ReadError};
use scene::Map;
use scene::ids::{Column, MaterialId};
use shaders::bind::{Filter, Stream};
use shaders::show::Show;
use shaders::surface::{Form, Pass, Program};
use shaders::target::Target;
use shaders::view::Depth;
use shaders::{decal, present};
use thiserror::Error;
use wgpu::{ErrorFilter, LoadOp, MapMode, PollType, StoreOp};

use crate::budget::{Budget, Kind, Maker};
use crate::card::Card;
use crate::full_screen::FullScreen;
use crate::layout::fill;
use crate::limits::{self, OverLimit};
use crate::pipelines::{Layouts, StepPipelines, Stills};
use crate::screen::{Read, Screen};
use crate::still::{self, Geometry, Textures};
use crate::uploads::Uploads;
use crate::window::Window;

/// A map on a card, ready to be drawn.
pub struct Renderer<'here> {
    pub(crate) card: &'here Card,
    map: &'here Map,
    plan: Plan,
    /// Which targets the host reads.
    back: Vec<Target>,
    /// The way into its window.
    window: Option<FullScreen>,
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

/// What a host does with the pictures.
pub enum Host<'host> {
    /// It [reads](Renderer::read) these targets, which the plan has.
    Reads(&'host [Target]),
    /// It has them [shown](Window::show). The plan has [`Target::Picture`].
    Shows(&'host Window),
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
    /// `lacking` are the materials that get stripes.
    pub async fn prepare(
        card: &'here Card,
        map: &'here Map,
        files: &mut impl Files,
        lacking: &Column<MaterialId, bool>,
        plan: Plan,
        host: Host<'_>,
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
        let textures = Textures::new(textures, still::cubes(map, files, &mut maker)?, &mut maker);
        let [frame_layout, pass_layout, material_layout] = &layouts.groups;
        let slots = &map.materials().textures;
        let materials = textures.groups(
            &map.names().materials,
            &map.materials().numbers,
            [Filter::Anisotropic, Filter::Linear],
            |material| {
                slots[material]
                    .iter()
                    .map(|(slot, of)| (slot.neutral(), *of))
            },
            material_layout,
            &mut maker,
        );
        let uploads = Uploads::new(map, &mut maker);
        let whole = wgpu::Buffer::as_entire_binding;
        let of_frame = [&uploads.moment, &placements].map(whole);
        let of_frame = fill(card, "frame", frame_layout, of_frame);
        let of_pass = fill(card, "pass", pass_layout, [whole(&uploads.view)]);
        let pipelines = StepPipelines::of(
            &layouts, map, lacking, &plan, &textures, &uploads, &mut maker,
        );
        let (back, window) = match host {
            Host::Reads(targets) => (targets, None),
            Host::Shows(window) => {
                let format = window.format();
                let present = FullScreen::present(card, &present::READS, format, &uploads);
                (&[][..], Some(present))
            }
        };
        let screen = Screen::new(&plan, back, size, &mut maker)?;
        let screen_groups = ScreenGroups::new(card, &plan, &pipelines, window.as_ref(), &screen);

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
            window,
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
            self.window.as_ref(),
            &self.screen,
        );
        Ok(())
    }

    /// The finished picture into the window that this was prepared for.
    pub(crate) fn show(&self, into: &mut wgpu::RenderPass<'_>) {
        let window = self.window.as_ref().expect("the host said that it shows");
        window.draw(into, &self.screen_groups.window, 0);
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
            StepPipelines::Decals(_) => 1,
            StepPipelines::FullScreen(full_screen) => full_screen.count(),
        };
        let window = self.window.as_ref().map_or(0, FullScreen::count);
        self.pipelines.iter().map(of).sum::<usize>() + window
    }

    /// Draws `frame`, which is of this renderer's map.
    pub fn draw(&self, frame: &Frame) {
        let mut commands = self.card.device.create_command_encoder(&Default::default());
        let written = self.uploads.write(self.card, frame, &mut commands);
        let shot = frame.shot();
        let steps = self.plan.steps().iter().zip(&self.pipelines);
        for ((step, pipelines), reads) in steps.zip(&self.screen_groups.of_steps) {
            match pipelines {
                StepPipelines::Stills(Pass::Lacking, _) if shot.stripes == Stripes::Off => {}
                StepPipelines::Stills(pass, stills) => {
                    // All forms of a pass give back the same.
                    let targets = Program::of(*pass, Form::Whole).targets;
                    let mut drawn = self.begin(&mut commands, step, targets);
                    self.draw_stills(&mut drawn, *pass, stills, frame);
                }
                StepPipelines::Decals(_) if frame.paints().is_empty() => {}
                StepPipelines::Decals(decals) => {
                    self.screen.copy_before(step, &mut commands);
                    let mut drawn = self.begin(&mut commands, step, &decal::TARGETS);
                    decals.draw(&mut drawn, reads, frame);
                }
                StepPipelines::FullScreen(full_screen) => {
                    let number = match (step.pass, shot.show) {
                        // The picture stays the game's.
                        (PassId::Show, None) => continue,
                        (PassId::Show, Some(show)) => show as usize,
                        (PassId::Ambient, Some(Show::Ambient)) => 1,
                        // It would lay its fog over what is shown.
                        (PassId::Sky, Some(Show::Ambient)) => continue,
                        _ => 0,
                    };
                    let mut drawn = self.begin(&mut commands, step, &[full_screen.target]);
                    full_screen.draw(&mut drawn, reads, number);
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

/// The bind groups that name the screen's targets.
struct ScreenGroups {
    /// What the program of each step reads. `None`: nothing of the screen.
    of_steps: Vec<Option<wgpu::BindGroup>>,
    /// What the way into the window reads, where there is one.
    window: Option<wgpu::BindGroup>,
}

impl ScreenGroups {
    fn new(
        card: &Card,
        plan: &Plan,
        pipelines: &[StepPipelines],
        window: Option<&FullScreen>,
        screen: &Screen,
    ) -> Self {
        let of = |(step, pipelines): (&Step, &StepPipelines)| match pipelines {
            StepPipelines::Stills(..) => None,
            StepPipelines::Decals(decals) => Some(decals.of_pass(card, step, screen)),
            StepPipelines::FullScreen(full_screen) => {
                Some(full_screen.of_pass(card, screen.read_by(step)))
            }
        };
        Self {
            of_steps: plan.steps().iter().zip(pipelines).map(of).collect(),
            window: window.map(|present| {
                let views = present::READS.map(|read| screen.view(read.target()));
                present.of_pass(card, views.map(wgpu::BindingResource::TextureView))
            }),
        }
    }
}
