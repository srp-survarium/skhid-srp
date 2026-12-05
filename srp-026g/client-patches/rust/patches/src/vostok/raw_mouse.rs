//! The mouse by Windows' raw input (patch 271, docs/notes/raw-mouse.md).
//!
//! The engine's platform mouse (`vostok::input::platform::mouse`) is a
//! DirectInput device it has to Acquire: `on_activate` (0x3B95B0) asks for
//! it, `set_exclusive` (0x3B9800) asks again at the level a scene wants,
//! `execute` (0x3B9680, the poll) reads its state and asks again when the
//! device was lost. The exclusive level is one window's at a time on the
//! whole machine, and a refused Acquire leaves every poll without input.
//!
//! Here are the same three places and the window procedure, for a mouse
//! that is never acquired:
//! - [`Polled`] (`mouse.poll`): the poll, which takes a [`Sample`] in place
//!   of the device's state;
//! - [`Asked`] (`mouse.level`, `mouse.activate`): the two asks for the device;
//! - [`Focus`] (`window.unhandled`): the game's window's WM_KILLFOCUS and
//!   WM_SETFOCUS;
//! - [`Inbox`]: a window of the polling thread's own that the mouse's raw
//!   input is posted to, so that a poll takes every [`Packet`] that has
//!   come, as a read of the device did (the game's window gets its messages
//!   on the main thread, once a frame it draws);
//! - [`User32`]: the system's side, raw input and the cursor's clip.

use core::cell::Cell;
use core::ffi::{CStr, c_void};
use core::marker::PhantomData;
use core::num::NonZeroU32;
use core::ptr::{NonNull, null};

use super::mouse_device::Level;
use super::{Context, Thread, ThreadBound, ThreadId};
use crate::raw;

/// The window loses the keyboard focus (WM_KILLFOCUS).
pub const FOCUS_LOST: u32 = 0x08;
/// The window gets the keyboard focus (WM_SETFOCUS).
pub const FOCUS_GAINED: u32 = 0x07;
/// Raw input for a window (WM_INPUT).
const INPUT: u32 = 0xFF;

/// A window (an HWND): never 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window(NonZeroU32);

impl Window {
    fn of(raw: u32) -> Option<Window> {
        NonZeroU32::new(raw).map(Window)
    }

    fn handle(self) -> *mut c_void {
        self.0.get() as usize as *mut c_void
    }
}

/// A rectangle of the screen, in its pixels (a RECT).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Rect {
    #[cfg(test)]
    pub const fn of(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect { left, top, right, bottom }
    }

    /// Its left, top, right and bottom, for the log.
    pub const fn edges(self) -> [i32; 4] {
        [self.left, self.top, self.right, self.bottom]
    }

    /// The one pixel at (`x`, `y`).
    pub const fn pixel(x: i32, y: i32) -> Rect {
        Rect { left: x, top: y, right: x.wrapping_add(1), bottom: y.wrapping_add(1) }
    }

    /// Whether the system's `self` is the clip asked for as `asked`: every
    /// edge within two pixels. Windows gives a program that does not scale
    /// itself (the game) the screen in its own pixels, and a clip told in
    /// them comes back rounded.
    pub const fn is(self, asked: Rect) -> bool {
        const fn near(a: i32, b: i32) -> bool {
            a.wrapping_sub(b).unsigned_abs() <= 2
        }
        near(self.left, asked.left) && near(self.top, asked.top) && near(self.right, asked.right) && near(self.bottom, asked.bottom)
    }

    /// Whether the system's `self` is what ClipCursor could make of `asked`:
    /// not empty and inside it (cut to the screen), give or take what a
    /// scaled screen's rounding moves an edge (a few pixels at 350 %).
    pub const fn made_of(self, asked: Rect) -> bool {
        const FEW: i32 = 8;
        self.left < self.right
            && self.top < self.bottom
            && self.left >= asked.left.saturating_sub(FEW)
            && self.top >= asked.top.saturating_sub(FEW)
            && self.right <= asked.right.saturating_add(FEW)
            && self.bottom <= asked.bottom.saturating_add(FEW)
    }
}

/// The mouse's buttons: bit n its (n + 1)th, left, right, middle and two
/// more, the order of DirectInput's and of the engine's own state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buttons(u8);

impl Buttons {
    pub const NONE: Buttons = Buttons(0);

    /// The button of each bit of `bits`.
    #[cfg(test)]
    pub const fn of(bits: u8) -> Buttons {
        Buttons(bits)
    }

    /// One bit a button held.
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// These with `pressed` held and `released` not.
    pub const fn after(self, pressed: Buttons, released: Buttons) -> Buttons {
        Buttons((self.0 | pressed.0) & !released.0)
    }

    /// RAWMOUSE's button flags: a pair of bits a button, down then up.
    fn of_flags(flags: u16) -> (Buttons, Buttons) {
        let (mut pressed, mut released) = (0u8, 0u8);
        for button in 0..5 {
            pressed |= ((flags >> (2 * button) & 1) as u8) << button;
            released |= ((flags >> (2 * button + 1) & 1) as u8) << button;
        }
        (Buttons(pressed), Buttons(released))
    }
}

/// How far a packet says the mouse went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// By this many of its counts, right and towards the player.
    By { x: i32, y: i32 },
    /// To this pixel of the screen: a pointer that knows where it is (a
    /// remote desktop's, a tablet's), not how far it went.
    To { x: i32, y: i32 },
}

