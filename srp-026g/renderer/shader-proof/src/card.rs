// SPDX-License-Identifier: GPL-3.0-or-later
//! Runs WGSL on the processor, by Mesa's driver lavapipe. No graphics card is ever opened: the driver's file has to be
//! the only one that Vulkan is told of, which is checked before Vulkan is loaded, and then the adapter is asked too.

use anyhow::{Context, Result, bail, ensure};
use wgpu::util::{BufferInitDescriptor, DeviceExt};

pub struct Card {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

/// The loader reads these, each a list of files, and opens every driver they name. Without them it opens all there are.
const ONLY: &str = "VK_DRIVER_FILES";
const ALSO: [&str; 2] = ["VK_ICD_FILENAMES", "VK_ADD_DRIVER_FILES"];

impl Card {
    pub fn open() -> Result<Self> {
        let drivers = std::env::var_os(ONLY)
            .with_context(|| format!("{ONLY} has to name lavapipe's file, lvp_icd.*.json"))?;
        for driver in std::env::split_paths(&drivers) {
            let name = driver.file_name().and_then(|name| name.to_str());
            ensure!(
                name.is_some_and(|name| name.starts_with("lvp_icd.")) && driver.is_file(),
                "{ONLY} names {}, which is not lavapipe's",
                driver.display()
            );
        }
        for also in ALSO {
            ensure!(
                std::env::var_os(also).is_none(),
                "{also} names other drivers"
            );
        }

        let mut wanted = wgpu::InstanceDescriptor::new_without_display_handle();
        wanted.backends = wgpu::Backends::VULKAN;
        let instance = wgpu::Instance::new(wanted);
        let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN));
        for adapter in &adapters {
            let info = adapter.get_info();
            ensure!(
                info.device_type == wgpu::DeviceType::Cpu,
                "{} is not the processor",
                info.name
            );
        }
        let Some(adapter) = adapters.first() else {
            bail!("lavapipe did not start");
        };
        let info = adapter.get_info();
        println!("ours on {}, {}", info.name, info.driver_info);
        // WebGPU's own limits and no feature.
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))?;
        Ok(Self { device, queue })
    }

    pub fn program(&self, source: &str, overrides: &[(&str, f64)]) -> wgpu::ComputePipeline {
        let module = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: None,
                source: wgpu::ShaderSource::Wgsl(source.into()),
            });
        self.device
            .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: None,
                layout: None,
                module: &module,
                entry_point: Some("prove"),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: overrides,
                    ..Default::default()
                },
                cache: None,
            })
    }

    /// Binds `given` in their order and, after them, room for `results` floats, and runs `count` times by 64.
    pub fn run(
        &self,
        program: &wgpu::ComputePipeline,
        given: &[&[u32]],
        results: usize,
        count: usize,
    ) -> Result<Vec<f32>> {
        let bytes = 4 * results as u64;
        let out = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: bytes,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let back = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: bytes,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut buffers = Vec::new();
        for words in given {
            let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
            buffers.push(self.device.create_buffer_init(&BufferInitDescriptor {
                label: None,
                contents: &bytes,
                usage: wgpu::BufferUsages::STORAGE,
            }));
        }
        buffers.push(out);
        let entries: Vec<_> = (buffers.iter().enumerate())
            .map(|(binding, buffer)| wgpu::BindGroupEntry {
                binding: binding as u32,
                resource: buffer.as_entire_binding(),
            })
            .collect();
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &program.get_bind_group_layout(0),
            entries: &entries,
        });
        let mut commands = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = commands.begin_compute_pass(&Default::default());
            pass.set_pipeline(program);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(count.div_ceil(64) as u32, 1, 1);
        }
        let out = &buffers[given.len()];
        commands.copy_buffer_to_buffer(out, 0, &back, 0, bytes);
        self.queue.submit([commands.finish()]);
        back.map_async(wgpu::MapMode::Read, .., |mapped| {
            mapped.expect("the buffer was made to be read");
        });
        self.device.poll(wgpu::PollType::wait_indefinitely())?;
        let mapped = back.get_mapped_range(..)?;
        let (words, _) = mapped.as_chunks::<4>();
        Ok(words.iter().map(|word| f32::from_le_bytes(*word)).collect())
    }
}
