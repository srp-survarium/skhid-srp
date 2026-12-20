//! The frame warp's pictures between frames in Direct3D, Windows and the
//! game's memory (the logic is `patches::frame_warp::show`;
//! docs/notes/frame-warp.md, "Pictures between frames"): a picture is the
//! newest published frame's picture turned through present.ps (the screen
//! image's own program, compiled again: shaders/frame_picture.sh), its
//! layers laid over, presented with no sync interval, all on the render
//! thread through the real context (patch 423) with the game's state saved
//! and set again.
//!
//! - [`Kit`]: our programs, sampler, constant buffer, rasterizer state and
//!   the GPU's event query, made once; the show's event the mouse stream's
//!   thread sets ([`Waker`]) and the exports the waits call.
//! - [`Screen`]: the render output the game presents with (kept at each of
//!   its Presents, `render_output.present`), read when a picture is asked:
//!   its back buffer's view and size, its window; [`present_at_once`], the
//!   game's Present at sync interval 0; [`display_changed`], the display's
//!   refresh rate, exact where the system's display configuration has it.
//! - The waits: [`LogicWait`] (render_process_commands' wait for the logic's
//!   commands, from its start) and [`wait_until`] (patch 255's frame limit),
//!   each woken by the show's event as by what it waits for, each asking for
//!   a picture only at the event or once the moment one named has come.
//! - The mouse stream's side ([`after_stream`]): a move that makes a picture
//!   due raises the device context's byte and sets the show's event.

use core::cell::Cell;
use core::ffi::{CStr, c_void};
use core::marker::PhantomData;
use core::ptr::{NonNull, null, null_mut};
use core::sync::atomic::{AtomicU32, Ordering};

use super::back_buffer::succeeded;
use super::clock::{Sleeper, counter, frequency};
use super::context::{Context, Reg};
use super::device_context::{self, Buffer, Child, Held, PixelShader, Query, RasterizerState, Real, RenderTargetView,
                            SamplerState, Topology, VertexShader, Viewport};
use super::hook::Thread;
use super::world::read;
use super::{GameCell, Lock, ThreadBound};
use crate::frame_warp::layers::Published;
use crate::frame_warp::show::{Gpu, Rate, StreamCounts, Trigger, Wakes, Window, Woke, asks};
use crate::mouse_stream::{Mark, Stamp};
use crate::raw;

/// The turned picture's vertex shader, a triangle over the target with its
/// texture coordinates: `frame_picture.sh build` of shaders/sm_4_0/frame_picture.vs.
static VERTEX_CODE: &[u8] = include_bytes!("../frame_warp/frame_picture.vs.dxbc");
/// The turned picture's pixel shader: shaders/sm_4_0/present.ps, the screen
/// image's own source, compiled again by `frame_picture.sh build` with the
/// pack's compiler and flags (t0 the picture, t1 its depth, t2 its world
/// picture, the gun layer's, s0, b0 the warp).
static PIXEL_CODE: &[u8] = include_bytes!("../frame_warp/present.ps.dxbc");

/// The show's event, an auto-reset one: set by the mouse stream's thread when
/// a move makes a picture due, waited on by the render thread's waits. 0 (a
/// handle Windows never gives) until the kit is made; never closed.
static EVENT: AtomicU32 = AtomicU32::new(0);

/// The mouse stream's thread, its id (0 until it runs): woken with a message
/// when a Present leaves a move to show.
static STREAM_THREAD: AtomicU32 = AtomicU32::new(0);

/// The message the render thread posts to the mouse stream's thread: look at
/// the pictures' schedule again (WM_APP + 420h; nothing else posts it).
pub(in crate::vostok) const LOOK_AGAIN: u32 = 0x8000 + 0x420;

/// The render output the game presents with, kept at each of its Presents.
static OUTPUT: Lock<Option<ThreadBound<raw::ResRenderOutput>>> = Lock::new(None);

/// The display last read: its monitor and the back buffer's size then.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Watched {
    monitor: u32,
    width: u32,
    height: u32,
}

static WATCHED: GameCell<Option<Watched>> = GameCell::new(None);

/// The limit's wait's own timer.
static SLEEPER: GameCell<Sleeper> = GameCell::new(Sleeper::UNMADE);

/// Which of the device's objects a creation refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Object {
    VertexShader,
    PixelShader,
    Sampler,
    Buffer,
    Rasterizer,
    Query,
}

/// Why no kit was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// No render device.
    NoDevice,
    /// The device refused one: the object and its HRESULT.
    Call(Object, u32),
    /// CreateEventA refused, its error.
    Event(u32),
    /// kernel32 or user32 lacks WaitForMultipleObjects or PostThreadMessageW.
    Lacks,
}

