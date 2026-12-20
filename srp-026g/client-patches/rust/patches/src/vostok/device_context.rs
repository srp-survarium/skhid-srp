//! Patch 423's runtime (the patch is `patches::device_context`;
//! docs/notes/frame-warp.md, "Our device context"): with SKHID_FRAME_WARP=on
//! the engine's device holds a context of ours in place of Direct3D's
//! immediate context (+180h), so every call the game, Scaleform and our
//! patches make on that context goes through our code, with no hook at any
//! call site.
//!
//! - The object is a generated constant (hook_entries_026g.asm, from
//!   d3d11_context_026g.tsv): one word, its vtable. Each slot's thunk puts
//!   the real context ([`DEVICE_CONTEXT_REAL`]) in place of `this` and jumps
//!   to the real method's same slot, which returns to the caller. A `due`
//!   slot (every Draw* and Dispatch*) first tests [`DEVICE_CONTEXT_DUE`]'s
//!   bit 0 and, set, enters the check point ([`check`]: the patch's handler
//!   with a [`DueCall`]), then goes on the same way.
//! - AddRef and Release are passed on: the count is the real context's. Our
//!   object is never freed (a constant); the real one goes when its last
//!   reference does, as without us.
//! - QueryInterface ([`query_interface`]) is the real context's answer, our
//!   object in place of the real one for IUnknown, ID3D11DeviceChild and
//!   ID3D11DeviceContext; any other interface (ID3D11DeviceContext1 and
//!   later, ID3D11Multithread, DXVK's own) is the real context's: nothing
//!   in the exe, Scaleform or our patches asks for one.
//! - Placed once, at `device.created` ([`install`]): the engine's device
//!   just made, before anything copies its context. [`start`] writes that
//!   site at the process's start, with the switch on alone: off, the game
//!   holds Direct3D's context exactly as before.
//! - The real context is reached only on the thread that made the device,
//!   the main thread, which renders ([`Caller::Render`]): a picture is drawn
//!   there or not at all.

use core::ffi::c_void;
use core::marker::PhantomData;
use core::ptr::{null, null_mut, NonNull};
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU8, Ordering};

use super::context::Context;
use super::hook::Thread;
use super::{ContextMethod, InstallRefused, Lock, ThreadBound, ThreadId};
use crate::raw;

/// The real context (D3D11CreateDevice's) that every thunk passes `this` on
/// as; null until [`install`]. Read by the generated thunks (its name is
/// hooks_026g.py's CONTEXT_REAL).
#[unsafe(no_mangle)]
static DEVICE_CONTEXT_REAL: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

/// Bit 0: a picture is due, so a `due` slot's thunk enters the check point.
/// Read by the generated thunks (hooks_026g.py's CONTEXT_DUE); written by
/// [`raise_due`] and [`DueCall::lower`] alone.
#[unsafe(no_mangle)]
static DEVICE_CONTEXT_DUE: AtomicU8 = AtomicU8::new(0);

/// The real context, bound to the thread that made the device (the render
/// thread); None until [`install`].
static PLACED: Lock<Option<ThreadBound<raw::ImmediateContext>>> = Lock::new(None);

/// [`start`] has been asked (once only, whatever it answered).
static STARTED: AtomicBool = AtomicBool::new(false);

/// A check point is under way (on any thread): no other enters meanwhile, and
/// none is entered from inside one.
static CHECKING: AtomicBool = AtomicBool::new(false);

/// IUnknown, ID3D11DeviceChild and ID3D11DeviceContext (d3d11.h): the
/// interfaces our object answers for itself.
const OURS: [[u8; 16]; 3] = [
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    [0xC8, 0xE5, 0x41, 0x18, 0xB0, 0x16, 0x9B, 0x48, 0xBC, 0xC8, 0x44, 0xCF, 0xB0, 0xD5, 0xDE, 0xAE],
    [0x6C, 0xA9, 0xBF, 0xC0, 0x89, 0xE0, 0xFB, 0x44, 0x8E, 0xAF, 0x26, 0xF8, 0x79, 0x61, 0x90, 0xDA],
];

/// E_NOINTERFACE, 80004002h.
const NO_INTERFACE: u32 = u32::from_be_bytes([0x80, 0x00, 0x40, 0x02]);

fn succeeded(result: u32) -> bool {
    result & 1 << 31 == 0
}

// ---- the start and the placing ----------------------------------------------------

/// Why [`start`] wrote nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartRefused {
    NotTheStart,
    Site(InstallRefused),
}

/// Writes `device.created` (`device_context.toml`'s hook installed on
/// demand), at memory.arenas_ready alone, once: there only the main thread
/// runs the game's code (vostok::memory_profile's start, whose check this
/// is), before the render device is made. Not called, the exe keeps the
/// game's bytes there and the device holds Direct3D's own context.
pub fn start(ctx: &Context<'_>) -> Result<(), StartRefused> {
    if !super::memory_profile::at_start(ctx) || STARTED.swap(true, Ordering::AcqRel) {
        return Err(StartRefused::NotTheStart);
    }
    let sites = super::device_context_on_demand();
    // SAFETY: checked above: inside allocate_region at the start, the main
    // thread alone runs the game's code until the jump is written.
    let unlocked = unsafe { super::hook::unlock_on_demand(ctx.thread(), &sites) }.map_err(StartRefused::Site)?;
    unlocked.write();
    Ok(())
}

/// Our context in the device's place: what [`install`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    /// Direct3D's context (its address, for the log).
    pub real: u32,
    /// Ours.
    pub ours: u32,
    /// The thread that made the device: the one the real context is reached on.
    pub render: ThreadId,
}

