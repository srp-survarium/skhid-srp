// SPDX-License-Identifier: GPL-3.0-or-later
//! The way into a window that a host has made.

use std::fmt::Debug;

use frame::Size;
use shaders::present;
use thiserror::Error;
use wgpu::{Backends, CurrentSurfaceTexture, TextureFormat};

use crate::card::{Card, CardError, Choice};
use crate::layout;
use crate::pipelines::module;
use crate::renderer::Renderer;

/// A window's own pictures, which the host's screen shows one after another.
pub struct Window {
    surface: wgpu::Surface<'static>,
    wanted: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
}

#[derive(Debug, Error)]
pub enum WindowError {
    #[error(transparent)]
    Card(#[from] CardError),
    #[error("the window takes no pictures: {0}")]
    NoSurface(#[from] wgpu::CreateSurfaceError),
    #[error("{card} cannot draw into this window as 8 bits a colour, only as {formats:?}")]
    NoFormat {
        card: String,
        formats: Vec<TextureFormat>,
    },
    #[error("the window is lost")]
    Lost,
}

/// What came of a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Shown,
    /// The window is hidden, or its size has just changed: the next one may be shown.
    NotNow,
}

impl Window {
    /// Opens a card for `window`, which has `size`.
    pub async fn open<W>(
        window: W,
        size: Size,
        choice: Choice<'_>,
    ) -> Result<(Card, Self), WindowError>
    where
        W: wgpu::DisplayAndWindowHandle + Clone + Debug + Send + Sync + 'static,
    {
        let mut wanted =
            wgpu::InstanceDescriptor::new_with_display_handle(Box::new(window.clone()));
        wanted.backends = Backends::VULKAN;
        let instance = wgpu::Instance::new(wanted);
        let surface = instance.create_surface(window)?;
        let card = Card::open(&instance, choice).await?;

        let can = surface.get_capabilities(&card.adapter);
        // The picture is encoded already, so the card must not do it again.
        let plain = [TextureFormat::Bgra8Unorm, TextureFormat::Rgba8Unorm];
        let Some(format) = plain.into_iter().find(|plain| can.formats.contains(plain)) else {
            return Err(WindowError::NoFormat {
                card: card.name(),
                formats: can.formats,
            });
        };
        let wanted = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Srgb,
            width: size.width.get(),
            height: size.height.get(),
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Opaque,
            view_formats: vec![],
        };
        surface.configure(&card.device, &wanted);

        let device = &card.device;
        let layout = layout::group(device, "present", &present::group());
        let module = module(device, "present", present::source());
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("present"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("present"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some(present::VERTEX),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(present::PIXEL),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let window = Self {
            surface,
            wanted,
            pipeline,
        };
        Ok((card, window))
    }

    /// The host resizes the renderer to the same.
    pub fn resize(&mut self, card: &Card, size: Size) {
        (self.wanted.width, self.wanted.height) = (size.width.get(), size.height.get());
        self.surface.configure(&card.device, &self.wanted);
    }

    /// Shows the last picture of `renderer`, which is as large as the window. Waits for the screen if it is behind.
    pub fn show(&self, renderer: &Renderer<'_>) -> Result<Shown, WindowError> {
        let device = &renderer.card.device;
        let here = match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(here) => here,
            CurrentSurfaceTexture::Suboptimal(_) | CurrentSurfaceTexture::Outdated => {
                self.surface.configure(device, &self.wanted);
                return Ok(Shown::NotNow);
            }
            CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Occluded => {
                return Ok(Shown::NotNow);
            }
            CurrentSurfaceTexture::Lost | CurrentSurfaceTexture::Validation => {
                return Err(WindowError::Lost);
            }
        };
        // The window's pictures take turns, so each time there is another one to draw into.
        let view = here.texture.create_view(&Default::default());
        let mut commands = device.create_command_encoder(&Default::default());
        let mut pass = commands.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("present"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: Default::default(),
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, renderer.picture(), &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        renderer.card.queue.submit([commands.finish()]);
        renderer.card.queue.present(here);
        Ok(Shown::Shown)
    }
}
