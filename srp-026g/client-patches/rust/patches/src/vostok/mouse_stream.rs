//! The mouse stream's thread (patch 419, `crate::mouse_stream`;
//! docs/notes/frame-warp.md, "Mouse stream"). With the frame warp's switch
//! on it owns the window the mouse's raw input is posted to, waits in
//! GetMessageW and puts each packet in the ring the moment it comes.
//! Readers, on any thread inside a hook: [`newest`], [`events`].
//!
//! The ring is behind one [`Lock`], held a few instructions at a time: the
//! thread's append, a reader's copy of a mark or of a chunk of events. So
//! the stream's thread never waits on a reader for longer than such a copy,
//! and runs at the time-critical priority, so that it takes a packet as it
//! comes even while the game's threads keep every core busy (its work is a
//! few microseconds a packet). The ring's slots are pages the thread
//! commits when it starts: with the switch off the game has none of it.

use core::ffi::{CStr, c_void};
use core::ptr::{NonNull, null, null_mut};

use super::raw_mouse::{Clicks, INPUT, User32, Window};
use super::{Lock, Thread, clock, generated};
use crate::mouse_stream::{Chunk, Event, Events, Mark, Ring, SIZE, Seq, Slot, Stamp};
use crate::raw;

/// The stream, as the rest of the game sees it.
enum Stream {
    /// Not started (the switch off, or not asked for yet).
    Off,
    /// Its thread making its ring and window; [`start`] waits for it.
    Starting(Calls),
    /// Its thread putting the window's packets in the ring.
    Running { window: Window, ring: Ring },
    /// Its thread could not make its ring or window, or register the mouse.
    Refused(NotStarted),
    /// Its message wait ended (GetMessageW failed or took a WM_QUIT): no
    /// more packets; the ring is still read.
    Ended { window: Window, ring: Ring },
}

/// The stream's one owner: its thread writes the ring, any thread reads it.
static STREAM: Lock<Stream> = Lock::new(Stream::Off);

/// What the stream's thread calls, found by [`start`].
#[derive(Clone, Copy)]
struct Calls {
    user: User32,
    get_message: NonNull<c_void>,
    current_thread: NonNull<c_void>,
    priority: NonNull<c_void>,
}

// SAFETY: the addresses of user32's and kernel32's exports, the same for
// every thread of the process and good for its life; each is called with
// its own arguments only.
unsafe impl Send for Calls {}

/// Why the stream did not start, with the system's error number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotStarted {
    /// user32 or kernel32 lacks GetMessageW, GetCurrentThread,
    /// SetThreadPriority or CreateThread.
    Lacks,
    /// CreateEventA made no event.
    Event(u32),
    /// CreateThread made no thread.
    Thread(u32),
    /// VirtualAlloc gave no pages for the ring.
    Memory(u32),
    /// CreateWindowExA made no window on the stream's thread.
    Window(u32),
    /// RegisterRawInputDevices refused the mouse for that window.
    Input(u32),
}

/// The stream running.
#[derive(Clone, Copy, Debug)]
pub struct Started {
    /// The window the mouse's raw input is registered for: patch 271 tells
    /// the system its registrations for it (from any thread).
    pub window: Window,
    /// Its thread's id.
    pub thread: u32,
    /// The stream's newest when it started.
    pub mark: Mark,
}

fn export(module: &CStr, name: &CStr) -> Option<NonNull<c_void>> {
    // SAFETY: kernel32's imports with NUL-terminated names: a module's
    // handle (user32 and kernel32 are the game's, never unloaded) or null,
    // then an export's address or null.
    unsafe {
        let module = NonNull::new((raw::engine_get_module_handle_a)(module.as_ptr().cast()))?;
        NonNull::new((raw::engine_get_proc_address)(module.as_ptr(), name.as_ptr().cast()))
    }
}

fn last_error() -> u32 {
    // SAFETY: kernel32's import, the calling thread's last error.
    unsafe { (raw::engine_get_last_error)() }
}