/// Why [`install`] left the device's context as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceRefused {
    /// The site's EDI is no device.
    NoDevice,
    /// The device has no context (D3D11CreateDevice failed, and the game's
    /// check let it through).
    NoContext,
    /// Placed already (device::create runs once).
    Twice,
    /// Our object's address is 0 (it is linked in every exe: never).
    Unlinked,
}

/// At `device.created`: the device's immediate context (+180h, just written
/// by D3D11CreateDevice) becomes ours, the real one kept for the thunks and
/// bound to this thread.
pub fn install(ctx: &Context<'_>) -> Result<Placed, PlaceRefused> {
    let thread = ctx.thread();
    // SAFETY: the site's EDI is the render device device::create is making
    // (sites_026g.tsv device.created), alive for the game; its +180h written
    // by D3D11CreateDevice on this thread just before.
    let device = unsafe { raw::site::device_created::device(ctx) }.ok_or(PlaceRefused::NoDevice)?;
    // SAFETY: as above.
    let real = unsafe { device.context() }.ok_or(PlaceRefused::NoContext)?;
    // SAFETY: the generated arena function: the address of our constant
    // object (hook_entries_026g.asm), never 0.
    let ours = unsafe { raw::device_context_object() }.ok_or(PlaceRefused::Unlinked)?;
    PLACED.with(thread, |placed| match placed {
        Some(_) => Err(PlaceRefused::Twice),
        None => {
            *placed = Some(ThreadBound::new(thread, real));
            Ok(())
        }
    })?;
    // The thunks' copy first: a call through ours needs it.
    DEVICE_CONTEXT_REAL.store(real.address() as usize as *mut c_void, Ordering::Release);
    // SAFETY: the device's +180h, which this thread alone writes during
    // device::create; nothing has copied it yet (Scaleform's HAL is made
    // after, at the render window's constructor), and every other reader
    // reads it at its call.
    unsafe { device.set_context(Some(ours)) };
    Ok(Placed { real: real.address(), ours: ours.address(), render: ThreadId::current(thread) })
}

/// QueryInterface of our context: the real context's answer, with our object
/// in place of the real one for the interfaces it is (`OURS`), so whoever
/// asks again for the context gets ours; any other interface is the real
/// context's own. The count is the real one's either way, which the real
/// QueryInterface raised.
///
/// # Safety
/// The three arguments of a QueryInterface called on our context (the
/// generated entry's), our context in place (only [`install`] hands it out).
pub(super) unsafe fn query_interface(ours: *mut c_void, iid: *const c_void, out: *mut *mut c_void) -> u32 {
    let real = DEVICE_CONTEXT_REAL.load(Ordering::Acquire);
    // SAFETY: the real context, set before our object was handed out: a live
    // COM object, its first word its vtable, whose first slot is
    // QueryInterface (stdcall), given the caller's own arguments.
    let asked = unsafe {
        let vtable = *real.cast::<*const *mut c_void>();
        let Some(query) = NonNull::new(*vtable) else { return NO_INTERFACE };
        raw::engine_com_query_interface(query, real, iid, out)
    };
    // SAFETY: a QueryInterface that succeeded read the IID (16 bytes) and
    // wrote the interface through `out`.
    if succeeded(asked) && unsafe { OURS.contains(&iid.cast::<[u8; 16]>().read_unaligned()) } {
        // SAFETY: as above: `out` holds the answer the caller asked for.
        unsafe { out.write(ours) };
    }
    asked
}

// ---- the check point ------------------------------------------------------------

/// A picture is due: the next call of a `due` method of our context (on any
/// thread) enters the check point, until [`DueCall::lower`].
pub fn raise_due(_: &Thread) {
    DEVICE_CONTEXT_DUE.store(1, Ordering::Release);
}

/// The same from a thread of our own that runs no hook (the mouse stream's,
/// patch 419: it raises the byte the moment a move makes a picture due).
pub(in crate::vostok) fn raise_due_off_hook() {
    DEVICE_CONTEXT_DUE.store(1, Ordering::Release);
}

/// Who called the method that entered the check point.
pub enum Caller<'t> {
    /// The render thread (the device's), with the real context.
    Render(Real<'t>),
    /// Another thread (a bake's, a texture load's callbacks): nothing may be
    /// drawn on it.
    Other(ThreadId),
}

/// A call of a `due` method of our context while a picture is due, before it
/// is passed on: the check point's argument.
pub struct DueCall<'t> {
    thread: &'t Thread,
    method: ContextMethod,
    caller: Caller<'t>,
}

impl<'t> DueCall<'t> {
    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    /// The method called, which is passed on once the check point returns.
    pub fn method(&self) -> ContextMethod {
        self.method
    }

    pub fn caller(&self) -> &Caller<'t> {
        &self.caller
    }

    /// The picture is handled: no check point until a picture is due again.
    pub fn lower(&self) {
        DEVICE_CONTEXT_DUE.store(0, Ordering::Release);
    }
}

/// The generated check point (`hook_device_context_due`): `handler` with the
/// call, unless another check point is under way (a re-entry, or another
/// thread's); the method is passed on after it either way.
pub(super) fn check(thread: &Thread, method: ContextMethod, handler: fn(&DueCall<'_>)) {
    if CHECKING.swap(true, Ordering::Acquire) {
        return;
    }
    let real = PLACED.with(thread, |placed| placed.as_ref().and_then(|bound| bound.get(thread).copied()));
    let caller = match real {
        Some(context) => Caller::Render(Real { context, _thread: PhantomData }),
        None => Caller::Other(ThreadId::current(thread)),
    };
    handler(&DueCall { thread, method, caller });
    CHECKING.store(false, Ordering::Release);
}

// ---- the real context, for a picture --------------------------------------------

/// The real immediate context on the render thread, inside a call of the
/// game's (`'t`): what a picture draws with, its methods called directly (not
/// through our object, so no check point is entered from here).
pub struct Real<'t> {
    context: raw::ImmediateContext,
    _thread: PhantomData<&'t Thread>,
}

