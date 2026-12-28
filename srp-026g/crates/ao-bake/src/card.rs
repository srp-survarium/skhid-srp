//! The rays on the graphics card: what `look.rs` says of a point, for millions of them (`look.comp`), with Vulkan's ray
//! queries.
//!
//! [`Card`] is the device and its programs, [`Scene`] a project's faces and eyes on it. Threads ask it side by side
//! ([`Scene::look`]), each with buffers of its own in the processor's memory, which the card reads and writes; the points
//! go in pieces of some milliseconds, on the card's queue for computing alone, at a low priority, and beside a game in
//! smaller ones with a rest after each ([`Pace`]). What a point sees does not hang on the piece it was in.
//!
//! The one module with `unsafe` code. What the driver asks of its caller is kept here: a handle lives as long as what
//! was made from it (the lifetimes of [`Memory`], [`Tree`] and [`Scene`]), a buffer is not touched while the card has it
//! ([`Lane::run`] waits), and every index a program follows is in bounds ([`Scene::new`] and [`Scene::pieces`] see to
//! it).
#![allow(unsafe_code)]

use std::ffi::CStr;
use std::marker::PhantomData;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use ash::{khr, vk};
use bytemuck::{Pod, Zeroable};

use surface_data::{Cut, LAYERS, There};

use crate::bvh::{Face, Holes, Sides, Skin};
use crate::eyes::{self, CELL, Eyes};
use crate::kept::{Note, Reach, Searches};
use crate::lights::{
    Ambient, Diffuse, Effect, Facing, HeightAmbient, Kind, Lights, PointShadows, Shape, Source,
};
use crate::look::{EACH, EYES, FAR, NEAR, Point, View, Way};
use crate::math::Vec3;
use crate::paint::Gives;
use crate::shine::{Over, Shine};
use crate::threads::parallel;

#[derive(Debug)]
pub enum Error {
    /// No card can do it: each there is, and what it lacks.
    NoCard(Vec<(String, String)>),
    Vulkan(vk::Result),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoCard(cards) => {
                f.write_str(
                    "the bake traces its rays on a graphics card with ray tracing (Vulkan's ray queries), and there is \
                     none here",
                )?;
                for (name, lacks) in cards {
                    write!(f, "; {name} has no {lacks}")?;
                }
                Ok(())
            }
            Self::Vulkan(error) => write!(f, "the graphics card: {error}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<vk::Result> for Error {
    fn from(error: vk::Result) -> Self {
        Self::Vulkan(error)
    }
}

/// What a program does with its points (`look.comp`).
#[derive(Clone, Copy, Debug)]
enum Work {
    Look,
    ForEyes,
    Seen,
    Keep,
    KeepEyes,
    WithLights,
    EyesWithLights,
    Find,
    KeepFind,
}

impl Work {
    const ALL: [Self; 9] = [
        Self::Look,
        Self::ForEyes,
        Self::Seen,
        Self::Keep,
        Self::KeepEyes,
        Self::WithLights,
        Self::EyesWithLights,
        Self::Find,
        Self::KeepFind,
    ];

    /// The most points in one piece.
    fn piece(self) -> usize {
        match self {
            Self::Look | Self::Seen | Self::Keep | Self::WithLights => PIECE,
            Self::ForEyes | Self::KeepEyes | Self::EyesWithLights | Self::Find | Self::KeepFind => {
                PIECE / 8
            }
        }
    }

    /// The points one of the program's groups takes.
    fn group(self) -> usize {
        match self {
            Self::Look | Self::Seen | Self::Keep | Self::WithLights => 32,
            Self::ForEyes | Self::KeepEyes | Self::EyesWithLights | Self::Find | Self::KeepFind => {
                1
            }
        }
    }
}

const PIECE: usize = 1 << 15;
/// How long a piece is to take beside a game.
const SHORT: Duration = Duration::from_millis(5);
/// The most faces in one structure: the card builds it in some milliseconds.
const RUN: usize = 1 << 16;
/// The most bytes copied to the card in one piece.
const COPIED: u64 = 1 << 24;

const EXTENSIONS: [&CStr; 4] = [
    khr::acceleration_structure::NAME,
    khr::ray_query::NAME,
    khr::deferred_host_operations::NAME,
    khr::global_priority::NAME,
];

/// How the card is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// Nothing else needs it.
    Alone,
    /// Beside a game: one short piece at a time, and as long a rest after it as it took.
    Beside,
}

/// Says the pace of the next piece of work.
pub type Paces = Box<dyn Fn() -> Pace + Send + Sync>;

pub struct Card {
    _entry: ash::Entry,
    instance: ash::Instance,
    device: ash::Device,
    trees: khr::acceleration_structure::Device,
    memory: vk::PhysicalDeviceMemoryProperties,
    // Ray-query results are only reused with the same device type and driver.
    tracer: [u32; 7],
    queue: Mutex<vk::Queue>,
    /// When it was done with the last of its work, and how long it worked on each kind and on how many points.
    busy: Mutex<(Instant, [(Duration, u64); 3])>,
    family: u32,
    layout: vk::PipelineLayout,
    /// One for each [`Work`].
    programs: [vk::Pipeline; Work::ALL.len()],
    pace: Paces,
}

impl Card {
    /// The first card that can trace; `pace` is asked before each piece of work.
    pub fn open(pace: Paces) -> Result<Self, Error> {
        let entry = ash::Entry::linked();
        let application =
            vk::ApplicationInfo::default().api_version(vk::make_api_version(0, 1, 3, 0));
        let info = vk::InstanceCreateInfo::default().application_info(&application);
        // SAFETY: the info and what it points to live through the call.
        let instance = unsafe { entry.create_instance(&info, None) }?;
        Self::of(entry, &instance, pace).inspect_err(|_| {
            // SAFETY: nothing made from it is left.
            unsafe { instance.destroy_instance(None) }
        })
    }

    fn of(entry: ash::Entry, instance: &ash::Instance, pace: Paces) -> Result<Self, Error> {
        let mut lacking = Vec::new();
        // SAFETY: the instance is alive.
        for physical in unsafe { instance.enumerate_physical_devices() }? {
            // SAFETY: the device is the instance's.
            let properties = unsafe { instance.get_physical_device_properties(physical) };
            match Self::family(instance, physical)? {
                Ok(family) => {
                    let mut tracer = [0; 7];
                    tracer[..3].copy_from_slice(&[
                        properties.vendor_id,
                        properties.device_id,
                        properties.driver_version,
                    ]);
                    tracer[3..].copy_from_slice(&bytemuck::cast::<_, [u32; 4]>(
                        properties.pipeline_cache_uuid,
                    ));
                    return Self::with(entry, instance, physical, family, pace, tracer);
                }
                Err(lacks) => lacking.push((
                    properties
                        .device_name_as_c_str()
                        .map_or_else(|_| "a card".into(), |name| name.to_string_lossy().into()),
                    lacks,
                )),
            }
        }
        Err(Error::NoCard(lacking))
    }

    /// The card's queue family for the work, one that draws nothing when there is one; or what the card lacks.
    fn family(
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
    ) -> Result<Result<u32, String>, vk::Result> {
        // SAFETY: the device is the instance's.
        let has = unsafe { instance.enumerate_device_extension_properties(physical) }?;
        let lacks = EXTENSIONS.iter().find(|&&name| {
            !has.iter()
                .any(|one| one.extension_name_as_c_str() == Ok(name))
        });
        if let Some(name) = lacks {
            return Ok(Err(name.to_string_lossy().into()));
        }
        // SAFETY: as above.
        let families = unsafe { instance.get_physical_device_queue_family_properties(physical) };
        Ok((0..families.len())
            .filter(|&at| families[at].queue_flags.contains(vk::QueueFlags::COMPUTE))
            .min_by_key(|&at| families[at].queue_flags.contains(vk::QueueFlags::GRAPHICS))
            .map(|at| at as u32)
            .ok_or_else(|| "queue for computing".into()))
    }

