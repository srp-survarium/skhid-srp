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
//! middle pixel of the window's client area, and while it is there the mouse
//! is raw input's alone, as an exclusive DirectInput mouse was (no message of
//! it to any window, no click puts another window in front: a window over
//! that pixel, a crosshair overlay program's, took the click and the
//! foreground otherwise); or the cursor is kept in that area while a match
//! draws a cursor of its own where the system's is (its menu, the kits, the
//! Tab list), which the mouse then moves as under DirectInput. Elsewhere it
//! is free, and the game's own cursor follows it as before.
//!
//! When Windows refuses raw input, the engine's DirectInput code runs as it
//! did (patch 202's lines then say what the device answers).
//!
//! With the frame warp's switch on (`SKHID_FRAME_WARP=on`) the packets come
//! from the mouse stream (patch 419, `mouse_stream`), whose thread owns the
//! window, in place of the polling thread's own ([`Feed`]); the poll hands
//! the game the same, and every registration of the mouse is for the
//! stream's window.

#![forbid(unsafe_code)]

use crate::mouse_stream::{self, FrameWarp, Mark, Polling, Reader};
use crate::vostok::display::CursorSet;
use crate::vostok::log::{Piece, Piece::*, line, parts};
use crate::vostok::mouse_device::Level;
use crate::vostok::mouse_stream::{self as stream, Started};
use crate::vostok::raw_mouse::{
    Asked, Buttons, Clicks, FOCUS_GAINED, FOCUS_LOST, Focus, Inbox, MatchCursor, MatchView, Motion, Named, Packet, Polled, Rect, Refused, Sample, Target,
    User32, Window,
};
use crate::vostok::renderer::get_environment;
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
    /// Anywhere, the mouse's clicks the system's too.
    Free,
    /// In the rectangle `asked`, which the system holds as `held` (cut to
    /// its screen, rounded by its scale), the system told so; the mouse's
    /// clicks as the system was last told.
    Kept { asked: Rect, held: Rect, clicks: Clicks },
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
            (Cursor::Kept { asked, held, .. }, Some(rect)) if asked == rect && holds(held) => None,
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

/// Where the mouse's packets come from, as the frame warp's switch says
/// once: the polling thread's own window (off), or the mouse stream's
/// thread's (on).
enum Feed {
    /// The polling thread's window, and its packets taken since the last
    /// poll.
    Inbox { inbox: ThreadBound<Inbox>, pending: Pending },
    /// The mouse stream, read up to its newest mark at each poll.
    Stream { polling: Polling, reader: Reader },
}

/// Why there is no feed.
enum NotOpened {
    Inbox(Refused),
    /// The stream did not start (its line says why).
    Stream,
}

/// Why a poll cannot take the packets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gone {
    /// The inbox is another thread's.
    OtherThread,
    /// The stream's thread ended its wait.
    Ended,
}

impl Feed {
    /// The feed the frame warp's switch asks for, and the window the mouse's
    /// raw input is registered for.
    fn open(thread: &Thread, user: User32, game: Window) -> Result<(Feed, Window), NotOpened> {
        match mouse_stream::frame_warp(thread) {
            FrameWarp::Off => {
                let (inbox, target) = user.open(thread, game).map_err(NotOpened::Inbox)?;
                Ok((Feed::Inbox { inbox, pending: Pending::NONE }, target))
            }
            FrameWarp::On => {
                let Started { window, reader, .. } = mouse_stream::start(thread, user).map_err(|_| NotOpened::Stream)?;
                Ok((Feed::Stream { polling: Polling::new(reader.newest()), reader }, window))
            }
        }
    }

    /// Takes the packets that have come: how many.
    fn take(&mut self, thread: &Thread) -> Result<u32, Gone> {
        match self {
            Feed::Inbox { inbox, pending } => {
                let inbox = inbox.get(thread).ok_or(Gone::OtherThread)?;
                let mut packets = 0u32;
                inbox.take(|packet| {
                    *pending = pending.with(packet);
                    packets = packets.saturating_add(1);
                });
                Ok(packets)
            }
            Feed::Stream { polling, .. } => Ok(polling.take(stream::newest(thread).ok_or(Gone::Ended)?)),
        }
    }