/// The real context in a hook (`thread`'s, for its length): on the render
/// thread with ours placed, None elsewhere. The frame's layers (frame warp)
/// draw and copy through it at their sites of the frame's tail, where the
/// game is between two of its context calls on this thread.
pub fn real(thread: &Thread) -> Option<Real<'_>> {
    let context = PLACED.with(thread, |placed| placed.as_ref().and_then(|bound| bound.get(thread).copied()))?;
    Some(Real { context, _thread: PhantomData })
}

/// The most render targets a pipeline binds (D3D11_SIMULTANEOUS_RENDER_TARGET_COUNT).
pub const RENDER_TARGETS: usize = 8;
/// The most viewports (D3D11_VIEWPORT_AND_SCISSORRECT_OBJECT_COUNT_PER_PIPELINE).
pub const VIEWPORTS: usize = 16;
/// The pixel shader's slots [`SavedState`] keeps of its resources, samplers
/// and constant buffers: 0 and 1, what a picture binds.
pub const PS_SLOTS: usize = 2;
/// The pixel shader's resource slots [`Real::ps_program_resources`] asks:
/// more than any program of the game's binds (its stage effects' textures
/// by name, under ten each).
pub const PROGRAM_SLOTS: usize = 16;

mod sealed {
    pub trait Sealed {}
}

/// A kind of the device's objects the context binds.
pub trait Kind: sealed::Sealed {}

macro_rules! kinds {
    ($($kind:ident: $what:literal),* $(,)?) => {$(
        #[doc = $what]
        pub enum $kind {}
        impl sealed::Sealed for $kind {}
        impl Kind for $kind {}
    )*};
}

kinds! {
    RenderTargetView: "An ID3D11RenderTargetView.",
    DepthStencilView: "An ID3D11DepthStencilView.",
    VertexShader: "An ID3D11VertexShader.",
    GeometryShader: "An ID3D11GeometryShader.",
    PixelShader: "An ID3D11PixelShader.",
    InputLayout: "An ID3D11InputLayout.",
    Buffer: "An ID3D11Buffer.",
    BlendState: "An ID3D11BlendState.",
    RasterizerState: "An ID3D11RasterizerState.",
    ShaderResourceView: "An ID3D11ShaderResourceView.",
    SamplerState: "An ID3D11SamplerState.",
    Query: "An ID3D11Query.",
}

/// A reference of ours to one of the device's objects (a Get* of the context
/// AddRefs what it answers): released when dropped. This thread's.
pub struct Held<K: Kind> {
    at: NonNull<c_void>,
    _kind: PhantomData<fn() -> K>,
    _local: PhantomData<*const ()>,
}

impl<K: Kind> Held<K> {
    /// # Safety
    /// `at` is null or an object of kind `K` one of whose references is ours
    /// to release.
    pub(in crate::vostok) unsafe fn adopt(at: *mut c_void) -> Option<Held<K>> {
        NonNull::new(at).map(|at| Held { at, _kind: PhantomData, _local: PhantomData })
    }

    /// The object, to bind it.
    pub fn child(&self) -> Child<'_, K> {
        Child { at: self.at, _held: PhantomData }
    }
}

impl<K: Kind> Drop for Held<K> {
    fn drop(&mut self) {
        // SAFETY: adopt's contract: one reference ours, released once.
        unsafe { raw::engine_d3d_child_release(self.at.as_ptr()) };
    }
}

/// One of the device's objects, alive while its holder is (`'a`): what a Set*
/// binds.
pub struct Child<'a, K: Kind> {
    at: NonNull<c_void>,
    _held: PhantomData<&'a Held<K>>,
}

impl<K: Kind> Clone for Child<'_, K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K: Kind> Copy for Child<'_, K> {}

impl<'a, K: Kind> Child<'a, K> {
    /// An object the engine (or Scaleform) holds a reference of for `'a`.
    ///
    /// # Safety
    /// `at` is an object of kind `K` alive for `'a`.
    pub(in crate::vostok) unsafe fn borrowed(at: NonNull<c_void>) -> Child<'a, K> {
        Child { at, _held: PhantomData }
    }

    /// Its address, to compare it with another of its kind (never read through).
    pub(in crate::vostok) fn address(self) -> u32 {
        self.at.as_ptr() as usize as u32
    }

    /// One more reference of it, for whoever the caller hands its address to
    /// (Scaleform's stack[0]): that holder releases it (a reference never
    /// released only keeps the object alive).
    pub(in crate::vostok) fn add_reference(self) -> u32 {
        // SAFETY: AddRef of an object alive for 'a (a holder's, or the
        // engine's at the hook): IUnknown's second slot.
        unsafe { raw::engine_d3d_child_add_ref(self.at.as_ptr()) };
        self.address()
    }
}

fn pointer<K: Kind>(child: Option<Child<'_, K>>) -> *mut c_void {
    child.map_or(null_mut(), |child| child.at.as_ptr())
}

