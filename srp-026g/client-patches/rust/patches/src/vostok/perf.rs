//! What patch 285's performance readout reads of the system: a thread's CPU
//! time (kernel32's GetThreadTimes), the logic thread opened by its id, the
//! Present's sync interval, and the video memory the process uses of what
//! Windows gives it (IDXGIAdapter3::QueryVideoMemoryInfo of the swap chain's
//! adapter).

use core::ffi::{CStr, c_void};
use core::ptr::{NonNull, null_mut};

use super::context::Context;
use super::hook::Thread;
use super::sync::ThreadId;
use super::system::System;
use crate::raw;

/// CPU time a thread has run, kernel and user, in FILETIME's 100 ns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CpuTime(pub u64);

/// GetCurrentThread's pseudo-handle: the calling thread.
const CURRENT_THREAD: isize = -2;
/// THREAD_QUERY_LIMITED_INFORMATION: enough for GetThreadTimes.
const QUERY_LIMITED: u32 = 0x800;

fn kernel32(name: &CStr) -> Option<NonNull<c_void>> {
    // SAFETY: GetModuleHandleA and GetProcAddress (the exe's imports) with
    // NUL-terminated names; kernel32 stays loaded for the process's life.
    unsafe {
        let module = NonNull::new((raw::engine_get_module_handle_a)(c"kernel32.dll".as_ptr().cast()))?;
        NonNull::new((raw::engine_get_proc_address)(module.as_ptr(), name.as_ptr().cast()))
    }
}

/// kernel32's GetThreadTimes and OpenThread, looked up once.
#[derive(Clone, Copy)]
pub struct ThreadClock {
    times: NonNull<c_void>,
    open: NonNull<c_void>,
}

/// A thread opened for its times, kept for the process's life (the logic
/// thread lives as long).
#[derive(Clone, Copy)]
pub struct OpenThread(NonNull<c_void>);

impl ThreadClock {
    pub fn find(_: &Thread) -> Option<ThreadClock> {
        Some(ThreadClock { times: kernel32(c"GetThreadTimes")?, open: kernel32(c"OpenThread")? })
    }

    /// The calling thread's CPU time.
    pub fn own(&self, _: &Thread) -> Option<CpuTime> {
        self.times_of(CURRENT_THREAD as *mut c_void)
    }

    /// `thread`'s CPU time.
    pub fn of(&self, _: &Thread, thread: OpenThread) -> Option<CpuTime> {
        self.times_of(thread.0.as_ptr())
    }

    /// The thread of `id` opened to read its times.
    pub fn open(&self, _: &Thread, id: ThreadId) -> Option<OpenThread> {
        // SAFETY: OpenThread's own export with an access mask, FALSE and an id;
        // the handle it answers is kept, never closed.
        NonNull::new(unsafe { raw::engine_open_thread(self.open, QUERY_LIMITED, 0, id.id()) }).map(OpenThread)
    }

    fn times_of(&self, handle: *mut c_void) -> Option<CpuTime> {
        let mut times = [[0u32; 2]; 4];
        let [creation, exit, kernel, user] = &mut times;
        // SAFETY: GetThreadTimes' own export with a thread handle (the pseudo
        // one or one OpenThread gave) and four FILETIMEs' room.
        let done = unsafe {
            raw::engine_get_thread_times(self.times, handle, creation.as_mut_ptr().cast(), exit.as_mut_ptr().cast(),
                                         kernel.as_mut_ptr().cast(), user.as_mut_ptr().cast())
        };
        let word = |t: [u32; 2]| u64::from(t[0]) | u64::from(t[1]) << 32;
        (done != 0).then(|| CpuTime(word(times[2]) + word(times[3])))
    }
}

/// At `render_output.present`: whether this Present waits for the vertical
/// sync (its sync interval, which present has just written).
pub fn present_synced(ctx: &Context<'_>) -> Option<bool> {
    // SAFETY: the context is this site's: ESI the render output present runs
    // on, on the render thread; the interval it wrote right before.
    let interval = unsafe { *raw::site::render_output_present::output(ctx)?.sync_interval() };
    Some(interval != 0)
}