    /// The buttons held as raw input has reported them, taken so far.
    fn held(&self) -> Buttons {
        match self {
            Feed::Inbox { pending, .. } => pending.sample.held,
            Feed::Stream { polling, .. } => polling.held(),
        }
    }

    /// Everything taken let go of: the movement, the wheel and the buttons,
    /// as the device's state began anew at each Acquire.
    fn let_go(&mut self) {
        match self {
            Feed::Inbox { pending, .. } => *pending = Pending::NONE,
            Feed::Stream { polling, reader } => {
                polling.let_go();
                reader.forget_place();
            }
        }
    }

    /// What a poll hands the game; the buttons held stay.
    fn hand(&mut self) -> Sample {
        match self {
            Feed::Inbox { pending, .. } => {
                let (left, sample) = pending.polled();
                *pending = left;
                sample
            }
            Feed::Stream { polling, .. } => polling.hand(),
        }
    }
}

/// The mouse by raw input.
struct Raw {
    user: User32,
    /// Where its packets come.
    feed: Feed,
    cursor: Cursor,
    seen: Seen,
    /// The packets taken so far, for the log.
    packets: u32,
    /// Where the cursor was last wanted with the game in front, for the log.
    wanted: Option<Wanted>,
    /// The buttons the last poll handed the game, for the log.
    handed: Buttons,
    /// The lines written so far of where the cursor is wanted and of a clip
    /// told again (at most [`NOTES`] a run).
    notes: u32,
    /// The lines written so far of the buttons with a match's cursor shown
    /// and of the game putting the cursor (at most [`NOTES`] a run).
    chatter: u32,
    /// The lines written so far of what should not be (at most [`ODD`] a run).
    odd: u32,
    /// The polls since the last packet, for the log.
    quiet: u32,
    /// The system's buttons of the mouse against raw input's.
    buttons: Agreement,
    /// What the system last made of a clip told that was not the clip
    /// (said once a rectangle).
    strange: Option<Rect>,
    /// The feed's window (the inbox's, or the stream's thread's): what the
    /// mouse's raw input is registered for (a focus message's handler tells
    /// the system from the main thread, a poll from the logic thread).
    target: Window,
    /// Whether the system lets the mouse be raw input's alone.
    alone: Alone,
    /// The lines written so far of the state's changes (at most [`STATES`]
    /// a run).
    states: u32,
    /// The game's bytes the log last named, for a line when they change
    /// with the cursor wanted where it was.
    view: Option<MatchView>,
    /// The polls in a row the buttons handed the game were the same and
    /// not none, for the log.
    held_for: u32,
}

/// What a poll's take found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Took {
    None,
    /// Packets, after this many polls in a row with none.
    After { quiet: u32 },
}

/// Who the mouse's raw input is registered for, as the log names it.
enum Registered {
    /// The inbox's window.
    Ours,
    Other(Named),
    Said(&'static str),
}

impl Registered {
    fn pieces(&self) -> [&str; 3] {
        match self {
            Registered::Ours => ["this patch's window", "", ""],
            Registered::Other(other) => {
                ["another window (class ", other.class(), if other.ours() { ", the game's own)" } else { ", another program's)" }]
            }
            Registered::Said(text) => [text, "", ""],
        }
    }
}

/// Whether the system lets the mouse's clicks be raw input's alone
/// ([`Clicks::Alone`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Alone {
    Unasked,
    /// It did (said once).
    Given,
    /// It refused (said once): the clicks stay the system's too for the run.
    Refused,
}