/// One packet of the mouse (a RAWMOUSE), parsed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet {
    pub motion: Motion,
    pub pressed: Buttons,
    pub released: Buttons,
    /// The wheel's turn, 120 a notch, positive away from the player.
    pub wheel: i32,
}

/// RAWINPUT's size for a mouse: its header (16) and a RAWMOUSE (24).
const PACKET_SIZE: usize = 40;

impl Packet {
    /// The packet of a RAWINPUT's bytes; None when it is not a mouse's.
    /// `screen` is the size in pixels a pointer's place is a 65535th of:
    /// the whole desktop's (true) or the first monitor's.
    fn of(bytes: &[u8; PACKET_SIZE], screen: impl FnOnce(bool) -> (i32, i32)) -> Option<Packet> {
        const MOUSE: u32 = 0; // RIM_TYPEMOUSE
        const ABSOLUTE: u16 = 1; // MOUSE_MOVE_ABSOLUTE
        const DESKTOP: u16 = 2; // MOUSE_VIRTUAL_DESKTOP
        const WHEEL: u16 = 0x400; // RI_MOUSE_WHEEL
        let word = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        let long = |at: usize| i32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        if long(0) as u32 != MOUSE {
            return None;
        }
        // RAWMOUSE at 16: usFlags, a pad, usButtonFlags, usButtonData,
        // ulRawButtons, lLastX, lLastY, ulExtraInformation.
        let (flags, buttons, data, x, y) = (word(16), word(20), word(22), long(28), long(32));
        let motion = if flags & ABSOLUTE != 0 {
            let (wide, high) = screen(flags & DESKTOP != 0);
            // both at most 65535: the product is a u32 (the arena has no 64-bit division)
            let pixel = |place: i32, size: i32| (place.clamp(0, 65535) as u32 * size.clamp(0, 65535) as u32 / 65535) as i32;
            Motion::To { x: pixel(x, wide), y: pixel(y, high) }
        } else {
            Motion::By { x, y }
        };
        let (pressed, released) = Buttons::of_flags(buttons);
        let wheel = if buttons & WHEEL != 0 { i32::from(data as i16) } else { 0 };
        Some(Packet { motion, pressed, released, wheel })
    }
}

/// A mouse's RAWINPUT in WOW64's layout: a 32-bit process on 64-bit Windows
/// gets GetRawInputBuffer's records as 64-bit code would (hDevice and wParam
/// 8 bytes each, the RAWMOUSE at 24, the records 8-aligned: the function's
/// remarks), where GetRawInputData gives it PACKET_SIZE bytes.
const WOW64_SIZE: usize = 48;

/// Where GetRawInputBuffer's block stopped making sense: the walk cannot
/// tell where the next record's data is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unknown {
    /// The count goes past the block: no header at `at`.
    PastBlock { at: usize },
    /// The record at `at` is no mouse's of either layout, or runs past the
    /// block: its header's dwType and dwSize.
    Record { at: usize, kind: u32, size: u32 },
}

/// The `count` records GetRawInputBuffer wrote into `block`, oldest first,
/// each as GetRawInputData gives a mouse's: the type, the size PACKET_SIZE,
/// the RAWMOUSE at 16 (the device and wParam, which nothing reads, 0). A
/// mouse's record is PACKET_SIZE bytes (a 32-bit Windows') or WOW64_SIZE
/// (WOW64's); another device's (none: the mouse alone is registered) is
/// stepped over by its size, a multiple of 8 in both layouts. At anything
/// else the walk stops: `Unknown`. Answers the bytes of the block the records
/// took.
pub fn records(block: &[u8], count: u32, mut each: impl FnMut([u8; PACKET_SIZE])) -> Result<usize, Unknown> {
    const MOUSE: u32 = 0; // RIM_TYPEMOUSE
    const RAWMOUSE: usize = 24;
    let dword = |bytes: &[u8]| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let mut at = 0usize;
    for _ in 0..count {
        let header = block.get(at..at.saturating_add(8)).ok_or(Unknown::PastBlock { at })?;
        let (kind, size32) = (dword(&header[..4]), dword(&header[4..]));
        let size = size32 as usize;
        let unknown = Unknown::Record { at, kind, size: size32 };
        let record = block.get(at..at.checked_add(size).ok_or(unknown)?).ok_or(unknown)?;
        if kind == MOUSE {
            let data = match size {
                PACKET_SIZE => 16,
                WOW64_SIZE => 24,
                _ => return Err(unknown),
            };
            let mut bytes = [0u8; PACKET_SIZE];
            bytes[..4].copy_from_slice(&record[..4]);
            bytes[4..8].copy_from_slice(&(PACKET_SIZE as u32).to_le_bytes());
            bytes[16..].copy_from_slice(&record[data..data + RAWMOUSE]);
            each(bytes);
        } else if size < 8 || !size.is_multiple_of(8) {
            return Err(unknown);
        }
        at += size;
    }
    Ok(at)
}

/// What a poll hands the game: the mouse's movement and wheel since the
/// poll before, and the buttons held now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sample {
    pub x: i32,
    pub y: i32,
    pub wheel: i32,
    pub held: Buttons,
}

