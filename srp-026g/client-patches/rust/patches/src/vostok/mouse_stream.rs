//! The mouse stream's thread (patch 419, `crate::mouse_stream`;
//! docs/notes/frame-warp.md, "Mouse stream"). With the frame warp's switch
//! on it owns the window the mouse's raw input is posted to, waits for its
//! queue (MsgWaitForMultipleObjectsEx) and puts each packet in the ring the
//! moment it comes, at the time-critical priority, so that it takes a packet
//! as it comes even while
//! the game's threads keep every core busy (its work is a few microseconds
//! a packet). It shares the ring with its readers by atomics alone
//! (`mouse_stream::Shared`): it never waits for one, so none can hold it up
//! however it is scheduled. The ring's slots are pages it commits when it
//! starts: with the switch off the game has none of it.
//!
//! The rest of the game asks [`newest`] (patch 271's poll) or takes a
//! [`Reader`] ([`reader`]) for the events between two marks; a reader works
//! on any thread, a thread of the patches' own too.

use core::ffi::{CStr, c_void};
use core::ptr::{NonNull, null, null_mut};

use super::frame_show::Look;
use super::raw_mouse::{Clicks, INPUT, User32, Window};
use super::{Lock, Thread, clock, generated};
use crate::mouse_stream::{Mark, Reader, SIZE, Shared, Slot, Stamp, Writer, begin};
use crate::raw;

/// The stream, as the rest of the game sees it.
enum Stream {
    /// Not started (the switch off, or not asked for yet).
    Off,
    /// Its thread making its ring and window; [`start`] waits for it.
    Starting(Calls),
    /// Its thread putting the window's packets in the ring.
    Running { window: Window, reader: Reader },
    /// Its thread could not make its ring or window, or register the mouse.
    Refused(NotStarted),
    /// Its message wait ended (the wait failed or took a WM_QUIT): no
    /// more packets; the ring is still read.
    Ended { window: Window, reader: Reader },
}

/// Where the stream is: its thread changes it at its start and its end
/// alone, never while it puts packets in the ring.
static STREAM: Lock<Stream> = Lock::new(Stream::Off);

/// The stream's newest mark and its claims, shared by atomics.
static SHARED: Shared = Shared::unbegun();