    fn with(
        entry: ash::Entry,
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        family: u32,
        pace: Paces,
        tracer: [u32; 7],
    ) -> Result<Self, Error> {
        let mut low = vk::DeviceQueueGlobalPriorityCreateInfoKHR::default()
            .global_priority(vk::QueueGlobalPriorityKHR::LOW);
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family)
            .queue_priorities(&[0.0])
            .push_next(&mut low)];
        let names = EXTENSIONS.map(CStr::as_ptr);
        let mut newer = vk::PhysicalDeviceVulkan12Features::default()
            .buffer_device_address(true)
            .scalar_block_layout(true)
            .storage_buffer8_bit_access(true)
            .shader_int8(true);
        let mut trees = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default()
            .acceleration_structure(true);
        let mut queries = vk::PhysicalDeviceRayQueryFeaturesKHR::default().ray_query(true);
        let features = vk::PhysicalDeviceFeatures::default().shader_int64(true);
        let info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queues)
            .enabled_extension_names(&names)
            .enabled_features(&features)
            .push_next(&mut newer)
            .push_next(&mut trees)
            .push_next(&mut queries);
        // SAFETY: the info and what it points to live through the call; the card has the extensions.
        let device = unsafe { instance.create_device(physical, &info, None) }?;
        // SAFETY: the family's first queue was asked for above; the instance is alive.
        let (queue, memory) = unsafe {
            (
                device.get_device_queue(family, 0),
                instance.get_physical_device_memory_properties(physical),
            )
        };
        let mut group = vk::PhysicalDeviceSubgroupProperties::default();
        let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut group);
        // SAFETY: the device belongs to the instance and both structures live through the query.
        unsafe { instance.get_physical_device_properties2(physical, &mut properties) };
        let ballot = group.subgroup_size == 32
            && group
                .supported_stages
                .contains(vk::ShaderStageFlags::COMPUTE)
            && group
                .supported_operations
                .contains(vk::SubgroupFeatureFlags::BALLOT);
        let (layout, programs) = Self::programs(&device, ballot).inspect_err(|_| {
            // SAFETY: nothing made from it is left.
            unsafe { device.destroy_device(None) }
        })?;
        Ok(Self {
            _entry: entry,
            trees: khr::acceleration_structure::Device::new(instance, &device),
            instance: instance.clone(),
            device,
            memory,
            tracer,
            queue: Mutex::new(queue),
            busy: Mutex::new((Instant::now(), Default::default())),
            family,
            layout,
            programs,
            pace,
        })
    }

    fn programs(
        device: &ash::Device,
        ballot: bool,
    ) -> Result<(vk::PipelineLayout, [vk::Pipeline; Work::ALL.len()]), vk::Result> {
        let program: &[u8] = if ballot {
            include_bytes!(concat!(env!("OUT_DIR"), "/ballot.spv"))
        } else {
            include_bytes!(concat!(env!("OUT_DIR"), "/look.spv"))
        };
        let code = ash::util::read_spv(&mut std::io::Cursor::new(program))
            .expect("the program is whole words");
        let push = [vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::COMPUTE)
            .size(size_of::<Push>() as u32)];
        let info = vk::PipelineLayoutCreateInfo::default().push_constant_ranges(&push);
        // SAFETY: the info lives through the call.
        let layout = unsafe { device.create_pipeline_layout(&info, None) }?;
        let info = vk::ShaderModuleCreateInfo::default().code(&code);
        // SAFETY: the code is a SPIR-V program (glslc made it at the build).
        let module = unsafe { device.create_shader_module(&info, None) }?;
        let works = Work::ALL.map(|work| (work as u32).to_le_bytes());
        let entry = [vk::SpecializationMapEntry::default().size(4)];
        let special = works.each_ref().map(|work| {
            vk::SpecializationInfo::default()
                .map_entries(&entry)
                .data(work)
        });
        let infos = special.each_ref().map(|special| {
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::COMPUTE)
                .module(module)
                .name(c"main")
                .specialization_info(special);
            vk::ComputePipelineCreateInfo::default()
                .layout(layout)
                .stage(stage)
        });
        // SAFETY: the infos and what they point to live through the call; the layout has the program's constants.
        let made =
            unsafe { device.create_compute_pipelines(vk::PipelineCache::null(), &infos, None) };
        // SAFETY: the programs do not need it any more.
        unsafe { device.destroy_shader_module(module, None) };
        let made = made.map_err(|(_, error)| error)?;
        Ok((
            layout,
            made.try_into().expect("one program for each kind of work"),
        ))
    }

    /// Counts a piece of work that is done now and was given `took` ago: the card takes one after another.
    fn was_busy(&self, work: Work, took: Duration, count: u32) {
        let now = Instant::now();
        let mut busy = self.busy.lock().unwrap();
        let since = now.saturating_duration_since(busy.0).min(took);
        busy.0 = now;
        let kind = match work {
            Work::Keep | Work::WithLights => Work::Look,
            Work::KeepEyes | Work::EyesWithLights | Work::Find | Work::KeepFind => Work::ForEyes,
            _ => work,
        };
        let (time, points) = &mut busy.1[kind as usize];
        *time += since;
        *points += u64::from(count);
    }

    /// What the card worked on since the last time it was asked, for people.
    pub fn worked(&self) -> String {
        let worked = std::mem::take(&mut self.busy.lock().unwrap().1);
        let part = |name: &str, (time, points): (Duration, u64)| {
            let seconds = time.as_secs_f32();
            format!(
                "{name} {seconds:.1} s for {:.1} million",
                points as f32 / 1e6
            )
        };
        let [look, eyes, seen] = worked;
        [
            part("looks", look),
            part("looks for eyes", eyes),
            part("faces' places", seen),
        ]
        .join(", ")
    }

    /// Memory of `size` bytes with a buffer over it, `usage` beside its address.
    fn memory(
        &self,
        size: u64,
        usage: vk::BufferUsageFlags,
        kind: vk::MemoryPropertyFlags,
    ) -> Result<Memory<'_>, vk::Result> {
        let device = &self.device;
        // An empty buffer is not allowed.
        let info = vk::BufferCreateInfo::default()
            .size(size.max(16))
            .usage(usage | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS);
        // SAFETY: the info lives through the call.
        let buffer = unsafe { device.create_buffer(&info, None) }?;
        let mut held = Memory {
            device,
            buffer,
            memory: vk::DeviceMemory::null(),
            address: 0,
            size: info.size,
        };
        // SAFETY: the buffer is the device's.
        let needs = unsafe { device.get_buffer_memory_requirements(buffer) };
        let index = (0..self.memory.memory_type_count)
            .find(|&at| {
                needs.memory_type_bits >> at & 1 == 1
                    && self.memory.memory_types[at as usize]
                        .property_flags
                        .contains(kind)
            })
            .ok_or(vk::Result::ERROR_FEATURE_NOT_PRESENT)?;
        let mut flags =
            vk::MemoryAllocateFlagsInfo::default().flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
        let info = vk::MemoryAllocateInfo::default()
            .allocation_size(needs.size)
            .memory_type_index(index)
            .push_next(&mut flags);
        // SAFETY: the info lives through the call.
        held.memory = unsafe { device.allocate_memory(&info, None) }?;
        // SAFETY: the memory is of a kind and size the buffer takes, and bound to it once.
        unsafe { device.bind_buffer_memory(buffer, held.memory, 0) }?;
        let of = vk::BufferDeviceAddressInfo::default().buffer(buffer);
        // SAFETY: the buffer was made for it, and has its memory.
        held.address = unsafe { device.get_buffer_device_address(&of) };
        Ok(held)
    }

    /// `values` in the card's own memory.
    fn upload<T: Pod>(&self, values: &[T]) -> Result<Memory<'_>, vk::Result> {
        let bytes: &[u8] = bytemuck::cast_slice(values);
        let mut from = Mapped::<u8>::new(self, bytes.len(), vk::BufferUsageFlags::TRANSFER_SRC)?;
        from.slice().copy_from_slice(bytes);
        let to = self.memory(
            bytes.len() as u64,
            vk::BufferUsageFlags::TRANSFER_DST | vk::BufferUsageFlags::STORAGE_BUFFER,
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
        )?;
        let mut lane = Lane::new(self)?;
        let mut at = 0;
        while at < to.size {
            let size = COPIED.min(to.size - at);
            let region = [vk::BufferCopy::default()
                .src_offset(at)
                .dst_offset(at)
                .size(size)];
            // SAFETY: both buffers are `to.size` long, which the region stays in, and live until the copy is done.
            lane.run((self.pace)(), |commands| unsafe {
                self.device
                    .cmd_copy_buffer(commands, from.memory.buffer, to.buffer, &region);
            })?;
            at += size;
        }
        Ok(to)
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        // SAFETY: what was made from the device borrows the card and is gone; the card has nothing left to do.
        unsafe {
            for program in self.programs {
                self.device.destroy_pipeline(program, None);
            }
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

/// A buffer and its memory.
struct Memory<'a> {
    device: &'a ash::Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    /// Where the card's programs find it.
    address: vk::DeviceAddress,
    size: u64,
}

impl Drop for Memory<'_> {
    fn drop(&mut self) {
        // SAFETY: the card is done with it: `Lane::run` waits for all it was given.
        unsafe {
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

/// `len` values in the processor's memory that the card reads and writes too.
struct Mapped<'a, T> {
    memory: Memory<'a>,
    at: *mut T,
    len: usize,
    values: PhantomData<T>,
}

// SAFETY: it is the one owner of the memory `at` points to.
unsafe impl<T: Send> Send for Mapped<'_, T> {}

impl<'a, T: Pod> Mapped<'a, T> {
    fn new(card: &'a Card, len: usize, usage: vk::BufferUsageFlags) -> Result<Self, vk::Result> {
        let memory = card.memory(
            (len * size_of::<T>()) as u64,
            usage,
            vk::MemoryPropertyFlags::HOST_VISIBLE
                | vk::MemoryPropertyFlags::HOST_COHERENT
                | vk::MemoryPropertyFlags::HOST_CACHED,
        )?;
        let (whole, none) = (vk::WHOLE_SIZE, vk::MemoryMapFlags::empty());
        // SAFETY: the memory is of a kind the processor sees, and mapped once, whole, until it is freed.
        let at = unsafe { card.device.map_memory(memory.memory, 0, whole, none) }?;
        Ok(Self {
            memory,
            at: at.cast(),
            len,
            values: PhantomData,
        })
    }

    fn slice(&mut self) -> &mut [T] {
        // SAFETY: the memory is `len` values long and aligned to 64 bytes at least, any bytes are a value (`Pod`), and
        // the card is not at it while this borrows it (`Lane::run` waits for the card).
        unsafe { std::slice::from_raw_parts_mut(self.at, self.len) }
    }
}

/// Commands to the card, one piece of work at a time.
struct Lane<'a> {
    card: &'a Card,
    pool: vk::CommandPool,
    commands: vk::CommandBuffer,
    done: vk::Fence,
}

impl<'a> Lane<'a> {
    fn new(card: &'a Card) -> Result<Self, vk::Result> {
        let device = &card.device;
        let mut lane = Self {
            card,
            pool: vk::CommandPool::null(),
            commands: vk::CommandBuffer::null(),
            done: vk::Fence::null(),
        };
        let pool = vk::CommandPoolCreateInfo::default().queue_family_index(card.family);
        // SAFETY: the info lives through the call.
        lane.pool = unsafe { device.create_command_pool(&pool, None) }?;
        let commands = vk::CommandBufferAllocateInfo::default()
            .command_pool(lane.pool)
            .command_buffer_count(1);
        // SAFETY: the pool is the device's.
        lane.commands = unsafe { device.allocate_command_buffers(&commands) }?[0];
        // SAFETY: the info lives through the call.
        lane.done = unsafe { device.create_fence(&vk::FenceCreateInfo::default(), None) }?;
        Ok(lane)
    }