/// user32's functions for raw input and the cursor, found once. The game
/// imports none of them.
#[derive(Clone, Copy)]
pub struct User32 {
    register: NonNull<c_void>,
    data: NonNull<c_void>,
    buffer: NonNull<c_void>,
    create_window: NonNull<c_void>,
    window_thread: NonNull<c_void>,
    peek: NonNull<c_void>,
    queue: NonNull<c_void>,
    default: NonNull<c_void>,
    foreground: NonNull<c_void>,
    client_rect: NonNull<c_void>,
    to_screen: NonNull<c_void>,
    clip: NonNull<c_void>,
    get_clip: NonNull<c_void>,
    metrics: NonNull<c_void>,
    class_name: NonNull<c_void>,
    key_state: NonNull<c_void>,
    registered: NonNull<c_void>,
}

// SAFETY: addresses of user32's exports, the same for every thread of the
// process and good for its life (user32 is the game's window's, never
// unloaded); each is called with its own arguments only.
unsafe impl Send for User32 {}

impl User32 {
    /// None when user32 lacks one of them (no Windows since XP does).
    pub fn find(_: &Thread) -> Option<User32> {
        // SAFETY: kernel32's imports through the exe's slots with
        // NUL-terminated names; a module's handle or null.
        let user32 = NonNull::new(unsafe { (raw::engine_get_module_handle_a)(c"user32.dll".as_ptr().cast()) })?;
        let export = |name: &CStr| {
            // SAFETY: as above: an export's address or null.
            NonNull::new(unsafe { (raw::engine_get_proc_address)(user32.as_ptr(), name.as_ptr().cast()) })
        };
        Some(User32 {
            register: export(c"RegisterRawInputDevices")?,
            data: export(c"GetRawInputData")?,
            buffer: export(c"GetRawInputBuffer")?,
            create_window: export(c"CreateWindowExA")?,
            window_thread: export(c"GetWindowThreadProcessId")?,
            peek: export(c"PeekMessageW")?,
            queue: export(c"GetQueueStatus")?,
            default: export(c"DefWindowProcA")?,
            foreground: export(c"GetForegroundWindow")?,
            client_rect: export(c"GetClientRect")?,
            to_screen: export(c"ClientToScreen")?,
            clip: export(c"ClipCursor")?,
            get_clip: export(c"GetClipCursor")?,
            metrics: export(c"GetSystemMetrics")?,
            class_name: export(c"GetClassNameA")?,
            key_state: export(c"GetAsyncKeyState")?,
            registered: export(c"GetRegisteredRawInputDevices")?,
        })
    }

    /// An [`Inbox`] of the calling thread's, and its window, with the mouse's raw input
    /// posted to it while a window of the game's process is in front
    /// ([`Clicks::Shared`]: the mouse's own messages and the cursor stay as
    /// they are).
    /// SDL's recipe (`WIN_RawInputThread`): a window of the system's class
    /// "Message" under HWND_MESSAGE, the mouse registered for it.
    ///
    /// Not on the thread of `game`, the game's window (the game on one
    /// core polls there): that thread's pump takes the messages of every
    /// window of its own (`process_messages` 0x18AC0, PeekMessageA with no
    /// window), the inbox's packets among them, before a poll could.
    pub fn open(self, thread: &Thread, game: Window, drain: Drain) -> Result<(ThreadBound<Inbox>, Window), Refused> {
        // SAFETY: GetWindowThreadProcessId with no place for the process:
        // the window's thread, 0 for no window.
        let pump = unsafe { raw::engine_get_window_thread_process_id(self.window_thread, game.handle(), core::ptr::null_mut()) };
        if pump == ThreadId::current(thread).id() {
            return Err(Refused::Pumped);
        }
        let message_only = -3isize as usize as *mut c_void; // HWND_MESSAGE
        // SAFETY: CreateWindowExA of a system class by its NUL-terminated
        // name, no title, style, place, menu, module or parameter: a
        // window of the calling thread's, or null.
        let window = unsafe {
            raw::engine_create_window_ex_a(
                self.create_window,
                0,
                c"Message".as_ptr().cast(),
                null(),
                0,
                0,
                0,
                0,
                0,
                message_only,
                core::ptr::null_mut(),
                core::ptr::null_mut(),
                core::ptr::null_mut(),
            )
        };
        let Some(window) = Window::of(window as usize as u32) else {
            // SAFETY: kernel32's import, the calling thread's last error.
            return Err(Refused::Window(unsafe { (raw::engine_get_last_error)() }));
        };
        self.register(window, Clicks::Shared).map_err(Refused::Input)?;
        Ok((ThreadBound::new(thread, Inbox { window, user: self, drain: Cell::new(drain), _thread: PhantomData }), window))
    }

    /// The mouse's raw input registered for `target`, an inbox's window,
    /// with the clicks `clicks`: the process's one registration of the
    /// mouse, replaced whole. Err: the system's error number, the
    /// registration as it was. From any thread of the process (the
    /// registration is the process's; a poll takes the packets on the
    /// inbox's thread).
    pub fn register(self, target: Window, clicks: Clicks) -> Result<(), u32> {
        // RAWINPUTDEVICE: the generic desktop page's mouse.
        #[repr(C)]
        struct Device {
            page: u16,
            usage: u16,
            flags: u32,
            target: *mut c_void,
        }
        const NO_LEGACY: u32 = 0x30; // RIDEV_NOLEGACY
        const CAPTURE_MOUSE: u32 = 0x200; // RIDEV_CAPTUREMOUSE
        let flags = match clicks {
            Clicks::Shared => 0,
            Clicks::Alone => NO_LEGACY | CAPTURE_MOUSE,
        };
        let device = Device { page: 1, usage: 2, flags, target: target.handle() };
        // SAFETY: RegisterRawInputDevices with one device of ours, read
        // during the call, and its size.
        let registered =
            unsafe { raw::engine_register_raw_input_devices(self.register, (&raw const device).cast(), 1, size_of::<Device>() as u32) };
        if registered == 0 {
            // SAFETY: kernel32's import, the calling thread's last error.
            return Err(unsafe { (raw::engine_get_last_error)() });
        }
        Ok(())
    }