/// The exports the pictures call.
#[derive(Clone, Copy)]
struct Calls {
    wait_any: NonNull<c_void>,
    post: NonNull<c_void>,
}

fn export(module: &CStr, name: &CStr) -> Option<NonNull<c_void>> {
    // SAFETY: kernel32's imports with NUL-terminated names: the module's
    // handle (kernel32 and user32 are the game's, never unloaded) or null,
    // then the export's address or null.
    unsafe {
        let module = NonNull::new((raw::engine_get_module_handle_a)(module.as_ptr().cast()))?;
        NonNull::new((raw::engine_get_proc_address)(module.as_ptr(), name.as_ptr().cast()))
    }
}

impl Calls {
    fn find() -> Option<Calls> {
        Some(Calls {
            wait_any: export(c"kernel32.dll", c"WaitForMultipleObjects")?,
            post: export(c"user32.dll", c"PostThreadMessageW")?,
        })
    }
}

/// What a wait needs of the kit: the show's event and WaitForMultipleObjects.
#[derive(Clone, Copy)]
pub struct Waker {
    event: NonNull<c_void>,
    wait_any: NonNull<c_void>,
}

/// Our constant buffer, one reference: released when dropped (the render
/// thread's).
struct Constants(raw::HwResource);

impl Constants {
    fn child(&self) -> Child<'_, Buffer> {
        // SAFETY: our live buffer, held while `self` is: its address is the
        // ID3D11Buffer the binding takes.
        unsafe { Child::borrowed(NonNull::new_unchecked(self.0.address() as usize as *mut c_void)) }
    }
}

impl Drop for Constants {
    fn drop(&mut self) {
        // SAFETY: the reference CreateBuffer gave us, released once.
        unsafe { raw::engine_d3d_resource_release(Some(self.0)) };
    }
}

/// Everything a picture is drawn with, made once (the render thread's).
pub struct Kit {
    vertex: Held<VertexShader>,
    pixel: Held<PixelShader>,
    sampler: Held<SamplerState>,
    constants: Constants,
    raster: Held<RasterizerState>,
    query: Held<Query>,
    /// The query was ended once (before, GetData of it is not asked).
    ended: Cell<bool>,
    calls: Calls,
    waker: Waker,
}

/// The game's ID3D11Device (the render device's +17Ch).
fn device(_: &Thread) -> Option<NonNull<c_void>> {
    // SAFETY: the render device's global, a pointer the game sets once when
    // it makes the device; its ID3D11Device (+17Ch).
    let d3d = unsafe { raw::image::device_global().device().map(|device| device.d3d()) }?;
    NonNull::new(d3d.cast())
}

