//! Optional Windows DLL. A scoped call owns each foreign borrow. No native
//! pointer (including the D3D11 immediate context) is stored in Layers.
use crate::{Delivery, Layers, Movie, ViewId, Viewport, d3d11, port, trace};
use std::{ffi::c_void, panic::catch_unwind, sync::LazyLock};
use ui_abi::{Api, RenderMode, VERSION};

static LAYERS: LazyLock<Layers> = LazyLock::new(Layers::default);
static REFERENCE: std::sync::Mutex<Option<d3d11::Reference>> = std::sync::Mutex::new(None);
static API: Api = Api {
    version: VERSION,
    size: size_of::<Api>() as u32,
    event_size: size_of::<ui_abi::Event>() as u32,
    engine_size: size_of::<ui_abi::Engine>() as u32,
    access: native::access,
    retire: native::retire,
    open,
    close,
    pointer,
    cursor,
    present,
    event,
    compare,
    next_login,
    next_replay,
    create: native::create,
    restart,
};

mod native;

/// # Safety
/// Keep the library loaded during all uses of the returned table.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn skhid_ui_v1() -> *const Api {
    catch_unwind(|| {
        trace::LOADED.record();
        // This is the last point where the arena can keep the entire
        // original engine if the experimental installation is incomplete.
        if std::env::var("SKHID_RUST_UI").as_deref() == Ok("exclusive")
            && !crate::screen::lobby::path().is_ok_and(|exe| exe.is_file())
        {
            return std::ptr::null();
        }
        &API as *const _
    })
    .unwrap_or(std::ptr::null())
}

const _: ui_abi::Entry = skhid_ui_v1;

/// Count free virtual space, including fragmentation, on the 32-bit
/// game. Never dereference a region's address or log memory contents.
pub(crate) fn space() -> (usize, usize) {
    use windows::Win32::System::Memory::{MEM_FREE, MEMORY_BASIC_INFORMATION, VirtualQuery};
    let mut at = 0usize;
    let mut free = 0usize;
    let mut largest = 0;
    loop {
        let mut info = MEMORY_BASIC_INFORMATION::default();
        let len = size_of::<MEMORY_BASIC_INFORMATION>();
        // SAFETY: VirtualQuery takes a numeric address, including zero,
        // and a writable, aligned descriptor of the given size.
        if unsafe { VirtualQuery(Some(at as *const _), &mut info, len) } != len {
            break;
        }
        if info.State == MEM_FREE {
            free = free.saturating_add(info.RegionSize);
            largest = largest.max(info.RegionSize);
        }
        let Some(next) = (info.BaseAddress as usize).checked_add(info.RegionSize) else {
            break;
        };
        if next <= at {
            break;
        }
        at = next;
    }
    (free, largest)
}

// The game holds a temporary copy of the lobby SWF for the pipe
// and the latest complete output. The VM, art and render caches
// live entirely in the helper. Refusal permits the stock factory.
fn room(kind: Movie) -> bool {
    if kind != Movie::LobbyMenu && !trace::enabled() {
        return true;
    }
    let (free, largest) = space();
    trace::opened(kind, free, largest);
    kind != Movie::LobbyMenu
        || (free >= 256 << 20
            && largest >= 128 << 20
            && crate::screen::lobby::path().is_ok_and(|exe| exe.is_file()))
}

// SAFETY contract of Api::open: name and data are the cook's pinned,
// readable regions for this call and do not alias any mutable input.
unsafe extern "C" fn open(
    movie: u32,
    name: *const u8,
    name_len: u32,
    data: *const u8,
    len: u32,
) -> u32 {
    catch_unwind(|| {
        let id = ViewId::new(movie)?;
        trace::timing::original(id, None);
        if name.is_null()
            || data.is_null()
            || name_len > 4096
            || len as usize > crate::movie::MAX_BYTES
        {
            LAYERS.close(id);
            return None;
        }
        // SAFETY: name_len readable bytes under the cook's borrow.
        let path = unsafe { std::slice::from_raw_parts(name, name_len as usize) };
        // SAFETY: len readable bytes, still pinned until the hook returns.
        let bytes = unsafe { std::slice::from_raw_parts(data, len as usize) };
        LAYERS.close(id);
        let requested = Movie::from_path(path);
        let mode = std::env::var("SKHID_RUST_UI");
        if mode.as_deref() == Ok("cursor") {
            trace::timing::original(id, requested);
        }
        if requested.is_some_and(|kind| !room(kind)) {
            return None;
        }
        match requested {
            Some(Movie::Cursor) if LAYERS.open(id, path, bytes) => {
                trace::OPEN.record();
                Some(1)
            }
            Some(Movie::LoginMenu)
                if mode.as_deref() == Ok("interactive") && LAYERS.open_login(id, bytes) =>
            {
                trace::SCREEN.record();
                Some(2)
            }
            Some(Movie::ReplayPlayer)
                if mode.as_deref() == Ok("interactive") && LAYERS.open_replay(id, bytes) =>
            {
                trace::SCREEN.record();
                Some(2)
            }
            Some(kind)
                if (matches!(mode.as_deref(), Ok("all" | "compare"))
                    || (mode.as_deref() == Ok("login") && kind == Movie::LoginMenu))
                    && LAYERS.open_screen(id, kind, bytes) =>
            {
                trace::SCREEN.record();
                Some(2)
            }
            None => {
                trace::UNKNOWN.record();
                None
            }
            _ => None,
        }
    })
    .ok()
    .flatten()
    .unwrap_or(0)
}