    /// Whether a raw input message is in the calling thread's queue
    /// (GetQueueStatus's high word: what the queue holds now).
    fn raw_input_queued(self) -> bool {
        const RAW_INPUT: u32 = 0x400; // QS_RAWINPUT
        // SAFETY: GetQueueStatus takes the kinds asked for; the calling
        // thread's queue's bits.
        let status = unsafe { raw::engine_get_queue_status(self.queue, RAW_INPUT) };
        status >> 16 & RAW_INPUT != 0
    }

    /// The window in front, if any.
    pub fn front(self) -> Option<Window> {
        // SAFETY: GetForegroundWindow takes nothing; a handle or null.
        Window::of(unsafe { raw::engine_get_foreground_window(self.foreground) } as usize as u32)
    }

    /// `window` as the log names it: its class and whose it is.
    pub fn named(self, window: Window) -> Named {
        let mut class = [0u8; 48];
        // SAFETY: GetClassNameA writes at most the room given, NUL included,
        // and answers the characters written, 0 for a window that is gone.
        let len = unsafe { raw::engine_get_class_name_a(self.class_name, window.handle(), class.as_mut_ptr().cast(), class.len() as u32) };
        let mut process = 0u32;
        // SAFETY: GetWindowThreadProcessId writes the process's id where it
        // is told; kernel32's import answers this process's.
        let ours = unsafe {
            raw::engine_get_window_thread_process_id(self.window_thread, window.handle(), &mut process) != 0
                && process == (raw::engine_get_current_process_id)()
        };
        for byte in &mut class {
            if !(byte.is_ascii_graphic() || *byte == b' ' || *byte == 0) {
                *byte = b'?';
            }
        }
        Named { class, len: (len as usize).min(class.len()), ours }
    }

    /// The mouse's buttons the system holds now (GetAsyncKeyState: the
    /// physical buttons, whichever the left-handed setting calls the first),
    /// in raw input's order.
    pub fn held(self) -> Buttons {
        // VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2
        const KEYS: [u32; 5] = [1, 2, 4, 5, 6];
        let mut held = 0u8;
        for (button, key) in KEYS.into_iter().enumerate() {
            // SAFETY: GetAsyncKeyState takes a key's number and answers a
            // SHORT, its top bit the key held.
            let state = unsafe { raw::engine_get_async_key_state(self.key_state, key) };
            held |= ((state >> 15 & 1) as u8) << button;
        }
        Buttons(held)
    }

    /// The window this process's raw input of the mouse is registered for
    /// now: one registration a process, the last RegisterRawInputDevices'.
    pub fn target(self) -> Target {
        // RAWINPUTDEVICE: usUsagePage, usUsage, dwFlags, hwndTarget.
        let mut devices = [[0u32; 3]; 8];
        let mut count = devices.len() as u32;
        // SAFETY: GetRegisteredRawInputDevices writes at most `count`
        // records of the size given and answers how many, or -1.
        let found = unsafe { raw::engine_get_registered_raw_input_devices(self.registered, devices.as_mut_ptr().cast(), &mut count, 12) };
        if found == u32::MAX {
            return Target::Unknown;
        }
        const MOUSE: u32 = 2 << 16 | 1; // usage 2 of page 1
        match devices.iter().take(found as usize).find(|device| device[0] == MOUSE) {
            None => Target::Nobody,
            Some(device) => Window::of(device[2]).map_or(Target::Focus, Target::Window),
        }
    }

    /// The pixel of the screen at the middle of `window`'s client area;
    /// None for a window with none (minimized, gone).
    pub fn middle(self, window: Window) -> Option<Rect> {
        let Rect { left, top, right, bottom } = self.client(window)?;
        let half = |from: i32, to: i32| from.wrapping_add(to.wrapping_sub(from) / 2);
        Some(Rect::pixel(half(left, right), half(top, bottom)))
    }