impl Kit {
    pub fn make(thread: &Thread) -> Result<Kit, Refused> {
        let calls = Calls::find().ok_or(Refused::Lacks)?;
        let device = device(thread).ok_or(Refused::NoDevice)?.as_ptr();
        let (mut vertex, mut pixel) = (null_mut(), null_mut());
        // SAFETY: CreateVertexShader / CreatePixelShader of the live device
        // with bytecode of ours (fxc's, shader model 4) and its length, no
        // class linkage; each shader into its out pointer.
        let (vertex_code, pixel_code, vertex, pixel) = unsafe {
            let v = raw::engine_device_create_vertex_shader(device, VERTEX_CODE.as_ptr().cast(), VERTEX_CODE.len() as u32,
                                                            null_mut(), &mut vertex);
            let p = raw::engine_device_create_pixel_shader(device, PIXEL_CODE.as_ptr().cast(), PIXEL_CODE.len() as u32,
                                                           null_mut(), &mut pixel);
            (v, p, Held::<VertexShader>::adopt(vertex), Held::<PixelShader>::adopt(pixel))
        };
        let vertex = vertex.filter(|_| succeeded(vertex_code)).ok_or(Refused::Call(Object::VertexShader, vertex_code))?;
        let pixel = pixel.filter(|_| succeeded(pixel_code)).ok_or(Refused::Call(Object::PixelShader, pixel_code))?;
        // D3D11_SAMPLER_DESC: s_accumulator's as register_samplers makes it
        // (0x157937..0x15794A): MIN_MAG_MIP_POINT, CLAMP on the three axes, no
        // bias, anisotropy 1, NEVER, a white border, all mips
        let sampler: [u32; 13] = [0, 3, 3, 3, 0, 1, 1, 1.0f32.to_bits(), 1.0f32.to_bits(), 1.0f32.to_bits(),
                                  1.0f32.to_bits(), 0, f32::MAX.to_bits()];
        let mut state = null_mut();
        // SAFETY: CreateSamplerState of the live device with a desc of ours of
        // its size (52 bytes); the state into `state`.
        let (code, sampler) = unsafe {
            let code = raw::engine_device_create_sampler_state(device, sampler.as_ptr().cast(), &mut state);
            (code, Held::<SamplerState>::adopt(state))
        };
        let sampler = sampler.filter(|_| succeeded(code)).ok_or(Refused::Call(Object::Sampler, code))?;
        // D3D11_BUFFER_DESC: srp_frame_warp's 48 bytes, DEFAULT, a constant buffer
        let desc: [u32; 6] = [48, 0, 4, 0, 0, 0];
        let mut buffer = None;
        // SAFETY: CreateBuffer of the live device with a desc of ours, no
        // initial data; the buffer into `buffer`.
        let code = unsafe { raw::engine_device_create_buffer(device, desc.as_ptr().cast(), null(), &mut buffer) };
        // a buffer the device gave is ours to release, whatever it answered
        let constants = buffer.map(Constants).filter(|_| succeeded(code)).ok_or(Refused::Call(Object::Buffer, code))?;
        // D3D11_RASTERIZER_DESC: SOLID, CULL_NONE, clockwise front, no bias,
        // depth clip on, no scissor, no multisample, no line antialiasing
        let raster: [u32; 10] = [3, 1, 0, 0, 0, 0, 1, 0, 0, 0];
        let mut state = null_mut();
        // SAFETY: CreateRasterizerState of the live device with a desc of ours
        // of its size (40 bytes); the state into `state`.
        let (code, raster) = unsafe {
            let code = raw::engine_device_create_rasterizer_state(device, raster.as_ptr().cast(), &mut state);
            (code, Held::<RasterizerState>::adopt(state))
        };
        let raster = raster.filter(|_| succeeded(code)).ok_or(Refused::Call(Object::Rasterizer, code))?;
        // D3D11_QUERY_DESC: D3D11_QUERY_EVENT, no flags
        let desc: [u32; 2] = [0, 0];
        let mut query = null_mut();
        // SAFETY: CreateQuery of the live device with a desc of ours; the
        // query into `query`.
        let (code, query) = unsafe {
            let code = raw::engine_device_create_query(device, desc.as_ptr().cast(), &mut query);
            (code, Held::<Query>::adopt(query))
        };
        let query = query.filter(|_| succeeded(code)).ok_or(Refused::Call(Object::Query, code))?;
        // SAFETY: CreateEventA with no attributes and no name: an auto-reset
        // event, not set, or null.
        let Some(event) = NonNull::new(unsafe { (raw::engine_create_event_a)(null_mut(), 0, 0, null()) }) else {
            // SAFETY: kernel32's import, this thread's last error.
            return Err(Refused::Event(unsafe { (raw::engine_get_last_error)() }));
        };
        EVENT.store(event.as_ptr() as usize as u32, Ordering::Release);
        Ok(Kit { vertex, pixel, sampler, constants, raster, query, ended: Cell::new(false), calls,
                 waker: Waker { event, wait_any: calls.wait_any } })
    }

    pub fn waker(&self) -> Waker {
        self.waker
    }

    /// Whether the GPU has done every Present's commands (the query ended
    /// before each).
    pub fn gpu(&self, real: &Real<'_>) -> Gpu {
        match (self.ended.get(), real.query_done(self.query.child())) {
            (false, _) | (true, Some(true)) => Gpu::Idle,
            (true, Some(false) | None) => Gpu::Busy,
        }
    }

    /// The query ended (before a Present of the game's).
    pub fn end(&self, real: &Real<'_>) {
        real.end(self.query.child());
        self.ended.set(true);
    }