/// `rect` for the log: `<left>,<top> to <right>,<bottom>`.
fn edges(rect: Rect) -> [Piece<'static>; 11] {
    let [left, top, right, bottom] = rect.edges().map(|edge| (Text(if edge < 0 { "-" } else { "" }), Dec(edge.unsigned_abs())));
    [left.0, left.1, Text(","), top.0, top.1, Text(" to "), right.0, right.1, Text(","), bottom.0, bottom.1]
}

/// The most lines a run writes of one kind of the cursor's (where it is
/// wanted and a clip told again; the buttons with a match's cursor shown and
/// the game putting the cursor): a flicker cannot flood the log, and the
/// second kind, a line a click, does not use up the first's.
const NOTES: u32 = 40;

/// The most lines a run writes of what should not be: raw input apart from
/// the system's buttons, a clip the system made another rectangle of.
const ODD: u32 = 20;

/// The polls in a row the system's buttons differ from raw input's before
/// the log says so: a press between a poll's take and its look is one.
const APART: u32 = 3;

/// The most lines a run writes of the state's changes: the keyboard focus,
/// the clip told or freed, whose the clicks are, the game's bytes, a
/// silence of the mouse and a button held long.
const STATES: u32 = 200;

/// The polls with the game in front and no packet before the log says so,
/// and checks who the mouse's raw input is registered for (the logic polls
/// about 60 times a second: some 5 s).
const QUIET: u32 = 300;

/// The polls a button is handed the game held, the same, before the log
/// says so (some 30 s): a release that never came holds it for good, and a
/// right button held makes every move of the lobby a turn of its camera,
/// never its cursor's.
const STUCK: u32 = 1800;

/// Whether the buttons raw input has reported are the ones the system holds,
/// over the polls with the game in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Agreement {
    /// Not seen the same since the game came in front: a button pressed or
    /// let go with another window in front was that window's, and raw
    /// input's buttons begin anew.
    Unsettled,
    Same,
    /// Different for this many polls in a row, after they were the same.
    Apart(u32),
}

impl Agreement {
    /// After a poll that found them `same` or not.
    const fn then(self, same: bool) -> Agreement {
        match (self, same) {
            (_, true) => Agreement::Same,
            (Agreement::Unsettled, false) => Agreement::Unsettled,
            (Agreement::Same, false) => Agreement::Apart(1),
            (Agreement::Apart(polls), false) => Agreement::Apart(polls.saturating_add(1)),
        }
    }
}