    /// `window`'s client area on the screen; None for a window with none
    /// (minimized, gone).
    pub fn client(self, window: Window) -> Option<Rect> {
        let mut client = Rect { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: GetClientRect writes the RECT it is given.
        if unsafe { raw::engine_get_client_rect(self.client_rect, window.handle(), (&raw mut client).cast()) } == 0 {
            return None;
        }
        if client.right <= 0 || client.bottom <= 0 {
            return None;
        }
        let mut corner = [0i32; 2];
        // SAFETY: ClientToScreen reads and writes the POINT it is given.
        if unsafe { raw::engine_client_to_screen(self.to_screen, window.handle(), corner.as_mut_ptr().cast()) } == 0 {
            return None;
        }
        let [left, top] = corner;
        Some(Rect { left, top, right: left.wrapping_add(client.right), bottom: top.wrapping_add(client.bottom) })
    }

    /// Where the cursor is kept now (the whole desktop when nowhere).
    pub fn clip(self) -> Option<Rect> {
        let mut rect = Rect { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: GetClipCursor writes the RECT it is given.
        (unsafe { raw::engine_get_clip_cursor(self.get_clip, (&raw mut rect).cast()) } != 0).then_some(rect)
    }

    /// Keeps the cursor in `rect`, or anywhere (None).
    /// False when the system refused it.
    pub fn confine(self, rect: Option<Rect>) -> bool {
        let rect = rect.as_ref().map_or(null(), |rect| (rect as *const Rect).cast());
        // SAFETY: ClipCursor reads the RECT during the call, or takes null.
        unsafe { raw::engine_clip_cursor(self.clip, rect) != 0 }
    }

    /// The mouse's packet of a WM_INPUT; None for another device's.
    fn packet(self, input: u32) -> Option<Packet> {
        const INPUT: u32 = 1 << 28 | 3; // RID_INPUT
        const HEADER: u32 = 16; // RAWINPUTHEADER
        let mut bytes = [0u8; PACKET_SIZE];
        let mut size = PACKET_SIZE as u32;
        // SAFETY: GetRawInputData copies the input of the message's handle
        // into `bytes`, at most `size` of them; a larger one (no mouse's)
        // is refused.
        let copied = unsafe {
            raw::engine_get_raw_input_data(self.data, input as usize as *mut c_void, INPUT, bytes.as_mut_ptr().cast(), &mut size, HEADER)
        };
        if copied != PACKET_SIZE as u32 {
            return None;
        }
        self.parse(&bytes)
    }

    /// The mouse's packet of a RAWINPUT's bytes as GetRawInputData gives
    /// them; None for another device's.
    fn parse(self, bytes: &[u8; PACKET_SIZE]) -> Option<Packet> {
        Packet::of(bytes, |desktop| {
            // SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN; SM_CXSCREEN, SM_CYSCREEN.
            let (wide, high) = if desktop { (78, 79) } else { (0, 1) };
            // SAFETY: GetSystemMetrics takes a number and answers one.
            unsafe { (raw::engine_get_system_metrics(self.metrics, wide) as i32, raw::engine_get_system_metrics(self.metrics, high) as i32) }
        })
    }
}

/// Whose the mouse's clicks are while the game's process is in front: how
/// its raw input is registered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clicks {
    /// The system's too (no flags): its messages of the mouse go to the
    /// window under the cursor, and a click on another window puts that
    /// window in front.
    Shared,
    /// Raw input's alone (RIDEV_NOLEGACY | RIDEV_CAPTUREMOUSE): no window
    /// gets a message of the mouse and no click puts one in front. An
    /// exclusive DirectInput mouse's own registration (Wine's
    /// dinput/tests/device8.c reads it back on Windows). The cursor still
    /// moves, and the system does not see the buttons.
    Alone,
}

/// A window for the log.
#[derive(Clone, Copy)]
pub struct Named {
    class: [u8; 48],
    len: usize,
    ours: bool,
}

impl Named {
    /// Its class's name (a character outside ASCII a `?`); empty for a
    /// window that is gone.
    pub fn class(&self) -> &str {
        core::str::from_utf8(&self.class[..self.len]).unwrap_or("?")
    }

    /// Whether it is a window of the game's own process.
    pub fn ours(&self) -> bool {
        self.ours
    }
}

/// Who gets this process's raw input of the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// No registration of the mouse: none comes.
    Nobody,
    /// The window with the keyboard focus (a registration with no window).
    Focus,
    Window(Window),
    /// The system did not say.
    Unknown,
}

/// Why there is no [`Inbox`], with the system's error number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// CreateWindowExA made no window.
    Window(u32),
    /// RegisterRawInputDevices refused the mouse.
    Input(u32),
    /// The calling thread pumps the game's window's messages.
    Pumped,
}

/// A window that only gets messages (under HWND_MESSAGE), the mouse's raw
/// input posted to it: its thread's alone (a [`ThreadBound`] keeps it), as
/// a window's messages are. It lives as long as the game.
pub struct Inbox {
    window: Window,
    user: User32,
    drain: Cell<Drain>,
    /// Not `Send`: its thread's queue.
    _thread: PhantomData<*mut ()>,
}

/// How an [`Inbox`] takes what came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drain {
    /// GetRawInputBuffer: a block of reports a call, so a poll's work does
    /// not grow with the mouse's rate (a 8000 Hz mouse posts 80 WM_INPUT in
    /// a frame of 10 ms, and a slow frame leaves the next one more).
    Buffer,
    /// A WM_INPUT at a time (PeekMessageW, GetRawInputData, DefWindowProcA):
    /// once the system refused a block or wrote a record of neither layout.
    Messages,
}

/// Why an [`Inbox`] went over to [`Drain::Messages`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fallback {
    /// GetRawInputBuffer answered -1: GetLastError's value then.
    Refused { error: u32 },
    /// A block of `count` records it wrote stopped making sense.
    Unknown { unknown: Unknown, count: u32 },
}

/// What a take found out about the system, for the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finding {
    /// It went over to [`Drain::Messages`].
    Fallback(Fallback),
    /// After a full block the queue's bits said no raw input was queued,
    /// and the next block had `count` records all the same.
    Unflagged { count: u32 },
}

/// GetRawInputBuffer's block: 85 reports of WOW64's 48 bytes, 102 of a
/// 32-bit Windows' 40; 8-aligned, as WOW64 asks.
#[repr(C, align(8))]
struct Block([u8; 4096]);