    /// The published frame's picture turned by `warp` (srp_frame_warp's rows,
    /// `Warp::constant`) drawn into the back buffer of `screen`, its layers
    /// laid over, the query ended: everything before the picture's Present.
    /// The game's state is saved first and set again after. False (nothing
    /// drawn) without the back buffer's view.
    pub fn draw(&self, real: &Real<'_>, published: &Published<'_>, screen: &Screen, warp: &[f32; 12]) -> bool {
        let Some(back) = screen.back_buffer() else { return false };
        let size = published.made().shape().hud();
        let viewport = Viewport { x: 0.0, y: 0.0, width: size.width as f32, height: size.height as f32,
                                  min_depth: 0.0, max_depth: 1.0 };
        // where the frame's world picture (t2, the gun layer's) holds the world, as the frame's own draw had it
        let warp = published.record().behind.in_rows(*warp);
        let mut rows = [0u8; 48];
        for (bytes, value) in rows.chunks_exact_mut(4).zip(&warp) {
            bytes.copy_from_slice(&value.to_le_bytes());
        }
        let saved = real.save();
        real.om_set_render_targets(&[Some(back)], None);
        real.rs_set_viewports(&[viewport]);
        real.rs_set_state(Some(self.raster.child()));
        real.ia_set_input_layout(None);
        real.ia_set_topology(Topology::TRIANGLE_LIST);
        real.vs_set_shader(Some(self.vertex.child()));
        real.gs_set_shader(None);
        real.ps_set_shader(Some(self.pixel.child()));
        // SAFETY: our constant buffer of 48 bytes, the rows' size, not mapped.
        unsafe { real.update_buffer(self.constants.0, &rows) };
        real.ps_set_constant_buffers(&[Some(self.constants.child())]);
        real.ps_set_samplers(&[Some(self.sampler.child())]);
        real.ps_set_resources(&[Some(published.picture()), Some(published.depth())]);
        // t2 is no slot SavedState keeps: set back to what the game had there after the draw
        let world = published.world().map(|world| (world, real.ps_resource(2)));
        if let Some((world, _)) = world {
            real.ps_set_resource(2, Some(world));
        }
        real.om_set_blend(None, [0.0; 4], u32::MAX);
        real.draw(3, 0);
        if let Some((_, game)) = &world {
            real.ps_set_resource(2, game.as_ref().map(Held::child));
        }
        published.made().lay(real, back, published.multiply(), published.hud());
        self.end(real);
        drop(saved);
        true
    }

    /// The stream's thread woken to look at the schedule again (a Present
    /// left a move that came after its reading).
    pub fn wake_stream(&self, _: &Thread) {
        let id = STREAM_THREAD.load(Ordering::Acquire);
        if id != 0 {
            // SAFETY: PostThreadMessageW (its export) to the stream's thread
            // (it reads its queue whole), a message of ours with no data.
            unsafe { raw::engine_post_thread_message_w(self.calls.post, id, LOOK_AGAIN, 0, 0) };
        }
    }
}

/// The display the game's window is on, as read at a change of it.
#[derive(Clone, Copy, Debug)]
pub struct Display {
    pub rate: Rate,
    /// Its device's name (MONITORINFOEXA's szDevice, `\\.\DISPLAY1`), NUL-padded.
    pub name: [u8; 32],
}

/// user32's exports the display's reading calls, looked for at its first read.
#[derive(Clone, Copy)]
enum DisplayCalls {
    Unlooked,
    Found {
        monitor: NonNull<c_void>,
        settings: NonNull<c_void>,
        /// The display configuration's (Windows 7 and later; Wine's too): the exact rate.
        config: Option<ConfigCalls>,
    },
    /// No MonitorFromWindow or EnumDisplaySettingsW.
    Missing,
}

#[derive(Clone, Copy)]
struct ConfigCalls {
    sizes: NonNull<c_void>,
    query: NonNull<c_void>,
    info: NonNull<c_void>,
}

static DISPLAY_CALLS: GameCell<DisplayCalls> = GameCell::new(DisplayCalls::Unlooked);