/// What the stream's thread calls, found by [`start`].
#[derive(Clone, Copy)]
struct Calls {
    user: User32,
    wait: NonNull<c_void>,
    peek: NonNull<c_void>,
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
    /// user32 or kernel32 lacks MsgWaitForMultipleObjectsEx, PeekMessageW,
    /// GetCurrentThread, SetThreadPriority or CreateThread.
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
#[derive(Clone, Copy)]
pub struct Started {
    /// The window the mouse's raw input is registered for: patch 271 tells
    /// the system its registrations for it (from any thread).
    pub window: Window,
    /// Its thread's id.
    pub thread: u32,
    pub reader: Reader,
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
    let (Some(wait), Some(peek), Some(current_thread), Some(priority), Some(create)) = (
        export(c"user32.dll", c"MsgWaitForMultipleObjectsEx"),
        export(c"user32.dll", c"PeekMessageW"),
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
        Stream::Off => *stream = Stream::Starting(Calls { user, wait, peek, current_thread, priority }),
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
            Stream::Running { window, reader } | Stream::Ended { window, reader } => {
                Ok(Started { window: *window, thread: id, reader: *reader })
            }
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
fn slots() -> Result<&'static [Slot; SIZE], u32> {
    const MEM_COMMIT: u32 = 0x1000;
    const MEM_RESERVE: u32 = 0x2000;
    const PAGE_READWRITE: u32 = 0x04;
    // SAFETY: the exe's import: fresh zeroed pages of our own, or null.
    let pages = unsafe { (raw::engine_virtual_alloc)(null_mut(), size_of::<[Slot; SIZE]>() as u32, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) };
    let pages = NonNull::new(pages.cast::<[Slot; SIZE]>()).ok_or_else(last_error)?;
    // SAFETY: the slots' size of zeroed pages, aligned to a page (beyond an
    // atomic's alignment), never freed; a slot is atomics alone, and zeros
    // are atomics' zeros.
    Ok(unsafe { pages.as_ref() })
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
    let running = STREAM.with_current(|stream| match made {
        Ok((window, slots)) => {
            let (writer, reader) = begin(&SHARED, slots, Stamp::at(clock::ticks()));
            *stream = Stream::Running { window, reader };
            Some((window, writer))
        }
        Err(why) => {
            *stream = Stream::Refused(why);
            None
        }
    });
    // SAFETY: the starter's event, open until the starter has seen it set.
    unsafe { (raw::engine_set_event)(done as usize as u32) };
    let Some((window, writer)) = running else { return 0 };
    read(calls, window, writer);
    STREAM.with_current(|stream| {
        if let Stream::Running { window, reader } = *stream {
            *stream = Stream::Ended { window, reader };
        }
    });
    0
}

/// INFINITE, WAIT_TIMEOUT, QS_ALLINPUT, MWMO_INPUTAVAILABLE, PM_REMOVE, WM_QUIT.
const FOREVER: u32 = u32::MAX;
const WAIT_TIMEOUT: u32 = 0x102;
const ALL_INPUT: u32 = 0x4FF;
const INPUT_AVAILABLE: u32 = 0x4;
const REMOVE: u32 = 1;
const QUIT: u32 = 0x12;

/// Every message of the thread's queue as it comes (MsgWaitForMultipleObjectsEx
/// waits for the next, a message seen before but not taken too; PeekMessageW
/// takes each, the system's sent messages handled inside it): a WM_INPUT of
/// the window becomes events of the ring, stamped when PeekMessageW gave it.
/// After the queue is read, the frame warp's pictures between frames are
/// told of the newest mark (`frame_show::after_stream`): a picture due is
/// raised now, one due later arms the wait's timeout for that moment; the
/// render thread's message (`frame_show::LOOK_AGAIN`, after a Present) wakes
/// it to look again. Returns when the wait ends: a WM_QUIT, or the wait failed.
///
/// The queue is read whole, so this thread is never one Windows holds to
/// be not responding, and no other thread's queue is touched: the logic
/// thread owns no window (raw-mouse.md, "That read of the queue must
/// stay").
fn read(calls: Calls, window: Window, mut writer: Writer) {
    // SAFETY: kernel32's import: this thread's id.
    super::frame_show::stream_runs(unsafe { (raw::engine_get_current_thread_id)() });
    let per_millisecond = clock::divide(clock::ticks_per_second(), 1000).max(1);
    // MSG: hwnd, message, wParam, lParam, time, pt; room for lPrivate.
    let mut message = [0u32; 8];
    let mut armed = None::<u64>;
    loop {
        let timeout = armed.map_or(FOREVER, |at| {
            clock::divide(at.saturating_sub(clock::ticks()).saturating_add(per_millisecond - 1), per_millisecond) as u32
        });
        // SAFETY: MsgWaitForMultipleObjectsEx (its export) with no handles:
        // until this thread's queue has a message or the timeout passed.
        let woke = unsafe {
            raw::engine_msg_wait_for_multiple_objects_ex(calls.wait, 0, null(), timeout, ALL_INPUT, INPUT_AVAILABLE)
        };
        let look = match woke {
            0 => Look::Packets,
            WAIT_TIMEOUT => Look::Moment,
            _ => return,
        };
        // SAFETY: PeekMessageW writes the MSG it is given: any message of
        // this thread's (no window, no range), taken off the queue.
        while unsafe { raw::engine_peek_message_w(calls.peek, message.as_mut_ptr().cast(), null_mut(), 0, 0, REMOVE) } != 0 {
            let stamp = Stamp::at(clock::ticks());
            let [to, kind, wparam, lparam, ..] = message;
            if kind == QUIT {
                return;
            }
            if to == 0 && kind == super::frame_show::LOOK_AGAIN {
                super::frame_show::stream_looked();
            }
            // nothing else is posted to the window; the thread gets LOOK_AGAIN alone
            if kind != INPUT || Window::of(to) != Some(window) {
                continue;
            }
            if let Some(packet) = calls.user.input(window, wparam, lparam) {
                writer.push(packet, stamp);
            }
        }
        armed = super::frame_show::after_stream(writer.newest(), Stamp::at(clock::ticks()), look);
    }
}

/// The stream's newest mark; None while it does not run (the switch off,
/// refused, its wait ended).
pub fn newest(thread: &Thread) -> Option<Mark> {
    STREAM.with(thread, |stream| match stream {
        Stream::Running { reader, .. } => Some(*reader),
        Stream::Off | Stream::Starting(_) | Stream::Refused(_) | Stream::Ended { .. } => None,
    })
    .map(Reader::newest)
}

/// A reader of the stream once it has started (it may have ended since:
/// its events are still read); None with the switch off or the stream
/// refused. A reader works on any thread and may be kept.
pub fn reader(thread: &Thread) -> Option<Reader> {
    STREAM.with(thread, |stream| match stream {
        Stream::Running { reader, .. } | Stream::Ended { reader, .. } => Some(*reader),
        Stream::Off | Stream::Starting(_) | Stream::Refused(_) => None,
    })
}
