// SPDX-License-Identifier: GPL-3.0-or-later
//! What has the picture's size: made anew when that changes, and only then.

use frame::plan::Step;
use frame::{Plan, Size};
use shaders::target::Target;
use wgpu::{BufferUsages, TextureUsages};

use crate::PrepareError;
use crate::budget::{Kind, Maker};
use crate::layout;
use crate::limits::check_size;

pub(crate) struct Screen {
    pub size: Size,
    /// Those of the plan, in its order.
    targets: Vec<Made>,
    copies: Vec<Copied>,
}

struct Made {
    target: Target,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    /// Where it goes on its way back, if the host asked for it.
    back: Option<wgpu::Buffer>,
}

/// What a target held before a step that both reads it and draws into it.
struct Copied {
    target: Target,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

/// A target as it was read back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    pub target: Target,
    pub size: Size,
    /// Of the target's format, in rows from the top without gaps.
    pub bytes: Vec<u8>,
}

impl Read {
    /// The bytes of each pixel, from the upper left.
    pub fn pixels(&self) -> std::slice::ChunksExact<'_, u8> {
        self.bytes.chunks_exact(self.target.format().bytes())
    }
}

impl Screen {
    /// `back`: which targets the host will read.
    pub fn new(
        plan: &Plan,
        back: &[Target],
        size: Size,
        maker: &mut Maker<'_, '_>,
    ) -> Result<Self, PrepareError> {
        check_size(size)?;
        let make = |maker: &mut Maker<'_, '_>, target: Target, usage| {
            let texture = maker.texture(
                Kind::Targets,
                target.name(),
                layout::target(target),
                [size.width.get(), size.height.get(), 1],
                1,
                usage | TextureUsages::TEXTURE_BINDING,
            );
            let view = texture.create_view(&Default::default());
            (texture, view)
        };
        let copies = (plan.copies().into_iter())
            .map(|target| {
                let (texture, view) = make(maker, target, TextureUsages::COPY_DST);
                Copied {
                    target,
                    texture,
                    view,
                }
            })
            .collect();
        let targets = (plan.lives().iter())
            .map(|life| {
                let target = life.target;
                let usage = TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC;
                let (texture, view) = make(maker, target, usage);
                let back = back.contains(&target).then(|| {
                    let usage = BufferUsages::COPY_DST | BufferUsages::MAP_READ;
                    let bytes = row(target, size) * u64::from(size.height.get());
                    maker.buffer(Kind::ReadBack, target.name(), usage, bytes)
                });
                Made {
                    target,
                    texture,
                    view,
                    back,
                }
            })
            .collect();
        Ok(Self {
            size,
            targets,
            copies,
        })
    }

    fn of(&self, target: Target) -> &Made {
        (self.targets.iter().find(|made| made.target == target))
            .expect("the plan has every target that one of its steps names")
    }

    pub fn view(&self, target: Target) -> &wgpu::TextureView {
        &self.of(target).view
    }

    fn copy(&self, target: Target) -> &Copied {
        (self.copies.iter().find(|copied| copied.target == target))
            .expect("the plan has a copy of every target that a step reads as it was before")
    }

    /// Records the copies that `step` reads.
    pub fn copy_before(&self, step: &Step, commands: &mut wgpu::CommandEncoder) {
        for target in step.before() {
            let now = &self.of(target).texture;
            let copy = &self.copy(target).texture;
            commands.copy_texture_to_texture(now.as_image_copy(), copy.as_image_copy(), now.size());
        }
    }

    /// What the program of `step` reads, in the order of its bindings.
    pub fn read_by<'here>(
        &'here self,
        step: &'here Step,
    ) -> impl Iterator<Item = wgpu::BindingResource<'here>> {
        (step.reads.iter())
            .filter_map(|read| match *read {
                frame::Read::Own(target) | frame::Read::Whole(target) => Some(self.view(target)),
                frame::Read::Before(target) => Some(&self.copy(target).view),
                frame::Read::SameDepth => None,
            })
            .map(wgpu::BindingResource::TextureView)
    }

    /// Records the copy of a target into its buffer for the way back.
    pub fn copy_back(&self, target: Target, commands: &mut wgpu::CommandEncoder) -> &wgpu::Buffer {
        let Made { texture, back, .. } = self.of(target);
        let buffer = back.as_ref().expect("the host asked for it when it began");
        let bytes_per_row = Some(row(target, self.size) as u32);
        commands.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row,
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
        buffer
    }

    /// `mapped` is that buffer, which has a gap after each row.
    pub fn read(&self, target: Target, mapped: &[u8]) -> Read {
        let filled = target.format().bytes() * self.size.width.get() as usize;
        let rows = mapped.chunks_exact(row(target, self.size) as usize);
        Read {
            target,
            size: self.size,
            bytes: rows.flat_map(|row| &row[..filled]).copied().collect(),
        }
    }
}

/// From one row to the next in a buffer that a card copies into, in bytes.
fn row(target: Target, size: Size) -> u64 {
    let filled = target.format().bytes() as u64 * u64::from(size.width.get());
    filled.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT.into())
}