    /// Has the card do what `record` puts into the commands, and waits until it is done; returns how long that took.
    fn run(
        &mut self,
        pace: Pace,
        record: impl FnOnce(vk::CommandBuffer),
    ) -> Result<Duration, vk::Result> {
        let (device, commands, done) = (&self.card.device, self.commands, [self.done]);
        let once = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        // SAFETY: the card is done with the commands of the time before.
        unsafe {
            device.reset_command_pool(self.pool, vk::CommandPoolResetFlags::empty())?;
            device.begin_command_buffer(commands, &once)?;
        }
        record(commands);
        // What the card wrote is there for the processor, and for what the card does next.
        let barrier = [vk::MemoryBarrier::default()
            .src_access_mask(vk::AccessFlags::MEMORY_WRITE)
            .dst_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::HOST_READ)];
        let (from, to) = (
            vk::PipelineStageFlags::ALL_COMMANDS,
            vk::PipelineStageFlags::ALL_COMMANDS | vk::PipelineStageFlags::HOST,
        );
        let list = [commands];
        let submit = [vk::SubmitInfo::default().command_buffers(&list)];
        let none = vk::DependencyFlags::empty();
        // SAFETY: the commands were begun above; the infos live through the calls; the queue is this thread's alone while
        // it is locked.
        unsafe {
            device.cmd_pipeline_barrier(commands, from, to, none, &barrier, &[], &[]);
            device.end_command_buffer(commands)?;
            let queue = self.card.queue.lock().unwrap();
            let given = Instant::now();
            device.queue_submit(*queue, &submit, done[0])?;
            // Beside a game every thread's work waits while this one holds the queue.
            let held = match pace {
                Pace::Alone => {
                    drop(queue);
                    None
                }
                Pace::Beside => Some(queue),
            };
            device.wait_for_fences(&done, true, u64::MAX)?;
            let took = given.elapsed();
            if held.is_some() {
                std::thread::sleep(took);
            }
            device.reset_fences(&done)?;
            Ok(took)
        }
    }
}

impl Drop for Lane<'_> {
    fn drop(&mut self) {
        // SAFETY: the card is done with them: `run` waited.
        unsafe {
            self.card.device.destroy_fence(self.done, None);
            self.card.device.destroy_command_pool(self.pool, None);
        }
    }
}

/// An acceleration structure, and the memory it lies in.
struct Tree<'a> {
    card: &'a Card,
    it: vk::AccelerationStructureKHR,
    address: vk::DeviceAddress,
    _memory: Memory<'a>,
}

impl Drop for Tree<'_> {
    fn drop(&mut self) {
        let trees = &self.card.trees;
        // SAFETY: the card is done with it: `Lane::run` waited.
        unsafe { trees.destroy_acceleration_structure(self.it, None) };
    }
}

impl<'a> Tree<'a> {
    /// The structure of `kind` over the `count` triangles or instances of `geometry`.
    fn build(
        card: &'a Card,
        kind: vk::AccelerationStructureTypeKHR,
        geometry: vk::AccelerationStructureGeometryKHR<'_>,
        count: u32,
    ) -> Result<Self, vk::Result> {
        /// More than any card asks a scratch buffer's address to be a multiple of.
        const ALIGNED: u64 = 256;
        let geometries = [geometry];
        let range = [vk::AccelerationStructureBuildRangeInfoKHR::default().primitive_count(count)];
        let info = vk::AccelerationStructureBuildGeometryInfoKHR::default()
            .ty(kind)
            .mode(vk::BuildAccelerationStructureModeKHR::BUILD)
            .flags(vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE)
            .geometries(&geometries);
        let mut sizes = vk::AccelerationStructureBuildSizesInfoKHR::default();
        let on_card = vk::AccelerationStructureBuildTypeKHR::DEVICE;
        // SAFETY: there is a count for the one geometry.
        unsafe {
            card.trees
                .get_acceleration_structure_build_sizes(on_card, &info, &[count], &mut sizes);
        }
        let own = vk::MemoryPropertyFlags::DEVICE_LOCAL;
        let size = sizes.acceleration_structure_size;
        let usage = vk::BufferUsageFlags::ACCELERATION_STRUCTURE_STORAGE_KHR;
        let memory = card.memory(size, usage, own)?;
        let create = vk::AccelerationStructureCreateInfoKHR::default()
            .buffer(memory.buffer)
            .size(size)
            .ty(kind);
        // SAFETY: the buffer is as large as asked for above, and holds nothing else.
        let it = unsafe { card.trees.create_acceleration_structure(&create, None) }?;
        let mut tree = Self {
            card,
            it,
            address: 0,
            _memory: memory,
        };
        let size = sizes.build_scratch_size + ALIGNED;
        let scratch = card.memory(size, vk::BufferUsageFlags::STORAGE_BUFFER, own)?;
        let info = info
            .dst_acceleration_structure(it)
            .scratch_data(vk::DeviceOrHostAddressKHR {
                device_address: scratch.address.next_multiple_of(ALIGNED),
            });
        // SAFETY: the sizes are those the driver asked for; what the geometry lies in is held by the caller through the
        // call, and `run` waits for the build.
        Lane::new(card)?.run((card.pace)(), |commands| unsafe {
            card.trees
                .cmd_build_acceleration_structures(commands, &[info], &[&range]);
        })?;
        let of =
            vk::AccelerationStructureDeviceAddressInfoKHR::default().acceleration_structure(it);
        // SAFETY: the structure is the device's.
        tree.address = unsafe { card.trees.get_acceleration_structure_device_address(&of) };
        Ok(tree)
    }

    /// Over triangles: those with a `skin` ask the program whether a ray stops at them.
    fn of_faces(card: &'a Card, faces: &[Laid<'_>], skin: bool) -> Result<Self, vk::Result> {
        let usage = vk::BufferUsageFlags::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR;
        let mut corners = Mapped::<[Vec3; 3]>::new(card, faces.len(), usage)?;
        for (corners, laid) in corners.slice().iter_mut().zip(faces) {
            *corners = laid.face.corners;
        }
        let count = faces.len() as u32;
        let triangles = vk::AccelerationStructureGeometryTrianglesDataKHR::default()
            .vertex_format(vk::Format::R32G32B32_SFLOAT)
            .vertex_stride(size_of::<Vec3>() as u64)
            .max_vertex((3 * count).saturating_sub(1))
            .index_type(vk::IndexType::NONE_KHR)
            .vertex_data(vk::DeviceOrHostAddressConstKHR {
                device_address: corners.memory.address,
            });
        let geometry = vk::AccelerationStructureGeometryKHR::default()
            .geometry_type(vk::GeometryTypeKHR::TRIANGLES)
            .flags(if skin {
                vk::GeometryFlagsKHR::NO_DUPLICATE_ANY_HIT_INVOCATION
            } else {
                vk::GeometryFlagsKHR::OPAQUE
            })
            .geometry(vk::AccelerationStructureGeometryDataKHR { triangles });
        let kind = vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL;
        Self::build(card, kind, geometry, count)
    }

    /// Over other structures: each with the number of its first face, the mask rays pick it by, and whether they may pass
    /// its backs or fronts.
    fn of_trees(card: &'a Card, parts: &[(&Tree<'_>, u32, u8, bool)]) -> Result<Self, vk::Result> {
        let usage = vk::BufferUsageFlags::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR;
        let mut instances = Mapped::<[u32; 16]>::new(card, parts.len(), usage)?;
        for (words, &(tree, first, mask, culled)) in instances.slice().iter_mut().zip(parts) {
            let flags = if culled {
                vk::GeometryInstanceFlagsKHR::empty()
            } else {
                vk::GeometryInstanceFlagsKHR::TRIANGLE_FACING_CULL_DISABLE
            };
            // VkAccelerationStructureInstanceKHR: three rows of the placement, the number and the mask, the flags, the
            // structure's address.
            assert!(first < 1 << 24, "the number has 24 bits");
            *words = [0; 16];
            for axis in 0..3 {
                words[5 * axis] = 1f32.to_bits();
            }
            words[12] = first | u32::from(mask) << 24;
            words[13] = flags.as_raw() << 24;
            words[14] = tree.address as u32;
            words[15] = (tree.address >> 32) as u32;
        }
        let data = vk::AccelerationStructureGeometryInstancesDataKHR::default().data(
            vk::DeviceOrHostAddressConstKHR {
                device_address: instances.memory.address,
            },
        );
        let geometry = vk::AccelerationStructureGeometryKHR::default()
            .geometry_type(vk::GeometryTypeKHR::INSTANCES)
            .geometry(vk::AccelerationStructureGeometryDataKHR { instances: data });
        let kind = vk::AccelerationStructureTypeKHR::TOP_LEVEL;
        Self::build(card, kind, geometry, parts.len() as u32)
    }
}

/// A face as the scene lays it out on the card.
#[derive(Clone, Copy)]
struct Laid<'a> {
    face: &'a Face,
    gives: Gives,
    /// Whether an eye looks through it somewhere.
    through: bool,
    /// The model whose own it is; 0: the scene's.
    model: u32,
    /// Its place among the scene's faces and, after them, the models' own.
    number: usize,
}

impl Laid<'_> {
    /// A number that is near for faces near each other: the metres of its middle along the axes, their bits in turn.
    fn place(&self) -> u64 {
        let [a, b, c] = self.face.corners;
        let middle = (a + b + c) * (1.0 / 3.0);
        let [x, y, z] = [middle.x, middle.y, middle.z].map(|at| (at + 2048.0) as u64);
        (0..12)
            .flat_map(|bit| [x, y, z].map(|at| at >> bit & 1))
            .enumerate()
            .fold(0, |place, (at, bit)| place | bit << at)
    }
}