impl Inbox {
    /// Takes every packet of the mouse that has come, the oldest first.
    /// Some(Fallback) when it went over to a WM_INPUT at a time in this
    /// call: what came before is taken from blocks, the rest one at a time,
    /// none lost, unless a record of neither layout cut its block short.
    pub fn take(&self, mut each: impl FnMut(Packet)) -> Option<Finding> {
        if self.drain.get() == Drain::Messages {
            self.take_messages(&mut each);
            return None;
        }
        const HEADER: u32 = 16; // RAWINPUTHEADER, as a 32-bit caller names it
        // The queue's bits first: with no raw input queued a call would find
        // nothing (under Wine an empty call is a server request).
        if !self.user.raw_input_queued() {
            return None;
        }
        let mut block = Block([0; 4096]);
        let mut found = None;
        // Whether the queue's bits said raw input was queued before the call.
        let mut flagged = true;
        loop {
            let mut size = block.0.len() as u32;
            // SAFETY: GetRawInputBuffer writes whole RAWINPUT records of the
            // calling thread's queue (`Inbox` is not `Send`) into the block,
            // at most `size` bytes, and answers their count, 0 for none, or
            // -1; the block is 8-aligned and outlives the call.
            let count = unsafe { raw::engine_get_raw_input_buffer(self.user.buffer, block.0.as_mut_ptr().cast(), &mut size, HEADER) };
            if count == u32::MAX {
                // SAFETY: GetLastError reads the calling thread's last error, GetRawInputBuffer's.
                let error = unsafe { (raw::engine_get_last_error)() };
                self.drain.set(Drain::Messages);
                self.take_messages(&mut each);
                return Some(Finding::Fallback(Fallback::Refused { error }));
            }
            if count == 0 {
                return found;
            }
            if !flagged {
                found = Some(Finding::Unflagged { count });
            }
            match records(&block.0, count, |bytes| if let Some(packet) = self.user.parse(&bytes) { each(packet) }) {
                Err(unknown) => {
                    self.drain.set(Drain::Messages);
                    self.take_messages(&mut each);
                    return Some(Finding::Fallback(Fallback::Unknown { unknown, count }));
                }
                Ok(used) => {
                    flagged = self.user.raw_input_queued();
                    // Room for one more record (the system wants a byte more
                    // than its size) and the bits clear: the queue had no
                    // more. After a full block it may hold more whatever the
                    // bits say (they are promised clear only once all is
                    // read): the next call tells.
                    if !flagged && block.0.len() - used > WOW64_SIZE {
                        return found;
                    }
                }
            }
        }
    }

    /// Takes the WM_INPUT of the inbox one at a time.
    fn take_messages(&self, each: &mut impl FnMut(Packet)) {
        const REMOVE: u32 = 1; // PM_REMOVE
        // MSG: hwnd, message, wParam, lParam, time, pt.
        let mut message = [0u32; 7];
        loop {
            // The queue's bits first: under Wine an empty PeekMessageW is a
            // server call and the driver's events, every poll; with no raw
            // input in the queue it would find nothing.
            if !self.user.raw_input_queued() {
                return;
            }
            // SAFETY: PeekMessageW writes the MSG it is given; this
            // window's WM_INPUT alone is taken off its thread's queue (the
            // caller's: `Inbox` is not `Send`).
            let found = unsafe { raw::engine_peek_message_w(self.user.peek, message.as_mut_ptr().cast(), self.window.handle(), INPUT, INPUT, REMOVE) };
            if found == 0 {
                return;
            }
            let (wparam, lparam) = (message[2], message[3]);
            let packet = self.user.packet(lparam);
            // SAFETY: DefWindowProcA with the message as it was taken: the
            // system frees a WM_INPUT's data there.
            unsafe { raw::engine_def_window_proc_a(self.user.default, self.window.handle(), INPUT, wparam, lparam) };
            if let Some(packet) = packet {
                each(packet);
            }
        }
    }
}

/// The platform mouse of a site inside one of its functions.
fn platform(mouse: raw::Mouse) -> Option<(Window, Level)> {
    // SAFETY: the mouse of the running function (its lock held by it); the
    // vtable is read to check it is the platform mouse before the rest.
    let (window, exclusive) = unsafe {
        if *mouse.vtable() != raw::image::MOUSE_VTABLE {
            return None;
        }
        (*mouse.window(), *mouse.exclusive())
    };
    Some((Window::of(window)?, if exclusive != 0 { Level::Exclusive } else { Level::NonExclusive }))
}

/// `mouse.poll`: `mouse::execute` before its read of the device.
pub struct Polled<'c> {
    pub window: Window,
    pub level: Level,
    state: raw::DeviceState,
    site: PhantomData<&'c ()>,
}

impl<'c> Polled<'c> {
    pub fn at(ctx: &'c Context<'_>) -> Option<Polled<'c>> {
        use raw::site::mouse_poll as site;
        // SAFETY: the site is inside execute: ESI its mouse, the site's
        // ESP its frame, both alive for the hook.
        let (mouse, state) = unsafe { (site::mouse(ctx)?, site::frame(ctx)?.state()) };
        let (window, level) = platform(mouse)?;
        Some(Polled { window, level, state, site: PhantomData })
    }

    /// The device's state is `sample`: what the site's `read` exit copies
    /// into the mouse, every byte of it written.
    pub fn read(self, sample: Sample) {
        let held = |button: u32| if sample.held.0 >> button & 1 != 0 { 0x80u32 << (8 * (button % 4)) } else { 0 };
        // SAFETY: the frame's DIMOUSESTATE2, execute's local for the read
        // (at): this hook's thread alone, the function still running.
        unsafe {
            *self.state.x() = sample.x;
            *self.state.y() = sample.y;
            *self.state.wheel() = sample.wheel;
            *self.state.buttons() = held(0) | held(1) | held(2) | held(3);
            *self.state.more_buttons() = held(4);
        }
    }
}

