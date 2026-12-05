//! Patch 271: the mouse read from Windows' raw input
//! (docs/notes/raw-mouse.md).
//!
//! The engine's mouse is a DirectInput device, exclusive wherever the game
//! moves its own cursor. Windows gives the exclusive level to one window of
//! the machine at a time and refuses every other ask; the engine answers a
//! refusal by asking again at the next poll, with no input meanwhile, so a
//! refused game has no mouse.
//!
//! With this patch the device is never asked for. The mouse's raw input,
//! which no other program can hold, is posted to a window of the polling
//! thread's own, and every poll takes all of it that has come: as fresh as
//! the device's state was. Where the engine wanted the exclusive level and
//! the game is in front, no click leaves the game: the cursor is kept on the
//! middle pixel of the window's client area, or in that area while a match
//! draws a cursor of its own where the system's is (its menu, the kits, the
//! Tab list), which the mouse then moves as under DirectInput. Elsewhere it
//! is free, and the game's own cursor follows it as before.
//!
//! When Windows refuses raw input, the engine's DirectInput code runs as it
//! did (patch 202's lines then say what the device answers).

#![forbid(unsafe_code)]

use crate::vostok::display::CursorSet;
use crate::vostok::log::{Piece, Piece::*, line};
use crate::vostok::mouse_device::Level;
use crate::vostok::raw_mouse::{
    Asked, Buttons, FOCUS_GAINED, FOCUS_LOST, Fallback, Focus, Inbox, MatchCursor, MatchView, Motion, Packet, Polled, Rect, Refused, Sample, Unknown, User32,
    Window,
};
use crate::vostok::{Context, Flow, Lock, NoExit, RawMouseOnActivateExit, RawMouseOnLevelExit, RawMouseOnPollExit, Thread, ThreadBound};

/// The message `window.unhandled`'s entry calls [`on_message`] for.
pub const MESSAGES: [u32; 2] = [FOCUS_LOST, FOCUS_GAINED];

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

/// Where the cursor is wanted while the game's window is in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// Anywhere: the non-exclusive level (the login and the lobby in a
    /// window, whose cursor is the system's).
    Free,
    /// On the client area's middle pixel: the exclusive level with no
    /// cursor of the match's own (play; the login and the lobby in
    /// fullscreen, whose cursor moves by the mouse's counts).
    Pinned,
    /// In the client area: the exclusive level while a match draws its
    /// cursor where the system's is.
    Confined,
}

impl Wanted {
    /// For the level the engine wants and the match's cursor, asked only
    /// for the exclusive level.
    pub fn of(level: Level, cursor: impl FnOnce() -> MatchCursor) -> Wanted {
        match level {
            Level::Exclusive => match cursor() {
                MatchCursor::Hidden => Wanted::Pinned,
                MatchCursor::Shown => Wanted::Confined,
            },
            Level::NonExclusive => Wanted::Free,
        }
    }
}

/// Where the patch keeps the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Free,
    /// In the rectangle `asked`, which the system holds as `held` (cut to
    /// its screen, rounded by its scale), the system told so.
    Kept { asked: Rect, held: Rect },
}

/// What to tell the system about the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clip {
    To(Rect),
    Off,
}

impl Cursor {
    /// The cursor `wanted` in a rectangle (None: anywhere), `now` where the
    /// system keeps it: what to tell it. It is told only what it does not
    /// have; a cursor of ours is freed while the system still holds it so,
    /// and another clip (another program's, set since) is left alone.
    pub fn then(self, wanted: Option<Rect>, now: impl Fn() -> Option<Rect>) -> Option<Clip> {
        let holds = |held: Rect| now().is_some_and(|now| now.is(held));
        match (self, wanted) {
            (Cursor::Kept { asked, held }, Some(rect)) if asked == rect && holds(held) => None,
            (_, Some(rect)) => Some(Clip::To(rect)),
            (Cursor::Kept { held, .. }, None) => holds(held).then_some(Clip::Off),
            (Cursor::Free, None) => None,
        }
    }
}

/// What the log last said of the game's window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seen {
    Never,
    InFront,
    Behind,
}

/// The mouse by raw input.
struct Raw {
    user: User32,
    /// Where its packets come, the polling thread's.
    inbox: ThreadBound<Inbox>,
    pending: Pending,
    cursor: Cursor,
    seen: Seen,
    /// The packets taken so far, for the log.
    packets: u32,
    /// Where the cursor was last wanted with the game in front, for the log.
    wanted: Option<Wanted>,
    /// The buttons the last poll handed the game, for the log.
    handed: Buttons,
    /// The cursor's lines written so far (at most [`NOTES`] a run).
    notes: u32,
}

