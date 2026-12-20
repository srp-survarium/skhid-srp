//! Patch 275: borderless fullscreen (docs/notes/borderless.md). With the
//! Graphics tab's "Borderless" ticked (`srp_borderless`, read from user.cfg
//! once at the start by patch 83, so it holds for the run), the game's
//! fullscreen is a window without caption or frame covering its monitor,
//! never DXGI's exclusive fullscreen: no SetFullscreenState(TRUE), no display
//! mode change, a focus loss a plain deactivation. Its swap chain, made in a
//! fullscreen start with Windows' own DXGI (not under DXVK), is the flip
//! model: two buffers, FLIP_DISCARD, tearing allowed where the system has it.
//! The back buffer keeps `r_resolution`; DXGI stretches it to the window, and
//! the cursor and the window size the game reads are mapped between the two.
//! A window (Fullscreen unticked) and the stock exclusive fullscreen are the
//! engine's own.
//!
//! The frame warp's pictures (patch 420, `SKHID_FRAME_WARP=on`) put every
//! Present at sync interval 0 and need its flip model in every run with
//! Windows' own DXGI: there the swap chain is made so in a run started in a
//! window and in an exclusive run too (without the tearing flag in an
//! exclusive run: DXGI refuses it in exclusive fullscreen), and the tearing
//! flag goes only where the pictures' presentation allows tearing
//! (`frame_warp::show::Presentation`).
//!
//! The hooks, each acting only in a borderless run and, but for the swap
//! chain's and the cursor's, only for a fullscreen output:
//!
//! - `render_output.create_swap_chain`: the flip-model swap chain made in the
//!   engine's place; refused, the engine makes its own, said once;
//! - `render_output.show` (the first frame) and `render_output.fullscreen_size`
//!   (Settings to fullscreen): the window made a popup covering the monitor of
//!   the engine's fullscreen output, not topmost, instead of
//!   SetFullscreenState and set_size's topmost window;
//! - `render_output.apply_state`: the state applied without SetFullscreenState;
//! - `render_output.minimize`, `render_output.present_check`: no fullscreen
//!   exit and no minimized window at a focus loss; with +EFh kept 1,
//!   goto_fullscreen's re-entry each tick does nothing;
//! - `render_output.windowed_size`: Settings to a window, the engine's;
//! - `render_output.resize_buffers`, `render_output.swap_present`: a flip
//!   swap chain's ResizeBuffers given its flags again, its Present the
//!   tearing flag at sync interval 0 and the back buffer bound again after;
//! - `cursor.read`, `cursor.set`, `engine.client_size`: while the window
//!   covers its monitor, the game's cursor and its window are the back
//!   buffer's, as they are in a window and in exclusive fullscreen.
//!
//! Nothing a match computes: the window, the swap chain and the cursor only.

#![forbid(unsafe_code)]

use crate::vostok::display::{ALLOW_TEARING, CursorRead, CursorSet, Made, Monitor, Output, PRESENT_ALLOW_TEARING,
                             Point, Rect, Size, SwapPresent, answer_client_size, set_resize_flags};
use crate::vostok::log::{Piece, Piece::*, line};
use crate::vostok::{BorderlessOnApplyExit, BorderlessOnClientSizeExit, BorderlessOnCreateExit,
                    BorderlessOnFullscreenSizeExit, BorderlessOnMinimizeExit, BorderlessOnPresentCheckExit,
                    BorderlessOnShowExit, BorderlessOnSwapPresentExit, Context, Flow, Lock, NoExit, Reg, Thread};

/// The swap chain of a borderless run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chain {
    /// Not made yet.
    Unmade,
    /// The engine's own (one buffer, DISCARD): under DXVK, after a start in a
    /// window, or the flip model refused.
    Stock,
    /// Two buffers, FLIP_DISCARD; `tearing` made with ALLOW_TEARING.
    Flip { tearing: bool },
}

impl Chain {
    /// The flags ResizeBuffers must be given again, where the engine's 0 is not them.
    pub fn resize_flags(self) -> Option<u32> {
        matches!(self, Chain::Flip { tearing: true }).then_some(ALLOW_TEARING)
    }

