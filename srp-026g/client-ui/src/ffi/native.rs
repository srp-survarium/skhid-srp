//! The C++ surface the game uses for independently loaded movies.
//! MovieView owns a borrow from create through delete_resource. The display
//! layer may fail or be retired in the meantime, so the object and its
//! virtual methods have an independent lifetime. Only the original view's
//! destruction can end that lifetime.
use super::{LAYERS, Movie, ViewId, Viewport, trace};
use std::{
    collections::HashMap,
    ffi::{CStr, c_void},
    mem::offset_of,
    panic::catch_unwind,
    sync::{Arc, LazyLock, Mutex, Once},
};
use ui_abi::{Engine, Event, StateRef};

mod state;
mod values;
pub(super) use state::retire;
pub(super) use values::access;

unsafe extern "C" {
    // Read-only tables emitted by build.rs for this exact x86 target.
    static ui_movie_methods: [u32; 0xc4 / 4];
    static ui_bag_methods: [u32; 4];
    static ui_root_methods: [u32; 0xcc / 4];
}

#[repr(C)]
struct Instance {
    methods: &'static [u32; 0xc4 / 4],
    reserved: u32,
    states: &'static [u32; 4],
    root: Box<Root>,
    padding: [u32; 2],
    timer: u32,
    view: u32,
    kind: Movie,
    state: state::Bag,
    warning: Once,
}

#[repr(C)]
struct Root {
    methods: &'static [u32; 0xcc / 4],
    reserved: u32,
    movie: u32,
    values: Arc<values::Interface>,
}

const _: () = {
    assert!(offset_of!(Instance, states) == 8);
    assert!(offset_of!(Instance, root) == 0xc);
    // Movie::Invoke and InvokeV follow root+8 back to the movie and
    // read this optional profiling sink before calling the root.
    assert!(offset_of!(Root, movie) == 8);
    assert!(offset_of!(Instance, timer) == 0x18);
};

static LIVE: LazyLock<Mutex<HashMap<ViewId, Arc<Instance>>>> = LazyLock::new(Default::default);

pub(super) fn owns(id: ViewId) -> bool {
    LIVE.lock().is_ok_and(|items| items.contains_key(&id))
}

pub(super) fn stopped(id: ViewId) -> Option<u32> {
    // At most one notification for the entire life of the movie. A
    // preview, a closed view and a recycled address have no such owner.
    let items = LIVE.lock().ok()?;
    let mut result = None;
    items
        .get(&id)?
        .warning
        .call_once(|| result = Some(ui_abi::MOVIE_STOPPED));
    result
}

pub(super) fn release(id: ViewId) {
    let removed = LIVE.lock().ok().and_then(|mut items| items.remove(&id));
    if let Some(movie) = removed {
        // A final state release can call the game. Drop it on the cook's
        // thread without holding the registry or state bag lock.
        movie.state.clear();
        trace::RELEASED.record();
    }
}

fn lookup(movie: u32) -> Option<Arc<Instance>> {
    LIVE.lock().ok()?.get(&ViewId::new(movie)?).cloned()
}

/// # Safety
/// Both buffers must be pinned for the call. The output slot must be
/// writable and the two state operations live through close. A result must be
/// used only at the game's movie sites until the paired close. The view
/// ID is opaque and returned only to this view's own native handler.
pub(super) unsafe extern "C" fn create(
    view: u32,
    name: *const u8,
    name_len: u32,
    data: *const u8,
    len: u32,
    engine: *const Engine,
    instance: *mut *mut c_void,
) -> u32 {
    catch_unwind(|| {
        if view == 0
            || name.is_null()
            || data.is_null()
            || name_len > 4096
            || instance.is_null()
            || !(14..=crate::movie::MAX_BYTES).contains(&(len as usize))
        {
            return None;
        }
        // SAFETY: create borrows the compatible table until its return.
        let engine = *unsafe { engine.as_ref() }?;
        // SAFETY: name_len bytes in the original cook's resource name.
        let path = unsafe { std::slice::from_raw_parts(name, name_len as usize) };
        // An exclusive start ends here, any other loads the original movie.
        let Some(kind) = Movie::from_path(path) else {
            trace::UNKNOWN.record();
            return None;
        };
        if !super::room(kind) {
            return None;
        }
        let opened = match kind {
            Movie::Cursor => 1,
            Movie::LoginMenu
            | Movie::LobbyMenu
            | Movie::Hud
            | Movie::MainMenu
            | Movie::ReplayPlayer
            | Movie::PlayerIcons => 2,
        };
        // SAFETY: the length belongs to the pinned file of this name.
        let bytes = unsafe { std::slice::from_raw_parts(data, len as usize) };
        // The cyclic pointer is an ABI back-reference only. Rust uses the
        // cookie to look up the layer and never dereferences the cookie.
        let movie = Arc::<Instance>::new_cyclic(|this| Instance {
            // SAFETY: generated read-only table ending in ForceCollectGarbage.
            methods: unsafe { &ui_movie_methods },
            reserved: 0,
            // SAFETY: generated through GetStateAddRef.
            states: unsafe { &ui_bag_methods },
            root: Box::new(Root {
                // SAFETY: generated with Invoke/V at +C4h and +C8h.
                methods: unsafe { &ui_root_methods },
                reserved: 0,
                movie: this.as_ptr() as u32,
                values: values::Interface::new(this.as_ptr() as u32),
            }),
            padding: [0; 2],
            timer: 0,
            view,
            kind,
            // SAFETY: the two generated operations stay valid until close.
            state: unsafe { state::Bag::new(engine) },
            warning: Once::new(),
        });
        let handle = Arc::as_ptr(&movie);
        let id = ViewId::new(handle as u32)?;
        // Validate every shape and timeline selection while the caller can
        // still use the original factory. A later resize bakes fresh tiles.
        let probe = Viewport::new(1280, 720)?;
        let ready = match kind {
            Movie::Cursor => LAYERS.open(id, path, bytes) && LAYERS.draw(id, probe).is_some(),
            _ => LAYERS.create_screen(id, kind, bytes, probe),
        };
        if !ready {
            LAYERS.close(id);
            return None;
        }
        let Ok(mut items) = LIVE.lock() else {
            LAYERS.close(id);
            return None;
        };
        items.insert(id, movie);
        // SAFETY: the caller provided an exclusive output slot. The live
        // registry pins the instance from here through the matching close.
        unsafe { instance.write(handle.cast_mut().cast()) };
        trace::created(kind);
        Some(opened)
    })
    .ok()
    .flatten()
    .unwrap_or(0)
}

