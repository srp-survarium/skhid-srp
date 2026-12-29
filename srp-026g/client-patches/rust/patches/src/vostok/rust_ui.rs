//! The optional Rust UI DLL. The game's render and update threads each
//! copy the immutable ABI table under the lock, then drop the lock before
//! calling it. Movie identities never confer permission to access a movie.
use super::{Context, Lock, Thread, context::Reg, hook, memory_profile, renderer, ui, world::read};
use crate::raw;
use core::{ffi::CStr, mem::MaybeUninit};
use ui_abi::{Argument, Binding, Event, LoginAction, Reason, RenderMode, ReplayAction, Text};

pub mod exclusive;

type Api = ui_abi::Api<Option<raw::GfxExternalState>, Option<raw::GfxMovie>, Option<raw::GfxValue>>;
type Engine = ui_abi::Engine<Option<raw::GfxExternalState>, Option<raw::GfxMovie>, Option<raw::GfxValue>>;

#[derive(Clone, Copy)]
enum Runtime {
    Dormant,
    Installing,
    Active(Api, Mode),
    Unavailable,
}

#[derive(Clone, Copy)]
enum Mode {
    Compare,
    Replace,
    Independent(Loader),
}

#[derive(Clone, Copy)]
enum Loader {
    Fallback,
    RustOnly,
}

static RUNTIME: Lock<Runtime> = Lock::new(Runtime::Dormant);

/// Only the renderer writes this. Between the two sites the game
/// renders exactly one view, including the early return for an empty
/// display list. Never carry the D3D context across those sites.
static COMPARISON: Lock<Option<Api>> = Lock::new(None);

/// Register only screens that accepted the whole input contract. No text
/// or object arguments are inspected for other movies. A view is removed
/// before its cookie becomes available to the allocator again.
#[derive(Clone, Copy, PartialEq, Eq)]
struct MovieId(u32);

static SCREENS: Lock<[Option<MovieId>; 16]> = Lock::new([None; 16]);

pub(super) fn registered(thread: &Thread, movie: raw::GfxMovie) -> bool {
    let id = MovieId(movie.address());
    SCREENS.with(thread, |ids| ids.contains(&Some(id)))
}

fn screen<'t>(ctx: &'t Context<'_>, movie: raw::GfxMovie) -> Option<Screen<'t>> {
    registered(ctx.thread(), movie).then_some(())?;
    let id = MovieId(movie.address());
    Some(Screen { id, api: active(ctx.thread())?, thread: ctx.thread() })
}

fn forget(thread: &Thread, id: MovieId) {
    SCREENS.with(thread, |ids| {
        if let Some(slot) = ids.iter_mut().find(|s| **s == Some(id)) {
            *slot = None;
        }
    });
}

struct Screen<'t> {
    id: MovieId,
    api: Api,
    thread: &'t Thread,
}

impl Screen<'_> {
    /// # Safety
    /// All text and argument slices in the event must be readable until
    /// this call returns. Only the DLL's copy outlives this hook.
    unsafe fn deliver(&self, event: Event) -> bool {
        // SAFETY: the DLL stays loaded. The hook pins the event's
        // borrowed buffers for the entire synchronous call.
        match unsafe { (self.api.event)(self.id.0, &event) } {
            1 => true,
            0 => false,
            _ => {
                forget(self.thread, self.id);
                false
            }
        }
    }

    fn unsupported(&self, reason: Reason) {
        // SAFETY: no borrowed buffers.
        unsafe { self.deliver(Event::Unsupported(reason)) };
    }
}

fn active(thread: &Thread) -> Option<Api> {
    RUNTIME.with(thread, |state| match *state {
        Runtime::Active(api, _) => Some(api),
        _ => None,
    })
}

fn load(thread: &Thread) -> Option<Api> {
    let dll = renderer::load_beside_exe(thread, c"skhid_ui.dll")?;
    // SAFETY: the DLL beside our game has a versioned C export. Keep the
    // module loaded for the life of all hooks, as load_beside_exe does.
    let entry = unsafe { dll.export(ui_abi::ENTRY) }?;
    // SAFETY: entry is the generated binding's no-argument v1 export.
    let table = unsafe { raw::engine_skhid_ui_v1(entry) };
    // SAFETY: even an incompatible table has a two-word header. Do not
    // form a reference to the full table until its size has been checked.
    let header = unsafe { table.cast::<[u32; 2]>().as_ref() }?;
    if *header != [ui_abi::VERSION, size_of::<Api>() as u32] {
        return None;
    }
    // SAFETY: the compatible DLL owns the complete immutable table.
    let api = unsafe { table.cast::<Api>().read() };
    (api.event_size == size_of::<Event>() as u32 && api.engine_size == size_of::<Engine>() as u32).then_some(api)
}

/// # Safety
/// The caller owns a live, managed value. For a member operation its
/// name is a live C string. A getter's other value is writable, a
/// setter's other value readable. Release consumes one reference.
pub(super) unsafe fn access(
    op: ui_abi::Access, value: raw::GfxValue, name: Option<&CStr>, index: u32,
    other: Option<raw::GfxValue>,
) -> bool {
    let Runtime::Active(api, Mode::Independent(_)) = RUNTIME.with_current(|state| *state) else { return false };
    let key = name.map_or(core::ptr::null(), |name| name.as_ptr().cast());
    // SAFETY: the DLL stays loaded. The caller pins the live values
    // and key until return. No lock is held over dispatch.
    unsafe { (api.access)(op, Some(value), key, index, other) != 0 }
}