/// Starts the stream's thread, once a run (patch 271's first mouse hook,
/// with the switch on), and waits until it has made its ring and window
/// and registered the mouse for the window (flags 0, as patch 271's
/// inbox), or could not.
pub(crate) fn start(thread: &Thread, user: User32) -> Result<Started, NotStarted> {
    let (Some(get_message), Some(current_thread), Some(priority), Some(create)) = (
        export(c"user32.dll", c"GetMessageW"),
        export(c"kernel32.dll", c"GetCurrentThread"),
        export(c"kernel32.dll", c"SetThreadPriority"),
        export(c"kernel32.dll", c"CreateThread"),
    ) else {
        return Err(NotStarted::Lacks);
    };
    // SAFETY: CreateEventA with no attributes and no name: a manual-reset
    // event, not set, or null.
    let Some(done) = NonNull::new(unsafe { (raw::engine_create_event_a)(null_mut(), 1, 0, null()) }) else {
        return Err(NotStarted::Event(last_error()));
    };
    STREAM.with(thread, |stream| match stream {
        Stream::Off => *stream = Stream::Starting(Calls { user, get_message, current_thread, priority }),
        Stream::Starting(_) | Stream::Running { .. } | Stream::Refused(_) | Stream::Ended { .. } => panic!("the mouse stream started twice"),
    });
    let mut id = 0u32;
    // SAFETY: CreateThread's own export: the generated ThreadProc entry
    // (process lifetime), its parameter the event (open until it is set:
    // the wait below); null and 0 are valid for the security, the stack
    // size and the flags, and it writes the thread's id where it is told.
    let handle = unsafe {
        raw::engine_create_thread(create, null_mut(), 0, generated::mouse_stream_worker as *const _, done.as_ptr(), 0, &mut id)
    };
    let made = if handle.is_null() {
        let error = last_error();
        STREAM.with(thread, |stream| *stream = Stream::Off);
        Err(NotStarted::Thread(error))
    } else {
        // SAFETY: the thread runs on without this handle, closed once; it
        // sets the event once its ring and window are made or refused (its
        // first work), and the wait is for that.
        unsafe {
            (raw::engine_close_handle)(handle);
            (raw::engine_wait_for_single_object)(done.as_ptr(), u32::MAX);
        }
        STREAM.with(thread, |stream| match stream {
            Stream::Running { window, ring } | Stream::Ended { window, ring } => Ok(Started { window: *window, thread: id, mark: ring.newest() }),
            Stream::Refused(why) => Err(*why),
            Stream::Off | Stream::Starting(_) => unreachable!("the stream's thread tells its outcome before the event"),
        })
    };
    // SAFETY: the event made above, no longer used by either thread.
    unsafe { (raw::engine_close_handle)(done.as_ptr()) };
    made
}

/// THREAD_PRIORITY_TIME_CRITICAL.
const TIME_CRITICAL: u32 = 15;

/// The ring's slots: pages of the process's own, committed when the stream
/// starts and never given back (the stream lives as long as the game).
/// Err: VirtualAlloc's error number.
fn slots() -> Result<&'static mut [Slot; SIZE], u32> {
    const MEM_COMMIT: u32 = 0x1000;
    const MEM_RESERVE: u32 = 0x2000;
    const PAGE_READWRITE: u32 = 0x04;
    // SAFETY: the exe's import: fresh pages of our own, or null.
    let base = unsafe { (raw::engine_virtual_alloc)(null_mut(), size_of::<[Slot; SIZE]>() as u32, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) };
    let base = NonNull::new(base.cast::<[Slot; SIZE]>()).ok_or_else(last_error)?;
    let first = base.as_ptr().cast::<Slot>();
    for at in 0..SIZE {
        // SAFETY: inside the pages, which are the slots' size, aligned to
        // a page (beyond a slot's alignment), and no one else's.
        unsafe { first.add(at).write(Slot::EMPTY) };
    }
    // SAFETY: every slot written above; the pages are never freed and this
    // is the one reference to them.
    Ok(unsafe { &mut *base.as_ptr() })
}