// These functions are reached through the generated x86 entries. They
// take cdecl arguments at Rust's stack alignment. The renderer already
// reads the current viewport directly from the view on every present.
#[unsafe(no_mangle)]
unsafe extern "C" fn ui_host_viewport(movie: u32, size: *const u32) {
    if size.is_null() || !lookup(movie).is_some_and(|m| m.kind != Movie::Cursor) {
        return;
    }
    // SAFETY: SetViewport pins a complete viewport through this call.
    let width = unsafe { size.read() };
    // SAFETY: height immediately follows width at 0x2AF425.
    let height = unsafe { size.add(1).read() };
    // SAFETY: the event contains two initialized scalars.
    unsafe { super::event(movie, &Event::Resize { width, height }) };
}

// The game's three constructor settings are already applied at Stage::open
// so the very first frame and all later tile bakes have the same transform.
#[unsafe(no_mangle)]
extern "C" fn ui_host_scale(_: u32, mode: u32) {
    if mode != 0 {
        trace::SETUP.record();
    }
}

#[unsafe(no_mangle)]
extern "C" fn ui_host_align(_: u32, align: u32) {
    if align != 5 {
        trace::SETUP.record();
    }
}

#[unsafe(no_mangle)]
extern "C" fn ui_host_alpha(_: u32, alpha: f32) {
    if alpha != 0. {
        trace::SETUP.record();
    }
}

#[unsafe(no_mangle)]
extern "C" fn ui_host_restart(movie: u32, _: u32) {
    // SAFETY: this is the same scalar identity as at MovieImpl::Restart.
    unsafe { super::restart(movie) };
}

#[unsafe(no_mangle)]
extern "C" fn ui_host_advance(movie: u32, seconds: f32, _: u32, _: u32) -> f32 {
    // The cursor stops its timeline. setCursor selects the next frame.
    if let Some(owner) = lookup(movie).filter(|m| m.kind != Movie::Cursor) {
        owner.drain();
        // SAFETY: a by-value frame delta, copied before returning.
        unsafe { super::event(movie, &Event::Advance { seconds }) };
    }
    0.
}

impl Instance {
    fn dispatch(&self, request: crate::game::Request) {
        request.dispatch(|action| {
            self.state
                .dispatch(self.kind, &self.root, action)
                .unwrap_or_else(|| {
                    trace::INACTIVE.record();
                    crate::Value::Undefined
                })
        });
    }

    fn query(&self, query: crate::Query) -> Option<crate::Answer> {
        if !self.state.can_dispatch() {
            return None;
        }
        LAYERS.query(ViewId::new(self.root.movie)?, query, |request| {
            self.dispatch(request)
        })
    }