/// A face that a ray does not simply stop at (`Skin` in `look.comp`).
#[derive(Clone, Copy, Default, Pod, Zeroable)]
#[repr(C)]
struct CardSkin {
    /// 0: it is whole; else 1 and its cut's number.
    cut: u32,
    /// Whether it is [`Sides::Paint`].
    paint: u32,
    number: u32,
    through: u32,
    model: u32,
    uv: [[f32; 2]; 3],
    weights: [f32; 3],
    normal: Vec3,
}

/// What any face is to the light that falls on it (`Lit` in `look.comp`).
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct CardFace {
    normal: Vec3,
    gives: Gives,
}

impl CardFace {
    fn of(laid: &Laid<'_>) -> Self {
        let [a, b, c] = laid.face.corners;
        let normal = (b - a).cross(c - a);
        // One with no size is met by no ray.
        let length = normal.dot(normal).sqrt().max(f32::MIN_POSITIVE);
        Self {
            normal: normal * (1.0 / length),
            gives: laid.gives,
        }
    }
}

impl CardSkin {
    fn of(laid: &Laid<'_>) -> Self {
        let [a, b, c] = laid.face.corners;
        let whole = Self {
            paint: u32::from(laid.face.sides == Sides::Paint),
            through: u32::from(laid.through),
            model: laid.model,
            normal: (b - a).cross(c - a),
            ..Self::default()
        };
        match laid.face.skin {
            Skin::Solid => whole,
            Skin::Cut {
                cut,
                uv,
                weights,
                number,
            } => Self {
                cut: cut + 1,
                number,
                uv,
                weights,
                ..whole
            },
        }
    }
}

/// `Cut` in `look.comp`.
#[derive(Clone, Copy, Default, Pod, Zeroable)]
#[repr(C)]
struct CardCut {
    layers: u32,
    /// The first of its entries.
    there: u32,
    picture: [u32; LAYERS],
    along: [[[f32; 3]; 2]; LAYERS],
}

/// `There` in `look.comp`.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct CardThere([f32; 3]);

/// The cuts and all their entries, one's after another's.
fn cuts_of(holes: &Holes) -> (Vec<CardCut>, Vec<CardThere>) {
    let mut entries = Vec::new();
    let cuts = holes.cuts.iter().map(|cut| {
        assert_eq!(cut.there.len(), Cut::entries(cut.layers.len()));
        let mut one = CardCut {
            layers: cut.layers.len() as u32,
            there: entries.len() as u32,
            ..CardCut::default()
        };
        for (at, layer) in cut.layers.iter().enumerate() {
            assert!(
                (layer.picture as usize) < holes.pictures.len(),
                "every picture a cut goes by is the scene's"
            );
            one.picture[at] = layer.picture;
            one.along[at] = layer.along;
        }
        // A card may take a number under the least normal one for 0, and what begins right beside 0 would begin at it.
        let told = |weight: f32| match weight.is_subnormal() {
            true => f32::MIN_POSITIVE.copysign(weight),
            false => weight,
        };
        let entry = |there: &There| CardThere([told(there.from), told(there.to), there.stops]);
        entries.extend(cut.there.iter().map(entry));
        one
    });
    (cuts.collect(), entries)
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct CardMap {
    first: u32,
    width: u32,
    height: u32,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct CardWay {
    first: u32,
    count: u32,
    over: f32,
    full: f32,
    reach: f32,
    contact: f32,
    bounces: u32,
    eyes: u32,
    first_eye: u32,
    about: u32,
    first_about: u32,
    lamps: u32,
}

/// `Lamp` in `look.comp`.
#[derive(Clone, Copy, Default, Pod, Zeroable)]
#[repr(C)]
struct CardLamp {
    kind: u32,
    by_eye: u32,
    /// For a point light a bit for each of the six sides it has a shadow map for, else 1; 0: it casts none.
    shadows: u32,
    passes: f32,
    place: Vec3,
    direction: Vec3,
    glow: Vec3,
    range: f32,
    power: f32,
    reach: f32,
    umbra: f32,
    penumbra: f32,
    edge: f32,
}

impl CardLamp {
    /// `None` for what is no lamp.
    fn of(source: &Source) -> Option<Self> {
        let by_eye = |diffuse| u32::from(diffuse == Diffuse::ByEye);
        // `kind` as `look.comp` names them.
        match &source.kind {
            Kind::Point(point) => {
                let (shadows, passes) = match point.shadows {
                    PointShadows::None => (0, 0.0),
                    PointShadows::Faces { faces, passes } => {
                        let bits = (0..).zip(faces).map(|(at, face)| u32::from(face) << at);
                        (bits.sum(), passes)
                    }
                };
                Some(Self {
                    kind: 0,
                    by_eye: by_eye(point.diffuse),
                    shadows,
                    passes,
                    place: point.place,
                    glow: Vec3::from_array(point.glow.mean()),
                    range: point.falloff.range,
                    power: point.falloff.power,
                    ..Self::default()
                })
            }
            Kind::Spot(spot) => Some(Self {
                kind: 1,
                by_eye: by_eye(spot.diffuse),
                shadows: u32::from(spot.shadows.is_some()),
                passes: spot.shadows.unwrap_or_default(),
                place: spot.place,
                direction: spot.direction,
                glow: Vec3::from_array(spot.glow.mean()),
                range: spot.falloff.range,
                power: spot.falloff.power,
                reach: spot.reach,
                umbra: spot.umbra,
                penumbra: spot.penumbra,
                edge: spot.edge,
            }),
            Kind::Sun(sun) => Some(Self {
                kind: 2,
                by_eye: by_eye(sun.diffuse),
                shadows: u32::from(sun.shadows),
                direction: sun.direction,
                glow: Vec3::from_array(sun.light),
                ..Self::default()
            }),
            Kind::Ambient(_) | Kind::HeightAmbient(_) | Kind::Skylight(_) => None,
        }
    }
}

/// `Placed` in `look.comp`: an ambient light that adds.
#[derive(Clone, Copy, Default, Pod, Zeroable)]
#[repr(C)]
struct CardPlaced {
    kind: u32,
    place: Vec3,
    light: Vec3,
    radius: f32,
    power: f32,
    axes: [Vec3; 3],
    sides: Vec3,
}

impl CardPlaced {
    fn of(source: &Source) -> Option<Self> {
        let Kind::Ambient(Ambient {
            effect: Effect::Adds(light),
            shape,
        }) = source.kind
        else {
            return None;
        };
        let light = Vec3::from_array(light);
        // `kind` as `look.comp` names them.
        Some(match shape {
            Shape::Sphere {
                place,
                radius,
                power,
                facing,
            } => Self {
                kind: match facing {
                    Facing::Any => 0,
                    Facing::DotNormal => 1,
                    Facing::Smart => 2,
                },
                place,
                light,
                radius,
                power,
                ..Self::default()
            },
            Shape::Box {
                place,
                axes,
                sides,
                faces,
            } => Self {
                kind: 3 + u32::from(faces),
                place,
                light,
                axes,
                sides,
                ..Self::default()
            },
        })
    }
}

/// `Height` in `look.comp`.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct CardHeight {
    low_limit: f32,
    high_limit: f32,
    power: f32,
    low: Vec3,
    high: Vec3,
}

impl CardHeight {
    fn of(lights: &Lights) -> Self {
        let height = lights.sources.iter().find_map(|source| match source.kind {
            Kind::HeightAmbient(height) => Some(height),
            _ => None,
        });
        // With none the light is the same at every height.
        let height = height.unwrap_or(HeightAmbient {
            low_limit: 0.0,
            high_limit: 1.0,
            power: 1.0,
            low: [1.0; 3],
            high: [1.0; 3],
        });
        Self {
            low_limit: height.low_limit,
            high_limit: height.high_limit,
            power: height.power,
            low: Vec3::from_array(height.low),
            high: Vec3::from_array(height.high),
        }
    }
}

/// `Around` in `look.comp`.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct CardAround {
    light: Vec3,
    record: u32,
}

/// A colour as `tint_at` in `look.comp` reads it: 9 bits a part, and 5 for the power of two they are parts of.
fn tint_word(colour: [f32; 3]) -> u32 {
    let most = colour.into_iter().fold(0.0, f32::max);
    // The part of the largest is under 511 of 512: the rounding does not carry it over.
    let power = ((most * (512.0 / 511.0)).log2().floor() as i32 + 1).clamp(-15, 16);
    let [r, g, b] = colour.map(|part| ((part * 2f32.powi(9 - power)).round() as u32).min(511));
    r | g << 9 | b << 18 | ((power + 15) as u32) << 27
}

/// `Scene` in `look.comp`.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Header {
    tree: u64,
    lit: u64,
    skins: u64,
    maps: u64,
    texels: u64,
    cuts: u64,
    there: u64,
    directions: u64,
    ways: u64,
    lamps: u64,
    sky: u64,
    around: u64,
    charts: u64,
    tiles: u64,
    open: u64,
    received: u64,
    tint: u64,
    placed: u64,
    away: u64,
    low: Vec3,
    cells: [i32; 3],
    cell: f32,
    far: f32,
    most: u32,
    each: u32,
    near: f32,
    solids: u32,
    lamp_count: u32,
    placed_count: u32,
    sky_side: u32,
    spacing: f32,
    height: CardHeight,
    _to_eight: u32,
}

/// `Push` in `look.comp`.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Push {
    scene: u64,
    points: u64,
    views: u64,
    reaches: u64,
    gathered: u64,
    count: u32,
    end: u32,
}

/// The faces of one model that is not among the scene's: only its own points meet them.
pub struct Own {
    /// Its number, over 0.
    pub model: u32,
    pub faces: Vec<Face>,
    /// What each gives back of the light on it.
    pub gives: Vec<Gives>,
}