    /// A flip swap chain's Present flags at `interval`: tearing allowed with
    /// no sync interval where `tears` (the presentation allows it); None for
    /// the engine's own swap chain.
    pub fn present_flags(self, interval: u32, tears: Tears) -> Option<u32> {
        match self {
            Chain::Flip { tearing } => {
                Some(if tearing && interval == 0 && tears == Tears::Allowed { PRESENT_ALLOW_TEARING } else { 0 })
            }
            Chain::Unmade | Chain::Stock => None,
        }
    }
}

/// Whether a Present at sync interval 0 may tear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tears {
    Allowed,
    /// The frame warp's pictures with a tear-free presentation (Vertical sync).
    Never,
}

/// Whether this Present may tear: as the engine's own rule (no sync
/// interval) unless the frame warp's pictures present it tear-free.
fn tears(thread: &Thread) -> Tears {
    match crate::frame_warp::show::presentation(thread) {
        Some(presentation) if !presentation.tears() => Tears::Never,
        Some(_) | None => Tears::Allowed,
    }
}

/// What a swap chain made in the engine's place is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Want {
    /// A borderless run: the flip model with tearing where the system has it.
    Borderless,
    /// An exclusive run with the frame warp's pictures: the flip model without
    /// the tearing flag (DXGI refuses it in exclusive fullscreen).
    Pictures,
}

/// The window covering `monitor`, the back buffer `buffer` stretched to it;
/// every side at most [`MOST`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cover {
    monitor: Rect,
    buffer: Size,
}

/// The widest and highest a monitor or a back buffer is taken (Direct3D 11's
/// largest texture): the mapping's products stay within an i32.
const MOST: u32 = 16384;

/// `value` (a pixel's index in `from` pixels, held to [-from, 2 from]) scaled
/// to `to` pixels: the pixel whose centre the source pixel's centre falls in.
fn scale(value: i32, from: u32, to: u32) -> i32 {
    let (from, to) = (from as i32, to as i32);
    let value = value.clamp(-from, 2 * from);
    ((2 * value + 1) * to).div_euclid(2 * from)
}

impl Cover {
    pub fn new(monitor: Rect, buffer: Size) -> Option<Cover> {
        [monitor.width, monitor.height, buffer.width, buffer.height].iter().all(|&side| side <= MOST)
            .then_some(Cover { monitor, buffer })
    }

    pub fn monitor(self) -> Rect {
        self.monitor
    }

    pub fn buffer(self) -> Size {
        self.buffer
    }

    /// The system cursor's position (the desktop's) as the game's, in the
    /// back buffer's pixels from its corner: what the engine would read in a
    /// window of the buffer's size at the desktop's origin.
    pub fn to_buffer(self, screen: Point) -> Point {
        let m = self.monitor;
        Point { x: scale(screen.x.saturating_sub(m.left), m.width, self.buffer.width),
                y: scale(screen.y.saturating_sub(m.top), m.height, self.buffer.height) }
    }

    /// The game's cursor position (the back buffer's) as the desktop's,
    /// inside the monitor.
    pub fn to_screen(self, point: Point) -> Point {
        let m = self.monitor;
        let x = scale(point.x, self.buffer.width, m.width).clamp(0, m.width as i32 - 1);
        let y = scale(point.y, self.buffer.height, m.height).clamp(0, m.height as i32 - 1);
        Point { x: m.left.saturating_add(x), y: m.top.saturating_add(y) }
    }
}

/// Where a borderless run's window is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    /// The engine's window: a start in a window, Settings to a window, or
    /// before the first frame.
    Framed,
    /// The popup over its monitor.
    Covering(Cover),
}

/// What this run's fullscreen is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Display {
    /// Before the start read user.cfg.
    Unread,
    /// The stock exclusive fullscreen: none of the window's, the focus' or
    /// the cursor's hooks acts. `chain`: the engine's swap chain, or with the
    /// frame warp's pictures on Windows' own DXGI the flip model.
    Exclusive { chain: Chain },
    Borderless { chain: Chain, window: Window },
}

