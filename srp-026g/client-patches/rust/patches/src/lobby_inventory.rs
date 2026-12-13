//! Patch 294: the lobby movie given what an inventory action changed, not the whole inventory
//! (docs/notes/lobby-prediction.md, "One item, one item's work"; the owner, 2026-12-05: "1-2
//! frame freezes" changing a modification or upgrading).
//!
//! lobby_client::process_succeeded_inventory_action gives the movie the whole inventory
//! (fill_inventory_contents: an object built for every item, root.setup_inventory_data) after
//! three answers, each of which changed one item or none:
//!
//! - `83 46 07`, a modification's offer: the item's reroll_time written, which srp keeps at 0 and
//!   the movie does not show: nothing is given;
//! - `83 46 08`, a modification chosen: the item alone (update_inventory_item), when the whole
//!   inventory would give it nothing else ([`vostok::lobby_inventory::chosen_alone`]); else the
//!   whole inventory as before;
//! - `83 46 09`, an upgrade: nothing when the movie showed its result at once (its craft_item's
//!   fourth argument 1, [`on_lobby_call`]; srp follows every upgrade with the account's push, its
//!   `89`, the inventory with the donor gone, which the exe gives the movie whole); the whole
//!   inventory, as before, when it did not (it could not work the result out).
//!
//! The rest of the game reads its own inventory, written by then; fill_inventory_contents only
//! builds the movie's array and raises the lobby logic's `inventory_content_filled`, whose one
//! handler is the tutorial's (srp has none).
//!
//! With `SKHID_LOBBY_TIMING=on` (read once, at the start, where the timing's hooks are then
//! written; off, the exe keeps the game's bytes there) the lobby's thread's work for its movie is
//! timed: each call into the movie (root.setup_inventory_data, with the time the whole inventory's
//! objects took to build before, root.update_inventory_item, root.fill_player_profile_items and
//! root.ranking_set_data always logged, any other call of 1 ms or more), each call of the movie to
//! the exe of 1 ms or more, and each frame's sums: the
//! movie's advance (a click's handler runs in it, and what the movie draws again), the calls into
//! it, the exe's work at its calls. A frame's line is written for a click (the movie's mark after
//! a request it showed at once), a call's line, 5 ms of such work, or 20 ms in all.
#![forbid(unsafe_code)]

use crate::vostok::clock::{counter, divide, frequency};
use crate::vostok::log::{Piece, parts};
use crate::vostok::{
    Context, Flow, GameCell, LobbyCall, LobbyInventoryOnChoiceExit, LobbyInventoryOnLobbyCallExit,
    LobbyInventoryOnOfferExit, LobbyInventoryOnUpgradeExit, Lock, NoExit, Thread, ThreadId, lobby_inventory,
};

/// `83 46 07`: nothing given (the offer changes nothing the movie shows).
pub fn on_offer(_ctx: &mut Context<'_>) -> Flow<LobbyInventoryOnOfferExit> {
    Flow::Exit(LobbyInventoryOnOfferExit::Sent)
}

/// `83 46 08`: the chosen item alone, or the whole inventory when that would differ.
pub fn on_choice(ctx: &mut Context<'_>) -> Flow<LobbyInventoryOnChoiceExit> {
    if lobby_inventory::chosen_alone(ctx) {
        Flow::Exit(LobbyInventoryOnChoiceExit::Sent)
    } else {
        Flow::Continue
    }
}

/// What the last upgrade the movie asked for (craft_item) said of its result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Upgrade {
    /// None asked since the last answer.
    Unasked,
    /// The movie showed its result at once (its guess, which srp's `89` answers).
    Shown,
    /// The movie could not: the answer's inventory is all it gets.
    NotShown,
}

static UPGRADE: GameCell<Upgrade> = GameCell::new(Upgrade::Unasked);

/// The lobby movie's calls: an upgrade asked (craft_item: item, donor, money, shown).
pub fn on_lobby_call(ctx: &mut Context<'_>) -> Flow<LobbyInventoryOnLobbyCallExit> {
    let Some(call) = LobbyCall::at(ctx) else { return Flow::Continue };
    if call.method().to_bytes() == b"craft_item" {
        let asked = if call.uint_argument(3) == Some(1) { Upgrade::Shown } else { Upgrade::NotShown };
        UPGRADE.set(call.thread(), asked);
    }
    if lobby_inventory::timing_on() {
        called(&call);
    }
    Flow::Continue
}