pub fn start(ctx: &Context<'_>) {
    if !memory_profile::at_start(ctx) {
        return;
    }
    let thread = ctx.thread();
    let mut value = [0; 16];
    let len = renderer::get_environment(thread, c"SKHID_RUST_UI", &mut value);
    let mode = match &value[..len] {
        b"cursor" | b"login" | b"interactive" | b"all" => Mode::Replace,
        b"compare" => Mode::Compare,
        b"standalone" => Mode::Independent(Loader::Fallback),
        b"exclusive" => Mode::Independent(Loader::RustOnly),
        _ => return,
    };
    if !RUNTIME.with(thread, |state| match state {
        Runtime::Dormant => {
            *state = Runtime::Installing;
            true
        }
        _ => false,
    }) {
        return;
    }
    let installed = load(thread).and_then(|api| {
        // The installer must switch all allocations, their destructors
        // and system startup together. Keep the lengths in sync with
        // rust_ui.toml. A change to the list must update this partition.
        const COMMON: usize = 17;
        const PLAYERS: usize = COMMON + 4;
        let sites: [_; PLAYERS + 10] = super::rust_ui_on_demand();
        let installed = match mode {
            Mode::Independent(Loader::RustOnly) => &sites[..],
            Mode::Independent(Loader::Fallback) => &sites[..PLAYERS],
            Mode::Replace | Mode::Compare => &sites[..COMMON],
        };
        let (first, rest) = installed.split_at_checked(16)?;
        // SAFETY: at_start checked this is the initial allocate_region.
        // No other thread can execute the movie sites during the write.
        let unlocked = unsafe { hook::unlock_on_demand(thread, first) }.ok()?;
        // SAFETY: same initial allocation. Unlock both groups before
        // changing either and restore in reverse order. Factory and
        // open occupy the same page. A refusal leaves both intact.
        unsafe { hook::unlock_on_demand(thread, rest) }.ok()?.write();
        unlocked.write();
        Some(api)
    });
    RUNTIME.with(thread, |state| *state = installed.map_or(Runtime::Unavailable, |api| Runtime::Active(api, mode)));
}

/// # Safety
/// At either factory hook the cook pins the name and file in this
/// frame until build_movie returns. Neither buffer is modified.
unsafe fn inputs<'a>(_: &'a Context<'_>, frame: raw::FlashOpenFrame) -> Option<(&'a [u8], &'a [u8])> {
    // SAFETY: the NUL-terminated resource name passed to CreateMovie.
    let name = unsafe { ui::c_string(frame.name(), 4096) }?.to_bytes();
    // SAFETY: the cook pins these bytes until after build_movie returns.
    let data = unsafe { frame.bytes() };
    // SAFETY: the size paired with the bytes in the same live frame.
    let len = unsafe { read(frame.length()) };
    if data.is_null() || len == 0 || len > isize::MAX as u32 {
        return None;
    }
    // SAFETY: one live resource, pinned by the cook as above.
    let bytes = unsafe { core::slice::from_raw_parts(data, len as usize) };
    Some((name, bytes))
}

pub struct Created;

fn register(thread: &Thread, api: Api, id: MovieId, opened: u32) -> Option<()> {
    forget(thread, id);
    match opened {
        1 => Some(()),
        2 => {
            let registered = SCREENS.with(thread, |ids| {
                let slot = ids.iter_mut().find(|s| s.is_none())?;
                *slot = Some(id);
                Some(())
            });
            if registered.is_none() {
                // SAFETY: the DLL just opened this cookie. Retire it
                // before presentation can use an untracked movie.
                unsafe { (api.close)(id.0) };
            }
            registered
        }
        _ => None,
    }
}

pub fn create(ctx: &mut Context<'_>) -> Option<Created> {
    let Runtime::Active(api, Mode::Independent(loader)) = RUNTIME.with(ctx.thread(), |state| *state) else { return None };
    if matches!(loader, Loader::RustOnly) {
        // SAFETY: this is the image's permanent pointer slot. No heap
        // object is read. An unexpected native initialization would mix
        // callback allocators, so refuse before publishing any Rust view.
        if unsafe { raw::image::global_heap().heap() }.is_some() {
            exclusive::cannot_load(ctx);
        }
    }
    match (try_create(ctx, api), loader) {
        (None, Loader::RustOnly) => exclusive::cannot_load(ctx),
        (created, _) => created,
    }
}

fn try_create(ctx: &mut Context<'_>, api: Api) -> Option<Created> {
    use raw::site::rust_ui_create as site;
    // SAFETY: after allocating the 1Ch-byte view, before its three
    // interface words have been assigned. The cook still owns the file.
    let slots = unsafe { site::target(ctx) }?;
    // SAFETY: neither argument nor ESP has changed at this hook.
    let (name, data) = unsafe { inputs(ctx, site::frame(ctx)?) }?;
    let mut instance = core::ptr::null_mut();
    // SAFETY: the two buffers are borrowed for this call and instance
    // is a writable slot. All generated game functions remain linked.
    // The game borrows the result until the matching delete_resource.
    let opened = unsafe {
        (api.create)(
            slots.address(), name.as_ptr(), name.len() as u32, data.as_ptr(), data.len() as u32,
            &Engine {
                retain: raw::engine_movie_state_add_ref,
                release: raw::engine_movie_state_release,
                external: raw::engine_movie_external_call,
                function: raw::engine_movie_function_call,
                external_vtable: raw::image::FLASH_EXTERNAL_VTABLE,
                function_vtable: raw::image::FLASH_FUNCTION_VTABLE,
                recipients: ui_abi::Recipients {
                    hud: raw::image::WORLD_UI_HANDLER_VTABLE,
                    options: raw::image::OPTIONS_HANDLER_VTABLE,
                    lobby: raw::image::LOBBY_HANDLER_VTABLE,
                    chat: raw::image::CHAT_HANDLER_VTABLE,
                    relocate: raw::image::RELOCATE_HANDLER_VTABLE,
                    checkbox: raw::image::OPTIONS_BOOL_VTABLE,
                    slider: [raw::image::OPTIONS_FLOAT_VTABLE, raw::image::OPTIONS_GAMMA_VTABLE],
                    selector: [raw::image::OPTIONS_INT_VTABLE, raw::image::OPTIONS_RESOLUTION_VTABLE,
                               raw::image::OPTIONS_MONITOR_VTABLE, raw::image::OPTIONS_QUALITY_VTABLE,
                               raw::image::OPTIONS_CHOICE_VTABLE],
                },
            }, &mut instance,
        )
    };
    if instance.is_null() {
        return None;
    }
    let movie = MovieId(instance as usize as u32);
    register(ctx.thread(), api, movie, opened)?;
    let file = raw::image::movie_file();
    // SAFETY: this is the temporary file pointer written by build_movie
    // at 0x2AEB1D and normally cleared at 0x2AEB5F.
    unsafe { file.data().write_volatile(0) };
    // SAFETY: the length belongs to the same temporary file.
    unsafe { file.length().write_volatile(0) };
    // SAFETY: the factory has exclusive access to this new view. This
    // player has no Scaleform definition or display handle.
    unsafe { slots.definition().write(0) };
    // SAFETY: a successful creation supplies the live movie interface.
    unsafe { slots.instance().write(movie.0) };
    // SAFETY: this final slot tells the render loop it owns the draw.
    unsafe { slots.display().write(0) };
    // The open hook covers mov eax,esi too. Resume with its return value
    // at pop esi, the first whole instruction after the installed jump.
    ctx.set_reg(Reg::Eax, slots.address());
    Some(Created)
}