unsafe extern "C" fn event(movie: u32, event: *const ui_abi::Event) -> u32 {
    let Some(id) = ViewId::new(movie) else {
        return 2;
    };
    let accepted = catch_unwind(|| {
        // SAFETY: the arena owns this aligned, initialized event until return.
        let event = unsafe { event.as_ref() }?;
        if let ui_abi::Event::Unsupported(reason) = event {
            trace::unsupported(*reason);
        }
        // SAFETY: the arena's hook frame also pins its nested data.
        let update = unsafe { port::copy(event) }?;
        let delivery = LAYERS.update(id, update);
        if delivery.is_none()
            && let ui_abi::Event::Member { source, .. } = event
        {
            trace::rejected_member(*source);
        }
        delivery
    });
    if let Ok(Some(delivery)) = accepted {
        trace::COMMAND.record();
        if delivery == Delivery::Consumed {
            trace::INPUT.record();
            return 1;
        }
    } else {
        // The game holds this movie live until the call returns. Stop
        // reading argument buffers once its stream has been retired.
        if LAYERS.close(id) {
            trace::REJECTED.record();
        }
        return 2;
    }
    0
}

unsafe extern "C" fn next_login(movie: u32, action: *mut ui_abi::LoginAction) -> u32 {
    catch_unwind(|| {
        if action.is_null() {
            return None;
        }
        let next = LAYERS.next_login(ViewId::new(movie)?)?;
        // SAFETY: the calling hook reserves one aligned writable action
        // and never reads the storage unless this function returns 1.
        unsafe { action.write(next) };
        trace::SENT.record();
        Some(1)
    })
    .ok()
    .flatten()
    .unwrap_or(0)
}

unsafe extern "C" fn next_replay(movie: u32, action: *mut ui_abi::ReplayAction) -> u32 {
    catch_unwind(|| {
        if action.is_null() {
            return None;
        }
        let next = LAYERS.next_replay(ViewId::new(movie)?)?;
        // SAFETY: the caller holds one writable action slot and reads
        // the initialized result only on success.
        unsafe { action.write(next) };
        trace::replay(next);
        Some(1)
    })
    .ok()
    .flatten()
    .unwrap_or(0)
}

unsafe extern "C" fn restart(movie: u32) {
    let _ = catch_unwind(|| {
        if let Some(id) = ViewId::new(movie) {
            LAYERS.restart(id);
        }
    });
}

unsafe extern "C" fn close(movie: u32) {
    let _ = catch_unwind(|| {
        if let Some(id) = ViewId::new(movie) {
            trace::timing::original(id, None);
            if LAYERS.close(id) {
                trace::CLOSE.record();
            }
            native::release(id);
        }
    });
}

unsafe extern "C" fn pointer(movie: u32, x: f32, y: f32) {
    let _ = catch_unwind(|| {
        if ViewId::new(movie).is_some_and(|id| !native::owns(id) && LAYERS.pointer(id, x, y)) {
            trace::MOVE.record();
        }
    });
}

unsafe extern "C" fn cursor(movie: u32, frame: u32) {
    let _ = catch_unwind(|| {
        if ViewId::new(movie).is_some_and(|id| !native::owns(id) && LAYERS.select(id, frame)) {
            trace::SELECT.record();
        }
    });
}

unsafe extern "C" fn present(
    movie: u32,
    width: u32,
    height: u32,
    context: *mut c_void,
    mode: RenderMode,
) -> u32 {
    catch_unwind(|| {
        let viewport = Viewport::new(width, height)?;
        let id = ViewId::new(movie)?;
        let layer = match LAYERS.try_draw(id, viewport) {
            Ok(frame) => frame?,
            Err(_) => {
                trace::timing::original_draw(id);
                return native::stopped(id);
            }
        };
        // SAFETY: Api::present borrows the immediate context of this
        // viewport from the render thread until this call returns.
        let drawn = unsafe { d3d11::present(context, viewport, &layer, mode) };
        match drawn {
            Some(d3d11::Presentation::Displayed) => {
                if layer.displayed().is_err() {
                    LAYERS.close(id);
                }
                trace::presented(layer.kind);
                Some(1)
            }
            Some(d3d11::Presentation::Reference(reference)) => {
                *REFERENCE.lock().ok()? = Some(reference);
                Some(2)
            }
            Some(d3d11::Presentation::Original) => None,
            None => {
                // A failed target cannot own input for an invisible movie.
                if layer.kind != Movie::Cursor && !native::owns(id) {
                    LAYERS.close(id);
                }
                trace::FALLBACK.record();
                None
            }
        }
    })
    .ok()
    .flatten()
    .unwrap_or(0)
}

unsafe extern "C" fn compare(context: *mut c_void) -> u32 {
    catch_unwind(|| {
        let reference = REFERENCE.lock().ok()?.take()?;
        // SAFETY: render thread at the end of the same view. No game
        // reference from before the original draw was retained.
        match unsafe { reference.compare(context) } {
            Some(true) => Some(1),
            Some(false) => Some(2),
            None => {
                trace::NO_SAMPLE.record();
                None
            }
        }
    })
    .ok()
    .flatten()
    .unwrap_or(0)
}