impl Display {
    fn chain(self) -> Option<Chain> {
        match self {
            Display::Exclusive { chain } | Display::Borderless { chain, .. } => Some(chain),
            Display::Unread => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The start: user.cfg's `srp_borderless`.
    Started { borderless: bool },
    /// The swap chain made.
    Made(Chain),
    /// The window placed over its monitor.
    Covered(Cover),
    /// The window made the engine's window again.
    Framed,
}

/// The one transition.
pub fn step(state: Display, event: Event) -> Display {
    use Display::*;
    match (state, event) {
        (Unread, Event::Started { borderless: true }) => Borderless { chain: Chain::Unmade, window: Window::Framed },
        (Unread, Event::Started { borderless: false }) => Exclusive { chain: Chain::Unmade },
        (Borderless { chain: Chain::Unmade, window }, Event::Made(chain)) => Borderless { chain, window },
        (Exclusive { chain: Chain::Unmade }, Event::Made(chain)) => Exclusive { chain },
        (Borderless { chain, .. }, Event::Covered(cover)) => Borderless { chain, window: Window::Covering(cover) },
        (Borderless { chain, .. }, Event::Framed) => Borderless { chain, window: Window::Framed },
        (state, _) => state,
    }
}

/// A lock: the window's thread makes, places and presents; the cursor and
/// the window's size are asked from the game's other threads too.
static DISPLAY: Lock<Display> = Lock::new(Display::Unread);

fn display(thread: &Thread) -> Display {
    DISPLAY.with(thread, |state| *state)
}

fn drive(thread: &Thread, event: Event) {
    DISPLAY.with(thread, |state| *state = step(*state, event));
}

/// The start (patch 83's, user.cfg read once): `srp_borderless` as user.cfg has it.
pub fn start(thread: &Thread, borderless: bool) {
    drive(thread, Event::Started { borderless });
    if borderless {
        line(&[Text("borderless: on: fullscreen is a borderless window in this run")]);
    }
}

/// This run's fullscreen is borderless (the Settings' "running" answer).
pub fn runs_borderless(thread: &Thread) -> bool {
    matches!(display(thread), Display::Borderless { .. })
}

/// A borderless run and a fullscreen output: the engine's exclusive
/// fullscreen is not asked for.
fn borderless_fullscreen(thread: &Thread, output: &Output<'_>) -> bool {
    runs_borderless(thread) && output.fullscreen()
}

fn signed(value: i32) -> [Piece<'static>; 2] {
    [Text(if value < 0 { "-" } else { "" }), Dec(value.unsigned_abs())]
}

/// The window made a popup over its monitor, the state told, said.
fn cover(thread: &Thread, output: &Output<'_>) {
    let (Some(monitor), Some(buffer)) = (output.monitor(thread), output.buffer()) else {
        line(&[Text("borderless: no monitor or back buffer size: the window left as it is")]);
        return;
    };
    let rect = monitor.rect();
    let Some(covers) = Cover::new(rect, buffer) else {
        line(&[Text("borderless: a monitor or a back buffer over 16384 pixels: the window left as it is")]);
        return;
    };
    let placed = output.cover(thread, rect);
    if placed {
        drive(thread, Event::Covered(covers));
    }
    let [lsign, left] = signed(rect.left);
    let [tsign, top] = signed(rect.top);
    line(&[Text("borderless: the window covers "),
           Text(match monitor {
               Monitor::Output(_) => "the fullscreen output's monitor",
               Monitor::Primary(_) => "the primary monitor (no fullscreen output's)",
           }),
           Text(" at "), lsign, left, Text(","), tsign, top, Text(", "), Dec(rect.width), Text("x"), Dec(rect.height),
           Text(", the picture "), Dec(buffer.width), Text("x"), Dec(buffer.height),
           Text(if placed { "" } else { " (SetWindowPos refused)" })]);
}

/// Before the engine's CreateSwapChain, with Windows' own DXGI: the flip
/// model in a borderless run started fullscreen, and in every run while the
/// frame warp's pictures may run (every Present at sync interval 0, shown
/// whole by the system's compositor without the tearing flag).
pub fn on_create(ctx: &mut Context<'_>) -> Flow<BorderlessOnCreateExit> {
    let thread = ctx.thread();
    let pictures = crate::frame_warp::show::presentation(thread).is_some();
    let want = match display(thread) {
        Display::Borderless { chain: Chain::Unmade, .. } => Want::Borderless,
        Display::Exclusive { chain: Chain::Unmade } if pictures => Want::Pictures,
        _ => return Flow::Continue,
    };
    let head = match want {
        Want::Borderless => Text("borderless: "),
        Want::Pictures => Text("swap chain (the frame warp's pictures, an exclusive run): "),
    };
    let Some(output) = Output::at_create(ctx) else { return Flow::Continue };
    if !output.fullscreen() && !pictures {
        drive(thread, Event::Made(Chain::Stock));
        line(&[head, Text("the start is in a window: the engine's swap chain")]);
        return Flow::Continue;
    }
    if crate::hud_options::dxvk_loaded(thread) {
        drive(thread, Event::Made(Chain::Stock));
        line(&[head, Text("DXVK: the engine's swap chain")]);
        return Flow::Continue;
    }
    match output.make_flip(thread, want == Want::Borderless) {
        Made::Flip { tearing } => {
            drive(thread, Event::Made(Chain::Flip { tearing }));
            let tearing = match (want, tearing) {
                (Want::Borderless, true) => ", tearing allowed",
                (Want::Borderless, false) => ", the system allows no tearing",
                (Want::Pictures, _) => ", no tearing flag",
            };
            line(&[head, Text("flip-model swap chain, 2 buffers, FLIP_DISCARD"), Text(tearing)]);
            Flow::Exit(BorderlessOnCreateExit::Created)
        }
        Made::Refused(code) => {
            drive(thread, Event::Made(Chain::Stock));
            line(&[head, Text("the flip model refused (HRESULT "), Hex(code), Text("): the engine's swap chain")]);
            Flow::Continue
        }
        Made::NoFactory => {
            drive(thread, Event::Made(Chain::Stock));
            line(&[head, Text("no DXGI factory: the engine's swap chain")]);
            Flow::Continue
        }
        Made::Dxvk => {
            drive(thread, Event::Made(Chain::Stock));
            line(&[head, Text("the DXGI is DXVK's: the engine's swap chain")]);
            Flow::Continue
        }
    }
}

/// The first frame shows the window: covering its monitor, no SetFullscreenState.
pub fn on_show(ctx: &mut Context<'_>) -> Flow<BorderlessOnShowExit> {
    let thread = ctx.thread();
    let Some(output) = Output::at_show(ctx) else { return Flow::Continue };
    if !borderless_fullscreen(thread, &output) {
        return Flow::Continue;
    }
    cover(thread, &output);
    Flow::Exit(BorderlessOnShowExit::Entered)
}

/// Settings to fullscreen: the window over its monitor, not set_size's topmost one.
pub fn on_fullscreen_size(ctx: &mut Context<'_>) -> Flow<BorderlessOnFullscreenSizeExit> {
    let thread = ctx.thread();
    let Some(output) = Output::at_fullscreen_size(ctx) else { return Flow::Continue };
    if !borderless_fullscreen(thread, &output) {
        return Flow::Continue;
    }
    cover(thread, &output);
    Flow::Exit(BorderlessOnFullscreenSizeExit::Placed)
}

/// Settings to a window: the engine's window again.
pub fn on_windowed_size(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if matches!(display(thread), Display::Borderless { window: Window::Covering(_), .. }) {
        drive(thread, Event::Framed);
        line(&[Text("borderless: a window again")]);
    }
    Flow::Continue
}

/// resize's apply_fullscreen_state: the window is the state, applied.
pub fn on_apply(ctx: &mut Context<'_>) -> Flow<BorderlessOnApplyExit> {
    let thread = ctx.thread();
    let Some(output) = Output::at_apply(ctx) else { return Flow::Continue };
    if !borderless_fullscreen(thread, &output) {
        return Flow::Continue;
    }
    output.mark_in_state();
    Flow::Exit(BorderlessOnApplyExit::Returned)
}

/// The focus lost: a plain deactivation, the window left where it is.
pub fn on_minimize(ctx: &mut Context<'_>) -> Flow<BorderlessOnMinimizeExit> {
    let thread = ctx.thread();
    let Some(output) = Output::at_minimize(ctx) else { return Flow::Continue };
    if !borderless_fullscreen(thread, &output) {
        return Flow::Continue;
    }
    Flow::Exit(BorderlessOnMinimizeExit::Kept)
}

/// Each Present: no check of an exclusive fullscreen that is never asked for.
pub fn on_present_check(ctx: &mut Context<'_>) -> Flow<BorderlessOnPresentCheckExit> {
    let thread = ctx.thread();
    let Some(output) = Output::at_present_check(ctx) else { return Flow::Continue };
    if !borderless_fullscreen(thread, &output) {
        return Flow::Continue;
    }
    Flow::Exit(BorderlessOnPresentCheckExit::Checked)
}

/// ResizeBuffers of a swap chain made with tearing allowed: the flag again.
pub fn on_resize_buffers(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(flags) = display(ctx.thread()).chain().and_then(Chain::resize_flags) {
        set_resize_flags(ctx, flags);
    }
    Flow::Continue
}

/// The flip swap chain's Present: tearing allowed with no sync interval
/// (unless the frame warp's pictures present it tear-free), the back buffer
/// bound again after it.
pub fn on_swap_present(ctx: &mut Context<'_>) -> Flow<BorderlessOnSwapPresentExit> {
    let thread = ctx.thread();
    let Some(chain @ Chain::Flip { .. }) = display(thread).chain() else { return Flow::Continue };
    let Some(present) = SwapPresent::at(ctx) else { return Flow::Continue };
    let Some(flags) = chain.present_flags(present.interval(), tears(thread)) else { return Flow::Continue };
    let presented = present.present_flip(thread, flags);
    ctx.set_reg(Reg::Eax, presented);
    Flow::Exit(BorderlessOnSwapPresentExit::Presented)
}

/// A Present of the frame warp's pictures (patch 420), at sync interval 0:
/// its flags (the tearing flag where the presentation allows tearing and the
/// flip-model swap chain was made with it).
pub fn picture_present(thread: &Thread) -> u32 {
    display(thread).chain().and_then(|chain| chain.present_flags(0, tears(thread))).unwrap_or(0)
}

fn covering(thread: &Thread) -> Option<Cover> {
    match display(thread) {
        Display::Borderless { window: Window::Covering(cover), .. } => Some(cover),
        _ => None,
    }
}

/// The game reads the system cursor: the back buffer's point under it.
pub fn on_cursor_read(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(cover) = covering(ctx.thread())
        && let Some(cursor) = CursorRead::at(ctx)
    {
        cursor.set(cover.to_buffer(cursor.point()));
    }
    Flow::Continue
}

/// The game puts the system cursor at a point of the back buffer.
pub fn on_cursor_set(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(cover) = covering(ctx.thread())
        && let Some(cursor) = CursorSet::at(ctx)
    {
        cursor.set(cover.to_screen(cursor.point()));
    }
    Flow::Continue
}

/// The game asks the window's client size: the back buffer's.
pub fn on_client_size(ctx: &mut Context<'_>) -> Flow<BorderlessOnClientSizeExit> {
    match covering(ctx.thread()) {
        Some(cover) if answer_client_size(ctx, cover.buffer()) => Flow::Exit(BorderlessOnClientSizeExit::Answered),
        _ => Flow::Continue,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: Rect = Rect { left: 2560, top: -200, width: 2560, height: 1440 };

    fn cover(width: u32, height: u32) -> Cover {
        Cover::new(MONITOR, Size { width, height }).unwrap()
    }

    #[test]
    fn the_same_size_maps_by_the_monitor_s_corner_only() {
        let c = cover(2560, 1440);
        for (x, y) in [(0, 0), (1, 2), (2559, 1439), (1280, 720)] {
            let screen = Point { x: MONITOR.left + x, y: MONITOR.top + y };
            assert_eq!(c.to_buffer(screen), Point { x, y });
            assert_eq!(c.to_screen(Point { x, y }), screen);
        }
    }

    #[test]
    fn a_smaller_buffer_is_stretched_and_points_come_back() {
        let c = cover(1920, 1080);
        assert_eq!(c.to_buffer(Point { x: MONITOR.left, y: MONITOR.top }), Point { x: 0, y: 0 });
        assert_eq!(c.to_buffer(Point { x: MONITOR.left + 2559, y: MONITOR.top + 1439 }), Point { x: 1919, y: 1079 });
        assert_eq!(c.to_buffer(Point { x: MONITOR.left + 1280, y: MONITOR.top + 720 }), Point { x: 960, y: 540 });
        for x in (0..1920).step_by(7) {
            let p = Point { x, y: x * 1080 / 1920 };
            assert_eq!(c.to_buffer(c.to_screen(p)), p);
        }
        // the centre the game puts the cursor at is the monitor's
        assert_eq!(c.to_screen(Point { x: 960, y: 540 }), Point { x: MONITOR.left + 1280, y: MONITOR.top + 720 });
    }

    #[test]
    fn points_off_the_monitor_stay_off_it_for_the_engine_s_clamp_and_the_cursor_stays_on_it() {
        let c = cover(1280, 720);
        assert!(c.to_buffer(Point { x: MONITOR.left - 50, y: MONITOR.top - 1 }).x < 0);
        assert!(c.to_buffer(Point { x: MONITOR.left + 3000, y: 0 }).x >= 1280);
        // the engine clamps its cursor to the buffer's size, one past its last pixel
        assert_eq!(c.to_screen(Point { x: 1280, y: 720 }), Point { x: MONITOR.left + 2559, y: MONITOR.top + 1439 });
        assert_eq!(c.to_screen(Point { x: -5, y: -5 }), Point { x: MONITOR.left, y: MONITOR.top });
    }

    #[test]
    fn a_run_is_decided_once_and_its_swap_chain_once() {
        let started = step(Display::Unread, Event::Started { borderless: true });
        assert_eq!(started, Display::Borderless { chain: Chain::Unmade, window: Window::Framed });
        assert_eq!(step(started, Event::Started { borderless: false }), started);
        let exclusive = step(Display::Unread, Event::Started { borderless: false });
        assert_eq!(exclusive, Display::Exclusive { chain: Chain::Unmade });
        let made = step(started, Event::Made(Chain::Flip { tearing: true }));
        assert_eq!(step(made, Event::Made(Chain::Stock)), made);
        let covered = step(made, Event::Covered(cover(1920, 1080)));
        assert_eq!(covered, Display::Borderless { chain: Chain::Flip { tearing: true }, window: Window::Covering(cover(1920, 1080)) });
        assert_eq!(step(covered, Event::Framed), made);
        assert_eq!(Cover::new(MONITOR, Size { width: 16385, height: 1 }), None);
        // an exclusive run takes its swap chain once (the frame warp's flip model, or the engine's), and no window
        let flip = step(exclusive, Event::Made(Chain::Flip { tearing: false }));
        assert_eq!(flip, Display::Exclusive { chain: Chain::Flip { tearing: false } });
        for event in [Event::Made(Chain::Stock), Event::Covered(cover(1, 1)), Event::Framed] {
            assert_eq!(step(flip, event), flip);
        }
        assert_eq!(step(exclusive, Event::Covered(cover(1, 1))), exclusive);
    }

    #[test]
    fn a_flip_swap_chain_tears_only_without_a_sync_interval_and_resizes_with_its_flag() {
        let tearing = Chain::Flip { tearing: true };
        assert_eq!(tearing.present_flags(0, Tears::Allowed), Some(PRESENT_ALLOW_TEARING));
        assert_eq!(tearing.present_flags(1, Tears::Allowed), Some(0));
        // the frame warp's pictures presented tear-free (Vertical sync): no flag at sync interval 0
        assert_eq!(tearing.present_flags(0, Tears::Never), Some(0));
        assert_eq!(Chain::Flip { tearing: false }.present_flags(0, Tears::Allowed), Some(0));
        assert_eq!(Chain::Stock.present_flags(0, Tears::Allowed), None);
        assert_eq!(tearing.resize_flags(), Some(ALLOW_TEARING));
        assert_eq!(Chain::Flip { tearing: false }.resize_flags(), None);
        assert_eq!(Chain::Stock.resize_flags(), None);
    }
}