pub fn open(ctx: &Context<'_>) -> Option<()> {
    let api = active(ctx.thread())?;
    // SAFETY: at build_movie's return, ESI is the constructed view. Its
    // movie was assigned before the display handle at this site.
    let movie = unsafe { raw::site::rust_ui_open::view(ctx)?.movie() }?;
    // SAFETY: the original arguments are still above the saved registers.
    let (name, data) = unsafe { inputs(ctx, raw::site::rust_ui_open::frame(ctx)?) }?;
    let id = MovieId(movie.address());
    // SAFETY: both borrows above last through this call. The DLL copies
    // the data of a supported movie and never dereferences the cookie.
    let opened = unsafe { (api.open)(movie.address(), name.as_ptr(), name.len() as u32, data.as_ptr(), data.len() as u32) };
    register(ctx.thread(), api, id, opened)
}

pub fn login_tick(ctx: &Context<'_>) -> Option<()> {
    // SAFETY: login_menu::tick pins its login movie at the call to
    // Advance. Independent movies never enter the original Advance.
    let movie = unsafe { raw::site::rust_ui_login_tick::movie(ctx) }?;
    let active = screen(ctx, movie)?;
    // SAFETY: this is the same caller and lifetime as the Advance hook.
    unsafe { active.login_tick(movie) }
}

pub fn close(ctx: &Context<'_>) -> Option<()> {
    let api = active(ctx.thread())?;
    // SAFETY: delete_resource is about to clear this live block and free it.
    let movie = unsafe { raw::site::rust_ui_close::view(ctx)?.movie() }?;
    forget(ctx.thread(), MovieId(movie.address()));
    // SAFETY: the ABI table is live, the identity is a scalar only.
    unsafe { (api.close)(movie.address()) };
    Some(())
}

pub enum Callback { External, Function }

pub struct Destroyed;

pub fn retire(ctx: &mut Context<'_>, kind: Callback) -> Option<Destroyed> {
    use raw::site::{rust_ui_retire_external as external, rust_ui_retire_function as function};
    let Runtime::Active(api, Mode::Independent(loader)) = RUNTIME.with(ctx.thread(), |state| *state) else { return None };
    // SAFETY: both sites are deleting destructor entries. ECX still
    // has the derived vtable and ESP points at the caller's return.
    let (state, frame, expected) = unsafe {
        match kind {
            Callback::External => (external::state(ctx)?, external::frame(ctx)?, raw::image::FLASH_EXTERNAL_VTABLE),
            Callback::Function => (function::state(ctx)?, function::frame(ctx)?, raw::image::FLASH_FUNCTION_VTABLE),
        }
    };
    // SAFETY: the live destructor entry pins both words until return.
    let (caller, table) = unsafe { (read(frame.caller()), read(state.vtable())) };
    if table != expected {
        return None;
    }
    // The DLL may already be releasing the last reference. Only direct
    // game deletion can make the remaining movie references invalid.
    if caller != raw::image::MOVIE_LAST_RELEASE_RETURN {
        (api.retire)(state.address());
    }
    match loader {
        Loader::Fallback => None,
        Loader::RustOnly => {
            // SAFETY: this exact derived class in exclusive mode came
            // from our matching allocator. The destructor owns the
            // reference and its flags are still on the caller's stack.
            unsafe { exclusive::destroy(ctx, state, frame) };
            Some(Destroyed)
        }
    }
}

pub fn moved(ctx: &Context<'_>) -> Option<()> {
    let api = active(ctx.thread())?;
    // SAFETY: ESI is mouse_move's borrowed movie view.
    let movie = unsafe { raw::site::rust_ui_move::view(ctx)?.movie() }?;
    // SAFETY: the site is mouse_move's entry, before it reserves its locals.
    let frame = unsafe { raw::site::rust_ui_move::frame(ctx) }?;
    // SAFETY: mouse_move receives the two positions by value in that frame.
    let (x, y) = unsafe { (read(frame.x()), read(frame.y())) };
    // SAFETY: the table is live, arguments are scalars.
    unsafe { (api.pointer)(movie.address(), x, y) };
    Some(())
}

pub enum Menu { Login, Lobby }

