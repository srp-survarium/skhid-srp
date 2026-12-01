//! Patch 270: the mouse read from Windows' raw input
//! (docs/notes/raw-mouse.md).
//!
//! The engine's mouse is a DirectInput device, exclusive in a match. Windows
//! gives the exclusive level to one window of the machine at a time and
//! refuses every other ask; the engine answers a refusal by asking again at
//! the next poll, with no input meanwhile, so a refused game has no mouse.
//!
//! With this patch the device is never asked for. The window gets the
//! mouse's raw input (WM_INPUT), which no other program can hold; the poll
//! hands the game what came since the poll before. Where the engine wanted
//! the exclusive level (a match), the cursor is kept at the middle of the
//! window while the game is in front, as DirectInput kept it still; in the
//! menus it is free, and the game's own cursor follows it as before.
//!
//! When Windows refuses raw input, the engine's DirectInput code runs as it
//! did (patch 202's lines then say what the device answers).

#![forbid(unsafe_code)]

use crate::vostok::log::{Piece::*, line};
use crate::vostok::mouse_device::Level;
use crate::vostok::raw_mouse::{Asked, Buttons, FOCUS_LOST, INPUT, Message, Motion, Packet, Polled, Rect, Sample, User32, Window};
use crate::vostok::{Context, Flow, Lock, NoExit, RawMouseOnActivateExit, RawMouseOnLevelExit, RawMouseOnPollExit, Thread};

/// The messages `window.unhandled`'s entry calls [`on_message`] for.
pub const MESSAGES: [u32; 2] = [FOCUS_LOST, INPUT];

/// The mouse's input since the last poll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pending {
    /// The movement and the wheel since the poll, the buttons held now.
    sample: Sample,
    /// Where a pointer that tells its place was last.
    place: Option<(i32, i32)>,
}

impl Pending {
    pub const NONE: Pending = Pending { sample: Sample { x: 0, y: 0, wheel: 0, held: Buttons::NONE }, place: None };

    /// With `packet` taken in. A pointer's first place moves nothing.
    pub fn with(self, packet: Packet) -> Pending {
        let (x, y, place) = match (packet.motion, self.place) {
            (Motion::By { x, y }, _) => (x, y, None),
            (Motion::To { x, y }, Some((from_x, from_y))) => (x.wrapping_sub(from_x), y.wrapping_sub(from_y), Some((x, y))),
            (Motion::To { x, y }, None) => (0, 0, Some((x, y))),
        };
        let sample = Sample {
            x: self.sample.x.wrapping_add(x),
            y: self.sample.y.wrapping_add(y),
            wheel: self.sample.wheel.wrapping_add(packet.wheel),
            held: self.sample.held.after(packet.pressed, packet.released),
        };
        Pending { sample, place }
    }

    /// A poll: what it hands the game, and what is left (the buttons held).
    pub fn polled(self) -> (Pending, Sample) {
        (Pending { sample: Sample { x: 0, y: 0, wheel: 0, held: self.sample.held }, place: self.place }, self.sample)
    }
}

/// Where the patch keeps the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Free,
    /// In this rectangle, the system told so.
    Kept(Rect),
}

/// What to tell the system about the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clip {
    To(Rect),
    Off,
}

impl Cursor {
    /// The cursor `wanted` in a rectangle (None: anywhere), `now` where the
    /// system keeps it. The system is told only what it does not have: a
    /// clip another program set after ours is left alone.
    pub fn then(self, wanted: Option<Rect>, now: impl FnOnce() -> Option<Rect>) -> (Cursor, Option<Clip>) {
        match (self, wanted) {
            (_, Some(rect)) => (Cursor::Kept(rect), (now() != Some(rect)).then_some(Clip::To(rect))),
            (Cursor::Kept(ours), None) => (Cursor::Free, (now() == Some(ours)).then_some(Clip::Off)),
            (Cursor::Free, None) => (Cursor::Free, None),
        }
    }
}

/// The mouse by raw input.
#[derive(Clone, Copy)]
struct Raw {
    user: User32,
    pending: Pending,
    cursor: Cursor,
}

impl Raw {
    fn keep(&mut self, wanted: Option<Rect>) {
        let user = self.user;
        let (cursor, clip) = self.cursor.then(wanted, || user.clip());
        self.cursor = cursor;
        match clip {
            Some(Clip::To(rect)) => user.confine(Some(rect)),
            Some(Clip::Off) => user.confine(None),
            None => {}
        }
    }

    /// The cursor where `level` wants it: at the window's middle for the
    /// exclusive one while the window is in front, else free. Says whether
    /// the window is in front.
    fn hold(&mut self, window: Window, level: Level) -> bool {
        let front = self.user.front() == Some(window);
        let wanted = if front && level == Level::Exclusive { self.user.middle(window) } else { None };
        self.keep(wanted);
        front
    }
}

/// Where the game's mouse input comes from.
#[derive(Clone, Copy)]
enum Source {
    /// Not asked yet: the first hook of the mouse asks.
    Untried,
    Raw(Raw),
    /// Windows refused raw input: the engine's own device.
    DirectInput,
}

static MOUSE: Lock<Source> = Lock::new(Source::Untried);