/// `mouse.level` and `mouse.activate`: the engine about to ask DirectInput
/// for the device, at the level its flag says.
pub struct Asked {
    pub window: Window,
    pub level: Level,
}

impl Asked {
    /// At `mouse.level`: set_exclusive with its flag kept.
    pub fn at_level(ctx: &Context<'_>) -> Option<Asked> {
        // SAFETY: the site is inside set_exclusive: ESI its mouse.
        let (window, level) = platform(unsafe { raw::site::mouse_level::mouse(ctx) }?)?;
        Some(Asked { window, level })
    }

    /// At `mouse.activate`: on_activate.
    pub fn at_activate(ctx: &Context<'_>) -> Option<Asked> {
        // SAFETY: the site is inside on_activate: ECX its mouse.
        let (window, level) = platform(unsafe { raw::site::mouse_activate::mouse(ctx) }?)?;
        Some(Asked { window, level })
    }
}

/// Whether a match draws a cursor of its own where the system's is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchCursor {
    Hidden,
    Shown,
}

/// What the game says of a match's cursor: the three bytes [`MatchCursor`]
/// is made of, read once (the patches' log names them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchView {
    /// The game world the active scene (world +D4h).
    pub active: bool,
    /// The hud's cursor shown (hud +2DCh).
    pub hud: bool,
    /// The main menu shown (+44h).
    pub menu: bool,
}

impl MatchView {
    /// The game's now. The one reader of the system's cursor is
    /// `mouse_helper::get_cursor_position` (0x25E4B0, the exe's only call
    /// of GetCursorPos), from the game world's `on_mouse_move` (0x25D0E0).
    /// That takes a move while the hud's cursor is shown (`show_cursor`
    /// 0x23A930, hud +2DCh: the kits, patch 86's Tab list, the replay
    /// controls), and the main menu's `on_mouse_move` (0x2017A0) gives it
    /// every move while the menu is shown over the world (+44h). Either
    /// counts while the game world is the active scene (+D4h): the lobby's
    /// and the login's cursors move by the mouse's counts (0x26D090).
    pub fn now(_: &Thread) -> MatchView {
        let game = raw::image::game();
        // SAFETY: the game is a static object of the image (all 0 before
        // game::game: nothing shown), its world, hud and menu inside it;
        // bytes the game's logic thread writes, the caller's (the mouse's
        // poll and set_exclusive run there).
        unsafe {
            let world = game.world();
            MatchView { active: *world.active() != 0, hud: *world.ui().cursor_shown() != 0, menu: *game.options().shown() != 0 }
        }
    }

    pub fn cursor(self) -> MatchCursor {
        if self.active && (self.hud || self.menu) { MatchCursor::Shown } else { MatchCursor::Hidden }
    }
}

/// `window.unhandled` at a change of the game's window's keyboard focus:
/// WM_KILLFOCUS before another window has the keyboard, WM_SETFOCUS when
/// the window has it again (message_processor passes both to
/// DefWindowProcA, its table's 0x18444).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Lost,
    Gained,
}