/// The display the window is on when it changed since the last ask (its
/// monitor, or the back buffer's size, as a mode change makes it): its
/// refresh rate (exact where the display configuration has it, else
/// EnumDisplaySettingsW's whole hertz) and its device's name; None when it
/// did not change.
pub fn display_changed(thread: &Thread, screen: &Screen) -> Option<Display> {
    let (monitor_call, settings, config) = match DISPLAY_CALLS.get(thread) {
        DisplayCalls::Found { monitor, settings, config } => (monitor, settings, config),
        DisplayCalls::Missing => return None,
        DisplayCalls::Unlooked => {
            let found = match (export(c"user32.dll", c"MonitorFromWindow"), export(c"user32.dll", c"EnumDisplaySettingsW")) {
                (Some(monitor), Some(settings)) => {
                    let config = (|| {
                        Some(ConfigCalls {
                            sizes: export(c"user32.dll", c"GetDisplayConfigBufferSizes")?,
                            query: export(c"user32.dll", c"QueryDisplayConfig")?,
                            info: export(c"user32.dll", c"DisplayConfigGetDeviceInfo")?,
                        })
                    })();
                    DisplayCalls::Found { monitor, settings, config }
                }
                _ => DisplayCalls::Missing,
            };
            DISPLAY_CALLS.set(thread, found);
            match found {
                DisplayCalls::Found { monitor, settings, config } => (monitor, settings, config),
                // said once: the rate not told
                DisplayCalls::Missing | DisplayCalls::Unlooked => return Some(Display { rate: Rate::Unknown, name: [0; 32] }),
            }
        }
    };
    let window = screen.window?;
    // SAFETY: MonitorFromWindow (its export) with the game's window and
    // MONITOR_DEFAULTTONEAREST: a monitor's handle.
    let monitor = NonNull::new(unsafe { raw::engine_monitor_from_window(monitor_call, window.as_ptr(), 2) })?;
    let now = Watched { monitor: monitor.as_ptr() as usize as u32, width: screen.width, height: screen.height };
    if WATCHED.get(thread) == Some(now) {
        return None;
    }
    WATCHED.set(thread, Some(now));
    // MONITORINFOEXA: cbSize, rcMonitor, rcWork, dwFlags, szDevice[32]
    let mut info = [0u32; 18];
    info[0] = 72;
    // SAFETY: GetMonitorInfoA through the game's delayed user32 slot, into
    // a MONITORINFOEXA whose cbSize says its size.
    if unsafe { (raw::engine_get_monitor_info_a)(monitor.as_ptr(), info.as_mut_ptr().cast()) } == 0 {
        return Some(Display { rate: Rate::Unknown, name: [0; 32] });
    }
    let mut name = [0u8; 32];
    for (i, byte) in name.iter_mut().enumerate() {
        *byte = (info[10 + i / 4] >> (8 * (i % 4))) as u8;
    }
    // the device's name as EnumDisplaySettingsW takes it (an ASCII name, widened)
    let mut wide = [0u16; 32];
    for (to, &from) in wide.iter_mut().zip(name.iter().take_while(|&&byte| byte != 0)) {
        *to = u16::from(from);
    }
    // DEVMODEW: 220 bytes, dmSize at +44h, dmDisplayFrequency at +B8h
    let mut mode = [0u32; 55];
    mode[0x44 / 4] = 220;
    // SAFETY: EnumDisplaySettingsW (its export) of a NUL-terminated device
    // name, ENUM_CURRENT_SETTINGS, into a DEVMODEW whose dmSize says its size.
    let got = unsafe { raw::engine_enum_display_settings_w(settings, wide.as_ptr(), u32::MAX, mode.as_mut_ptr().cast()) };
    let whole = match got {
        0 => Rate::Unknown,
        _ => Rate::whole(mode[0xB8 / 4]),
    };
    let exact = config.and_then(|config| configured_rate(config, &wide)).and_then(|(n, d)| Rate::exact(n, d, whole));
    Some(Display { rate: exact.unwrap_or(whole), name })
}

/// The display configuration's paths and modes read at most (more: the
/// whole hertz).
const PATHS: usize = 16;
const MODES: usize = 32;

/// The refresh rate of the active display path whose source is the GDI
/// device `device` (a NUL-terminated wide name): its target mode's vertical
/// sync frequency (DISPLAYCONFIG_VIDEO_SIGNAL_INFO's vSyncFreq), else the
/// path's own refreshRate, as numerator and denominator.
fn configured_rate(calls: ConfigCalls, device: &[u16; 32]) -> Option<(u32, u32)> {
    // QDC_ONLY_ACTIVE_PATHS
    const ACTIVE: u32 = 2;
    // DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_SOURCE_DEVICE_NAME's 84 bytes
    const SOURCE_NAME: u32 = 1;
    const SOURCE_NAME_SIZE: u32 = 84;
    // DISPLAYCONFIG_MODE_INFO_TYPE_TARGET
    const TARGET: u32 = 2;
    // DISPLAYCONFIG_PATH_INFO: 72 bytes; DISPLAYCONFIG_MODE_INFO: 64
    const PATH_WORDS: usize = 72 / 4;
    const MODE_WORDS: usize = 64 / 4;
    let (mut paths, mut modes) = (0u32, 0u32);
    // SAFETY: GetDisplayConfigBufferSizes (its export) into two counts.
    if unsafe { raw::engine_get_display_config_buffer_sizes(calls.sizes, ACTIVE, &mut paths, &mut modes) } != 0
        || paths as usize > PATHS
        || modes as usize > MODES
    {
        return None;
    }
    let mut path_info = [0u32; PATHS * PATH_WORDS];
    let mut mode_info = [0u32; MODES * MODE_WORDS];
    // SAFETY: QueryDisplayConfig (its export) into arrays of the counts it
    // was given (at most PATHS paths and MODES modes), no topology asked.
    let queried = unsafe {
        raw::engine_query_display_config(calls.query, ACTIVE, &mut paths, path_info.as_mut_ptr().cast(), &mut modes,
                                         mode_info.as_mut_ptr().cast(), null_mut())
    };
    if queried != 0 {
        return None;
    }
    let modes = &mode_info[..(modes as usize).min(MODES) * MODE_WORDS];
    path_info.chunks_exact(PATH_WORDS).take((paths as usize).min(PATHS)).find_map(|path| {
        // DISPLAYCONFIG_SOURCE_DEVICE_NAME: its header (type, size, the source's adapter LUID and
        // id), then viewGdiDeviceName[32]
        let mut source = [0u32; 21];
        source[..5].copy_from_slice(&[SOURCE_NAME, SOURCE_NAME_SIZE, path[0], path[1], path[2]]);
        // SAFETY: DisplayConfigGetDeviceInfo (its export) with a source name
        // packet of the size its header says.
        if unsafe { raw::engine_display_config_get_device_info(calls.info, source.as_mut_ptr().cast()) } != 0 {
            return None;
        }
        let name = source[5..].iter().flat_map(|&word| [word as u16, (word >> 16) as u16]);
        if !name.zip(device.iter()).all(|(a, &b)| a == b) {
            return None;
        }
        // the target: its mode's index (+32), the path's refreshRate (+48, +52)
        let signal = modes.chunks_exact(MODE_WORDS).nth(path[8] as usize).filter(|mode| mode[0] == TARGET)
                          .map(|mode| (mode[8], mode[9]));
        signal.filter(|&(_, d)| d != 0).or(Some((path[12], path[13]))).filter(|&(_, d)| d != 0)
    })
}