impl Raw {
    /// A line of where the cursor is wanted or of a clip told again, while
    /// the run has some left.
    fn note(&mut self, pieces: &[Piece<'_>]) {
        if self.notes < NOTES {
            self.notes += 1;
            line(pieces);
            if self.notes == NOTES {
                line(&[Text("raw_mouse: no more lines of the cursor this run")]);
            }
        }
    }

    /// A line of the buttons with a match's cursor shown or of the game
    /// putting the cursor, while the run has some left.
    fn chat(&mut self, pieces: &[Piece<'_>]) {
        if self.chatter < NOTES {
            self.chatter += 1;
            line(pieces);
        }
    }

    /// A line of what should not be, while the run has some left.
    fn odd(&mut self, pieces: &[Piece<'_>]) {
        self.odd_parts(&[pieces]);
    }

    fn odd_parts(&mut self, pieces: &[&[Piece<'_>]]) {
        if self.odd < ODD {
            self.odd += 1;
            parts(pieces);
        }
    }

    /// A line of a change of the state, while the run has some left: every
    /// one, so that a mouse that stops leaves what came before it.
    fn state(&mut self, pieces: &[Piece<'_>]) {
        self.state2(pieces, &[]);
    }

    /// A line of a change of the state, of `pieces` and then `more`.
    fn state2(&mut self, pieces: &[Piece<'_>], more: &[Piece<'_>]) {
        if self.states < STATES {
            self.states += 1;
            parts(&[&[Text("raw_mouse: state: ")], pieces, more]);
            if self.states == STATES {
                line(&[Text("raw_mouse: state: no more lines of the state this run")]);
            }
        }
    }

    /// Who the mouse's raw input is registered for now, for the log.
    fn registered(&self) -> Registered {
        match self.user.target() {
            Target::Window(window) if window == self.target => Registered::Ours,
            Target::Window(other) => Registered::Other(self.user.named(other)),
            Target::Focus => Registered::Said("the window with the keyboard focus"),
            Target::Nobody => Registered::Said("no window: none comes"),
            Target::Unknown => Registered::Said("a window the system did not tell"),
        }
    }

    /// The mouse's clicks the system's too again, when they were raw input's
    /// alone. On any thread.
    fn share(&mut self) {
        let Cursor::Kept { asked, held, clicks: Clicks::Alone } = self.cursor else { return };
        match self.user.register(self.target, Clicks::Shared) {
            Ok(()) => self.state(&[Text("the mouse's clicks the system's too (flags 0)")]),
            Err(error) => {
                self.odd(&[Text("raw_mouse: RegisterRawInputDevices refused the mouse with the system's messages again, error "), Dec(error)])
            }
        }
        self.cursor = Cursor::Kept { asked, held, clicks: Clicks::Shared };
    }

    /// The system told what `wanted` asks, and whose the mouse's clicks are
    /// there: raw input's alone (`clicks`) only while the cursor is kept in
    /// `wanted` and the system holds it so, the system's too before it
    /// leaves. A clip the system refused leaves it and the state as they
    /// were (asked again at the next poll); a clip told is ours only when it
    /// is what the system could make of it. The system refusing the clicks
    /// alone leaves them shared for the run, with one line.
    fn keep(&mut self, wanted: Option<Rect>, clicks: Clicks) {
        let user = self.user;
        let step = self.cursor.then(wanted, || user.clip());
        if step.is_some() || wanted.is_none() || clicks == Clicks::Shared {
            self.share();
        }
        let was = self.cursor;
        self.cursor = match step {
            Some(Clip::To(asked)) if user.confine(Some(asked)) => {
                if let Cursor::Kept { asked: before, .. } = was
                    && before == asked
                {
                    self.note(&[Text("raw_mouse: the system lost the clip: told again")]);
                }
                self.state2(&[Text("the cursor kept in ")], &edges(asked));
                match user.clip() {
                    Some(held) if held.made_of(asked) => Cursor::Kept { asked, held, clicks: Clicks::Shared },
                    made => {
                        if made != self.strange
                            && let Some(made) = made
                        {
                            self.odd_parts(&[&[Text("raw_mouse: the system took the cursor's clip and holds another rectangle: ")], &edges(made)]);
                        }
                        self.strange = made;
                        Cursor::Free
                    }
                }
            }
            Some(Clip::Off) if user.confine(None) => {
                self.state(&[Text("the cursor freed")]);
                Cursor::Free
            }
            Some(Clip::To(_) | Clip::Off) => was,
            None if wanted.is_none() => Cursor::Free,
            None => was,
        };
        if clicks == Clicks::Alone
            && self.alone != Alone::Refused
            && let Cursor::Kept { asked, held, clicks: Clicks::Shared } = self.cursor
            && wanted == Some(asked)
        {
            match user.register(self.target, Clicks::Alone) {
                Ok(()) => {
                    if self.alone == Alone::Unasked {
                        line(&[
                            Text("raw_mouse: the mouse's clicks raw input's alone while the cursor is pinned"),
                            Text(" (no message of the mouse, no click puts a window in front)"),
                        ]);
                    }
                    self.alone = Alone::Given;
                    self.cursor = Cursor::Kept { asked, held, clicks: Clicks::Alone };
                    self.state(&[Text("the mouse's clicks raw input's alone (RIDEV_NOLEGACY | RIDEV_CAPTUREMOUSE)")]);
                }
                Err(error) => {
                    self.alone = Alone::Refused;
                    line(&[
                        Text("raw_mouse: RegisterRawInputDevices refused the mouse without the system's messages, error "),
                        Dec(error),
                        Text(": a click can reach the window under the pinned cursor"),
                    ]);
                }
            }
        }
    }

    /// Whose the clicks are wanted while the cursor is pinned: raw input's
    /// alone, asked for only with no button of the mouse held (the system
    /// would not see its release, and hold it pressed), and kept once had.
    fn pinned(&self) -> Clicks {
        match (self.cursor, self.alone) {
            (Cursor::Kept { clicks: Clicks::Alone, .. }, _) => Clicks::Alone,
            (_, Alone::Refused) => Clicks::Shared,
            _ if self.feed.held() == Buttons::NONE && self.user.held() == Buttons::NONE => Clicks::Alone,
            _ => Clicks::Shared,
        }
    }

    /// A line when where the cursor is wanted changed, with what made it.
    /// A state line when only the game's bytes changed.
    fn tell(&mut self, wanted: Wanted, view: Option<MatchView>) {
        let viewed = self.view;
        self.view = view.or(viewed);
        if self.wanted == Some(wanted) {
            if let Some(view) = view
                && viewed != Some(view)
            {
                self.state(&[
                    Text("the game's bytes now world active "),
                    Dec(view.active.into()),
                    Text(", hud cursor "),
                    Dec(view.hud.into()),
                    Text(", menu "),
                    Dec(view.menu.into()),
                ]);
            }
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
        let before = self.user.front();
        let front = before == Some(window);
        let seen = if front { Seen::InFront } else { Seen::Behind };
        if seen != self.seen {
            self.seen = seen;
            const AFTER: Piece = Text(": no mouse input, ");
            match before.map(|other| self.user.named(other)) {
                _ if front => line(&[Text("raw_mouse: the game in front")]),
                Some(other) => line(&[
                    Text("raw_mouse: another window in front (class "),
                    Text(other.class()),
                    Text(if other.ours() { ", the game's own)" } else { ", another program's)" }),
                    AFTER,
                    Dec(self.packets),
                    Text(" packets so far"),
                ]),
                None => line(&[Text("raw_mouse: no window in front"), AFTER, Dec(self.packets), Text(" packets so far")]),
            }
        }
        if !front {
            // another window of the game's own (a message box) needs the mouse's messages
            self.share();
            return false;
        }
        let mut view = None;
        let want = Wanted::of(level, || {
            let now = MatchView::now(thread);
            view = Some(now);
            now.cursor()
        });
        self.tell(want, view);
        let (wanted, clicks) = match want {
            Wanted::Free => (None, Clicks::Shared),
            Wanted::Pinned => (self.user.middle(window), self.pinned()),
            Wanted::Confined => (self.user.client(window), Clicks::Shared),
        };
        self.keep(wanted, clicks);
        // a clip told as another window came in front: no poll would free it
        if self.user.front() != Some(window) {
            self.keep(None, Clicks::Shared);
            return false;
        }
        true
    }

    /// Takes the packets that have come into the feed: the polls in a row
    /// with none before these, if any came. Gone on another thread than the
    /// inbox's, which cannot take them, and once the stream's wait ended.
    fn take(&mut self, thread: &Thread) -> Result<Took, Gone> {
        let packets = self.feed.take(thread)?;
        if self.packets == 0 && packets != 0 {
            line(&[Text("raw_mouse: the first packet of the mouse")]);
        }
        self.packets = self.packets.saturating_add(packets);
        let quiet = self.quiet;
        self.quiet = if packets == 0 { quiet.saturating_add(1) } else { 0 };
        Ok(if packets == 0 { Took::None } else { Took::After { quiet } })
    }

    /// At a poll with the game in front: a silence of the mouse of
    /// [`QUIET`] polls is said once, with who its raw input is registered
    /// for, and the registration made the inbox's again when it is not (a
    /// process has one a device kind: another module's takes the packets
    /// away); the packets' coming back after it is said too.
    fn hear(&mut self, took: Took) {
        if let Took::After { quiet } = took
            && quiet >= QUIET
        {
            self.state(&[Text("packets again after "), Dec(quiet), Text(" polls with none")]);
        }
        if self.quiet != QUIET {
            return;
        }
        let registered = self.registered();
        let [first, second, third] = registered.pieces();
        self.state(&[
            Text("no packet for "),
            Dec(QUIET),
            Text(" polls with the game in front; the mouse's raw input is registered for "),
            Text(first),
            Text(second),
            Text(third),
        ]);
        if let Registered::Ours = registered {
            return;
        }
        let clicks = match self.cursor {
            Cursor::Kept { clicks, .. } => clicks,
            Cursor::Free => Clicks::Shared,
        };
        match self.user.register(self.target, clicks) {
            Ok(()) => self.state(&[Text("the mouse's raw input registered for this patch's window again")]),
            Err(error) => self.odd(&[Text("raw_mouse: RegisterRawInputDevices refused the mouse for this patch's window again, error "), Dec(error)]),
        }
    }

    /// At a poll with the game in front: the buttons raw input has reported
    /// against the ones the system holds. DirectInput read the buttons'
    /// state; raw input tells each press and release once, so one that did
    /// not come leaves a button the game cannot see or cannot let go until
    /// its next press and release. [`APART`] polls apart, the log says so,
    /// with how long no packet came and who the mouse's raw input is for.
    fn compare(&mut self) {
        let (system, reported) = (self.user.held(), self.feed.held());
        self.buttons = self.buttons.then(system == reported);
        if self.buttons != Agreement::Apart(APART) {
            return;
        }
        let registered = self.registered();
        let [first, second, third] = registered.pieces();
        self.odd(&[
            Text("raw_mouse: the system holds the mouse's buttons "),
            Hex(system.bits().into()),
            Text(" and raw input has reported "),
            Hex(reported.bits().into()),
            Text(": "),
            Dec(self.packets),
            Text(" packets so far, the last "),
            Dec(self.quiet),
            Text(" polls ago; the mouse's raw input is registered for "),
            Text(first),
            Text(second),
            Text(third),
        ]);
    }

    /// Lets go of everything that has come: the movement, the wheel and
    /// the buttons, as the device's state began anew at each Acquire.
    fn forget(&mut self, thread: &Thread) {
        // a feed that is gone is the next poll's to say
        let _ = self.take(thread);
        self.feed.let_go();
        self.buttons = Agreement::Unsettled;
    }
}

/// SKHID_MOUSE=directinput in the game's environment: the mouse left to the
/// engine's own DirectInput device (the game's before revision 80), for
/// telling the two apart on a player's machine.
fn direct_input_asked(thread: &Thread) -> bool {
    let mut room = [0u8; 16];
    let len = get_environment(thread, c"SKHID_MOUSE", &mut room);
    room.get(..len).is_some_and(|value| value.eq_ignore_ascii_case(b"directinput"))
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
    /// mouse runs on, or with the frame warp's switch on the mouse stream.
    fn device(&mut self, thread: &Thread, window: Window) -> Option<&mut Raw> {
        if let Source::Untried = self {
            if direct_input_asked(thread) {
                line(&[Text("raw_mouse: SKHID_MOUSE=directinput: the mouse is DirectInput's")]);
                *self = Source::DirectInput;
                return None;
            }
            *self = match User32::find(thread).map(|user| (user, Feed::open(thread, user, window))) {
                Some((user, Ok((feed, target)))) => {
                    line(&[Text("raw_mouse: the mouse is read from raw input")]);
                    Source::Raw(Raw {
                        user,
                        feed,
                        cursor: Cursor::Free,
                        seen: Seen::Never,
                        packets: 0,
                        wanted: None,
                        handed: Buttons::NONE,
                        notes: 0,
                        chatter: 0,
                        odd: 0,
                        quiet: 0,
                        buttons: Agreement::Unsettled,
                        strange: None,
                        target,
                        alone: Alone::Unasked,
                        states: 0,
                        view: None,
                        held_for: 0,
                    })
                }
                Some((_, Err(NotOpened::Inbox(Refused::Window(error))))) => {
                    line(&[Text("raw_mouse: no window for raw input, error "), Dec(error), Text(": the mouse is DirectInput's")]);
                    Source::DirectInput
                }
                Some((_, Err(NotOpened::Inbox(Refused::Input(error))))) => {
                    line(&[Text("raw_mouse: RegisterRawInputDevices refused, error "), Dec(error), Text(": the mouse is DirectInput's")]);
                    Source::DirectInput
                }
                Some((_, Err(NotOpened::Inbox(Refused::Pumped)))) => {
                    line(&[Text("raw_mouse: the game on one core polls on its window's thread: the mouse is DirectInput's")]);
                    Source::DirectInput
                }
                Some((_, Err(NotOpened::Stream))) => {
                    line(&[Text("raw_mouse: the mouse stream did not start: the mouse is DirectInput's")]);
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
    /// another thread than the inbox's (the engine polls where it asks),
    /// or when the stream's thread ended its wait.
    fn polled(&mut self, thread: &Thread, window: Window, level: Level) -> Option<Sample> {
        let device = self.device(thread, window)?;
        let took = match device.take(thread) {
            Ok(took) => took,
            Err(gone) => {
                device.keep(None, Clicks::Shared);
                line(&[Text(match gone {
                    Gone::OtherThread => "raw_mouse: polled on another thread than raw input was asked on: the mouse is DirectInput's",
                    Gone::Ended => "raw_mouse: the mouse stream's thread ended its wait: the mouse is DirectInput's",
                })]);
                *self = Source::DirectInput;
                return None;
            }
        };
        // a button's release goes to the window in front: none stays held
        if !device.hold(thread, window, level) {
            device.feed.let_go();
            device.buttons = Agreement::Unsettled;
        } else {
            device.hear(took);
            if let Cursor::Kept { clicks: Clicks::Alone, .. } = device.cursor {
                // the system does not see the buttons of a mouse that is raw input's alone
                device.buttons = Agreement::Unsettled;
            } else {
                device.compare();
            }
        }
        let sample = device.feed.hand();
        // a button held while a match's cursor is shown is a click or a drag of the camera
        if sample.held != device.handed && device.wanted == Some(Wanted::Confined) {
            device.chat(&[Text("raw_mouse: the buttons held with a match's cursor shown "), Hex(sample.held.bits().into())]);
        }
        device.held_for = if sample.held != Buttons::NONE && sample.held == device.handed { device.held_for.saturating_add(1) } else { 0 };
        if device.held_for == STUCK {
            device.state(&[Text("the buttons "), Hex(sample.held.bits().into()), Text(" handed the game held for "), Dec(STUCK), Text(" polls")]);
        }
        device.handed = sample.held;
        Some(sample)
    }
}

/// The mouse's buttons as raw input has reported them, while the mouse is
/// raw input's alone: the system does not see its buttons then, and
/// GetAsyncKeyState answers what it last saw. None otherwise: the system's
/// state is the one to ask.
pub fn held_alone(thread: &Thread) -> Option<Buttons> {
    MOUSE.with(thread, |mouse| match mouse {
        Source::Raw(Raw { cursor: Cursor::Kept { clicks: Clicks::Alone, .. }, feed, .. }) => Some(feed.held()),
        Source::Raw(_) | Source::Untried | Source::DirectInput => None,
    })
}

/// The mouse stream's mark the last poll read up to (handed the game, or
/// let go of): what a frame drawn after that poll was made from (the frame
/// warp sends it with the frame). None while the mouse is not the stream's
/// (the switch off, DirectInput, no poll yet).
pub fn polled_to(thread: &Thread) -> Option<Mark> {
    MOUSE.with(thread, |mouse| match mouse {
        Source::Raw(Raw { feed: Feed::Stream { polling, .. }, .. }) => Some(polling.handed()),
        Source::Raw(_) | Source::Untried | Source::DirectInput => None,
    })
}

/// The mouse stream's marks the last poll handed the game between: the
/// frame's own input was made of what came from the first to the second
/// (patch 421 cuts it there). None while the mouse is not the stream's.
pub fn polled_range(thread: &Thread) -> Option<(Mark, Mark)> {
    MOUSE.with(thread, |mouse| match mouse {
        Source::Raw(Raw { feed: Feed::Stream { polling, .. }, .. }) => Some(polling.last_hand()),
        Source::Raw(_) | Source::Untried | Source::DirectInput => None,
    })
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
            device.chat(&[Text("raw_mouse: the game put the cursor at "), Dec(at(point.x)), Text(","), Dec(at(point.y))]);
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
                device.state(&[Text(match focus {
                    Focus::Lost => "the game's window lost the keyboard focus (WM_KILLFOCUS)",
                    Focus::Gained => "the game's window got the keyboard focus (WM_SETFOCUS)",
                })]);
                if focus == Focus::Lost {
                    device.keep(None, Clicks::Shared);
                }
                device.feed.let_go();
                device.buttons = Agreement::Unsettled;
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
    fn the_buttons_are_apart_only_after_they_were_the_same() {
        let polls = |from: Agreement, same: &[bool]| same.iter().fold(from, |now, same| now.then(*same));
        // in front with a button the other window got: nothing to say until they are the same once
        assert_eq!(polls(Agreement::Unsettled, &[false; 10]), Agreement::Unsettled);
        assert_eq!(polls(Agreement::Unsettled, &[false, true, false, false, false]), Agreement::Apart(APART));
        // a press between a poll's take and its look: one poll apart
        assert_eq!(polls(Agreement::Same, &[false, true]), Agreement::Same);
        assert_eq!(polls(Agreement::Apart(APART), &[false]), Agreement::Apart(APART + 1), "said once a stretch");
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
        let kept = Cursor::Kept { asked: client, held: client, clicks: Clicks::Shared };
        let desktop = || -> Option<Rect> { None };
        // kept: told once, then only when the system lost it
        assert_eq!(Cursor::Free.then(Some(client), desktop), Some(Clip::To(client)));
        assert_eq!(kept.then(Some(client), || Some(client)), None);
        assert_eq!(kept.then(Some(client), desktop), Some(Clip::To(client)));
        // pinned and confined, both ways
        let pin = Rect::of(1060, 590, 1061, 591);
        assert_eq!(kept.then(Some(pin), || Some(client)), Some(Clip::To(pin)));
        // the pin told once whoever has the clicks; told again when the system lost it
        let pinned = Cursor::Kept { asked: pin, held: pin, clicks: Clicks::Alone };
        assert_eq!(pinned.then(Some(pin), || Some(pin)), None);
        assert_eq!(pinned.then(Some(pin), desktop), Some(Clip::To(pin)));
        assert_eq!(pinned.then(Some(client), || Some(pin)), Some(Clip::To(client)));
        // the window moved; what the system made of the clip is ours
        assert_eq!(kept.then(Some(moved), || Some(client)), Some(Clip::To(moved)));
        let kept = Cursor::Kept { asked: moved, held: cut, clicks: Clicks::Shared };
        assert_eq!(kept.then(Some(moved), || Some(cut)), None);
        // freed: ours is taken off
        assert_eq!(kept.then(None, || Some(cut)), Some(Clip::Off));
        // another program's clip since, and no clip, are left
        assert_eq!(kept.then(None, || Some(Rect::of(0, 0, 800, 600))), None);
        assert_eq!(kept.then(None, desktop), None);
        assert_eq!(Cursor::Free.then(None, || panic!("a free cursor asks nothing")), None);
    }
}