pub fn select(ctx: &Context<'_>, menu: Menu) -> Option<()> {
    let api = active(ctx.thread())?;
    // SAFETY: both sites hold the exact same arguments, just before
    // pushing root.setCursor. ECX is the movie for Invoke in both cases.
    let (movie, frame) = unsafe {
        match menu {
            Menu::Login => (raw::site::rust_ui_login_cursor::movie(ctx)?, raw::site::rust_ui_login_cursor::frame(ctx)?),
            Menu::Lobby => (raw::site::rust_ui_lobby_cursor::movie(ctx)?, raw::site::rust_ui_lobby_cursor::frame(ctx)?),
        }
    };
    // SAFETY: the one GFx value lives in the caller's stack until Invoke
    // returns. Both sites construct a uint directly from the cursor number.
    let argument = unsafe { frame.argument() }?;
    // SAFETY: populated uint, not a managed object.
    let number = unsafe { read(argument.value()) };
    // SAFETY: the table is live, arguments are scalars.
    unsafe { (api.cursor)(movie.address(), number) };
    Some(())
}

pub struct Drawn;

pub fn present(ctx: &Context<'_>) -> Option<Drawn> {
    let Runtime::Active(api, mode) = RUNTIME.with(ctx.thread(), |state| *state) else { return None };
    // SAFETY: the sorted array holds the view until the renderer finishes.
    let view = unsafe { raw::site::rust_ui_present::view(ctx) }?;
    // SAFETY: the published view's display slot is immutable. A Rust
    // instance has no GFx display, even during a lost device or resize.
    let independent = matches!(mode, Mode::Independent(_)) && unsafe { read(view.display()) } == 0;
    let mode = match mode {
        Mode::Compare => RenderMode::Compare,
        Mode::Independent(_) | Mode::Replace => RenderMode::Replace,
    };
    // SAFETY: the movie and freshly updated viewport are in this live view.
    let (movie, width, height) = unsafe { (view.movie()?, read(view.width()), read(view.height())) };
    // SAFETY: render_flash_ui has bound its output and holds the device and
    // exclusive immediate context until it finishes rendering this list.
    let Some(context) = (unsafe { raw::image::device_global().device().and_then(|device| device.context()) }) else {
        return independent.then_some(Drawn);
    };
    // SAFETY: the context is borrowed on the render thread only during this
    // call. No reference to the output is retained across a resize.
    let drawn = unsafe { (api.present)(movie.address(), width, height, context.address() as *mut _, mode) };
    match (mode, drawn) {
        (RenderMode::Compare, 2) => {
            COMPARISON.with(ctx.thread(), |pending| *pending = Some(api));
            None
        }
        (RenderMode::Replace, 1) => Some(Drawn),
        (RenderMode::Replace, ui_abi::MOVIE_STOPPED) if independent => {
            exclusive::lost_movie(ctx);
            Some(Drawn)
        }
        _ => independent.then_some(Drawn),
    }
}

pub fn after(ctx: &Context<'_>) -> Option<()> {
    let api = COMPARISON.with(ctx.thread(), Option::take)?;
    // SAFETY: this is the same render thread just after the movie. The
    // renderer still holds the device and exclusive immediate context.
    let context = unsafe { raw::image::device_global().device()?.context() }?;
    // SAFETY: the DLL borrows it only for the comparison and drops the
    // reference data before returning to the loop.
    unsafe { (api.compare)(context.address() as *mut _) };
    Some(())
}

/// # Safety
/// The native string remains readable up to its NUL through the
/// synchronous delivery of the returned text.
unsafe fn text(bytes: *const u8) -> Option<Text> {
    // SAFETY: the C string is pinned by the caller.
    Text::from_bytes(unsafe { ui::c_string(bytes, 16 * 1024 * 1024) }?.to_bytes())
}

/// # Safety
/// The native value is initialized. Its string, if any, is pinned by
/// the GFx value's owner through the synchronous delivery.
unsafe fn argument(screen: &Screen<'_>, value: raw::GfxValue) -> Option<Argument> {
    // SAFETY: every GFx value has a kind. Inspect it before the union.
    let kind = unsafe { read(value.kind()) };
    if kind & !0x7f != 0 {
        screen.unsupported(Reason::ValueType(kind));
        return None;
    }
    // SAFETY: a numeric or object value has initialized its low word.
    let low = || unsafe { read(value.value()) };
    Some(match kind & 0x3f {
        0 => Argument::Undefined,
        1 => Argument::Null,
        // SAFETY: a bool has initialized only the first byte.
        2 => Argument::Bool(unsafe { read(value.boolean()) } != 0),
        3 => Argument::Int(low() as i32),
        ui::GFX_UINT => Argument::Uint(low()),
        ui::GFX_NUMBER => {
            // SAFETY: the kind selects both halves of a double.
            let high = unsafe { read(value.value_high()) };
            Argument::Number((u64::from(low()) | (u64::from(high) << 32)).to_le_bytes())
        }
        ui::GFX_STRING => {
            let bytes = if kind & ui::GFX_MANAGED != 0 {
                // SAFETY: a managed string holds a reference to its node.
                unsafe { value.managed()?.text() }
            } else {
                // SAFETY: an unmanaged string holds the C string directly.
                unsafe { value.text() }
            };
            // SAFETY: either string lives through this delivery.
            let Some(string) = (unsafe { text(bytes) }) else {
                screen.unsupported(Reason::Text);
                return None;
            };
            Argument::String(string)
        }
        8 => Argument::Object(low()),
        9 => Argument::Array(low()),
        _ => {
            screen.unsupported(Reason::ValueType(kind));
            return None;
        }
    })
}

pub fn viewport(ctx: &Context<'_>) -> Option<()> {
    use raw::site::rust_ui_viewport as site;
    // SAFETY: SetViewport starts with the movie in ECX and its
    // reference to a complete viewport in the first argument.
    let (movie, size) = unsafe { (site::movie(ctx)?, site::frame(ctx)?.dimensions()?) };
    let active = screen(ctx, movie)?;
    // SAFETY: the two first words of the borrowed viewport.
    let (width, height) = unsafe { (read(size.width()), read(size.height())) };
    // SAFETY: no borrowed buffers.
    unsafe { active.deliver(Event::Resize { width, height }) };
    Some(())
}