/// The game's render output at the Present of its chain's last member
/// (`render_output.present`): kept for the pictures.
pub fn keep_output(ctx: &Context<'_>) {
    // SAFETY: the context is this site's: ESI the render output the game
    // presents with, which lives with the game's window.
    let Some(output) = (unsafe { raw::site::render_output_present::output(ctx) }) else { return };
    let thread = ctx.thread();
    OUTPUT.with(thread, |kept| {
        if kept.as_ref().and_then(|kept| kept.get(thread)) != Some(&output) {
            *kept = Some(ThreadBound::new(thread, output));
        }
    });
}

/// The game's Present about to be called (`render_output.present`) goes at
/// sync interval 0: EAX there is the interval present chose (0x3CF8E0..
/// 0x3CF8F9: 1 with `r_vsync` or its caller's flag, else 0), which it passes
/// to IDXGISwapChain::Present (`push eax` 0x3CF90C; patch 275's flip Present
/// at 0x3CF905 takes it from EAX too). The output's +E8h keeps the game's
/// own (patch 285's readout reads it).
pub fn present_at_once(ctx: &mut Context<'_>) {
    ctx.set_reg(Reg::Eax, 0);
}

/// At `render_output.swap_present`, its exit taken: the swap chain's Present
/// not made, its answer S_OK (EAX at the exit 0x3CF910, which
/// res_render_output::present returns to renderer::render: none of its
/// checks of a lost device or a failed Present fires).
pub fn present_skipped(ctx: &mut Context<'_>) {
    ctx.set_reg(Reg::Eax, 0);
}

/// The render output as a picture finds it.
#[derive(Clone, Copy)]
pub struct Screen {
    output: raw::ResRenderOutput,
    width: u32,
    height: u32,
    window: Option<NonNull<c_void>>,
}

/// The kept render output read now (the render thread's); None before the
/// game's first Present.
pub fn screen(thread: &Thread) -> Option<Screen> {
    let output = OUTPUT.with(thread, |kept| kept.as_ref().and_then(|kept| kept.get(thread)).copied())?;
    // SAFETY: the game's render output, which lives with its window (the
    // game's one, for the run); its plain words, written by this thread.
    unsafe {
        Some(Screen {
            output,
            width: read(output.buffer_width()),
            height: read(output.buffer_height()),
            window: NonNull::new(read(output.window()) as usize as *mut c_void),
        })
    }
}

impl Screen {
    /// The window as a picture of the layers of `size` finds it.
    pub fn window(&self, size: super::render_size::Size) -> Window {
        const GWL_STYLE: u32 = -16i32 as u32;
        const WS_MINIMIZE: u32 = 1 << 29;
        let Some(window) = self.window else { return Window::Minimised };
        // SAFETY: GetWindowLongA through the game's delayed user32 slot with
        // the game's window.
        let style = unsafe { (raw::engine_get_window_long_a)(window.as_ptr(), GWL_STYLE) };
        if style & WS_MINIMIZE != 0 {
            Window::Minimised
        } else if (self.width, self.height) != (size.width, size.height) {
            Window::Resized
        } else {
            Window::Shown
        }
    }

    fn back_buffer(&self) -> Option<Child<'_, RenderTargetView>> {
        // SAFETY: the output's +D0h, 0 or the back buffer's view, which only
        // resize releases (on this thread, never during a picture).
        let at = NonNull::new(unsafe { read(self.output.back_buffer_view()) } as usize as *mut c_void)?;
        // SAFETY: as above: a live view of the engine's for the picture.
        Some(unsafe { Child::borrowed(at) })
    }
}

