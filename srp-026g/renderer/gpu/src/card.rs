// SPDX-License-Identifier: GPL-3.0-or-later
use thiserror::Error;
use wgpu::{Backends, DeviceType};

/// A graphics card, or the processor in its place. It is held to [`LIMITS`], whatever this one could do.
pub struct Card {
    pub(crate) adapter: wgpu::Adapter,
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
}

/// Which one to open. There is no second choice: a picture says nothing if nobody knows what drew it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice<'name> {
    /// The processor, by a driver such as Mesa's lavapipe.
    Processor,
    /// The graphics card with this in its name.
    Named(&'name str),
}

#[derive(Debug, Error)]
pub enum CardError {
    #[error("{} is {}, and there are: {}", wanted, if *fit == 0 { "not there" } else { "more than one" }, there.join(", "))]
    NotOne {
        wanted: String,
        fit: usize,
        there: Vec<String>,
    },
    #[error("{name} does not do what the renderer needs: {why}")]
    Refused {
        name: String,
        why: wgpu::RequestDeviceError,
    },
}

/// The one feature beyond WebGPU's core. Every desktop card has it, and the game's textures are in these formats.
const FEATURES: wgpu::Features = wgpu::Features::TEXTURE_COMPRESSION_BC;

/// WebGPU's own for every machine but one: the cubes of a map's probes are one array, a cube is six of its layers, and
/// London has 157 of them. Every desktop card has at least 2,048.
pub(crate) const LIMITS: wgpu::Limits = wgpu::Limits {
    max_texture_array_layers: 1024,
    ..wgpu::Limits::defaults()
};

impl Card {
    /// Without a window. [`Window::open`](crate::Window::open) opens one for a window.
    pub async fn alone(choice: Choice<'_>) -> Result<Self, CardError> {
        let mut wanted = wgpu::InstanceDescriptor::new_without_display_handle();
        wanted.backends = Backends::VULKAN;
        Self::open(&wgpu::Instance::new(wanted), choice).await
    }

    pub(crate) async fn open(
        instance: &wgpu::Instance,
        choice: Choice<'_>,
    ) -> Result<Self, CardError> {
        let mut there = Vec::new();
        let mut fit = Vec::new();
        for adapter in instance.enumerate_adapters(Backends::VULKAN).await {
            let info = adapter.get_info();
            let is_processor = info.device_type == DeviceType::Cpu;
            let fits = match choice {
                Choice::Processor => is_processor,
                Choice::Named(name) => !is_processor && info.name.contains(name),
            };
            there.push(info.name);
            if fits {
                fit.push(adapter);
            }
        }
        let (Some(adapter), true) = (fit.pop(), fit.is_empty()) else {
            return Err(CardError::NotOne {
                wanted: match choice {
                    Choice::Processor => "a driver for the processor".into(),
                    Choice::Named(name) => format!("a card named {name}"),
                },
                fit: fit.len(),
                there,
            });
        };
        let wanted = wgpu::DeviceDescriptor {
            required_features: FEATURES,
            required_limits: LIMITS,
            ..Default::default()
        };
        let (device, queue) = (adapter.request_device(&wanted).await).map_err(|why| {
            let name = adapter.get_info().name;
            CardError::Refused { name, why }
        })?;
        Ok(Self {
            adapter,
            device,
            queue,
        })
    }

    /// Sends what is on its way and waits until the card has it.
    pub(crate) fn settle(&self) -> Result<(), wgpu::PollError> {
        self.queue.submit([]);
        (self.device.poll(wgpu::PollType::wait_indefinitely())).map(|_| ())
    }

    /// [Settles](Self::settle) once much is `sent`, in bytes. The card takes a copy of what it is sent and lets go of it
    /// only after a submission.
    pub(crate) fn settle_after(&self, sent: &mut usize) -> Result<(), wgpu::PollError> {
        const ON_THE_WAY: usize = 32 << 20;
        if *sent > ON_THE_WAY {
            self.settle()?;
            *sent = 0;
        }
        Ok(())
    }

    /// The card's name and its driver's.
    pub fn name(&self) -> String {
        let info = self.adapter.get_info();
        format!("{}, {}", info.name, info.driver_info)
    }
}