/// IID_IDXGIDevice, 54ec77fa-1377-44e6-8c32-88fd5f44c84c.
const IID_DXGI_DEVICE: [u8; 16] = [0xFA, 0x77, 0xEC, 0x54, 0x77, 0x13, 0xE6, 0x44, 0x8C, 0x32, 0x88, 0xFD, 0x5F, 0x44, 0xC8, 0x4C];
/// IID_IDXGIAdapter3, 645967a4-1392-4310-a798-8053ce3e93fd (Windows 10).
const IID_DXGI_ADAPTER3: [u8; 16] =
    [0xA4, 0x67, 0x59, 0x64, 0x92, 0x13, 0x10, 0x43, 0xA7, 0x98, 0x80, 0x53, 0xCE, 0x3E, 0x93, 0xFD];
/// DXGI_MEMORY_SEGMENT_GROUP_LOCAL: the GPU's own memory.
const SEGMENT_LOCAL: u32 = 0;

/// IID_IDXGIFactory, 7b7166ec-21c7-44ae-b21a-c9ae321ae369.
const IID_DXGI_FACTORY: [u8; 16] = [0xEC, 0x66, 0x71, 0x7B, 0xC7, 0x21, 0xAE, 0x44, 0xB2, 0x1A, 0xC9, 0xAE, 0x32, 0x1A, 0xE3, 0x69];

/// The swap chain the game presents through: DXGI's own (Windows' with
/// Direct3D 11, a GPU-bound frame waiting in the event query after Present;
/// or Wine's wined3d), or DXVK's (ours from `dxvk\`, or a Wine prefix's),
/// whose Present waits for the frame before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presenter {
    Dxgi,
    Dxvk,
}

impl Presenter {
    /// At `render_output.present`: the swap chain's factory (its parent) is
    /// DXVK's when it answers an interface Windows' does not (display.rs,
    /// IDXGIVkMonitorInfo).
    pub fn at_present(ctx: &Context<'_>) -> Option<Presenter> {
        // SAFETY: the context is this site's: ESI the render output, its swap
        // chain the live one, on the render thread.
        let chain = unsafe { raw::site::render_output_present::output(ctx)?.swap_chain() }?;
        Some(if dxvk_factory(chain) { Presenter::Dxvk } else { Presenter::Dxgi })
    }
}

/// Whose the budget is: Windows' own (its video memory manager) and DXVK's
/// (Vulkan's memory budget) are measured; Wine's wined3d guesses one from
/// its table of GPUs, which a verdict cannot go by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Budget {
    Measured,
    Guessed,
}

/// The video memory the process uses and the budget it is given, bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoMemoryUse {
    pub used: u64,
    pub budget: u64,
    pub source: Budget,
}

/// The swap chain's adapter as an IDXGIAdapter3, kept (one reference) for
/// the process's life (the adapter outlives a device made again), and whose
/// its budget is.
#[derive(Clone, Copy)]
pub struct VideoMemory {
    adapter: NonNull<c_void>,
    source: Budget,
}