/// `83 46 09`: nothing given when the movie showed the upgrade at once (srp's `89` after it gives
/// the inventory), else the whole inventory, as the stock game gives it.
pub fn on_upgrade(ctx: &mut Context<'_>) -> Flow<LobbyInventoryOnUpgradeExit> {
    let thread = ctx.thread();
    let asked = UPGRADE.get(thread);
    UPGRADE.set(thread, Upgrade::Unasked);
    match asked {
        Upgrade::Shown => Flow::Exit(LobbyInventoryOnUpgradeExit::Sent),
        Upgrade::Unasked | Upgrade::NotShown => Flow::Continue,
    }
}

/// memory.arenas_ready: the timing's hooks written when `SKHID_LOBBY_TIMING` is on.
pub fn on_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if lobby_inventory::timing_asked(ctx.thread()) {
        // a refusal leaves the game's bytes: the timing stays off (nothing to log this early)
        let _ = lobby_inventory::start_timing(ctx);
    }
    Flow::Continue
}

/// The scopes open at once: the movie's advance, the exe's calls into the movie and the movie's
/// calls to the exe run nested (a click's handler calls the exe, which calls the movie).
const DEPTH: usize = 8;

/// The longest method name kept (the lobby's are `root.<name>`, under 40 bytes).
const NAME: usize = 48;

/// The movie's mark after a request it showed at once (`LocalPlayerProfile.ACTION_MARK`, its
/// `request_players_range` at this start; lobby-prediction.md, "The mark"): a click.
const MARK_CALL: &[u8] = b"request_players_range";
const ACTION_MARK: u32 = 20975 * 100 * 1000;

/// A frame this long is logged whatever ran in it: 1.5 refreshes of a 75 Hz screen, in tenths
/// of a millisecond.
const LONG_FRAME: u32 = 200;

/// A frame whose movie and exe work for the movie took this long is logged (tenths of a ms).
const BUSY_FRAME: u32 = 50;

/// Whose code runs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    /// The movie's advance: its events' handlers (a click's), its timers, its components drawn.
    Advance,
    /// A call of the exe into the movie (Movie::Invoke): the movie's handler.
    Invoke,
    /// A call of the movie to the exe (ExternalInterface.call): the exe's work.
    Callback,
}

#[derive(Clone, Copy)]
struct Open {
    scope: Scope,
    /// The method, copied at the call's start (at most [`NAME`] bytes; none for the advance).
    name: [u8; NAME],
    len: usize,
    start: u64,
    /// The whole inventory's objects' build, for root.setup_inventory_data.
    built: Option<u64>,
}

/// A frame of the lobby: what ran for the movie since the last frame's end, each scope's own
/// time (a call nested in it not counted twice).
#[derive(Clone, Copy)]
struct Frame {
    advance: u64,
    invoked: u64,
    exe: u64,
    /// A mark was asked in it: a click shown at once.
    click: bool,
    /// A call's own line was written in it.
    noted: bool,
}

const QUIET: Frame = Frame { advance: 0, invoked: 0, exe: 0, click: false, noted: false };

struct Timing {
    /// The lobby's thread: its frames' and fill_inventory_contents' (the movie's other callers
    /// are not timed).
    lobby: Option<ThreadId>,
    /// fill_inventory_contents' start, until its setup_inventory_data call.
    filling: Option<u64>,
    open: [Option<Open>; DEPTH],
    /// Scopes open, those past [`DEPTH`] counted only.
    depth: usize,
    /// Since when the innermost open scope runs.
    since: u64,
    frame: Frame,
    /// The last frame's end.
    ended: Option<u64>,
    /// The clicks so far, the last one's time, and the long frames within a second of one.
    clicks: u32,
    clicked: Option<u64>,
    near: u32,
}

static TIMING: Lock<Timing> = Lock::new(Timing {
    lobby: None,
    filling: None,
    open: [None; DEPTH],
    depth: 0,
    since: 0,
    frame: QUIET,
    ended: None,
    clicks: 0,
    clicked: None,
    near: 0,
});

const SETUP: &[u8] = b"root.setup_inventory_data";
const UPDATE: &[u8] = b"root.update_inventory_item";

/// The calls logged whatever they took: the inventory's two, and the two an answer of the
/// server's is seen by, the kit given and the ranking's rows (srp's answers come as rows: a
/// mark's, the presets').
const ALWAYS: [&[u8]; 4] = [SETUP, UPDATE, b"root.fill_player_profile_items", b"root.ranking_set_data"];