/// The stream's thread (the generated ThreadProc entry's handler): its ring
/// and window made and the mouse registered for the window, the starter
/// told, then every message of its queue as it comes until the wait ends.
pub(super) unsafe fn worker(done: *mut c_void) -> u32 {
    let Some(calls) = STREAM.with_current(|stream| match stream {
        Stream::Starting(calls) => Some(*calls),
        Stream::Off | Stream::Running { .. } | Stream::Refused(_) | Stream::Ended { .. } => None,
    }) else {
        unreachable!("the mouse stream's thread runs only from its start")
    };
    // SAFETY: GetCurrentThread's handle of this thread (a pseudo-handle,
    // never closed) and a priority's number.
    unsafe {
        raw::engine_set_thread_priority(calls.priority, raw::engine_get_current_thread(calls.current_thread), TIME_CRITICAL);
    }
    let made = slots().map_err(NotStarted::Memory).and_then(|slots| {
        let window = calls.user.message_window().map_err(NotStarted::Window)?;
        calls.user.register(window, Clicks::Shared).map_err(NotStarted::Input)?;
        Ok((window, slots))
    });
    let window = STREAM.with_current(|stream| match made {
        Ok((window, slots)) => {
            *stream = Stream::Running { window, ring: Ring::new(slots, Stamp::at(clock::ticks())) };
            Some(window)
        }
        Err(why) => {
            *stream = Stream::Refused(why);
            None
        }
    });
    // SAFETY: the starter's event, open until the starter has seen it set.
    unsafe { (raw::engine_set_event)(done as usize as u32) };
    let Some(window) = window else { return 0 };
    read(calls, window);
    STREAM.with_current(|stream| {
        if let Stream::Running { window, ring } = core::mem::replace(stream, Stream::Off) {
            *stream = Stream::Ended { window, ring };
        }
    });
    0
}

/// Every message of the thread's queue as it comes (GetMessageW waits for
/// the next; the system's sent messages are handled inside it): a WM_INPUT
/// of the window becomes events of the ring, stamped when GetMessageW gave
/// it. Returns when the wait ends: GetMessageW 0 (a WM_QUIT) or -1.
///
/// The queue is read whole, so this thread is never one Windows holds to
/// be not responding, and no other thread's queue is touched: the logic
/// thread owns no window (raw-mouse.md, "That read of the queue must
/// stay").
fn read(calls: Calls, window: Window) {
    // MSG: hwnd, message, wParam, lParam, time, pt; room for lPrivate.
    let mut message = [0u32; 8];
    loop {
        // SAFETY: GetMessageW writes the MSG it is given: any message of
        // this thread's (no window, no range).
        let got = unsafe { raw::engine_get_message_w(calls.get_message, message.as_mut_ptr().cast(), null_mut(), 0, 0) };
        if got == 0 || got == u32::MAX {
            return;
        }
        let stamp = Stamp::at(clock::ticks());
        let [to, kind, wparam, lparam, ..] = message;
        // nothing else is posted to the window or the thread
        if kind != INPUT || Window::of(to) != Some(window) {
            continue;
        }
        if let Some(packet) = calls.user.input(window, wparam, lparam) {
            STREAM.with_current(|stream| {
                if let Stream::Running { ring, .. } = stream {
                    ring.push(packet, stamp);
                }
            });
        }
    }
}

/// The stream's newest mark; None while it does not run (the switch off,
/// refused, its wait ended).
pub fn newest(thread: &Thread) -> Option<Mark> {
    STREAM.with(thread, |stream| match stream {
        Stream::Running { ring, .. } => Some(ring.newest()),
        Stream::Off | Stream::Starting(_) | Stream::Refused(_) | Stream::Ended { .. } => None,
    })
}

/// The stream's events after `from` through `to`, in order (`Step::Lost`
/// for a range the ring no longer holds), copied a chunk at a time under
/// the lock, which the caller never holds.
pub fn events(thread: &Thread, from: Mark, to: Mark) -> Events<impl FnMut(Seq, Seq, &mut [Event]) -> Chunk + '_> {
    Events::new(from, to, move |after, through, room| {
        STREAM.with(thread, |stream| match stream {
            Stream::Running { ring, .. } | Stream::Ended { ring, .. } => ring.chunk(after, through, room),
            // no ring, so no mark of one
            Stream::Off | Stream::Starting(_) | Stream::Refused(_) => Chunk::Events(0),
        })
    })
}

/// A pointer that tells its place moves by nothing at its next one: patch
/// 271's poll letting go of what came (its `Pending::NONE`).
pub fn forget_place(thread: &Thread) {
    STREAM.with(thread, |stream| {
        if let Stream::Running { ring, .. } = stream {
            ring.forget_place();
        }
    });
}