impl VideoMemory {
    /// At `render_output.present`: the adapter of the game's swap chain
    /// (GetDevice as an IDXGIDevice, its GetAdapter, that as an
    /// IDXGIAdapter3); None where DXGI has no IDXGIAdapter3 (before Windows
    /// 10) or a step fails.
    pub fn at_present(ctx: &Context<'_>) -> Option<VideoMemory> {
        // SAFETY: the context is this site's: ESI the render output, its swap
        // chain the one Present is about to be called on, on the render thread.
        let chain = unsafe { raw::site::render_output_present::output(ctx)?.swap_chain() }?;
        let source = match (System::running(), dxvk_factory(chain)) {
            (System::Windows, _) | (System::Wine, true) => Budget::Measured,
            (System::Wine, false) => Budget::Guessed,
        };
        let mut device = null_mut();
        // SAFETY: IDXGISwapChain::GetDevice of the live swap chain with an IID
        // and a pointer's room; a device it answers is ours to release.
        let asked = unsafe { raw::engine_swap_chain_get_device(Some(chain), IID_DXGI_DEVICE.as_ptr().cast(), &mut device) };
        let device = NonNull::new(device).filter(|_| asked & 1 << 31 == 0)?;
        let mut adapter = null_mut();
        // SAFETY: IDXGIDevice::GetAdapter of the device just answered; its
        // adapter is ours to release; the device is released after.
        let adapter = unsafe {
            let got = raw::engine_dxgi_device_get_adapter(device.as_ptr(), &mut adapter);
            raw::engine_dxgi_release(device.as_ptr());
            NonNull::new(adapter).filter(|_| got & 1 << 31 == 0)?
        };
        // SAFETY: IUnknown::QueryInterface (the vtable's first entry) of the
        // live adapter; the IDXGIAdapter3 it answers is kept, the adapter's own
        // reference released.
        unsafe {
            let vtable = *adapter.as_ptr().cast::<*const *mut c_void>();
            let query = NonNull::new(*vtable);
            let mut third = null_mut();
            let asked = match query {
                Some(query) => raw::engine_com_query_interface(query, adapter.as_ptr(), IID_DXGI_ADAPTER3.as_ptr().cast(),
                                                               &mut third),
                None => 1 << 31,
            };
            raw::engine_dxgi_release(adapter.as_ptr());
            NonNull::new(third).filter(|_| asked & 1 << 31 == 0).map(|adapter| VideoMemory { adapter, source })
        }
    }

    /// The GPU's own memory the process uses now, and its budget.
    pub fn now(&self, _: &Thread) -> Option<VideoMemoryUse> {
        // DXGI_QUERY_VIDEO_MEMORY_INFO: Budget, CurrentUsage,
        // AvailableForReservation, CurrentReservation (UINT64 each).
        let mut info = [0u32; 8];
        // SAFETY: IDXGIAdapter3::QueryVideoMemoryInfo of the kept adapter, node
        // 0, into the struct's room.
        let got = unsafe {
            raw::engine_adapter3_query_video_memory_info(self.adapter.as_ptr(), 0, SEGMENT_LOCAL, info.as_mut_ptr().cast())
        };
        let word = |at: usize| u64::from(info[at]) | u64::from(info[at + 1]) << 32;
        (got & 1 << 31 == 0 && word(0) > 0).then(|| VideoMemoryUse { used: word(2), budget: word(0), source: self.source })
    }
}

/// Whether the swap chain's factory (its parent) is DXVK's: it answers an
/// interface Windows' does not (display.rs, IDXGIVkMonitorInfo).
fn dxvk_factory(chain: raw::SwapChain) -> bool {
    let mut factory = null_mut();
    // SAFETY: IDXGIObject::GetParent of the live swap chain with an IID and a
    // pointer's room; a factory it answers is ours to release.
    let asked = unsafe { raw::engine_dxgi_get_parent(Some(chain), IID_DXGI_FACTORY.as_ptr().cast(), &mut factory) };
    let Some(factory) = NonNull::new(factory).filter(|_| asked & 1 << 31 == 0) else { return false };
    let dxvk = super::display::answers(factory, &super::display::DXVK_MONITOR_INFO);
    // SAFETY: the reference GetParent gave, released once.
    unsafe { raw::engine_dxgi_release(factory.as_ptr()) };
    dxvk
}


/// A rollback game_world_core::move takes (`world_core.rollback`): the
/// world's time before the move (core +18FC0h), the kept world's it loads
/// (the history item's +C0BB0h) and the tick (core +18FBCh, 50 ms).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rollback {
    pub world: u32,
    pub loaded: u32,
    pub tick: u32,
}

impl Rollback {
    pub fn at(ctx: &Context<'_>) -> Option<Rollback> {
        use raw::site::world_core_rollback as site;
        use super::world::read;
        // SAFETY: the context is this site's: EBX the world core move is moving,
        // ESI the kept item it is about to load, both alive while it runs, on
        // its thread; plain words of theirs.
        unsafe {
            let (core, item) = (site::core(ctx)?, site::item(ctx)?);
            Some(Rollback { world: read(core.time()), loaded: read(item.time()), tick: read(core.tick_ms()) })
        }
    }
}