impl Timing {
    /// The time since the last change of scope goes to the innermost scope's own.
    fn charge(&mut self, now: u64) {
        let ran = now.wrapping_sub(self.since);
        self.since = now;
        let top = self.depth.checked_sub(1).and_then(|at| self.open.get(at.min(DEPTH - 1))).and_then(|open| *open);
        match top.map(|open| open.scope) {
            Some(Scope::Advance) => self.frame.advance += ran,
            Some(Scope::Invoke) => self.frame.invoked += ran,
            Some(Scope::Callback) => self.frame.exe += ran,
            None => {}
        }
    }

    fn enter(&mut self, now: u64, scope: Scope, method: &[u8], built: Option<u64>) {
        self.charge(now);
        let mut name = [0u8; NAME];
        let len = method.len().min(NAME);
        if let (Some(to), Some(from)) = (name.get_mut(..len), method.get(..len)) {
            to.copy_from_slice(from);
        }
        if let Some(place) = self.open.get_mut(self.depth) {
            *place = Some(Open { scope, name, len, start: now, built });
        }
        self.depth += 1;
    }

    /// The innermost scope ends, when it is a `scope` (another's end is not this one's: a movie
    /// of another menu calls the exe through the same handler).
    fn leave(&mut self, now: u64, scope: Scope) -> Option<Open> {
        let at = self.depth.checked_sub(1)?;
        let top = self.open.get(at).copied();
        if matches!(top, Some(Some(open)) if open.scope != scope) {
            return None;
        }
        self.charge(now);
        self.depth = at;
        self.open.get_mut(at).and_then(Option::take)
    }
}

/// Whether this is the lobby's thread (the first to ask is: a frame's or a fill's).
fn lobby_thread(timing: &mut Timing, me: ThreadId) -> bool {
    *timing.lobby.get_or_insert(me) == me
}

/// fill_inventory_contents' start: on the lobby's thread, its build timed.
pub fn on_fill(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let me = ThreadId::current(thread);
    let now = counter(thread);
    TIMING.with(thread, |timing| {
        if lobby_thread(timing, me) {
            timing.filling = Some(now);
        }
    });
    Flow::Continue
}

/// Movie::Invoke's start: on the lobby's thread, its method copied and its start kept.
pub fn on_invoke(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let me = ThreadId::current(thread);
    if TIMING.with(thread, |timing| timing.lobby != Some(me)) {
        return Flow::Continue;
    }
    let mut name = [0u8; NAME];
    let len = lobby_inventory::invoked_method(ctx, &mut name);
    let name = name.get(..len).unwrap_or(&[]);
    let now = counter(thread);
    TIMING.with(thread, |timing| {
        let built = if name == SETUP { timing.filling.take().map(|start| now.wrapping_sub(start)) } else { None };
        timing.enter(now, Scope::Invoke, name, built);
    });
    Flow::Continue
}

/// Movie::Invoke's end: the call's time logged.
pub fn on_invoked(ctx: &mut Context<'_>) -> Flow<NoExit> {
    left(ctx.thread(), Scope::Invoke);
    Flow::Continue
}

/// The lobby movie's call to the exe, at its start (the lobby's thread): timed until GFx's
/// handler has it back ([`on_called`]); a mark is a click.
fn called(call: &LobbyCall<'_>) {
    let thread = call.thread();
    let me = ThreadId::current(thread);
    let method = call.method().to_bytes();
    let click = method == MARK_CALL && call.uint_argument(0) == Some(ACTION_MARK);
    let now = counter(thread);
    TIMING.with(thread, |timing| {
        if timing.lobby != Some(me) {
            return;
        }
        timing.enter(now, Scope::Callback, method, None);
        if click {
            timing.frame.click = true;
            timing.clicks += 1;
            timing.clicked = Some(now);
        }
    });
}

/// GFx's external interface handler has the game's callback back: the lobby movie's call over.
pub fn on_called(ctx: &mut Context<'_>) -> Flow<NoExit> {
    left(ctx.thread(), Scope::Callback);
    Flow::Continue
}

/// update_ui at the lobby movie's Advance.
pub fn on_advance(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let me = ThreadId::current(thread);
    let now = counter(thread);
    TIMING.with(thread, |timing| {
        if lobby_thread(timing, me) {
            timing.enter(now, Scope::Advance, &[], None);
        }
    });
    Flow::Continue
}