impl Source {
    /// The raw mouse, asked for at the first call (`window` the mouse's).
    fn device(&mut self, thread: &Thread, window: Window) -> Option<&mut Raw> {
        if let Source::Untried = self {
            *self = match User32::find(thread).map(|user| (user, user.register(window))) {
                Some((user, Ok(()))) => {
                    line(&[Text("raw_mouse: the mouse is read from WM_INPUT")]);
                    Source::Raw(Raw { user, pending: Pending::NONE, cursor: Cursor::Free })
                }
                Some((_, Err(error))) => {
                    line(&[Text("raw_mouse: RegisterRawInputDevices refused, error "), Dec(error), Text(": the mouse is DirectInput's")]);
                    Source::DirectInput
                }
                None => {
                    line(&[Text("raw_mouse: user32 lacks a function of raw input: the mouse is DirectInput's")]);
                    Source::DirectInput
                }
            };
        }
        match self {
            Source::Raw(device) => Some(device),
            Source::Untried | Source::DirectInput => None,
        }
    }
}

/// The poll: the input since the last one, none of it while another window
/// is in front (a button's release goes to that window: none stays held).
pub fn on_poll(ctx: &mut Context<'_>) -> Flow<RawMouseOnPollExit> {
    let Some(poll) = Polled::at(ctx) else { return Flow::Continue };
    let sample = MOUSE.with(ctx.thread(), |mouse| {
        let device = mouse.device(ctx.thread(), poll.window)?;
        if !device.hold(poll.window, poll.level) {
            device.pending = Pending::NONE;
        }
        let (pending, sample) = device.pending.polled();
        device.pending = pending;
        Some(sample)
    });
    match sample {
        Some(sample) => {
            poll.read(sample);
            Flow::Exit(RawMouseOnPollExit::Read)
        }
        None => Flow::Continue,
    }
}

/// set_exclusive: the cursor follows the new level at once (the game may
/// place the cursor right after it frees it).
pub fn on_level(ctx: &mut Context<'_>) -> Flow<RawMouseOnLevelExit> {
    let Some(asked) = Asked::at_level(ctx) else { return Flow::Continue };
    let ours = MOUSE.with(ctx.thread(), |mouse| mouse.device(ctx.thread(), asked.window).map(|device| device.hold(asked.window, asked.level)));
    if ours.is_some() { Flow::Exit(RawMouseOnLevelExit::Set) } else { Flow::Continue }
}

/// on_activate: no Acquire for a mouse that is raw input's.
pub fn on_activate(ctx: &mut Context<'_>) -> Flow<RawMouseOnActivateExit> {
    let Some(asked) = Asked::at_activate(ctx) else { return Flow::Continue };
    let ours = MOUSE.with(ctx.thread(), |mouse| mouse.device(ctx.thread(), asked.window).is_some());
    if ours { Flow::Exit(RawMouseOnActivateExit::Active) } else { Flow::Continue }
}

/// The window's WM_INPUT (a packet of the mouse) and WM_KILLFOCUS (the
/// cursor freed before another window has the keyboard).
pub fn on_message(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(message) = Message::at(ctx) else { return Flow::Continue };
    MOUSE.with(ctx.thread(), |mouse| {
        let Source::Raw(device) = mouse else { return };
        match message {
            Message::Input(input) => {
                if let Some(packet) = input.packet(device.user) {
                    device.pending = device.pending.with(packet);
                }
            }
            Message::FocusLost => {
                device.keep(None);
                device.pending = Pending::NONE;
            }
        }
    });
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(x: i32, y: i32) -> Packet {
        Packet { motion: Motion::By { x, y }, pressed: Buttons::NONE, released: Buttons::NONE, wheel: 0 }
    }

    #[test]
    fn a_poll_takes_the_movement_and_leaves_the_buttons() {
        let left = Buttons::of(1);
        let press = Packet { pressed: left, wheel: 120, ..moved(2, -1) };
        let pending = Pending::NONE.with(moved(3, 4)).with(press);
        let (left_over, sample) = pending.polled();
        assert_eq!(sample, Sample { x: 5, y: 3, wheel: 120, held: left });
        let (left_over, sample) = left_over.polled();
        assert_eq!(sample, Sample { x: 0, y: 0, wheel: 0, held: left });
        let release = Packet { released: left, ..moved(0, 0) };
        assert_eq!(left_over.with(release).polled().1.held, Buttons::NONE);
    }

    #[test]
    fn a_pointers_places_are_the_movement_between_them() {
        let at = |x, y| Packet { motion: Motion::To { x, y }, ..moved(0, 0) };
        let pending = Pending::NONE.with(at(100, 100));
        assert_eq!(pending.polled().1, Sample::default(), "the first place moves nothing");
        let (_, sample) = pending.with(at(110, 95)).with(at(111, 95)).polled();
        assert_eq!((sample.x, sample.y), (11, -5));
    }

    #[test]
    fn the_system_is_told_only_what_it_does_not_have() {
        let (middle, other) = (Rect::pixel(960, 540), Rect::pixel(1, 1));
        let desktop = || -> Option<Rect> { None };
        // kept: told once, then only when the system lost it
        assert_eq!(Cursor::Free.then(Some(middle), desktop), (Cursor::Kept(middle), Some(Clip::To(middle))));
        assert_eq!(Cursor::Kept(middle).then(Some(middle), || Some(middle)), (Cursor::Kept(middle), None));
        assert_eq!(Cursor::Kept(middle).then(Some(middle), desktop), (Cursor::Kept(middle), Some(Clip::To(middle))));
        // the window moved
        assert_eq!(Cursor::Kept(middle).then(Some(other), || Some(middle)), (Cursor::Kept(other), Some(Clip::To(other))));
        // freed: only a clip that is still ours is taken off
        assert_eq!(Cursor::Kept(middle).then(None, || Some(middle)), (Cursor::Free, Some(Clip::Off)));
        assert_eq!(Cursor::Kept(middle).then(None, || Some(other)), (Cursor::Free, None));
        assert_eq!(Cursor::Free.then(None, || panic!("a free cursor asks nothing")), (Cursor::Free, None));
    }
}
