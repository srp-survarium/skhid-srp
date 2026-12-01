//! The mouse by Windows' raw input (patch 270, docs/notes/raw-mouse.md).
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
//! - [`Message`] (`window.unhandled`): the window's WM_INPUT, a [`Packet`]
//!   of the mouse, and its WM_KILLFOCUS;
//! - [`User32`]: the system's side, raw input and the cursor's clip.

use core::ffi::{CStr, c_void};
use core::marker::PhantomData;
use core::num::NonZeroU32;
use core::ptr::{NonNull, null};

use super::mouse_device::Level;
use super::{Context, Thread};
use crate::raw;

/// The window loses the keyboard focus (WM_KILLFOCUS).
pub const FOCUS_LOST: u32 = 0x08;
/// Raw input for the window (WM_INPUT).
pub const INPUT: u32 = 0xFF;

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
    /// The one pixel at (`x`, `y`).
    pub const fn pixel(x: i32, y: i32) -> Rect {
        Rect { left: x, top: y, right: x.wrapping_add(1), bottom: y.wrapping_add(1) }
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
    foreground: NonNull<c_void>,
    client_rect: NonNull<c_void>,
    to_screen: NonNull<c_void>,
    clip: NonNull<c_void>,
    get_clip: NonNull<c_void>,
    metrics: NonNull<c_void>,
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
            foreground: export(c"GetForegroundWindow")?,
            client_rect: export(c"GetClientRect")?,
            to_screen: export(c"ClientToScreen")?,
            clip: export(c"ClipCursor")?,
            get_clip: export(c"GetClipCursor")?,
            metrics: export(c"GetSystemMetrics")?,
        })
    }

    /// Asks for the mouse's raw input as WM_INPUT to `window` while it is
    /// in front; the mouse's own messages and the cursor stay as they are.
    /// The system's error number when it refuses.
    pub fn register(self, window: Window) -> Result<(), u32> {
        // RAWINPUTDEVICE: the generic desktop page's mouse, no flags.
        #[repr(C)]
        struct Device {
            page: u16,
            usage: u16,
            flags: u32,
            target: *mut c_void,
        }
        let device = Device { page: 1, usage: 2, flags: 0, target: window.handle() };
        // SAFETY: RegisterRawInputDevices with one device of ours, read
        // during the call, and its size.
        let registered =
            unsafe { raw::engine_register_raw_input_devices(self.register, (&raw const device).cast(), 1, size_of::<Device>() as u32) };
        // SAFETY: kernel32's import, the calling thread's last error.
        if registered != 0 { Ok(()) } else { Err(unsafe { (raw::engine_get_last_error)() }) }
    }

    /// The window in front, if any.
    pub fn front(self) -> Option<Window> {
        // SAFETY: GetForegroundWindow takes nothing; a handle or null.
        Window::of(unsafe { raw::engine_get_foreground_window(self.foreground) } as usize as u32)
    }

    /// The pixel of the screen at the middle of `window`'s client area;
    /// None for a window with none (minimized, gone).
    pub fn middle(self, window: Window) -> Option<Rect> {
        let mut client = Rect { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: GetClientRect writes the RECT it is given.
        if unsafe { raw::engine_get_client_rect(self.client_rect, window.handle(), (&raw mut client).cast()) } == 0 {
            return None;
        }
        if client.right <= 0 || client.bottom <= 0 {
            return None;
        }
        let mut point = [client.right / 2, client.bottom / 2];
        // SAFETY: ClientToScreen reads and writes the POINT it is given.
        if unsafe { raw::engine_client_to_screen(self.to_screen, window.handle(), point.as_mut_ptr().cast()) } == 0 {
            return None;
        }
        Some(Rect::pixel(point[0], point[1]))
    }

    /// Where the cursor is kept now (the whole desktop when nowhere).
    pub fn clip(self) -> Option<Rect> {
        let mut rect = Rect { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: GetClipCursor writes the RECT it is given.
        (unsafe { raw::engine_get_clip_cursor(self.get_clip, (&raw mut rect).cast()) } != 0).then_some(rect)
    }

    /// Keeps the cursor in `rect`, or anywhere (None).
    pub fn confine(self, rect: Option<Rect>) {
        let rect = rect.as_ref().map_or(null(), |rect| (rect as *const Rect).cast());
        // SAFETY: ClipCursor reads the RECT during the call, or takes null.
        unsafe { raw::engine_clip_cursor(self.clip, rect) };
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
        Packet::of(&bytes, |desktop| {
            // SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN; SM_CXSCREEN, SM_CYSCREEN.
            let (wide, high) = if desktop { (78, 79) } else { (0, 1) };
            // SAFETY: GetSystemMetrics takes a number and answers one.
            unsafe { (raw::engine_get_system_metrics(self.metrics, wide) as i32, raw::engine_get_system_metrics(self.metrics, high) as i32) }
        })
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

/// `window.unhandled`: a message the window procedure passes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    /// WM_INPUT: raw input, by its handle.
    Input(RawInput),
    /// WM_KILLFOCUS.
    FocusLost,
}

/// A WM_INPUT's handle (an HRAWINPUT), good for its message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawInput(u32);

impl Message {
    /// None for a message that is neither.
    pub fn at(ctx: &Context<'_>) -> Option<Message> {
        use raw::site::window_unhandled as site;
        // SAFETY: the site is inside message_processor with its three
        // registers pushed: EDI the message, the site's ESP its frame, on
        // the window's thread; the lParam is a value, read once.
        let (message, lparam) = unsafe { (site::message(ctx), *site::frame(ctx)?.lparam()) };
        match message {
            INPUT => Some(Message::Input(RawInput(lparam))),
            FOCUS_LOST => Some(Message::FocusLost),
            _ => None,
        }
    }
}

impl RawInput {
    /// The mouse's packet; None for another device's input.
    pub fn packet(self, user: User32) -> Option<Packet> {
        user.packet(self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn another_devices_input_is_no_packet() {
        let mut keyboard = input(0, 0, 0, 1, 1);
        keyboard[0] = 1; // RIM_TYPEKEYBOARD
        assert_eq!(Packet::of(&keyboard, no_screen), None);
    }

    #[test]
    fn buttons_hold_until_released() {
        let held = Buttons::NONE.after(Buttons::of(0b101), Buttons::NONE);
        assert_eq!(held, Buttons::of(0b101));
        assert_eq!(held.after(Buttons::of(0b010), Buttons::of(0b001)), Buttons::of(0b110));
    }
}