/// The lobby's tick past update_ui: the advance over, and the frame with it.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let me = ThreadId::current(thread);
    let now = counter(thread);
    let second = frequency(thread).max(1);
    let ended = TIMING.with(thread, |timing| {
        if !lobby_thread(timing, me) {
            return None;
        }
        // nothing of the movie's is open here: a scope whose end was not seen goes
        timing.charge(now);
        timing.depth = 0;
        timing.open = [None; DEPTH];
        let frame = core::mem::replace(&mut timing.frame, QUIET);
        let length = timing.ended.replace(now).map(|before| now.wrapping_sub(before))?;
        let near = timing.clicked.is_some_and(|clicked| now.wrapping_sub(clicked) <= second);
        Some((frame, length, near))
    });
    if let Some((frame, length, near)) = ended {
        let length = tenths(thread, length);
        let (clicks, near) = TIMING.with(thread, |timing| {
            if near && length >= LONG_FRAME {
                timing.near += 1;
            }
            (timing.clicks, timing.near)
        });
        report_frame(thread, &frame, length, clicks, near);
    }
    Flow::Continue
}

/// A scope's end on the lobby's thread: a call's time logged.
fn left(thread: &Thread, scope: Scope) {
    let me = ThreadId::current(thread);
    let now = counter(thread);
    let closed = TIMING.with(thread, |timing| if timing.lobby == Some(me) { timing.leave(now, scope) } else { None });
    let Some(open) = closed else { return };
    let took = tenths(thread, now.wrapping_sub(open.start));
    let name = open.name.get(..open.len).unwrap_or(&[]);
    if open.scope == Scope::Advance || !(ALWAYS.contains(&name) || took >= 10) {
        return;
    }
    TIMING.with(thread, |timing| timing.frame.noted = true);
    report(thread, &open, took);
}

/// `ticks` of the performance counter in tenths of a millisecond.
fn tenths(thread: &Thread, ticks: u64) -> u32 {
    let frequency = frequency(thread).max(1);
    u32::try_from(divide(ticks.saturating_mul(10_000), frequency)).unwrap_or(u32::MAX)
}

/// Tenths of a millisecond as `<ms>.<tenth>`.
fn ms(tenths: u32) -> [Piece<'static>; 3] {
    [Piece::Dec(tenths / 10), Piece::Text("."), Piece::Dec(tenths % 10)]
}

fn report(thread: &Thread, open: &Open, took: u32) {
    let name = core::str::from_utf8(open.name.get(..open.len).unwrap_or(&[])).unwrap_or("(not text)");
    let head = [Piece::Text("lobby timing: "), Piece::Text(name), Piece::Text(" ")];
    match (open.scope, open.built) {
        (Scope::Callback, _) => parts(&[&head, &ms(took), &[Piece::Text(" ms in the exe (the movie's call)")]]),
        (_, Some(built)) => parts(&[
            &head,
            &ms(took),
            &[Piece::Text(" ms in the movie, its objects built in ")],
            &ms(tenths(thread, built)),
            &[Piece::Text(" ms before")],
        ]),
        (_, None) => parts(&[&head, &ms(took), &[Piece::Text(" ms in the movie")]]),
    }
}

/// A frame's line: one with a click, a call's line, [`BUSY_FRAME`] of work for the movie or
/// [`LONG_FRAME`] in all.
fn report_frame(thread: &Thread, frame: &Frame, length: u32, clicks: u32, near: u32) {
    let (advance, invoked, exe) = (tenths(thread, frame.advance), tenths(thread, frame.invoked), tenths(thread, frame.exe));
    let busy = advance.saturating_add(invoked).saturating_add(exe) >= BUSY_FRAME;
    if !(frame.click || frame.noted || busy || length >= LONG_FRAME) {
        return;
    }
    let click = [
        Piece::Text(", a click: "),
        Piece::Dec(clicks),
        Piece::Text(" so far, "),
        Piece::Dec(near),
        Piece::Text(" frames of 20 ms or more within 1 s of one"),
    ];
    parts(&[
        &[Piece::Text("lobby timing: movie frame ")],
        &ms(length),
        &[Piece::Text(" ms: its advance ")],
        &ms(advance),
        &[Piece::Text(" ms, calls into it ")],
        &ms(invoked),
        &[Piece::Text(" ms, the exe at its calls ")],
        &ms(exe),
        &[Piece::Text(" ms")],
        if frame.click { click.as_slice() } else { &[] },
    ]);
}