pub fn restart(ctx: &Context<'_>) -> Option<()> {
    // SAFETY: ECX at the entry to MovieImpl::Restart is the live movie.
    let active = screen(ctx, unsafe { raw::site::rust_ui_restart::movie(ctx) }?)?;
    // SAFETY: the DLL takes only the registered view's cookie.
    unsafe { (active.api.restart)(active.id.0) };
    Some(())
}

pub fn advance(ctx: &Context<'_>) -> Option<()> {
    use raw::site::rust_ui_advance as site;
    // SAFETY: Advance entry, the first argument is the frame delta.
    let (movie, frame) = unsafe { (site::movie(ctx)?, site::frame(ctx)?) };
    let active = screen(ctx, movie)?;
    // SAFETY: this is the entry, before Advance adjusts ESP.
    let caller = unsafe { read(frame.caller()) };
    if caller == raw::image::LOGIN_ADVANCE_RETURN {
        // SAFETY: login_menu::tick pins this movie and the game handler
        // through Advance, where the original runs these same callbacks.
        unsafe { active.login_tick(movie) }?;
    }
    // SAFETY: a float passed by value.
    let seconds = unsafe { read(frame.seconds()) };
    // SAFETY: no borrowed buffers.
    unsafe { active.deliver(Event::Advance { seconds }) };
    Some(())
}

pub struct Handled;

pub fn input(ctx: &mut Context<'_>) -> Option<Handled> {
    use raw::site::rust_ui_input as site;
    // SAFETY: HandleEvent entry, its argument is a borrowed event. The
    // first word is initialized even for focus and orientation events.
    let (movie, event) = unsafe { (site::movie(ctx)?, site::frame(ctx)?.event()?) };
    let active = screen(ctx, movie)?;
    // SAFETY: read the tag before selecting any fields of the union.
    let kind = unsafe { read(event.kind()) };
    let message = match kind {
        1..=3 => {
            // SAFETY: Move, Down and Up all carry these float positions.
            let (x, y) = unsafe { (read(event.x()), read(event.y())) };
            if kind == 1 {
                Event::Move { x, y }
            } else {
                // SAFETY: only Down and Up carry the button number.
                let number = unsafe { read(event.button()) };
                Event::Button { x, y, number, down: kind == 2 }
            }
        }
        4 => {
            // SAFETY: the wheel event carries a float delta.
            let delta = unsafe { read(event.wheel()) };
            if delta == 0.0 { return None; }
            Event::Wheel { delta }
        }
        5 | 6 => {
            // SAFETY: KeyDown and KeyUp carry translated code and modifiers.
            let (code, modifiers) = unsafe { (read(event.key()), read(event.modifiers())) };
            Event::Key { code, modifiers, down: kind == 5 }
        }
        0x1a => {
            // SAFETY: the game zero-extends its 16-bit character at 0x2AF703.
            let unit = unsafe { read(event.key()) } as u16;
            Event::Character { unit }
        }
        _ => return None,
    };
    // SAFETY: no borrowed buffers.
    if unsafe { active.deliver(message) } {
        ctx.set_reg(Reg::Eax, 1);
        Some(Handled)
    } else {
        None
    }
}

pub fn invoke(ctx: &Context<'_>) -> Option<()> {
    use raw::site::rust_ui_invoke as site;
    use ui_abi::{ElementAction, ElementTarget};
    // SAFETY: Invoke has saved its movie in ESI. The arguments above
    // the two pushes and 10h bytes of locals are pinned through return.
    let (movie, frame) = unsafe { (site::movie(ctx)?, site::frame(ctx)?) };
    let active = screen(ctx, movie)?;
    // SAFETY: Invoke has saved its caller above the two pushes and
    // locals. Only the four checked callers have the extra fields below.
    let caller = unsafe { read(frame.caller()) };
    let element = match caller {
        // The result of either lookup is used only by the paired
        // Invoke below. Repeat lookup and use together on the AVM.
        raw::image::HIGHLIGHT_LOOKUP_RETURN | raw::image::ENABLE_LOOKUP_RETURN => return Some(()),
        raw::image::HIGHLIGHT_ELEMENT_RETURN | raw::image::ENABLE_ELEMENT_RETURN => {
            // SAFETY: both path wrappers still own their first argument
            // and the subsequent by-value flag until Invoke returns.
            let (path, flag) = unsafe { (text(frame.element_path()), read(frame.element_enabled())) };
            let action = if caller == raw::image::ENABLE_ELEMENT_RETURN { ElementAction::Enable }
                         else { ElementAction::Highlight };
            Some((action, path.map(|path| ElementTarget::Path { path, enabled: flag != 0 })))
        }
        raw::image::HIGHLIGHT_INDEX_RETURN | raw::image::ENABLE_INDEX_RETURN => {
            // SAFETY: these two indexed wrappers have a longer frame.
            // Their first argument is the lookup name, the second a uint.
            let (method, index) = unsafe { (text(frame.element_method()), read(frame.element_index())) };
            let action = if caller == raw::image::ENABLE_INDEX_RETURN { ElementAction::Enable }
                         else { ElementAction::Highlight };
            Some((action, method.map(|method| ElementTarget::Indexed { method, index })))
        }
        _ => None,
    };
    if let Some((action, target)) = element {
        let Some(target) = target else {
            active.unsupported(Reason::Path);
            return None;
        };
        // SAFETY: the live caller frame pins the path until return.
        unsafe { active.deliver(Event::ElementAction { action, target }) };
        return Some(());
    }
    // Independent roots answer queries in the same call. Mirroring
    // them as well would run has_active_window's Esc handler twice.
    if RUNTIME.with(ctx.thread(), |runtime| matches!(*runtime, Runtime::Active(_, Mode::Independent(_)))) {
        // SAFETY: the optional output is the initialized second
        // argument of Movie::Invoke. Never inspect its contents here.
        if unsafe { frame.result() }.is_some() {
            return Some(());
        }
    }
    // SAFETY: the caller holds the method's C string for Invoke.
    let method = unsafe { text(frame.method()) };
    // SAFETY: count and pointer are a pair. With zero values the
    // pointer is not needed, including for a no-argument invocation.
    let count = unsafe { read(frame.count()) };
    let mut args = [Argument::Undefined; ui_abi::MAX_ARGUMENTS];
    let Some(method) = method else {
        active.unsupported(Reason::Invocation);
        return None;
    };
    let Some(out) = args.get_mut(..count as usize) else {
        active.unsupported(Reason::Arity(count));
        return None;
    };
    if count > 0 {
        // SAFETY: a nonzero count pins the GFx argument array.
        let Some(values) = (unsafe { frame.arguments() }) else {
            active.unsupported(Reason::MissingValues);
            return None;
        };
        for (i, dst) in out.iter_mut().enumerate() {
            // SAFETY: i is below count. Invoke owns any managed values
            // and its caller owns the unmanaged data through return.
            *dst = unsafe { argument(&active, values.at(i)) }?;
        }
    }
    // SAFETY: the entire slice and all borrowed text are live until
    // this call returns. No lock is held across delivery.
    unsafe { active.deliver(Event::Invoke { method, arguments: out.as_ptr(), count }) };
    Some(())
}