/// A picture's Present.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Presented {
    pub called: Stamp,
    pub returned: Stamp,
    /// IDXGISwapChain::Present's HRESULT.
    pub code: u32,
}

/// The back buffer presented at sync interval 0 (with the tearing flag where
/// the presentation allows tearing and patch 275's flip-model swap chain was
/// made with it: `borderless::picture_present`). A flip-model Present
/// leaves the back buffer unbound (patch 275's, and Windows 11's own for a
/// windowed game's swap chain), so after every picture's the backend's slot 0
/// is marked changed, as patch 275 marks it after the game's: its next flush
/// binds its targets again (one OMSetRenderTargets more where nothing was
/// unbound). None without a swap chain.
pub fn present(thread: &Thread, screen: &Screen) -> Option<Presented> {
    // SAFETY: the output's swap chain field (the game's live swap chain).
    let chain = unsafe { screen.output.swap_chain() }?;
    let flags = crate::borderless::picture_present(thread);
    let called = Stamp::at(counter(thread));
    // SAFETY: IDXGISwapChain::Present of the game's live swap chain on the
    // thread that renders, as the engine's own call.
    let code = unsafe { raw::engine_swap_chain_present(Some(chain), 0, flags) };
    let returned = Stamp::at(counter(thread));
    // SAFETY: the render backend's global, set once; its slot 0's changed
    // byte, which its own set_render_targets writes on this thread.
    unsafe {
        if let Some(backend) = raw::image::backend_global().backend() {
            *backend.render_target0_changed() = 1;
        }
    }
    Some(Presented { called, returned, code })
}

// ---- the mouse stream's thread ----------------------------------------------------

/// The stream's thread tells its id (once, as it starts reading).
pub(in crate::vostok) fn stream_runs(id: u32) {
    STREAM_THREAD.store(id, Ordering::Release);
}

/// What made the stream's thread look at the pictures' schedule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::vostok) enum Look {
    /// Packets taken.
    Packets,
    /// Its armed moment came (its wait's timeout).
    Moment,
}

/// The stream's thread's counts since the render thread last took them.
static RAISED: AtomicU32 = AtomicU32::new(0);
static ARMS: AtomicU32 = AtomicU32::new(0);
static FIRED: AtomicU32 = AtomicU32::new(0);
static LOOKED: AtomicU32 = AtomicU32::new(0);

/// The render thread's message (`LOOK_AGAIN`) taken by the stream's thread.
pub(in crate::vostok) fn stream_looked() {
    LOOKED.fetch_add(1, Ordering::Relaxed);
}

/// The stream's thread's counts since the last ask (the render thread's).
pub fn stream_counts(_: &Thread) -> StreamCounts {
    StreamCounts {
        raised: RAISED.swap(0, Ordering::Relaxed),
        armed: ARMS.swap(0, Ordering::Relaxed),
        fired: FIRED.swap(0, Ordering::Relaxed),
        looked: LOOKED.swap(0, Ordering::Relaxed),
    }
}

/// After the stream took packets or its armed moment came (its thread's):
/// a picture due raises the device context's byte and sets the show's event;
/// the moment of the counter to wake at when one will be.
pub(in crate::vostok) fn after_stream(newest: Mark, now: Stamp, look: Look) -> Option<u64> {
    match crate::frame_warp::show::trigger(newest, now) {
        Trigger::Raise => {
            RAISED.fetch_add(1, Ordering::Relaxed);
            if look == Look::Moment {
                FIRED.fetch_add(1, Ordering::Relaxed);
            }
            device_context::raise_due_off_hook();
            let event = EVENT.load(Ordering::Acquire);
            if event != 0 {
                // SAFETY: the show's event, never closed.
                unsafe { raw::engine_set_event(event) };
            }
            None
        }
        Trigger::Arm(at) => {
            ARMS.fetch_add(1, Ordering::Relaxed);
            Some(at.ticks())
        }
        Trigger::Nothing => None,
    }
}

// ---- the waits ------------------------------------------------------------------

/// WAIT_TIMEOUT.
const WAIT_TIMEOUT: u32 = 0x102;

/// The task pool, when the engine's event::wait would tell it of this
/// thread's blocking wait: the pool runs and the thread has an index.
fn pool(_: &Thread) -> Option<NonNull<c_void>> {
    // SAFETY: the pool's global, image words the pool's start writes; then
    // current_thread_index (no arguments: this thread's TLS slot).
    unsafe {
        let slot = raw::image::pool_slot();
        if read(slot.running()) == 0 || raw::engine_current_thread_index() == u32::MAX {
            return None;
        }
        NonNull::new(read(slot.pool()) as usize as *mut c_void)
    }
}