    fn drain(&self) {
        if !matches!(self.kind, Movie::Hud | Movie::MainMenu | Movie::LobbyMenu)
            || !self.state.can_dispatch()
        {
            return;
        }
        let Some(id) = ViewId::new(self.root.movie) else {
            return;
        };
        for _ in 0..256 {
            let Some(request) = LAYERS.next_game(id) else {
                break;
            };
            self.dispatch(request);
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn ui_host_collect(_: u32, _: u32) {
    // 0x28D8D8 requests collection. The view reclaims nodes between dispatches.
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ui_host_user_data(instance: *const Instance) -> u32 {
    // SAFETY: the entry's ECX points at an instance live until close.
    unsafe { (*instance).view }
}

/// # Safety
/// The caller pins a game event. Only the members of its actual variant
/// may be read. In particular KeyEvent initializes just one modifier byte.
unsafe fn input(event: *const u32) -> Option<Event> {
    if event.is_null() {
        return None;
    }
    // SAFETY: common discriminant at +0.
    let tag = unsafe { event.read() };
    Some(match tag {
        1..=3 => {
            // SAFETY: all three mouse events carry the X coordinate.
            let x = unsafe { event.add(2).cast::<f32>().read() };
            // SAFETY: Y immediately follows X.
            let y = unsafe { event.add(3).cast::<f32>().read() };
            if tag == 1 {
                Event::Move { x, y }
            } else {
                // SAFETY: only down and up initialize the button index.
                let number = unsafe { event.add(5).read() };
                Event::Button {
                    x,
                    y,
                    number,
                    down: tag == 2,
                }
            }
        }
        4 => {
            // SAFETY: wheel delta at +10h in a wheel event.
            let delta = unsafe { event.add(4).cast::<f32>().read() };
            if delta == 0. {
                return None;
            }
            Event::Wheel { delta }
        }
        5 | 6 => {
            // SAFETY: the translated virtual key of this key event.
            let code = unsafe { event.add(2).read() };
            // SAFETY: one modifier byte, ignoring adjacent padding.
            let modifiers = unsafe { event.add(1).cast::<u8>().read() };
            Event::Key {
                code,
                modifiers,
                down: tag == 5,
            }
        }
        0x1a => {
            // SAFETY: 0x2AF703 zero extends the character to one word.
            let unit = unsafe { event.add(2).read() } as u16;
            Event::Character { unit }
        }
        _ => return None,
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ui_host_handle(movie: u32, event: *const u32) -> u32 {
    catch_unwind(|| {
        let id = ViewId::new(movie)?;
        // SAFETY: the native game holds an initialized event of the
        // indicated type on its stack until this method returns.
        let event = unsafe { input(event) }?;
        if lookup(movie)?.kind == Movie::Cursor {
            let Event::Move { x, y } = event else {
                return None;
            };
            LAYERS.pointer(id, x, y).then_some(())?;
            trace::MOVE.record();
        } else {
            // SAFETY: input events carry only owned scalars.
            return Some(u32::from(unsafe { super::event(movie, &event) } == 1));
        }
        Some(1)
    })
    .ok()
    .flatten()
    .unwrap_or(0)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ui_host_invoke(
    root: *const Root,
    method: *const u8,
    result: *mut u32,
    args: *const u32,
    count: u32,
) -> u32 {
    catch_unwind(|| {
        if method.is_null() {
            return None;
        }
        // SAFETY: ECX at the entry is the live instance's root.
        let movie = unsafe { (*root).movie };
        let owner = lookup(movie)?;
        // SAFETY: Movie::Invoke passes a live NUL-terminated method name.
        let method = unsafe { CStr::from_ptr(method.cast()) };
        if !result.is_null() {
            if count != 0 {
                return None;
            }
            let query = match method.to_bytes() {
                // Patch 62 reads this boolean for F9 in the lobby and HUD.
                b"root.interface_hidden" => crate::Query::Hidden,
                b"root.get_mouse_over" => crate::Query::MouseOver,
                b"root.has_active_window" => crate::Query::ActiveWindow,
                b"root.is_typing" => crate::Query::Typing,
                b"root.active_tab_id" => crate::Query::ActiveTab,
                _ => return None,
            };
            let slot = match (query, owner.query(query)?) {
                (crate::Query::ActiveTab, crate::Answer::Tab(id)) => values::Slot::uint(id.get()),
                (crate::Query::ActiveTab, _) => return None,
                (_, crate::Answer::Boolean(value)) => {
                    owner.root.values.value(crate::Value::Bool(value))?
                }
                _ => return None,
            };
            // SAFETY: the caller initialized its writable result.
            unsafe { slot.write(&owner.root.values, result) }?;
            trace::QUERY.record();
            return Some(1);
        }
        if owner.kind != Movie::Cursor {
            // Movie::Invoke already delivered this call from the arena,
            // including the owning native object's arguments.
            if owner.kind == Movie::MainMenu {
                owner.query(crate::Query::Finish);
            }
            return Some(1);
        }
        if count != 1 || args.is_null() {
            return None;
        }
        if method != c"root.setCursor" {
            return None;
        }
        // SAFETY: one live value. Read its type before its payload.
        if unsafe { args.add(1).read() } != 4 {
            return None;
        }
        // SAFETY: the caller initialized a uint at value+8.
        let frame = unsafe { args.add(2).read() };
        let id = ViewId::new(movie)?;
        LAYERS.select(id, frame).then_some(())?;
        trace::SELECT.record();
        Some(1)
    })
    .ok()
    .flatten()
    .unwrap_or(0)
}

#[unsafe(no_mangle)]
extern "C" fn ui_host_invoke_v(_: u32, _: u32, _: u32, _: u32, _: u32) -> u32 {
    // movie_view tries the optional set_viewport. The cursor has none.
    0
}