pub fn set(ctx: &Context<'_>) -> Option<()> {
    use raw::site::rust_ui_set as site;
    // SAFETY: SetVariable starts with ECX the movie and its three arguments.
    let (movie, frame) = unsafe { (site::movie(ctx)?, site::frame(ctx)?) };
    let active = screen(ctx, movie)?;
    // SAFETY: both the path string and the native value are live here.
    let (path, value) = unsafe { (text(frame.name()), argument(&active, frame.argument()?)?) };
    let Some(path) = path else {
        active.unsupported(Reason::Path);
        return None;
    };
    // SAFETY: the string borrows above remain live through delivery.
    unsafe { active.deliver(Event::Set { path, value }) };
    Some(())
}

pub fn created(ctx: &Context<'_>) -> Option<()> {
    use raw::site::rust_ui_created as site;
    // SAFETY: this conversion branch has reserved its locals and
    // saved the four registers. The caller address is above them.
    let caller = unsafe { read(site::frame(ctx)?.caller()) };
    let make: fn(u32) -> Event = match caller {
        raw::image::CREATE_OBJECT_RETURN => |object| Event::NewObject { object },
        raw::image::CREATE_ARRAY_RETURN => |array| Event::NewArray { array },
        _ => return None,
    };
    // SAFETY: EBX is the active movie root and ESI the conversion
    // destination. Its target has been written at 0x7C712B. Its interface
    // is not initialized yet and must not be read here.
    let (movie, value) = unsafe { (site::root(ctx)?.movie()?, site::value(ctx)?) };
    let active = screen(ctx, movie)?;
    // SAFETY: the initialized target word is only used as an identity.
    let id = unsafe { read(value.value()) };
    // SAFETY: no borrowed buffers.
    unsafe { active.deliver(make(id)) };
    Some(())
}

pub fn member(ctx: &Context<'_>) -> Option<()> {
    use raw::site::rust_ui_member as site;
    // SAFETY: this is the AS3 interface's SetMember. The interface
    // holds its movie and the caller pins its target and arguments.
    let (movie, frame) = unsafe { (site::interface(ctx)?.movie()?, site::frame(ctx)?) };
    let active = screen(ctx, movie)?;
    // SAFETY: this is SetMember's entry. At exactly these three call
    // sites the game installs a native function, never a data object.
    // Do not inspect or forward its value or its handler pointer.
    let caller = unsafe { read(frame.caller()) };
    let binding = match caller {
        raw::image::BIND_SETTING_RETURN => {
            // SAFETY: the target is the already created settings row.
            Some(Binding::Setting { object: unsafe { read(frame.target()) } })
        }
        raw::image::BIND_CHAT_RETURN => Some(Binding::Chat),
        raw::image::BIND_RELOCATE_RETURN => Some(Binding::Relocate),
        _ => None,
    };
    if let Some(binding) = binding {
        // SAFETY: only the binding kind and optional scalar identity.
        unsafe { active.deliver(Event::Bind(binding)) };
        return Some(());
    }
    // SAFETY: these are SetMember's four arguments, never SetElement's.
    let (object, name, value, display) = unsafe {
        (read(frame.target()), text(frame.name()), argument(&active, frame.value()?)?, read(frame.display()))
    };
    if display != 0 {
        active.unsupported(Reason::DisplayMember);
        return None;
    }
    let Some(name) = name else {
        active.unsupported(Reason::Property);
        return None;
    };
    let source = core::num::NonZeroU32::new(caller)
        .filter(|at| (raw::image::UI_CODE_BEGIN..raw::image::UI_CODE_END).contains(&at.get()));
    // SAFETY: the key and any text in the value are valid until return.
    unsafe { active.deliver(Event::Member { object, name, value, source }) };
    Some(())
}

pub fn element(ctx: &Context<'_>) -> Option<()> {
    use raw::site::rust_ui_element as site;
    // SAFETY: this is the AS3 interface's SetElement. The interface
    // holds its movie and the caller pins its target and arguments.
    let (movie, frame) = unsafe { (site::interface(ctx)?.movie()?, site::frame(ctx)?) };
    let active = screen(ctx, movie)?;
    // SAFETY: SetElement receives a target, an index and a live value.
    let (array, index, value) = unsafe { (read(frame.target()), read(frame.index()), argument(&active, frame.value()?)?) };
    // SAFETY: any text in the value is valid until return.
    unsafe { active.deliver(Event::Element { array, index, value }) };
    Some(())
}