/// Up to `N` bindings as the context takes them: their objects or null.
fn pointers<K: Kind, const N: usize>(children: &[Option<Child<'_, K>>]) -> ([*mut c_void; N], u32) {
    let mut out = [null_mut(); N];
    let count = children.len().min(N);
    for (slot, child) in out.iter_mut().zip(children) {
        *slot = pointer(*child);
    }
    (out, count as u32)
}

/// What a Get* of `N` bindings answered, each held.
///
/// # Safety
/// Each of `got` is null or an object of kind `K` the context AddRef'd.
unsafe fn adopt_all<K: Kind, const N: usize>(got: [*mut c_void; N]) -> [Option<Held<K>>; N] {
    // SAFETY: the caller's.
    got.map(|at| unsafe { Held::adopt(at) })
}

/// The depth-stencil state the context binds, held (its kind is the game's:
/// fields_026g.tsv's d3d11::depth_stencil_state).
pub struct HeldDepthStencilState {
    state: raw::DepthStencilState,
    _local: PhantomData<*const ()>,
}

impl HeldDepthStencilState {
    /// # Safety
    /// `state` is a depth-stencil state one of whose references is ours to
    /// release (CreateDepthStencilState's).
    pub(in crate::vostok) unsafe fn adopt(state: raw::DepthStencilState) -> HeldDepthStencilState {
        HeldDepthStencilState { state, _local: PhantomData }
    }
}

impl Drop for HeldDepthStencilState {
    fn drop(&mut self) {
        // SAFETY: OMGetDepthStencilState AddRef'd it; released once.
        unsafe { raw::engine_depth_stencil_state_release(Some(self.state)) };
    }
}

/// A primitive topology (D3D11_PRIMITIVE_TOPOLOGY).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Topology(pub u32);

impl Topology {
    pub const TRIANGLE_LIST: Topology = Topology(4);
    pub const TRIANGLE_STRIP: Topology = Topology(5);
}

/// A D3D11_VIEWPORT.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Viewport {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub min_depth: f32,
    pub max_depth: f32,
}

/// The viewports bound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewports {
    count: usize,
    all: [Viewport; VIEWPORTS],
}

impl Viewports {
    pub fn as_slice(&self) -> &[Viewport] {
        &self.all[..self.count]
    }
}

/// The render targets bound: the views and the depth-stencil view.
pub struct RenderTargets {
    pub views: [Option<Held<RenderTargetView>>; RENDER_TARGETS],
    pub depth: Option<Held<DepthStencilView>>,
}

/// The input assembler's vertex buffer slot 0.
pub struct VertexBuffer {
    pub buffer: Option<Held<Buffer>>,
    pub stride: u32,
    pub offset: u32,
}

/// The blend state bound, with its factor and sample mask.
pub struct Blend {
    pub state: Option<Held<BlendState>>,
    pub factor: [f32; 4],
    pub mask: u32,
}

/// The depth-stencil state bound, with its stencil reference.
pub struct DepthStencil {
    pub state: Option<HeldDepthStencilState>,
    pub reference: u32,
}

// Every call below is one method of the real immediate context (d3d11.h's
// contract), on the render thread inside a call of the game's (`'t`: the
// context is alive, and this thread is the one using it), with arguments of
// the sizes the method reads and writes.
impl<'t> Real<'t> {
    pub fn om_render_targets(&self) -> RenderTargets {
        let (mut views, mut depth) = ([null_mut(); RENDER_TARGETS], null_mut());
        // SAFETY: see the impl; OMGetRenderTargets AddRefs each view it writes.
        unsafe {
            raw::engine_context_om_get_render_targets(Some(self.context), RENDER_TARGETS as u32, views.as_mut_ptr(),
                                                      &mut depth);
            RenderTargets { views: adopt_all(views), depth: Held::adopt(depth) }
        }
    }