/// A thread's buffers.
struct Asked<'a> {
    lane: Lane<'a>,
    points: Mapped<'a, Point>,
    views: Mapped<'a, View>,
    /// Of the points looked at for their eyes.
    reaches: Mapped<'a, Reach>,
    /// A count followed by 64 three-component eye positions per point. Read only on the card.
    gathered: Memory<'a>,
    /// How many points of each [`Work`] take the card [`SHORT`], by the last of its pieces.
    short: [usize; Work::ALL.len()],
}

impl<'a> Asked<'a> {
    fn new(card: &'a Card) -> Result<Self, vk::Result> {
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER;
        Ok(Self {
            lane: Lane::new(card)?,
            points: Mapped::new(card, PIECE, usage)?,
            views: Mapped::new(card, PIECE, usage)?,
            reaches: Mapped::new(card, Work::ForEyes.piece(), usage)?,
            gathered: card.memory(
                (Work::ForEyes.piece() * (1 + 3 * EYES) * 4) as u64,
                usage,
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?,
            short: Work::ALL.map(|work| work.piece() / 16),
        })
    }
}

/// The header a program finds everything by, and what it names that depends on which faces are looked through.
struct Held<'a> {
    header: Memory<'a>,
    _top: Tree<'a>,
    _runs: Vec<Tree<'a>>,
    _faces: [Memory<'a>; 2],
    _around: Option<Memory<'a>>,
}

/// A project's faces on the card, and the places for its eyes.
pub struct Scene<'a> {
    card: &'a Card,
    ways: u32,
    with_lights: bool,
    held: Held<'a>,
    _rest: [Memory<'a>; 10],
    _shade: Option<[Memory<'a>; 3]>,
    _whole: Option<[Memory<'a>; 2]>,
    /// Buffers no thread uses now.
    idle: Mutex<Vec<Asked<'a>>>,
    through: Vec<bool>,
}

impl<'a> Scene<'a> {
    /// Identifies the kind of card and the driver that compiled the rays' programs.
    pub(crate) fn tracer(&self) -> [u32; 7] {
        self.card.tracer
    }

    /// `ways` are those a point's `way` counts; which faces an eye looks through is found here, on `threads` threads.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        card: &'a Card,
        faces: &[Face],
        gives: &[Gives],
        holes: &Holes,
        own: &[Own],
        eyes: &Eyes,
        shine: &Shine,
        ways: &[Way],
        threads: usize,
    ) -> Result<Self, Error> {
        let (mut texels, mut map_list) = (Vec::new(), Vec::new());
        for map in &holes.pictures {
            map_list.push(CardMap {
                first: u32::try_from(texels.len()).expect("the maps are under 4 GB"),
                width: map.width(),
                height: map.height(),
            });
            texels.extend_from_slice(map.texels());
        }
        let (cuts, entries) = cuts_of(holes);
        // The last way is the faces' own.
        let ways: Vec<Way> = ways.iter().cloned().chain([eyes::asking()]).collect();
        let (mut directions, mut way_list) = (Vec::new(), Vec::new());
        for way in &ways {
            way_list.push(CardWay {
                first: directions.len() as u32,
                count: way.directions.len() as u32,
                over: way.over,
                full: way.full,
                reach: way.reach,
                contact: way.contact,
                bounces: way.bounces,
                eyes: way.eyes.len() as u32,
                first_eye: (directions.len() + way.directions.len()) as u32,
                about: way.about.len() as u32,
                first_about: (directions.len() + way.directions.len() + way.eyes.len()) as u32,
                lamps: way.lamps,
            });
            for part in [&way.directions, &way.eyes, &way.about] {
                directions.extend_from_slice(part);
            }
        }
        let lamps = shine.lights.sources.iter().filter_map(CardLamp::of);
        let lamps: Vec<_> = lamps.collect();
        let placed = shine.lights.sources.iter().filter_map(CardPlaced::of);
        let placed: Vec<_> = placed.collect();
        let rest = [
            card.upload(&map_list)?,
            card.upload(&texels)?,
            card.upload(&directions)?,
            card.upload(&way_list)?,
            card.upload(&eyes.away)?,
            card.upload(&lamps)?,
            card.upload(shine.sky.texels())?,
            card.upload(&placed)?,
            card.upload(&cuts)?,
            card.upload(&entries)?,
        ];
        let over = shine.over.as_ref();
        let bake = over.map(|over| &over.shade.bake);
        let shade = bake
            .map(|bake| {
                Ok::<_, vk::Result>([
                    card.upload(&bake.charts)?,
                    card.upload(&bake.tiles)?,
                    card.upload(bake.open())?,
                ])
            })
            .transpose()?;
        let [charts, tiles, open] = (shade.as_ref()).map_or([0; 3], |shade| {
            shade.each_ref().map(|memory| memory.address)
        });
        // What it takes for the shade of the ambient light around.
        let whole = (bake.filter(|_| over.is_some_and(|over| over.around.is_some())))
            .map(|bake| {
                Ok::<_, vk::Result>([
                    card.upload(bake.received())?,
                    card.upload(&bake.tints().map(tint_word).collect::<Vec<_>>())?,
                ])
            })
            .transpose()?;
        let [received, tint] = (whole.as_ref()).map_or([0; 2], |whole| {
            whole.each_ref().map(|memory| memory.address)
        });
        let header = Header {
            charts,
            tiles,
            open,
            received,
            tint,
            spacing: bake.map_or(0.0, |bake| bake.spacing),
            maps: rest[0].address,
            texels: rest[1].address,
            directions: rest[2].address,
            ways: rest[3].address,
            away: rest[4].address,
            lamps: rest[5].address,
            sky: rest[6].address,
            placed: rest[7].address,
            placed_count: placed.len() as u32,
            height: CardHeight::of(&shine.lights),
            cuts: rest[8].address,
            there: rest[9].address,
            low: eyes.low,
            cells: eyes.cells.map(|side| side as i32),
            cell: CELL,
            far: FAR,
            most: EYES as u32,
            each: EACH as u32,
            near: NEAR,
            lamp_count: lamps.len() as u32,
            sky_side: shine.sky.side() as u32,
            ..Header::zeroed()
        };
        let none = vec![false; faces.len()];
        let hold =
            |through: &[bool]| Self::hold(card, header, holes, (faces, gives), own, over, through);
        let mut scene = Self {
            card,
            ways: ways.len() as u32,
            with_lights: ways.iter().any(|way| way.lamps != 0),
            held: hold(&none)?,
            _rest: rest,
            _shade: shade,
            _whole: whole,
            idle: Mutex::new(Vec::new()),
            through: Vec::new(),
        };
        scene.through = scene.looked_through(faces, eyes, threads);
        if scene.through.contains(&true) {
            scene.held = hold(&scene.through)?;
        }
        Ok(scene)
    }

    /// Builds the structures over the faces, those marked in `through` among them, and the header that names it all.
    fn hold(
        card: &'a Card,
        header: Header,
        holes: &Holes,
        (faces, gives): (&[Face], &[Gives]),
        own: &[Own],
        over: Option<&Over>,
        through: &[bool],
    ) -> Result<Held<'a>, vk::Result> {
        assert_eq!(faces.len(), gives.len(), "each face gives light back");
        // Those a ray stops at, one-sided and two-sided; those with a skin, the same; the models' own.
        let mut kinds: [Vec<Laid<'_>>; 5] = Default::default();
        for (number, ((face, &gives), &through)) in faces.iter().zip(gives).zip(through).enumerate()
        {
            let skin = through || face.skin != Skin::Solid || face.sides == Sides::Paint;
            kinds[2 * usize::from(skin) + usize::from(face.sides == Sides::Both)].push(Laid {
                face,
                gives,
                through,
                model: 0,
                number,
            });
        }
        let mut before = faces.len();
        for own in own {
            assert_ne!(own.model, 0, "0 is no model");
            assert_eq!(
                own.faces.len(),
                own.gives.len(),
                "each face gives light back"
            );
            kinds[4].extend((before..).zip(own.faces.iter().zip(&own.gives)).map(
                |(number, (face, &gives))| Laid {
                    face,
                    gives,
                    through: false,
                    model: own.model,
                    number,
                },
            ));
            before += own.faces.len();
        }
        // The masks `look.comp` knows them by, and whether a ray may pass their backs or fronts.
        const ONE_SIDED: &[(u8, bool)] = &[(1, true)];
        const BOTH: &[(u8, bool)] = &[(2, false), (4, true)];
        const MODELS: &[(u8, bool)] = &[(8, true)];
        let seen_as = [ONE_SIDED, BOTH, ONE_SIDED, BOTH, MODELS];
        let solids = kinds[0].len() + kinds[1].len();
        let (mut runs, mut of) = (Vec::new(), Vec::new());
        let mut first = 0;
        for (kind, laid) in kinds.iter_mut().enumerate() {
            laid.sort_by_cached_key(Laid::place);
            for run in laid.chunks(RUN) {
                runs.push(Tree::of_faces(card, run, first >= solids)?);
                of.push((first as u32, seen_as[kind]));
                first += run.len();
            }
        }
        let laid = kinds.concat();
        let parts: Vec<_> = (runs.iter().zip(of))
            .flat_map(|(tree, (first, seen_as))| {
                seen_as
                    .iter()
                    .map(move |&(mask, culled)| (tree, first, mask, culled))
            })
            .collect();
        let top = Tree::of_trees(card, &parts)?;
        let skins: Vec<_> = (laid[solids..].iter()).map(CardSkin::of).collect();
        assert!(
            (skins.iter()).all(|skin| skin.cut as usize <= holes.cuts.len()),
            "every cut a face has is the scene's"
        );
        let skins = card.upload(&skins)?;
        let lit = card.upload(&laid.iter().map(CardFace::of).collect::<Vec<_>>())?;
        let around = over
            .map(|over| {
                let around = over.around.as_ref();
                let laid = laid.iter().map(|laid| CardAround {
                    light: around.map_or(Vec3::default(), |around| around[laid.number]),
                    record: over.shade.records[laid.number],
                });
                card.upload(&laid.collect::<Vec<_>>())
            })
            .transpose()?;
        let header = Header {
            tree: top.address,
            lit: lit.address,
            around: around.as_ref().map_or(0, |around| around.address),
            skins: skins.address,
            solids: solids as u32,
            ..header
        };
        Ok(Held {
            header: card.upload(&[header])?,
            _top: top,
            _runs: runs,
            _faces: [skins, lit],
            _around: around,
        })
    }

    /// Whether an eye looks through each of the faces somewhere. Of a face that goes on far past the eyes' box (a ground of
    /// kilometres) only the places there are asked.
    fn looked_through(&self, faces: &[Face], eyes: &Eyes, threads: usize) -> Vec<bool> {
        const RUN: usize = 1 << 13;
        parallel(threads, faces.len().div_ceil(RUN), |run| {
            let faces = &faces[run * RUN..faces.len().min((run + 1) * RUN)];
            let (mut points, mut of) = (Vec::new(), Vec::new());
            for (at, face) in faces.iter().enumerate() {
                let asked = eyes::asked(face, self.ways - 1);
                points.extend(asked.filter(|point| eyes.near(point.at)));
                of.resize(points.len(), at);
            }
            let mut through = vec![false; faces.len()];
            for (at, seen) in of.into_iter().zip(self.seen(&points)) {
                through[at] |= seen;
            }
            through
        })
        .concat()
    }

    /// Whether an eye looks through each face somewhere.
    pub fn through(&self) -> &[bool] {
        &self.through
    }

    /// What each of the points sees.
    pub fn look(&self, points: &[Point]) -> Vec<View> {
        self.look_noting(points, false, None, |_, _| ())
    }

    /// Also notes ties on a point's light rays and how far the search for eyes reached when keeping a bake.
    pub(crate) fn look_noting(
        &self,
        points: &[Point],
        keep: bool,
        searches: Option<&Searches<'_>>,
        mut note: impl FnMut(usize, Note<'_>),
    ) -> Vec<View> {
        let (look, eyes) = if self.with_lights {
            assert!(!keep, "a bake of the map's own light cannot be reused");
            (Work::WithLights, Work::EyesWithLights)
        } else if keep {
            (Work::Keep, Work::KeepEyes)
        } else {
            (Work::Look, Work::ForEyes)
        };
        // look.comp records a tie and a second search around an opening in the high bits.
        const NARROW: u32 = 1 << 30;
        let untie = |view: &mut View| {
            let tied = view.eyes >> 31 != 0;
            view.eyes &= NARROW - 1;
            tied
        };
        let mut views = self.pieces(look, points, |_, _| ());
        let mut for_eyes = Vec::new();
        let mut skipped = [0; 2];
        for (at, view) in views.iter_mut().enumerate() {
            if keep && untie(view) {
                note(at, Note::Tie);
            }
            if view.eyes > 0 {
                // When keeping a new bake we need the actual paths in this scene.
                if !keep && searches.is_some_and(|searches| searches.restore(&points[at], view)) {
                    skipped[usize::from(view.eyes != 0)] += 1;
                } else {
                    for_eyes.push(at);
                }
            }
        }
        if let Some(searches) = searches {
            searches.count(skipped);
        }
        let asked: Vec<Point> = for_eyes.iter().map(|&at| points[at]).collect();
        let mut noted = for_eyes.iter();
        let seen = self.pieces(eyes, &asked, |reaches, views| {
            for ((reach, view), &at) in reaches.iter().zip(views).zip(&mut noted) {
                if view.eyes == 0 {
                    note(at, Note::NoEyes(&points[at], reach));
                } else if view.eyes >> 30 == 1 {
                    // This point needed the full search and extra directions. A tied
                    // result, even one obtained by that longer search, is never saved.
                    let mut seen = *view;
                    untie(&mut seen);
                    note(at, Note::Narrow(&points[at], reach, &seen));
                } else {
                    note(at, Note::Eyes(reach));
                }
            }
        });
        for (at, mut view) in for_eyes.into_iter().zip(seen) {
            if keep && untie(&mut view) {
                note(at, Note::Tie);
            }
            if view.eyes > 0 {
                views[at] = view;
            } else {
                views[at].eyes = 0;
            }
        }
        views
    }

    /// Whether an eye sees each of the points.
    pub fn seen(&self, points: &[Point]) -> Vec<bool> {
        let views = self.pieces(Work::Seen, points, |_, _| ());
        views.into_iter().map(|view| view.eyes > 0).collect()
    }

    /// `each` is given how far the search went for each point of a piece, a piece after another, where eyes were looked for.
    ///
    /// # Panics
    /// When the card fails: the bake can not go on without it.
    fn pieces(
        &self,
        work: Work,
        points: &[Point],
        mut each: impl FnMut(&[Reach], &[View]),
    ) -> Vec<View> {
        assert!(
            points.iter().all(|point| point.way < self.ways),
            "a point looks one of the scene's ways"
        );
        let mut views = Vec::with_capacity(points.len());
        if points.is_empty() {
            return views;
        }
        let failed = |error| -> ! { panic!("{}", Error::Vulkan(error)) };
        let idle = self.idle.lock().unwrap().pop();
        let mut asked = idle
            .map_or_else(|| Asked::new(self.card), Ok)
            .unwrap_or_else(|error| failed(error));
        while views.len() < points.len() {
            let pace = (self.card.pace)();
            let left = &points[views.len()..];
            let most = match pace {
                Pace::Alone => work.piece(),
                Pace::Beside => asked.short[work as usize],
            };
            let piece = &left[..left.len().min(most)];
            asked.points.slice()[..piece.len()].copy_from_slice(piece);
            let took = self
                .trace(work, pace, &mut asked, piece.len() as u32)
                .unwrap_or_else(|error| failed(error));
            if pace == Pace::Beside {
                let short = SHORT.as_secs_f32() / took.as_secs_f32() * piece.len() as f32;
                asked.short[work as usize] = (short as usize).clamp(work.group(), work.piece() / 4);
            }
            views.extend_from_slice(&asked.views.slice()[..piece.len()]);
            if matches!(work, Work::KeepEyes) {
                each(
                    &asked.reaches.slice()[..piece.len()],
                    &views[views.len() - piece.len()..],
                );
            }
        }
        self.idle.lock().unwrap().push(asked);
        views
    }

    fn trace(
        &self,
        work: Work,
        pace: Pace,
        asked: &mut Asked<'a>,
        count: u32,
    ) -> Result<Duration, vk::Result> {
        let push = Push {
            scene: self.held.header.address,
            points: asked.points.memory.address,
            views: asked.views.memory.address,
            reaches: asked.reaches.memory.address,
            gathered: asked.gathered.address,
            count,
            end: 0,
        };
        let (card, push) = (self.card, bytemuck::bytes_of(&push));
        let (compute, stage) = (
            vk::PipelineBindPoint::COMPUTE,
            vk::ShaderStageFlags::COMPUTE,
        );
        // SAFETY: the program and its constants are of the layout; the addresses are of buffers that live until the work is
        // done, the points' and views' at least `count` long, and the indices in them are in bounds.
        let took = asked.lane.run(pace, |commands| unsafe {
            let device = &card.device;
            device.cmd_push_constants(commands, card.layout, stage, 0, push);
            // Separate the long visibility search from shading so that its
            // lanes need neither the bounce state nor the reduction storage.
            let gather = match work {
                Work::ForEyes | Work::EyesWithLights => Some(Work::Find),
                Work::KeepEyes => Some(Work::KeepFind),
                _ => None,
            };
            if let Some(gather) = gather {
                device.cmd_bind_pipeline(commands, compute, card.programs[gather as usize]);
                device.cmd_dispatch(commands, count, 1, 1);
                let ready = [vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::SHADER_WRITE)
                    .dst_access_mask(vk::AccessFlags::SHADER_READ)];
                let shader = vk::PipelineStageFlags::COMPUTE_SHADER;
                device.cmd_pipeline_barrier(
                    commands,
                    shader,
                    shader,
                    vk::DependencyFlags::empty(),
                    &ready,
                    &[],
                    &[],
                );
            }
            device.cmd_bind_pipeline(commands, compute, card.programs[work as usize]);
            device.cmd_dispatch(commands, count.div_ceil(work.group() as u32), 1, 1);
        })?;
        card.was_busy(work, took, count);
        Ok(took)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::LazyLock;

    use super::*;
    use crate::bvh::{Bvh, Layer, Picture};
    use crate::eyes::tests::room;
    use crate::lights::{self, Falloff, Glow, Spot, Sum, Sun};
    use crate::look::{Plain, seeking};
    use crate::shine::{Shade, SkyMap};
    use crate::texels::records;
    use crate::verify::tests::{baked, surface};
    use crate::volume::Box3;

    /// The machine's card, for every test of the crate that traces: a game may run beside them.
    pub static CARD: LazyLock<Card> = LazyLock::new(|| {
        Card::open(Box::new(|| Pace::Beside)).unwrap_or_else(|error| panic!("{error}"))
    });

    struct Random(u64);

    impl Random {
        fn next(&mut self) -> f32 {
            self.0 = (self.0)
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 40) as f32 / (1u64 << 24) as f32
        }

        fn place(&mut self, size: f32) -> Vec3 {
            Vec3::new(self.next() - 0.5, self.next() - 0.5, self.next() - 0.5) * size
        }

        /// A triangle in the room, one in two with holes.
        fn sheet(&mut self, at: usize) -> Face {
            let middle = Vec3::new(4.0, 1.5, 4.0) + self.place(7.0);
            let uv = [[0.0; 2]; 3].map(|uv| uv.map(|_: f32| 3.0 * self.next()));
            Face {
                corners: [0; 3].map(|_| middle + self.place(1.5)),
                skin: match at % 6 {
                    1 | 3 | 4 => Skin::Cut {
                        cut: (at / 6 % 5) as u32,
                        uv,
                        // A part of a sheet nobody painted has a weight of exactly 0.
                        weights: match at / 30 % 3 {
                            0 => [0.0; 3],
                            _ => [0; 3].map(|_| self.next()),
                        },
                        number: at as u32,
                    },
                    _ => Skin::Solid,
                },
                sides: match at % 5 {
                    0 => Sides::Both,
                    1 => Sides::Paint,
                    _ => Sides::Front,
                },
            }
        }

        /// Two pictures and five cuts by them: by the painted weight alone, by one picture alone, by both, a pane by two
        /// pictures, one of them turned, and one that is there at every weight but 0.
        fn holes(&mut self) -> Holes {
            let mut picture = |width: u32, height: u32| {
                let texels = (0..width * height).map(|_| (255.0 * self.next()) as u8);
                Picture::new(width, height, texels.collect()).unwrap()
            };
            let pictures = vec![picture(8, 4), picture(16, 16)];
            let there = |from: f32, to: f32, stops: f32| There { from, to, stops };
            let turned = Layer {
                picture: 1,
                along: [[1.02, -1.36, 0.17], [1.36, 1.02, -0.4]],
            };
            let from = |held: usize| 1.0 - held as f32 / 255.0;
            let cut = |layers: &[Layer], there: &dyn Fn(usize) -> There| Cut {
                layers: layers.to_vec(),
                there: (0..Cut::entries(layers.len())).map(there).collect(),
            };
            let cuts = vec![
                cut(&[], &|_| there(0.4, 1.0, 1.0)),
                cut(&[Layer::plain(0)], &|held| match held {
                    100.. => there(0.0, 1.0, 1.0),
                    _ => There::NOWHERE,
                }),
                cut(&[Layer::plain(0)], &|held| there(from(held), 1.0, 1.0)),
                cut(&[turned, Layer::plain(0)], &|held| {
                    there(from(held / 256), 0.2, (held % 256) as f32 / 255.0)
                }),
                cut(&[], &|_| {
                    let least = f32::from_bits(1);
                    there(least, -least, 1.0)
                }),
            ];
            Holes::new(pictures, cuts)
        }
    }

    /// A sun, lamps of both kinds with and without shadows, an ambient light of each shape, their change with the height, and
    /// a sky that is another by every direction. `by`: how far off their places they are.
    fn shine(by: Vec3) -> Shine {
        let lamp = |kind| Source {
            name: String::new(),
            kind,
            fixture: None,
        };
        let point = |place: Vec3, diffuse, shadows| {
            lamp(Kind::Point(lights::Point {
                place: place + by,
                glow: Glow::Steady([1.5, 0.7, 0.2]),
                falloff: Falloff {
                    range: 4.0,
                    power: 1.5,
                },
                diffuse,
                shadows,
            }))
        };
        let spot = |place: Vec3, shadows| {
            lamp(Kind::Spot(Spot {
                place: place + by,
                direction: Vec3::new(0.0, -0.8, 0.6),
                glow: Glow::Animated {
                    mean: [0.3, 0.9, 1.8],
                    period: 2.0,
                },
                falloff: Falloff {
                    range: 9.0,
                    power: 1.2,
                },
                reach: 4.0,
                umbra: 0.9,
                penumbra: 0.6,
                edge: 1.3,
                diffuse: Diffuse::V026g,
                shadows,
            }))
        };
        let faces = PointShadows::Faces {
            faces: [true, true, false, true, true, true],
            passes: 0.1,
        };
        let ambient = |light, shape| {
            lamp(Kind::Ambient(Ambient {
                effect: Effect::Adds(light),
                shape,
            }))
        };
        let ball = |light, place: Vec3, facing| {
            let shape = Shape::Sphere {
                place: place + by,
                radius: 5.0,
                power: 1.4,
                facing,
            };
            ambient(light, shape)
        };
        let boxed = |light, place: Vec3, faces| {
            let shape = Shape::Box {
                place: place + by,
                axes: [
                    Vec3::new(0.24, 0.0, 0.32),
                    Vec3::new(0.0, 0.5, 0.0),
                    Vec3::new(-0.32, 0.0, 0.24),
                ],
                sides: Vec3::new(0.3, 0.6, 0.45),
                faces,
            };
            ambient(light, shape)
        };
        let height = HeightAmbient {
            low_limit: 0.5 + by.y,
            high_limit: 2.5 + by.y,
            power: 1.7,
            low: [0.6, 1.0, 1.4],
            high: [1.5, 1.2, 0.5],
        };
        let lights = Lights {
            sources: vec![
                ball([0.4, 0.9, 1.6], Vec3::new(5.0, 1.0, 3.0), Facing::Smart),
                ball([0.5, 0.1, 0.0], Vec3::new(2.0, 2.0, 2.0), Facing::Any),
                ball([0.0, 0.6, 0.3], Vec3::new(3.0, 0.0, 6.0), Facing::DotNormal),
                boxed([0.7, 0.2, 0.2], Vec3::new(6.0, 1.0, 6.0), false),
                boxed([0.1, 0.8, 0.5], Vec3::new(3.0, 1.5, 3.0), true),
                lamp(Kind::HeightAmbient(height)),
                point(Vec3::new(2.0, 2.0, 2.5), Diffuse::V026g, faces),
                point(Vec3::new(6.5, 1.0, 5.5), Diffuse::ByEye, PointShadows::None),
                spot(Vec3::new(3.0, 2.8, 5.0), Some(0.2)),
                spot(Vec3::new(5.0, 2.8, 3.0), None),
                lamp(Kind::Sun(Sun {
                    direction: Vec3::new(0.48, -0.6, 0.64),
                    light: [3.0, 2.5, 2.0],
                    diffuse: Diffuse::ByEye,
                    shadows: true,
                })),
            ],
            probes: Vec::new(),
            left_out: Vec::new(),
            sum: Sum::SquareRoots,
        };
        Shine {
            lights,
            sky: SkyMap::new(16, |direction| {
                direction.array().map(|part| 0.3 + 0.2 * part)
            }),
            over: None,
        }
    }

    /// Holds the card's views to the plain rule's. A ray through the edge of two faces, or along the edge of a hole, may
    /// go to either side on the card: a few points differ by a ray or two of their 256.
    fn close(views: &[View], plain: &[View]) {
        let far = |of: fn(&View) -> f32, step: f32| {
            let pairs = views.iter().zip(plain);
            pairs.filter(|(a, b)| (of(a) - of(b)).abs() > step).count()
        };
        let some = views.len() / 100;
        let counts = [
            far(|view| view.open, 0.004),
            far(|view| view.light, 0.008),
            far(|view| view.colour.x, 0.016),
            far(|view| view.colour.y, 0.016),
            far(|view| view.colour.z, 0.016),
            far(|view| view.lit.y, 0.008),
            far(|view| view.blocked.x, 0.004),
            far(|view| view.blocked.y, 0.004),
            far(|view| view.blocked.z, 0.004),
            far(|view| view.shine.x, 0.02),
            far(|view| view.shine.y, 0.02),
            far(|view| view.shine.z, 0.02),
            far(|view| view.sky, 0.004),
            far(|view| view.near, 0.001),
            far(|view| view.met as f32, 1.5),
            far(|view| view.inside as f32, 1.5),
            far(|view| view.eyes as f32, 0.5),
        ];
        assert!(counts.iter().all(|&count| count <= some), "{counts:?}");
        assert!(far(|view| view.open, 0.05) == 0);
    }

    #[test]
    fn the_card_sees_what_the_rule_says() {
        let mut random = Random(3);
        let mut faces = room();
        faces.extend((0..200).map(|at| random.sheet(at)));
        let own: Vec<Face> = (0..12).map(|at| random.sheet(at)).collect();
        let holes = random.holes();
        let volume = Box3 {
            min: Vec3::new(-1.0, -1.0, -1.0),
            max: Vec3::new(9.0, 5.0, 9.0),
        };
        let spawns: Vec<Vec3> = (0..64)
            .map(|at| Vec3::new((at % 8) as f32 + 0.5, 0.0, (at / 8) as f32 + 0.5))
            .collect();
        let eyes = Eyes::of(&faces, &holes, &spawns, &volume);
        assert!(eyes.count() > 100, "{}", eyes.count());
        let way = |over: f32, eyes: bool| Way {
            directions: crate::bake::directions(256),
            over,
            full: 1.0,
            reach: 2.0,
            eyes: if eyes {
                seeking(&crate::bake::directions(256), &[])
            } else {
                Vec::new()
            },
            bounces: 3,
            lamps: 3,
            contact: 0.7,
            about: Vec::new(),
        };
        let ways = [way(0.02, true), way(-1.0, true), way(-1.0, false)];
        let mut give = |_: &Face| Gives {
            back: 0.8 * random.next(),
            through: (random.next() - 0.6).max(0.0),
            tint: Vec3::new(random.next(), random.next(), random.next()) * 2.0,
        };
        let gives: Vec<Gives> = faces.iter().map(&mut give).collect();
        let own_gives: Vec<Gives> = own.iter().map(give).collect();
        let shine = shine(Vec3::default());
        let models = [Own {
            model: 7,
            faces: own.clone(),
            gives: own_gives.clone(),
        }];
        let scene = Scene::new(
            &CARD, &faces, &gives, &holes, &models, &eyes, &shine, &ways, 1,
        )
        .unwrap();

        let bvh = Bvh::build(&faces, holes.clone());
        let plain = Plain {
            bvh: &bvh,
            through: scene.through(),
            eyes: &eyes,
            gives: &gives,
            shine: &shine,
        };
        let through =
            |face: &Face| eyes::asked(face, 0).any(|point| plain.seen(&point, &eyes::asking()));
        let differ = (faces.iter().zip(scene.through()))
            .filter(|(face, by_card)| through(face) != **by_card)
            .count();
        let found = scene.through().iter().filter(|&&through| through).count();
        assert!(found > 20 && differ <= 1, "{found} {differ}");

        let mut points = |model: u32| -> Vec<Point> {
            let point = |at: usize| {
                let normal = random.place(1.0);
                let normal = normal * (1.0 / normal.dot(normal).sqrt());
                Point {
                    at: Vec3::new(4.0, 1.5, 4.0) + random.place(1.0) * 2.9,
                    skip: if at.is_multiple_of(3) { 0.2 } else { 0.0 },
                    normal,
                    way: at as u32 % 3,
                    face: normal,
                    model,
                }
            };
            (0..3000).map(point).collect()
        };
        let of_scene = points(0);
        let views = scene.look(&of_scene);
        let says = |plain: &Plain<'_>, points: &[Point]| -> Vec<View> {
            let says = |point: &Point| plain.look(point, &ways[point.way as usize]);
            points.iter().map(says).collect()
        };
        close(&views, &says(&plain, &of_scene));
        assert!(views.iter().filter(|view| view.eyes > 0).count() > 300);
        // A second time: the same to the bit.
        assert_eq!(scene.look(&of_scene), views);

        // A model's own points meet its faces too, as if they were the scene's, and the scene's own do not.
        let of_model = points(7);
        let all: Vec<Face> = faces.iter().chain(&own).copied().collect();
        let bvh = Bvh::build(&all, holes.clone());
        let both = Plain {
            bvh: &bvh,
            through: &vec![false; all.len()],
            eyes: &eyes,
            gives: &[gives, own_gives].concat(),
            shine: &shine,
        };
        close(&scene.look(&of_model), &says(&both, &of_model));
    }

    /// Each ambient light by itself, and with the change by the height: 5 cm before walls and sheets of every slope, where all
    /// that comes is what one place of a face gives back. Beside other lights an error in one drowns.
    #[test]
    fn each_placed_light_falls_as_the_rule_has_it() {
        let mut random = Random(11);
        let mut faces = room();
        faces.extend((0..60).map(|at| Face {
            skin: Skin::Solid,
            ..random.sheet(at)
        }));
        let gives = vec![
            Gives {
                back: 1.0,
                through: 0.0,
                tint: Vec3::new(1.0, 1.0, 1.0),
            };
            faces.len()
        ];
        let nowhere = Box3 {
            min: Vec3::default(),
            max: Vec3::new(1.0, 1.0, 1.0),
        };
        let eyes = Eyes::of(&faces, &Holes::default(), &[], &nowhere);
        let ways = [Way {
            directions: crate::bake::directions(64),
            over: -1.0,
            full: 1.0,
            reach: 2.0,
            eyes: Vec::new(),
            about: Vec::new(),
            contact: 0.0,
            bounces: 1,
            lamps: 1,
        }];
        let points: Vec<Point> = (0..3000)
            .map(|at| {
                let [p, q, r] = faces[at % faces.len()].corners;
                let normal = (q - p).cross(r - p);
                let turn = if at.is_multiple_of(2) { 1.0 } else { -1.0 };
                let normal = normal * (turn / normal.dot(normal).sqrt());
                let (u, v) = (random.next(), random.next());
                let (u, v) = if u + v > 1.0 {
                    (1.0 - u, 1.0 - v)
                } else {
                    (u, v)
                };
                Point {
                    at: p + (q - p) * u + (r - p) * v - normal * 0.05,
                    skip: 0.0,
                    normal,
                    way: 0,
                    face: normal,
                    model: 0,
                }
            })
            .collect();
        let bvh = Bvh::build(&faces, Holes::default());
        let sources = || shine(Vec3::default()).lights.sources.into_iter();
        let height = |source: &Source| matches!(source.kind, Kind::HeightAmbient(_));
        let mut alone: Vec<Vec<Source>> = sources()
            .filter(|source| matches!(source.kind, Kind::Ambient(_)))
            .map(|source| vec![source])
            .collect();
        alone.push(
            sources()
                .filter(|s| height(s))
                .chain(alone[1].clone())
                .collect(),
        );
        assert_eq!(alone.len(), 6);
        for sources in alone {
            let mut shine = Shine::none();
            shine.lights.sources = sources;
            let scene = Scene::new(
                &CARD,
                &faces,
                &gives,
                &Holes::default(),
                &[],
                &eyes,
                &shine,
                &ways,
                1,
            );
            let scene = scene.unwrap();
            let plain = Plain {
                bvh: &bvh,
                through: scene.through(),
                eyes: &eyes,
                gives: &gives,
                shine: &shine,
            };
            let mut lit = 0;
            let mut apart = 0;
            for (point, view) in points.iter().zip(scene.look(&points)) {
                let rule = plain.look(point, &ways[0]).shine;
                let most = rule.x.max(rule.y).max(rule.z);
                let off = (view.shine - rule).array().map(f32::abs);
                lit += usize::from(most > 0.02);
                apart += usize::from(off.iter().any(|&off| off > 0.002 + 0.002 * most));
            }
            let lights = &shine.lights.sources;
            assert!(lit > 300 && apart <= 15, "{lit} {apart}: {lights:?}");
        }
    }

    /// Sheets in the sun, some of them a model's own, where the bake's texels are of its second lattice and over the lines of its
    /// tiles.
    #[test]
    fn the_card_takes_the_shade_the_rule_does() {
        const BY: Vec3 = Vec3::new(58.0, 0.0, -4.0);
        let mut random = Random(5);
        let mut sheets = |count: usize| -> Vec<Face> {
            let sheet = |at| {
                let face = random.sheet(at);
                Face {
                    corners: face.corners.map(|corner| corner + BY),
                    skin: Skin::Solid,
                    ..face
                }
            };
            (0..count).map(sheet).collect()
        };
        let (faces, own) = (sheets(200), sheets(12));
        let all: Vec<Face> = faces.iter().chain(&own).copied().collect();
        let mut random = Random(6);
        let mut give = |_: &Face| Gives {
            back: 0.8 * random.next(),
            through: (random.next() - 0.6).max(0.0),
            tint: Vec3::new(random.next(), random.next(), random.next()) * 2.0,
        };
        let gives: Vec<Gives> = all.iter().map(&mut give).collect();
        let (of_faces, of_own) = gives.split_at(faces.len());
        let each = |visual: u32, count: usize, occludes: bool| {
            (0..count).map(move |at| surface(visual, at as u16, at, 1, occludes))
        };
        let placed: Vec<_> = (each(2, faces.len(), true))
            .chain(each(6, own.len(), false))
            .collect();
        // With the shade, and with records that lead to none.
        let [shine, bright] = [true, false].map(|shaded| {
            let shade = || {
                let lists = [(&faces[..], of_faces), (&own[..], of_own)];
                let occludes = [false, false, true, false, false, false, false];
                let bake = baked("card", &placed, lists, 0.125, [1.0, 2.0], &occludes);
                let mut records = records(&placed, &bake);
                if !shaded {
                    records.fill(0);
                }
                Shade { bake, records }
            };
            let mut shine = shine(BY);
            let faces: Vec<&Face> = all.iter().collect();
            shine.over = Some(Over::new(&shine.lights, &faces, 1, shade()));
            shine
        });
        // One ray a point.
        let ways = [Way {
            directions: vec![Vec3::new(0.0, 0.0, 1.0)],
            over: 0.0,
            full: 1.0,
            reach: 2.0,
            eyes: Vec::new(),
            about: Vec::new(),
            contact: 0.0,
            bounces: 0,
            lamps: 1,
        }];
        let models = [Own {
            model: 7,
            faces: own.clone(),
            gives: of_own.to_vec(),
        }];
        let eyes = Eyes::nowhere();
        let scene = Scene::new(
            &CARD,
            &faces,
            of_faces,
            &Holes::default(),
            &models,
            &eyes,
            &shine,
            &ways,
            1,
        )
        .unwrap();
        // Rays that go about as the sun's light does, each to a place of a sheet.
        let sun = Vec3::new(0.48, -0.6, 0.64);
        let mut points = |model: u32, of: &[Face]| -> Vec<Point> {
            let mut point = |at: usize| {
                let [a, b, c] = of[at % of.len()].corners;
                let (one, two) = (random.next(), random.next());
                let place = a + ((b - a) * (1.0 - two) + (c - a) * two) * one.sqrt();
                let toward = sun + random.place(0.8);
                let toward = toward * (1.0 / toward.dot(toward).sqrt());
                Point {
                    at: place - toward * (0.05 + 0.4 * random.next()),
                    skip: 0.0,
                    normal: toward,
                    way: 0,
                    face: toward,
                    model,
                }
            };
            (0..3000).map(&mut point).collect()
        };
        for (model, of) in [(0, &faces), (7, &all)] {
            let (bvh, through) = (Bvh::build(of, Holes::default()), vec![false; of.len()]);
            let points = points(model, of);
            let says = |shine: &Shine| -> Vec<View> {
                let plain = Plain {
                    bvh: &bvh,
                    through: &through,
                    eyes: &eyes,
                    gives: &gives,
                    shine,
                };
                points
                    .iter()
                    .map(|point| plain.look(point, &ways[0]))
                    .collect()
            };
            let says_shaded = says(&shine);
            close(&scene.look(&points), &says_shaded);
            let taken = (says_shaded.iter().zip(says(&bright)))
                .filter(|(shaded, bright)| bright.shine.y - shaded.shine.y > 0.02)
                .count();
            // Ten times what `close` lets pass.
            assert!(taken > points.len() / 10, "{taken}");
        }
    }
}