pub fn append(ctx: &Context<'_>) -> Option<()> {
    use raw::site::rust_ui_append as site;
    // SAFETY: AS3 interface's PushBack. The interface holds its movie.
    let (movie, frame) = unsafe { (site::interface(ctx)?.movie()?, site::frame(ctx)?) };
    let active = screen(ctx, movie)?;
    // SAFETY: PushBack has just two arguments, a target and a live value.
    let (array, value) = unsafe { (read(frame.target()), argument(&active, frame.appended()?)?) };
    // SAFETY: any text in the value is valid until return.
    unsafe { active.deliver(Event::Append { array, value }) };
    Some(())
}

struct State(raw::GfxExternalState);

impl Drop for State {
    fn drop(&mut self) {
        // SAFETY: State owns exactly one reference from GetStateAddRef.
        unsafe { raw::engine_movie_state_release(Some(self.0)) };
    }
}

trait Recipient {
    const VTABLE: u32;
}

enum Login {}
impl Recipient for Login {
    const VTABLE: u32 = raw::image::LOGIN_HANDLER_VTABLE;
}

enum Playback {}
impl Recipient for Playback {
    const VTABLE: u32 = raw::image::WORLD_UI_HANDLER_VTABLE;
}

/// A live game tick and its own registered ExternalInterface. The
/// callback set is specific to the handler whose vtable we checked.
struct Interface<'tick, T> {
    state: State,
    movie: &'tick raw::GfxMovie,
    recipient: core::marker::PhantomData<T>,
}

impl<'tick, T: Recipient> Interface<'tick, T> {
    /// # Safety
    /// Only call at the corresponding game-thread tick. The game pins
    /// the movie and its registered handler for 'tick.
    unsafe fn acquire(movie: &'tick raw::GfxMovie) -> Option<Self> {
        // SAFETY: the live movie has a StateBag subobject at +8.
        let bag = unsafe { movie.states() };
        // SAFETY: type 6 selects the movie's ExternalInterface.
        // GetStateAddRef transfers a reference to us.
        let state = State(unsafe { raw::engine_movie_get_state(Some(bag), 6) }?);
        // SAFETY: every returned state has a vtable. Check its actual
        // class before looking at anything beyond the State base class.
        if unsafe { read(state.0.vtable()) } != raw::image::FLASH_EXTERNAL_VTABLE {
            return None;
        }
        // SAFETY: the checked game external interface owns this handler.
        let handler = unsafe { state.0.handler() }?;
        // SAFETY: the live handler's vtable selects its callback set.
        if unsafe { read(handler.vtable()) } != T::VTABLE {
            return None;
        }
        Some(Self { state, movie, recipient: core::marker::PhantomData })
    }

    /// # Safety
    /// A static method of T with exactly the supplied typed arguments.
    /// Keep any borrowed text alive until the synchronous return.
    unsafe fn call(&self, name: &CStr, values: &mut [raw::GfxValueStorage]) {
        let count = values.len() as u32;
        let args = raw::GfxValueStorage::first(values);
        // SAFETY: state holds the checked interface. The caller selected
        // the method for T and pins all arguments through this call.
        unsafe {
            raw::engine_movie_external_call(Some(self.state.0), Some(*self.movie), name.as_ptr().cast(), args, count);
        }
    }

    fn number(room: &mut raw::GfxValueStorage, number: u32) {
        let value = room.handle();
        // SAFETY: a fresh zeroed unmanaged uint in our local storage.
        unsafe {
            *value.kind() = ui::GFX_UINT;
            *value.value() = number;
        }
    }
}

impl Interface<'_, Login> {
    fn set_save(&self, save: bool) -> bool {
        // The native login handler fetches this value from the movie
        // itself at 0x28CF7C. Synchronize before handing it the two fields.
        let mut room = raw::GfxValueStorage::zeroed();
        let value = room.handle();
        // SAFETY: the local value is a zeroed, unmanaged GFx boolean.
        unsafe {
            *value.kind() = 2;
            *value.boolean() = u8::from(save);
        }
        // SAFETY: the path is static. The value lives through the call.
        // Set_Normal (0) requires an existing field.
        unsafe { raw::engine_movie_set_variable(Some(*self.movie), c"root.save_checkbox.selected".as_ptr().cast(), Some(value), 0) != 0 }
    }

    fn send(&self, action: LoginAction) {
        let mut values = [const { raw::GfxValueStorage::zeroed() }; 2];
        let (name, count): (&CStr, usize) = match &action {
            LoginAction::Submit(form) | LoginAction::Accept(form) => {
                if !self.set_save(form.save) {
                    return;
                }
                // SAFETY: action owns both NUL-terminated fields through
                // the callback, whose handler copies them synchronously.
                unsafe { ui::string_value(&mut values[0], form.login.text()) };
                // SAFETY: same ownership for the second field.
                unsafe { ui::string_value(&mut values[1], form.password.text()) };
                let name = match action {
                    LoginAction::Submit(_) => c"sign_in_button_clicked",
                    _ => c"eula_agree_button_clicked",
                };
                (name, 2)
            }
            LoginAction::Decline => (c"eula_not_agree_button_clicked", 0),
            LoginAction::Quit => (c"exit_button_clicked", 0),
            LoginAction::Cursor(frame) => {
                Self::number(&mut values[0], *frame as u32);
                (c"set_mouse_cursor", 1)
            }
            LoginAction::Sound(sound) => {
                Self::number(&mut values[0], *sound as u32);
                (c"sound_play", 1)
            }
        };
        // SAFETY: the login action determines name, count and types.
        // The form's storage is live through the synchronous callback.
        unsafe { self.call(name, &mut values[..count]) };
    }
}