    pub fn om_set_render_targets(&self, views: &[Option<Child<'_, RenderTargetView>>],
                                 depth: Option<Child<'_, DepthStencilView>>) {
        let (views, count) = pointers::<_, RENDER_TARGETS>(views);
        // SAFETY: see the impl; `count` views of their kinds.
        unsafe { raw::engine_context_om_set_render_targets(Some(self.context), count, views.as_ptr(), pointer(depth)) }
    }

    pub fn rs_viewports(&self) -> Viewports {
        let mut all = [Viewport::default(); VIEWPORTS];
        let mut count = VIEWPORTS as u32;
        // SAFETY: see the impl; room for `count` viewports.
        unsafe { raw::engine_context_rs_get_viewports(Some(self.context), &mut count, all.as_mut_ptr().cast()) };
        Viewports { count: (count as usize).min(VIEWPORTS), all }
    }

    pub fn rs_set_viewports(&self, viewports: &[Viewport]) {
        let count = viewports.len().min(VIEWPORTS);
        // SAFETY: see the impl; `count` viewports.
        unsafe { raw::engine_context_rs_set_viewports(Some(self.context), count as u32, viewports.as_ptr().cast()) }
    }

    /// The vertex shader (no class instances: the game's shaders are shader
    /// model 4, which has none).
    pub fn vs_shader(&self) -> Option<Held<VertexShader>> {
        let (mut shader, mut instances) = (null_mut(), 0u32);
        // SAFETY: see the impl; no room for class instances (0).
        unsafe {
            raw::engine_context_vs_get_shader(Some(self.context), &mut shader, null_mut(), &mut instances);
            Held::adopt(shader)
        }
    }

    pub fn vs_set_shader(&self, shader: Option<Child<'_, VertexShader>>) {
        // SAFETY: see the impl; no class instances.
        unsafe { raw::engine_context_vs_set_shader(Some(self.context), pointer(shader), null(), 0) }
    }

    /// The geometry shader (as [`Real::vs_shader`]): the engine has programs
    /// with one; a picture draws with none.
    pub fn gs_shader(&self) -> Option<Held<GeometryShader>> {
        let (mut shader, mut instances) = (null_mut(), 0u32);
        // SAFETY: see the impl; no room for class instances (0).
        unsafe {
            raw::engine_context_gs_get_shader(Some(self.context), &mut shader, null_mut(), &mut instances);
            Held::adopt(shader)
        }
    }

    pub fn gs_set_shader(&self, shader: Option<Child<'_, GeometryShader>>) {
        // SAFETY: see the impl; no class instances.
        unsafe { raw::engine_context_gs_set_shader(Some(self.context), pointer(shader), null(), 0) }
    }

    /// The pixel shader (as [`Real::vs_shader`]).
    pub fn ps_shader(&self) -> Option<Held<PixelShader>> {
        let (mut shader, mut instances) = (null_mut(), 0u32);
        // SAFETY: see the impl; no room for class instances (0).
        unsafe {
            raw::engine_context_ps_get_shader(Some(self.context), &mut shader, null_mut(), &mut instances);
            Held::adopt(shader)
        }
    }

    pub fn ps_set_shader(&self, shader: Option<Child<'_, PixelShader>>) {
        // SAFETY: see the impl; no class instances.
        unsafe { raw::engine_context_ps_set_shader(Some(self.context), pointer(shader), null(), 0) }
    }

    pub fn ia_input_layout(&self) -> Option<Held<InputLayout>> {
        let mut layout = null_mut();
        // SAFETY: see the impl.
        unsafe {
            raw::engine_context_ia_get_input_layout(Some(self.context), &mut layout);
            Held::adopt(layout)
        }
    }

    pub fn ia_set_input_layout(&self, layout: Option<Child<'_, InputLayout>>) {
        // SAFETY: see the impl.
        unsafe { raw::engine_context_ia_set_input_layout(Some(self.context), pointer(layout)) }
    }

    pub fn ia_topology(&self) -> Topology {
        let mut topology = 0;
        // SAFETY: see the impl.
        unsafe { raw::engine_context_ia_get_primitive_topology(Some(self.context), &mut topology) };
        Topology(topology)
    }

    pub fn ia_set_topology(&self, topology: Topology) {
        // SAFETY: see the impl.
        unsafe { raw::engine_context_ia_set_primitive_topology(Some(self.context), topology.0) }
    }

    pub fn ia_vertex_buffer(&self) -> VertexBuffer {
        let (mut buffer, mut stride, mut offset) = (null_mut(), 0, 0);
        // SAFETY: see the impl; slot 0 alone.
        unsafe {
            raw::engine_context_ia_get_vertex_buffers(Some(self.context), 0, 1, &mut buffer, &mut stride, &mut offset);
            VertexBuffer { buffer: Held::adopt(buffer), stride, offset }
        }
    }

    pub fn ia_set_vertex_buffer(&self, buffer: Option<Child<'_, Buffer>>, stride: u32, offset: u32) {
        let buffer = pointer(buffer);
        // SAFETY: see the impl; slot 0 alone.
        unsafe { raw::engine_context_ia_set_vertex_buffers(Some(self.context), 0, 1, &buffer, &stride, &offset) }
    }

    pub fn om_blend(&self) -> Blend {
        let (mut state, mut factor, mut mask) = (null_mut(), [0f32; 4], 0);
        // SAFETY: see the impl; the factor's four floats.
        unsafe {
            raw::engine_context_om_get_blend_state(Some(self.context), &mut state, factor.as_mut_ptr(), &mut mask);
            Blend { state: Held::adopt(state), factor, mask }
        }
    }

    pub fn om_set_blend(&self, state: Option<Child<'_, BlendState>>, factor: [f32; 4], mask: u32) {
        // SAFETY: see the impl; the factor's four floats.
        unsafe { raw::engine_context_om_set_blend_state(Some(self.context), pointer(state), factor.as_ptr(), mask) }
    }

    pub fn om_depth_stencil(&self) -> DepthStencil {
        let (mut state, mut reference) = (None, 0);
        // SAFETY: see the impl; OMGetDepthStencilState AddRefs the state it writes.
        unsafe { raw::engine_context_om_get_depth_stencil_state(Some(self.context), &mut state, &mut reference) };
        DepthStencil { state: state.map(|state| HeldDepthStencilState { state, _local: PhantomData }), reference }
    }

    pub fn om_set_depth_stencil(&self, state: Option<&HeldDepthStencilState>, reference: u32) {
        // SAFETY: see the impl.
        unsafe {
            raw::engine_context_om_set_depth_stencil_state(Some(self.context), state.map(|held| held.state), reference)
        }
    }

    pub fn rs_state(&self) -> Option<Held<RasterizerState>> {
        let mut state = null_mut();
        // SAFETY: see the impl.
        unsafe {
            raw::engine_context_rs_get_state(Some(self.context), &mut state);
            Held::adopt(state)
        }
    }

    pub fn rs_set_state(&self, state: Option<Child<'_, RasterizerState>>) {
        // SAFETY: see the impl.
        unsafe { raw::engine_context_rs_set_state(Some(self.context), pointer(state)) }
    }

    /// The pixel shader's resources in slots 0 and 1.
    pub fn ps_resources(&self) -> [Option<Held<ShaderResourceView>>; PS_SLOTS] {
        let mut got = [null_mut(); PS_SLOTS];
        // SAFETY: see the impl; room for PS_SLOTS views, each AddRef'd.
        unsafe {
            raw::engine_context_ps_get_shader_resources(Some(self.context), 0, PS_SLOTS as u32, got.as_mut_ptr());
            adopt_all(got)
        }
    }

    /// Resources from slot 0 (at most PS_SLOTS).
    pub fn ps_set_resources(&self, views: &[Option<Child<'_, ShaderResourceView>>]) {
        let (views, count) = pointers::<_, PS_SLOTS>(views);
        // SAFETY: see the impl; `count` views.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(self.context), 0, count, views.as_ptr()) }
    }

    /// The pixel shader's resources in slots 0 to [`PROGRAM_SLOTS`] - 1:
    /// every slot a program of the game's binds (its post-process's bind
    /// under ten).
    pub fn ps_program_resources(&self) -> [Option<Held<ShaderResourceView>>; PROGRAM_SLOTS] {
        let mut got = [null_mut(); PROGRAM_SLOTS];
        // SAFETY: see the impl; room for PROGRAM_SLOTS views, each AddRef'd.
        unsafe {
            raw::engine_context_ps_get_shader_resources(Some(self.context), 0, PROGRAM_SLOTS as u32, got.as_mut_ptr());
            adopt_all(got)
        }
    }

    /// The pixel shader's resource in one slot, below [`PROGRAM_SLOTS`] (None
    /// past it).
    pub fn ps_resource(&self, slot: usize) -> Option<Held<ShaderResourceView>> {
        if slot >= PROGRAM_SLOTS {
            return None;
        }
        let mut got = [null_mut()];
        // SAFETY: see the impl; room for one view, AddRef'd.
        unsafe {
            raw::engine_context_ps_get_shader_resources(Some(self.context), slot as u32, 1, got.as_mut_ptr());
            Held::adopt(got[0])
        }
    }

    /// One resource slot, below [`PROGRAM_SLOTS`] (a slot past it is left).
    pub fn ps_set_resource(&self, slot: usize, view: Option<Child<'_, ShaderResourceView>>) {
        if slot >= PROGRAM_SLOTS {
            return;
        }
        let views = [pointer(view)];
        // SAFETY: see the impl; one view at a slot in the context's range.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(self.context), slot as u32, 1, views.as_ptr()) }
    }

    /// The pixel shader's samplers in slots 0 and 1.
    pub fn ps_samplers(&self) -> [Option<Held<SamplerState>>; PS_SLOTS] {
        let mut got = [null_mut(); PS_SLOTS];
        // SAFETY: see the impl; room for PS_SLOTS samplers, each AddRef'd.
        unsafe {
            raw::engine_context_ps_get_samplers(Some(self.context), 0, PS_SLOTS as u32, got.as_mut_ptr());
            adopt_all(got)
        }
    }

    /// Samplers from slot 0 (at most PS_SLOTS).
    pub fn ps_set_samplers(&self, samplers: &[Option<Child<'_, SamplerState>>]) {
        let (samplers, count) = pointers::<_, PS_SLOTS>(samplers);
        // SAFETY: see the impl; `count` samplers.
        unsafe { raw::engine_context_ps_set_samplers(Some(self.context), 0, count, samplers.as_ptr()) }
    }

    /// The pixel shader's constant buffers in slots 0 and 1.
    pub fn ps_constant_buffers(&self) -> [Option<Held<Buffer>>; PS_SLOTS] {
        let mut got = [null_mut(); PS_SLOTS];
        // SAFETY: see the impl; room for PS_SLOTS buffers, each AddRef'd.
        unsafe {
            raw::engine_context_ps_get_constant_buffers(Some(self.context), 0, PS_SLOTS as u32, got.as_mut_ptr());
            adopt_all(got)
        }
    }

    /// Constant buffers from slot 0 (at most PS_SLOTS).
    pub fn ps_set_constant_buffers(&self, buffers: &[Option<Child<'_, Buffer>>]) {
        let (buffers, count) = pointers::<_, PS_SLOTS>(buffers);
        // SAFETY: see the impl; `count` buffers.
        unsafe { raw::engine_context_ps_set_constant_buffers(Some(self.context), 0, count, buffers.as_ptr()) }
    }

    pub fn draw(&self, vertices: u32, start: u32) {
        // SAFETY: see the impl.
        unsafe { raw::engine_context_draw(Some(self.context), vertices, start) }
    }

    /// Every command given so far sent to the GPU (ID3D11DeviceContext::Flush),
    /// as a Present sends them: a frame whose Present is not made.
    pub fn flush(&self) {
        // SAFETY: see the impl.
        unsafe { raw::engine_context_flush(Some(self.context)) }
    }

    /// The query's end, after every command given before it.
    pub fn end(&self, query: Child<'_, Query>) {
        // SAFETY: see the impl.
        unsafe { raw::engine_context_end(Some(self.context), query.at.as_ptr()) }
    }

    /// Whether the GPU has done every command given before the query's last
    /// end (GetData with no data and D3D11_ASYNC_GETDATA_DONOTFLUSH: S_OK
    /// done, S_FALSE not yet); None for an error (the device removed).
    pub fn query_done(&self, query: Child<'_, Query>) -> Option<bool> {
        const DO_NOT_FLUSH: u32 = 1;
        // SAFETY: see the impl; no data asked (null, 0 bytes): the answer says it.
        let code = unsafe { raw::engine_context_get_data(Some(self.context), query.at.as_ptr(), null_mut(), 0, DO_NOT_FLUSH) };
        match code {
            0 => Some(true),
            1 => Some(false),
            _ => None,
        }
    }

    /// The whole of a buffer of ours made `data` (UpdateSubresource of
    /// subresource 0, no box: a constant buffer is written whole).
    ///
    /// # Safety
    /// `buffer` is a buffer alive for the call, of `data`'s size, not mapped.
    pub(in crate::vostok) unsafe fn update_buffer(&self, buffer: raw::HwResource, data: &[u8]) {
        // SAFETY: see the impl and the caller's.
        unsafe {
            raw::engine_context_update_subresource(Some(self.context), Some(buffer), 0, null(), data.as_ptr().cast(), 0, 0)
        }
    }

    /// The view's depth and stencil cleared (`flags`: D3D11_CLEAR_DEPTH 1,
    /// D3D11_CLEAR_STENCIL 2).
    pub fn clear_depth_stencil(&self, view: Child<'_, DepthStencilView>, flags: u32, depth: f32, stencil: u8) {
        // SAFETY: see the impl.
        unsafe {
            raw::engine_context_clear_depth_stencil_view(Some(self.context), view.at.as_ptr(), flags, depth, stencil)
        }
    }

    /// Every texel of the view's target `colour` (RGBA, 0 to 1).
    pub fn clear_render_target(&self, view: Child<'_, RenderTargetView>, colour: [f32; 4]) {
        // SAFETY: see the impl; the colour's four floats.
        unsafe { raw::engine_context_clear_render_target_view(Some(self.context), view.at.as_ptr(), colour.as_ptr()) }
    }

    /// The whole of `from` into `to` (CopyResource): two textures of one
    /// size, format group and sample count, neither mapped (the callers'
    /// textures are made from `from`'s own desc).
    ///
    /// # Safety
    /// `to` and `from` are textures alive for the call that satisfy that.
    pub(in crate::vostok) unsafe fn copy_resource(&self, to: raw::HwResource, from: raw::HwResource) {
        // SAFETY: see the impl and the caller's.
        unsafe { raw::engine_context_copy_resource(Some(self.context), Some(to), Some(from)) }
    }

    /// The game's state a picture changes, asked of the context now (each
    /// object AddRef'd): dropped, it is all set again and released.
    pub fn save(&self) -> SavedState<'_, 't> {
        SavedState {
            real: self,
            targets: self.om_render_targets(),
            viewports: self.rs_viewports(),
            vertex_shader: self.vs_shader(),
            geometry_shader: self.gs_shader(),
            pixel_shader: self.ps_shader(),
            layout: self.ia_input_layout(),
            topology: self.ia_topology(),
            vertices: self.ia_vertex_buffer(),
            blend: self.om_blend(),
            depth_stencil: self.om_depth_stencil(),
            rasterizer: self.rs_state(),
            resources: self.ps_resources(),
            samplers: self.ps_samplers(),
            constants: self.ps_constant_buffers(),
        }
    }
}

/// The game's pipeline state a picture changes, as the context had it when
/// [`Real::save`] asked: the render targets, the viewports, the vertex,
/// geometry and pixel shaders, the input layout, the topology, vertex buffer
/// 0, the blend, depth-stencil and rasterizer states, and the pixel shader's
/// resources, samplers and constant buffers 0 and 1. Dropped, each is set
/// again (the shader resources before the render targets, so no view the
/// game binds is unbound by D3D's hazard rules) and every reference
/// released. Nothing else may be changed by a picture.
pub struct SavedState<'r, 't> {
    real: &'r Real<'t>,
    targets: RenderTargets,
    viewports: Viewports,
    vertex_shader: Option<Held<VertexShader>>,
    geometry_shader: Option<Held<GeometryShader>>,
    pixel_shader: Option<Held<PixelShader>>,
    layout: Option<Held<InputLayout>>,
    topology: Topology,
    vertices: VertexBuffer,
    blend: Blend,
    depth_stencil: DepthStencil,
    rasterizer: Option<Held<RasterizerState>>,
    resources: [Option<Held<ShaderResourceView>>; PS_SLOTS],
    samplers: [Option<Held<SamplerState>>; PS_SLOTS],
    constants: [Option<Held<Buffer>>; PS_SLOTS],
}

fn children<K: Kind, const N: usize>(held: &[Option<Held<K>>; N]) -> [Option<Child<'_, K>>; N] {
    core::array::from_fn(|i| held[i].as_ref().map(Held::child))
}

impl Drop for SavedState<'_, '_> {
    fn drop(&mut self) {
        let real = self.real;
        real.ps_set_resources(&children(&self.resources));
        real.ps_set_samplers(&children(&self.samplers));
        real.ps_set_constant_buffers(&children(&self.constants));
        real.vs_set_shader(self.vertex_shader.as_ref().map(Held::child));
        real.gs_set_shader(self.geometry_shader.as_ref().map(Held::child));
        real.ps_set_shader(self.pixel_shader.as_ref().map(Held::child));
        real.ia_set_input_layout(self.layout.as_ref().map(Held::child));
        real.ia_set_topology(self.topology);
        real.ia_set_vertex_buffer(self.vertices.buffer.as_ref().map(Held::child), self.vertices.stride,
                                  self.vertices.offset);
        real.om_set_blend(self.blend.state.as_ref().map(Held::child), self.blend.factor, self.blend.mask);
        real.om_set_depth_stencil(self.depth_stencil.state.as_ref(), self.depth_stencil.reference);
        real.rs_set_state(self.rasterizer.as_ref().map(Held::child));
        real.rs_set_viewports(self.viewports.as_slice());
        real.om_set_render_targets(&children(&self.targets.views),
                                   self.targets.depth.as_ref().map(Held::child));
        // the references go with the fields, after this
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vostok::ContextThunk;

    /// The exe's own calls of the context, read at their sites (static
    /// reading, each by what the code around it does): the method, its byte
    /// offset there, and the site.
    const EXE: [(ContextMethod, u32, &str); 16] = [
        // InitHAL (0x2B03C0) keeps the context at HAL+F9D4h, then AddRefs it (after the device's, 0x2B0422)
        (ContextMethod::AddRef, 0x04, "0x2B0430"),
        // the screen image: Draw(4, start), the quad (0x1BD576..0x1BD57D)
        (ContextMethod::Draw, 0x34, "0x1BD57D"),
        // DrawIndexedInstanced(indices, instances, start, 0, 0), then imul edi,ebx (the count drawn)
        (ContextMethod::DrawIndexedInstanced, 0x50, "0x3C92D5"),
        // map2D: Map(resource, 0, READ (1), DO_NOT_WAIT (100000h) or 0, &mapped)
        (ContextMethod::Map, 0x38, "0x3D0FBB"),
        // process_compression: Unmap(resource +1ACh, 0)
        (ContextMethod::Unmap, 0x3C, "0x12EF79"),
        // HAL BeginScene: IASetPrimitiveTopology(4: TRIANGLELIST)
        (ContextMethod::IASetPrimitiveTopology, 0x60, "0x2B08ED"),
        // device::get_query_data: GetData(query, data, 4, 0), its answer compared with S_FALSE (1)
        (ContextMethod::GetData, 0x74, "0x3BB41E"),
        // HAL BeginScene: OMSetDepthStencilState(HAL+FC10h, 0)
        (ContextMethod::OMSetDepthStencilState, 0x90, "0x2B0907"),
        // RSSetViewports(1, viewport)
        (ContextMethod::RSSetViewports, 0xB0, "0x11C11A"),
        // CopyResource(staging, source) then Map(staging, 0, READ, 0) at 0x16F838: a read-back
        (ContextMethod::CopyResource, 0xBC, "0x16F7FE"),
        // on_texture_loaded_res_impl: UpdateSubresource(texture, mip, 0, data, row pitch, slice pitch) a level
        (ContextMethod::UpdateSubresource, 0xC0, "0x3BDC6B"),
        // ClearRenderTargetView(view, &colour), a view at a time
        (ContextMethod::ClearRenderTargetView, 0xC8, "0x3C8866"),
        // ClearDepthStencilView(view, 3: DEPTH | STENCIL, 1.0, stencil)
        (ContextMethod::ClearDepthStencilView, 0xD4, "0x13C95B"),
        // HAL BeginScene: OMGetRenderTargets(1, HAL+F9D8h, HAL+F9DCh)
        (ContextMethod::OMGetRenderTargets, 0x164, "0x2B08DD"),
        // device::destroy (0x3BB380): ClearState() at the exit
        (ContextMethod::ClearState, 0x1B8, "0x3BB390"),
        // process_compression: Flush() after its copies
        (ContextMethod::Flush, 0x1BC, "0x12EEEF"),
    ];

    #[test]
    fn the_table_has_every_slot_of_d3d11_h() {
        // 3 of IUnknown, 4 of ID3D11DeviceChild, 108 of ID3D11DeviceContext
        assert_eq!(ContextMethod::ALL.len(), 115);
        for (slot, method) in ContextMethod::ALL.iter().enumerate() {
            assert_eq!(method.slot() as usize, slot);
            assert_eq!(ContextMethod::at_slot(slot as u32), Some(*method));
        }
        assert_eq!(ContextMethod::at_slot(115), None);
        assert_eq!(ContextMethod::ALL[114], ContextMethod::FinishCommandList);
    }

    #[test]
    fn the_exes_calls_are_at_the_tables_offsets() {
        for (method, offset, site) in EXE {
            assert_eq!(method.offset(), offset, "{} at {site}", method.name());
        }
    }

    #[test]
    fn the_engine_rows_are_at_the_tables_offsets() {
        // engine_026g.tsv's rows on ID3D11DeviceContext, which engine_026g.py checks against the table
        let rows = include_str!("../../../../engine_026g.tsv");
        let mut seen = 0;
        for row in rows.lines().filter(|row| row.contains("\tID3D11DeviceContext+")) {
            let (symbol, rest) = row.split_once('\t').unwrap();
            let offset = rest.split('\t').next().unwrap().trim_start_matches("ID3D11DeviceContext+");
            let offset = u32::from_str_radix(offset.trim_start_matches("0x"), 16).unwrap();
            let name = symbol.trim_start_matches("engine_context_").replace('_', "");
            let method = ContextMethod::ALL.iter().find(|m| m.name().to_ascii_lowercase() == name).unwrap();
            assert_eq!(method.offset(), offset, "{symbol}");
            seen += 1;
        }
        assert!(seen >= 30);
    }

    #[test]
    fn query_interface_alone_is_ours_and_every_draw_is_checked() {
        for method in ContextMethod::ALL {
            let expected = match method.name() {
                "QueryInterface" => ContextThunk::Ours,
                name if name.starts_with("Draw") || name.starts_with("Dispatch") => ContextThunk::Due,
                _ => ContextThunk::Pass,
            };
            assert_eq!(method.thunk(), expected, "{}", method.name());
        }
    }

    #[test]
    fn our_interfaces_are_d3d11_hs() {
        // IUnknown {00000000-0000-0000-C000-000000000046}, ID3D11DeviceChild
        // {1841e5c8-16b0-489b-bcc8-44cfb0d5deae}, ID3D11DeviceContext
        // {c0bfa96c-e089-44fb-8eaf-26f8796190da}, as GUIDs lie in memory
        let guid = |d1: u32, d2: u16, d3: u16, d4: [u8; 8]| {
            let mut out = [0u8; 16];
            out[..4].copy_from_slice(&d1.to_le_bytes());
            out[4..6].copy_from_slice(&d2.to_le_bytes());
            out[6..8].copy_from_slice(&d3.to_le_bytes());
            out[8..].copy_from_slice(&d4);
            out
        };
        assert_eq!(OURS[0], guid(0, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]));
        assert_eq!(OURS[1], guid(0x1841_e5c8, 0x16b0, 0x489b, [0xbc, 0xc8, 0x44, 0xcf, 0xb0, 0xd5, 0xde, 0xae]));
        assert_eq!(OURS[2], guid(0xc0bf_a96c, 0xe089, 0x44fb, [0x8e, 0xaf, 0x26, 0xf8, 0x79, 0x61, 0x90, 0xda]));
        assert_eq!(NO_INTERFACE, 0x8000_4002);
    }
}