/// render_process_commands about to wait for the logic's commands
/// (`render_channel.wait`, its wait argument set): the channel's event.
pub struct LogicWait<'h> {
    channel: NonNull<c_void>,
    _hook: PhantomData<&'h Context<'h>>,
}

impl<'h> LogicWait<'h> {
    /// None with the wait argument 0 (the game's own goes on, past the wait).
    pub fn at(ctx: &'h Context<'_>) -> Option<LogicWait<'h>> {
        // SAFETY: the context is this site's: ESP's +14h the wait argument (a
        // byte of the caller's push), EDI the render channel, its event's
        // handle (+88h) the producer sets when it pushes into an empty queue
        // (owner_push_back 0x1F2EF..0x1F2FB).
        let (wait, handle) = unsafe {
            let wait = raw::site::render_channel_wait::frame(ctx).map(|frame| read(frame.wait()))?;
            let handle = raw::site::render_channel_wait::channel(ctx).map(|channel| read(channel.event_handle()))?;
            (wait, handle)
        };
        if wait == 0 {
            return None;
        }
        NonNull::new(handle as usize as *mut c_void).map(|channel| LogicWait { channel, _hook: PhantomData })
    }

    /// The wait render_process_commands makes there, in place of its 64
    /// yields and its threading::event::wait of `milliseconds` (the 16 of
    /// 0x21394): a poll of the channel's event, then, the task pool told of
    /// each blocking wait as event::wait tells it, waits on the channel's
    /// event (the first of the two, so it wins when both are set and is
    /// reset as the game's wait resets it) and the show's; at the show's, or
    /// at the moment `woken` last asked (`show::asks`), `woken` runs (the pool
    /// told it no longer waits) and the wait goes on to the same end. Returns
    /// when the channel's event is set or the milliseconds since its start
    /// have passed: the ticks it waited (`woken`'s left out) and its wakes.
    pub fn wait(&self, thread: &Thread, waker: Waker, milliseconds: u32,
                woken: &mut dyn FnMut(&Thread) -> Option<u64>) -> (u64, Wakes) {
        let started = counter(thread);
        let millisecond = crate::vostok::clock::divide(frequency(thread), 1000).max(1);
        let end = started.saturating_add(u64::from(milliseconds) * millisecond);
        let (mut asked, mut spent, mut wakes) = (None::<u64>, 0u64, Wakes::NONE);
        // SAFETY: the exe's import on the channel's live event, no wait.
        if unsafe { (raw::engine_wait_for_single_object)(self.channel.as_ptr(), 0) } == 0 {
            return (counter(thread).saturating_sub(started), wakes);
        }
        let pool = pool(thread);
        let handles = [self.channel.as_ptr(), waker.event.as_ptr()];
        loop {
            let now = counter(thread);
            if now >= end {
                break;
            }
            let until = asked.map_or(end, |at| at.min(end));
            let timeout =
                crate::vostok::clock::divide(until.saturating_sub(now).saturating_add(millisecond - 1), millisecond) as u32;
            // SAFETY: the pool's on_current_thread_locks / unlocks around a
            // blocking wait, as event::wait calls them (EDI the pool); then
            // WaitForMultipleObjects (its export) on two live handles, any, a
            // timeout.
            let answer = unsafe {
                if let Some(pool) = pool {
                    raw::engine_pool_thread_locks(pool.as_ptr());
                }
                let answer = raw::engine_wait_for_multiple_objects(waker.wait_any, 2, handles.as_ptr().cast(), 0, timeout);
                if let Some(pool) = pool {
                    raw::engine_pool_thread_unlocks(pool.as_ptr());
                }
                answer
            };
            let woke = match answer {
                1 => Woke::Event,
                WAIT_TIMEOUT => Woke::Timeout,
                _ => break,
            };
            let now = counter(thread);
            if !asks(woke, asked.map(Stamp::at), Stamp::at(now)) {
                continue;
            }
            wakes.count(woke);
            asked = woken(thread);
            spent += counter(thread).saturating_sub(now);
        }
        (counter(thread).saturating_sub(started).saturating_sub(spent), wakes)
    }
}

/// Patch 255's wait for its schedule's `due`, at a screen image: woken by
/// the show's event in its system part (`Sleeper::sleep_until_woken`): the
/// ticks it waited (`woken`'s left out) and its wakes.
pub fn wait_until(thread: &Thread, waker: Waker, due: u64,
                  woken: &mut dyn FnMut(&Thread) -> Option<u64>) -> (u64, Wakes) {
    let mut sleeper = SLEEPER.get(thread);
    let waited = sleeper.sleep_until_woken(thread, due, frequency(thread), waker.event, waker.wait_any, woken);
    SLEEPER.set(thread, sleeper);
    waited
}