impl Screen<'_> {
    /// # Safety
    /// Only call from login_menu::tick for the current login movie.
    unsafe fn login_tick(&self, movie: raw::GfxMovie) -> Option<()> {
        // Bound time spent in one tick. Never cross a change of screen
        // with a cached game interface. A preview returns no actions.
        for _ in 0..16 {
            let mut action = MaybeUninit::uninit();
            // SAFETY: the allocation fits one whole action, is writable
            // and stays alive until after the DLL returns.
            if unsafe { (self.api.next_login)(self.id.0, action.as_mut_ptr()) } != 1 {
                break;
            }
            // SAFETY: the v1 DLL writes a complete typed action on 1.
            let action = unsafe { action.assume_init() };
            // SAFETY: this is the login movie lifetime guaranteed above.
            let Some(login) = (unsafe { Interface::<Login>::acquire(&movie) }) else {
                self.unsupported(Reason::Handler);
                return None;
            };
            let local = matches!(action, LoginAction::Sound(_) | LoginAction::Cursor(_));
            login.send(action);
            if !local {
                break;
            }
        }
        Some(())
    }
}

/// The replay movie held at game_world.after_move, even during pause.
/// Only commit a keyboard command to one VM. If Rust owns the movie,
/// the next frame can deliver its reply here, including when a hidden
/// movie gets no Advance on the 25 Hz UI clock.
pub struct Replay<'t> {
    movie: ui::Movie<'t>,
    stream: Option<Screen<'t>>,
}

impl<'t> Replay<'t> {
    /// # Safety
    /// The caller is the game thread after the simulation move. The
    /// replay client's HUD owns raw_movie, held by movie for this frame.
    pub(super) unsafe fn begin(ctx: &'t Context<'_>, raw_movie: raw::GfxMovie, movie: ui::Movie<'t>) -> Self {
        let stream = screen(ctx, raw_movie).and_then(|stream| {
            // SAFETY: this is the replay frame guaranteed by the caller.
            unsafe { stream.replay_tick(raw_movie) }?;
            Some(stream)
        });
        Self { movie, stream }
    }

    pub fn id(&self) -> usize {
        self.movie.id()
    }

    pub fn key(&self, key: &'static CStr) {
        let consumed = self.stream.as_ref().is_some_and(|stream| {
            let Some(name) = Text::from_bytes(key.to_bytes()) else { return false };
            // SAFETY: replay_keys owns a static name for every key.
            unsafe { stream.deliver(Event::ReplayKey(name)) }
        });
        if !consumed {
            self.movie.invoke_text(c"root.srp_key", key);
        }
    }

    pub fn places(&self, places: [bool; super::world::Places::COUNT]) -> bool {
        self.stream.as_ref().is_some_and(|stream| {
            // SAFETY: the whole set of replay places is owned by the event.
            unsafe { stream.deliver(Event::ReplayPlaces(places)) }
        }) || self.movie.invoke_bools(c"root.srp_places", places)
    }
}

impl Screen<'_> {
    /// # Safety
    /// At game_world.after_move on a replay, before notifying the movie
    /// of changes in the match. The UI remains live through this call.
    unsafe fn replay_tick(&self, movie: raw::GfxMovie) -> Option<()> {
        for _ in 0..32 {
            let mut slot = MaybeUninit::uninit();
            // SAFETY: the output is valid for one complete replay action.
            if unsafe { (self.api.next_replay)(self.id.0, slot.as_mut_ptr()) } != 1 {
                break;
            }
            // SAFETY: a 1 return initializes one typed replay action.
            let action = unsafe { slot.assume_init() };
            // SAFETY: live replay HUD as guaranteed by the caller. Check
            // the registered handler before every individual callback.
            let Some(player) = (unsafe { Interface::<Playback>::acquire(&movie) }) else {
                self.unsupported(Reason::Handler);
                return None;
            };
            let seek = matches!(action, ReplayAction::Seek(_));
            player.send(action);
            if seek {
                // A seek can replace the match state. Revisit the live
                // roster after the seek before handling the next request.
                break;
            }
        }
        Some(())
    }
}

impl Interface<'_, Playback> {
    fn send(&self, action: ReplayAction) {
        let mut values = [const { raw::GfxValueStorage::zeroed() }; 2];
        let (name, count): (&CStr, usize) = match action {
            ReplayAction::Toggle(playing) => {
                Self::boolean(&mut values[0], playing);
                (c"button_play_clicked", 1)
            }
            ReplayAction::Seek(position) => {
                Self::number(&mut values[0], position.millis());
                (c"update_position", 1)
            }
            ReplayAction::Rate(rate) => {
                let value = values[0].handle();
                let bits = rate.get().to_bits();
                // SAFETY: local zeroed GFx storage for an unmanaged f64,
                // read as a double by the game at 0x233E4D.
                unsafe {
                    *value.kind() = ui::GFX_NUMBER;
                    *value.value() = bits as u32;
                    *value.value_high() = (bits >> 32) as u32;
                }
                (c"update_play_speed", 1)
            }
            ReplayAction::Smooth(enabled) => {
                Self::boolean(&mut values[0], enabled);
                (c"camera_smooth_changed", 1)
            }
            ReplayAction::FreeView => (c"select_free_view", 0),
            ReplayAction::Follow(place, view) => {
                Self::number(&mut values[0], place.index());
                Self::number(&mut values[1], view as u32);
                (c"select_player", 2)
            }
            ReplayAction::Sound(sound) => {
                Self::number(&mut values[0], sound as u32);
                (c"sound_play", 1)
            }
        };
        // SAFETY: each branch supplies the exact static name and GFx
        // values accepted by game_world_ui::scaleform_callback.
        unsafe { self.call(name, &mut values[..count]) };
    }

    fn boolean(room: &mut raw::GfxValueStorage, flag: bool) {
        let value = room.handle();
        // SAFETY: a zeroed, unmanaged GFx bool lives in local storage.
        unsafe {
            *value.kind() = 2;
            *value.boolean() = u8::from(flag);
        }
    }
}