/// The most lines a run writes of where the cursor is wanted, of a clip
/// told again and of the game putting the cursor: a flicker cannot flood the
/// log, and a report's first minutes are in it.
const NOTES: u32 = 40;

impl Raw {
    /// One of the cursor's lines, while the run has some left.
    fn note(&mut self, pieces: &[Piece<'_>]) {
        if self.notes < NOTES {
            self.notes += 1;
            line(pieces);
            if self.notes == NOTES {
                line(&[Text("raw_mouse: no more lines of the cursor this run")]);
            }
        }
    }

    /// The system told what `wanted` asks. A clip the system refused leaves
    /// it and the state as they were (asked again at the next poll); a clip
    /// told is ours only when it is what the system could make of it.
    fn keep(&mut self, wanted: Option<Rect>) {
        let user = self.user;
        let was = self.cursor;
        self.cursor = match was.then(wanted, || user.clip()) {
            Some(Clip::To(asked)) if user.confine(Some(asked)) => {
                if let Cursor::Kept { asked: before, .. } = was
                    && before == asked
                {
                    self.note(&[Text("raw_mouse: the system lost the clip: told again")]);
                }
                match user.clip() {
                    Some(held) if held.made_of(asked) => Cursor::Kept { asked, held },
                    _ => Cursor::Free,
                }
            }
            Some(Clip::Off) if user.confine(None) => Cursor::Free,
            Some(Clip::To(_) | Clip::Off) => was,
            None if wanted.is_none() => Cursor::Free,
            None => was,
        };
    }

    /// A line when where the cursor is wanted changed, with what made it.
    fn tell(&mut self, wanted: Wanted, view: Option<MatchView>) {
        if self.wanted == Some(wanted) {
            return;
        }
        self.wanted = Some(wanted);
        let what = match wanted {
            Wanted::Free => "raw_mouse: the cursor free (the non-exclusive level)",
            Wanted::Pinned => "raw_mouse: the cursor pinned at the middle",
            Wanted::Confined => "raw_mouse: the cursor confined to the window",
        };
        match view {
            Some(view) => self.note(&[
                Text(what),
                Text(" (world active "),
                Dec(view.active.into()),
                Text(", hud cursor "),
                Dec(view.hud.into()),
                Text(", menu "),
                Dec(view.menu.into()),
                Text(")"),
            ]),
            None => self.note(&[Text(what)]),
        }
    }

    /// The cursor where `level` and the match want it ([`Wanted`]) while
    /// the window is in front. With another window in front the system's
    /// clip is left alone: Windows drops a clip when the window in front
    /// changes, WM_KILLFOCUS frees ours ([`on_message`]), and a clip the
    /// same as ours then is another program's. Says whether the window is
    /// in front, and writes a line when that changed: a mouse that does
    /// nothing with another window in front is in the log.
    fn hold(&mut self, thread: &Thread, window: Window, level: Level) -> bool {
        let front = self.user.front() == Some(window);
        let seen = if front { Seen::InFront } else { Seen::Behind };
        if seen != self.seen {
            self.seen = seen;
            if front {
                line(&[Text("raw_mouse: the game in front")]);
            } else {
                line(&[Text("raw_mouse: another window in front: no mouse input, "), Dec(self.packets), Text(" packets so far")]);
            }
        }
        if !front {
            return false;
        }
        let mut view = None;
        let want = Wanted::of(level, || {
            let now = MatchView::now(thread);
            view = Some(now);
            now.cursor()
        });
        self.tell(want, view);
        let wanted = match want {
            Wanted::Free => None,
            Wanted::Pinned => self.user.middle(window),
            Wanted::Confined => self.user.client(window),
        };
        self.keep(wanted);
        // a clip told as another window came in front: no poll would free it
        if self.user.front() != Some(window) {
            self.keep(None);
            return false;
        }
        true
    }

    /// Takes the packets that have come into `pending`. False on another
    /// thread than the inbox's, which cannot take them.
    fn take(&mut self, thread: &Thread) -> bool {
        let Some(inbox) = self.inbox.get(thread) else { return false };
        let (mut pending, mut packets) = (self.pending, 0u32);
        let fallback = inbox.take(|packet| {
            pending = pending.with(packet);
            packets = packets.saturating_add(1);
        });
        const AFTER: Piece = Text(": a WM_INPUT at a time from now on");
        match fallback {
            None => {}
            Some(Fallback::Refused { error }) => line(&[Text("raw_mouse: GetRawInputBuffer refused, error "), Dec(error), AFTER]),
            Some(Fallback::Unknown { unknown: Unknown::PastBlock { at }, count }) => line(&[
                Text("raw_mouse: GetRawInputBuffer's count of "),
                Dec(count),
                Text(" records goes past its block at offset "),
                Dec(at as u32),
                AFTER,
            ]),
            Some(Fallback::Unknown { unknown: Unknown::Record { at, kind, size }, count }) => line(&[
                Text("raw_mouse: GetRawInputBuffer wrote a record of neither layout, type "),
                Dec(kind),
                Text(" size "),
                Dec(size),
                Text(" at offset "),
                Dec(at as u32),
                Text(" of a block of "),
                Dec(count),
                Text(" records"),
                AFTER,
            ]),
        }
        if self.packets == 0 && packets != 0 {
            line(&[Text("raw_mouse: the first packet of the mouse")]);
        }
        self.packets = self.packets.saturating_add(packets);
        self.pending = pending;
        true
    }

    /// Lets go of everything that has come: the movement, the wheel and
    /// the buttons, as the device's state began anew at each Acquire.
    fn forget(&mut self, thread: &Thread) {
        self.take(thread);
        self.pending = Pending::NONE;
    }
}

/// Where the game's mouse input comes from.
enum Source {
    /// Not asked yet: the first hook of the mouse asks.
    Untried,
    Raw(Raw),
    /// Windows refused raw input: the engine's own device.
    DirectInput,
}

static MOUSE: Lock<Source> = Lock::new(Source::Untried);

impl Source {
    /// The raw mouse, asked for at the first call (`window` the mouse's,
    /// the game's): its inbox is the calling thread's, the one the engine's
    /// mouse runs on.
    fn device(&mut self, thread: &Thread, window: Window) -> Option<&mut Raw> {
        if let Source::Untried = self {
            *self = match User32::find(thread).map(|user| (user, user.open(thread, window))) {
                Some((user, Ok(inbox))) => {
                    line(&[Text("raw_mouse: the mouse is read from raw input")]);
                    Source::Raw(Raw {
                        user,
                        inbox,
                        pending: Pending::NONE,
                        cursor: Cursor::Free,
                        seen: Seen::Never,
                        packets: 0,
                        wanted: None,
                        handed: Buttons::NONE,
                        notes: 0,
                    })
                }
                Some((_, Err(Refused::Window(error)))) => {
                    line(&[Text("raw_mouse: no window for raw input, error "), Dec(error), Text(": the mouse is DirectInput's")]);
                    Source::DirectInput
                }
                Some((_, Err(Refused::Input(error)))) => {
                    line(&[Text("raw_mouse: RegisterRawInputDevices refused, error "), Dec(error), Text(": the mouse is DirectInput's")]);
                    Source::DirectInput
                }
                Some((_, Err(Refused::Pumped))) => {
                    line(&[Text("raw_mouse: the game on one core polls on its window's thread: the mouse is DirectInput's")]);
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

    /// A poll of the raw mouse: what it hands the game. None when the mouse
    /// is DirectInput's, which it also becomes when the poll runs on
    /// another thread than the inbox's (the engine polls where it asks).
    fn polled(&mut self, thread: &Thread, window: Window, level: Level) -> Option<Sample> {
        let device = self.device(thread, window)?;
        if !device.take(thread) {
            device.keep(None);
            line(&[Text("raw_mouse: polled on another thread than raw input was asked on: the mouse is DirectInput's")]);
            *self = Source::DirectInput;
            return None;
        }
        // a button's release goes to the window in front: none stays held
        if !device.hold(thread, window, level) {
            device.pending = Pending::NONE;
        }
        let (pending, sample) = device.pending.polled();
        device.pending = pending;
        // a button held while a match's cursor is shown is a click or a drag of the camera
        if sample.held != device.handed && device.wanted == Some(Wanted::Confined) {
            device.note(&[Text("raw_mouse: the buttons held with a match's cursor shown "), Hex(sample.held.bits().into())]);
        }
        device.handed = sample.held;
        Some(sample)
    }
}

/// The poll: the input since the last one, none of it while another window
/// is in front.
pub fn on_poll(ctx: &mut Context<'_>) -> Flow<RawMouseOnPollExit> {
    let Some(poll) = Polled::at(ctx) else { return Flow::Continue };
    match MOUSE.with(ctx.thread(), |mouse| mouse.polled(ctx.thread(), poll.window, poll.level)) {
        Some(sample) => {
            poll.read(sample);
            Flow::Exit(RawMouseOnPollExit::Read)
        }
        None => Flow::Continue,
    }
}

/// set_exclusive: the cursor follows the new level at once (the game may
/// place the cursor right after it frees it), and what came before it is
/// let go, as the device's Unacquire and Acquire let it go.
pub fn on_level(ctx: &mut Context<'_>) -> Flow<RawMouseOnLevelExit> {
    let Some(asked) = Asked::at_level(ctx) else { return Flow::Continue };
    let ours = MOUSE.with(ctx.thread(), |mouse| {
        let device = mouse.device(ctx.thread(), asked.window)?;
        device.forget(ctx.thread());
        device.hold(ctx.thread(), asked.window, asked.level);
        Some(())
    });
    if ours.is_some() { Flow::Exit(RawMouseOnLevelExit::Set) } else { Flow::Continue }
}

/// on_activate: no Acquire for a mouse that is raw input's; what came while
/// the input was off is let go.
pub fn on_activate(ctx: &mut Context<'_>) -> Flow<RawMouseOnActivateExit> {
    let Some(asked) = Asked::at_activate(ctx) else { return Flow::Continue };
    let ours = MOUSE.with(ctx.thread(), |mouse| mouse.device(ctx.thread(), asked.window).map(|device| device.forget(ctx.thread())));
    if ours.is_some() { Flow::Exit(RawMouseOnActivateExit::Active) } else { Flow::Continue }
}

/// mouse_helper::set_cursor_position (0x29A680): the game puts the system's
/// cursor (show_cursor's centring, a drag's end, the lobby camera's), in
/// the cursor's lines of the log.
pub fn on_cursor_set(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(point) = CursorSet::at(ctx).map(|set| set.point()) else { return Flow::Continue };
    MOUSE.with(ctx.thread(), |mouse| {
        if let Source::Raw(device) = mouse {
            // the point in the window, its corner 0,0 (past it: the game's own clamp)
            let at = |v: i32| v.clamp(0, i32::MAX) as u32;
            device.note(&[Text("raw_mouse: the game put the cursor at "), Dec(at(point.x)), Text(","), Dec(at(point.y))]);
        }
    });
    Flow::Continue
}

/// The game's window's WM_KILLFOCUS and WM_SETFOCUS, on the main thread.
/// At a loss the cursor is freed before another window has the keyboard; at
/// both the buttons are let go: a release can go to another window, and a
/// focus can leave and come back with no other window in front that a poll
/// would see (another program's window under Wine's Wayland driver), as the
/// device's state began anew at each Acquire.
pub fn on_message(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(focus) = Focus::at(ctx) {
        MOUSE.with(ctx.thread(), |mouse| {
            if let Source::Raw(device) = mouse {
                if focus == Focus::Lost {
                    device.keep(None);
                }
                device.pending = Pending::NONE;
            }
        });
    }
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
    fn the_cursor_is_pinned_while_playing_and_confined_while_a_match_shows_one() {
        let never = || -> MatchCursor { panic!("asked only for the exclusive level") };
        assert_eq!(Wanted::of(Level::Exclusive, || MatchCursor::Hidden), Wanted::Pinned);
        assert_eq!(Wanted::of(Level::Exclusive, || MatchCursor::Shown), Wanted::Confined);
        assert_eq!(Wanted::of(Level::NonExclusive, never), Wanted::Free);
    }

    #[test]
    fn the_system_is_told_only_what_it_does_not_have() {
        let (client, moved) = (Rect::of(100, 50, 2020, 1130), Rect::of(700, 50, 2620, 1130));
        // the window partly off a screen of 2560 x 1440: the system cuts the clip
        let cut = Rect::of(700, 50, 2560, 1130);
        let kept = Cursor::Kept { asked: client, held: client };
        let desktop = || -> Option<Rect> { None };
        // kept: told once, then only when the system lost it
        assert_eq!(Cursor::Free.then(Some(client), desktop), Some(Clip::To(client)));
        assert_eq!(kept.then(Some(client), || Some(client)), None);
        assert_eq!(kept.then(Some(client), desktop), Some(Clip::To(client)));
        // pinned and confined, both ways
        let pin = Rect::of(1060, 590, 1061, 591);
        assert_eq!(kept.then(Some(pin), || Some(client)), Some(Clip::To(pin)));
        assert_eq!(Cursor::Kept { asked: pin, held: pin }.then(Some(client), || Some(pin)), Some(Clip::To(client)));
        // the window moved; what the system made of the clip is ours
        assert_eq!(kept.then(Some(moved), || Some(client)), Some(Clip::To(moved)));
        let kept = Cursor::Kept { asked: moved, held: cut };
        assert_eq!(kept.then(Some(moved), || Some(cut)), None);
        // freed: ours is taken off
        assert_eq!(kept.then(None, || Some(cut)), Some(Clip::Off));
        // another program's clip since, and no clip, are left
        assert_eq!(kept.then(None, || Some(Rect::of(0, 0, 800, 600))), None);
        assert_eq!(kept.then(None, desktop), None);
        assert_eq!(Cursor::Free.then(None, || panic!("a free cursor asks nothing")), None);
    }
}