impl Focus {
    /// None for another message.
    pub fn at(ctx: &Context<'_>) -> Option<Focus> {
        // SAFETY: the site is inside message_processor: EDI the message, a value.
        match unsafe { raw::site::window_unhandled::message(ctx) } {
            FOCUS_LOST => Some(Focus::Lost),
            FOCUS_GAINED => Some(Focus::Gained),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec;
    use std::vec::Vec;

    /// A RAWINPUT of a mouse: its flags, button flags and data, lLastX, lLastY.
    fn input(flags: u16, buttons: u16, data: u16, x: i32, y: i32) -> [u8; PACKET_SIZE] {
        let mut bytes = [0u8; PACKET_SIZE];
        bytes[4..8].copy_from_slice(&(PACKET_SIZE as u32).to_le_bytes());
        bytes[16..18].copy_from_slice(&flags.to_le_bytes());
        bytes[20..22].copy_from_slice(&buttons.to_le_bytes());
        bytes[22..24].copy_from_slice(&data.to_le_bytes());
        bytes[28..32].copy_from_slice(&x.to_le_bytes());
        bytes[32..36].copy_from_slice(&y.to_le_bytes());
        bytes
    }

    fn no_screen(_: bool) -> (i32, i32) {
        panic!("a relative packet asks for no screen")
    }

    #[test]
    fn a_packet_is_its_motion_buttons_and_wheel() {
        // left down, right up, the wheel a notch towards the player
        let packet = Packet::of(&input(0, 0x1 | 0x8 | 0x400, (-120i16) as u16, -3, 7), no_screen).unwrap();
        assert_eq!(packet.motion, Motion::By { x: -3, y: 7 });
        assert_eq!((packet.pressed, packet.released), (Buttons::of(0b00001), Buttons::of(0b00010)));
        assert_eq!(packet.wheel, -120);
        // the fifth button down; button data without the wheel's flag is not a turn
        let packet = Packet::of(&input(0, 0x100, 120, 0, 0), no_screen).unwrap();
        assert_eq!((packet.pressed, packet.wheel), (Buttons::of(0b10000), 0));
    }

    #[test]
    fn a_pointers_place_is_a_pixel_of_its_screen() {
        let screen = |desktop: bool| if desktop { (3840, 1080) } else { (1920, 1080) };
        let packet = Packet::of(&input(1, 0, 0, 65535, 32767), screen).unwrap();
        assert_eq!(packet.motion, Motion::To { x: 1920, y: 539 });
        let packet = Packet::of(&input(1 | 2, 0, 0, 65535, 0), screen).unwrap();
        assert_eq!(packet.motion, Motion::To { x: 3840, y: 0 });
    }

    /// `bytes` as GetRawInputBuffer writes them in WOW64: the header's
    /// handle and wParam 8 bytes each, the rest 8 bytes on.
    fn wow64(bytes: [u8; PACKET_SIZE]) -> [u8; WOW64_SIZE] {
        let mut out = [0u8; WOW64_SIZE];
        out[..4].copy_from_slice(&bytes[..4]);
        out[4..8].copy_from_slice(&(WOW64_SIZE as u32).to_le_bytes());
        out[8..16].copy_from_slice(&[0xAA; 8]); // hDevice
        out[16..24].copy_from_slice(&[0xBB; 8]); // wParam
        out[24..].copy_from_slice(&bytes[16..]);
        out
    }

    fn walked(block: &[u8], count: u32) -> (Vec<Packet>, Result<(), Unknown>) {
        let mut out = Vec::new();
        let done = records(block, count, |bytes| out.push(Packet::of(&bytes, no_screen).unwrap()));
        (out, done.map(|_| ()))
    }

    #[test]
    fn a_buffers_records_are_the_packets_of_either_layout() {
        let packets = [input(0, 0x1, 0, 3, -2), input(0, 0x400, 120, -1, 9), input(0, 0x2, 0, 0, 0)];
        let expect: Vec<Packet> = packets.iter().map(|bytes| Packet::of(bytes, no_screen).unwrap()).collect();
        let native: Vec<u8> = packets.iter().flatten().copied().collect();
        assert_eq!(walked(&native, 3), (expect.clone(), Ok(())));
        let wide: Vec<u8> = packets.iter().flat_map(|bytes| wow64(*bytes)).collect();
        assert_eq!(walked(&wide, 3), (expect.clone(), Ok(())));
        // another device's record (a WOW64 keyboard's 40 bytes) is stepped over
        let mut keyboard = [0u8; 40];
        keyboard[0] = 1;
        keyboard[4] = 40;
        let mixed: Vec<u8> = [&wide[..48], &keyboard[..], &wide[48..]].concat();
        assert_eq!(walked(&mixed, 4), (expect, Ok(())));
    }

    #[test]
    fn a_walk_answers_the_bytes_its_records_took() {
        let packet = input(0, 0, 0, 1, 1);
        let wide: Vec<u8> = (0..85).flat_map(|_| wow64(packet)).chain([0u8; 16]).collect();
        assert_eq!((wide.len(), records(&wide, 85, |_| ())), (4096, Ok(4080)), "a full block: no room for one more");
        assert_eq!(records(&wide, 84, |_| ()), Ok(4032), "room for one more: the queue had no more");
    }

    #[test]
    fn a_record_of_neither_layout_stops_the_walk() {
        let first = input(0, 0, 0, 1, 1);
        let mut odd = input(0, 0, 0, 2, 2);
        odd[4] = 44; // a mouse's record of 44 bytes
        let block: Vec<u8> = [first, odd, first].iter().flatten().copied().collect();
        let (taken, done) = walked(&block, 3);
        assert_eq!((taken.len(), done), (1, Err(Unknown::Record { at: PACKET_SIZE, kind: 0, size: 44 })));
        // a count past the block's bytes
        assert_eq!(walked(&block[..40], 2), (vec![Packet::of(&first, no_screen).unwrap()], Err(Unknown::PastBlock { at: 40 })));
        // a record of no size
        assert_eq!(walked(&[0u8; 16], 1).1, Err(Unknown::Record { at: 0, kind: 0, size: 0 }));
    }

    #[test]
    fn another_devices_input_is_no_packet() {
        let mut keyboard = input(0, 0, 0, 1, 1);
        keyboard[0] = 1; // RIM_TYPEKEYBOARD
        assert_eq!(Packet::of(&keyboard, no_screen), None);
    }

    #[test]
    fn a_clip_is_ours_within_the_screens_rounding() {
        let held = Rect::of(100, 50, 2020, 1130);
        assert!(held.is(held));
        assert!(Rect::of(99, 50, 2021, 1131).is(held), "a pixel off");
        assert!(!Rect::of(110, 50, 2030, 1130).is(held), "another place");
        assert!(!Rect::of(0, 0, 2560, 1440).is(held), "the desktop");
        // what ClipCursor could make of a clip: cut to the screen, rounded
        assert!(Rect::of(700, 50, 2560, 1130).made_of(Rect::of(700, 50, 2620, 1130)));
        assert!(Rect::of(2400, 1350, 2404, 1354).made_of(Rect::pixel(2400, 1350)), "a pixel on a screen scaled 350 %");
        assert!(!Rect::of(0, 0, 2560, 1440).made_of(Rect::pixel(1060, 590)), "refused: the desktop");
        assert!(!Rect::of(0, 0, 800, 600).made_of(held), "another program's");
    }

    #[test]
    fn buttons_hold_until_released() {
        let held = Buttons::NONE.after(Buttons::of(0b101), Buttons::NONE);
        assert_eq!(held, Buttons::of(0b101));
        assert_eq!(held.after(Buttons::of(0b010), Buttons::of(0b001)), Buttons::of(0b110));
    }
}
