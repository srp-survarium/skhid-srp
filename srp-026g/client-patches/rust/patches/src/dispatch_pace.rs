//! Patch 411: while a match is shown, a frame makes its resources for at
//! most BUDGET (the freeze of every game when a player joins; #3598).
//!
//! The frame thread's dispatch (engine_world::tick's
//! resources::dispatch_callbacks, 0x13CE0) makes every resource its thread
//! is to make (create_resources 0x103460: an effect compiled, its shaders
//! made) and ends every finished query (end_and_delete_self: the callbacks
//! that make models, skins, players) in one call, with no budget: a player
//! who joins brings his kits' to every game of the match at once.
//!
//! Here (vostok::dispatch reads the walks and puts items back):
//! - `on_create`, `on_ready`: each walk's next item in the per-frame
//!   dispatch goes now while BUDGET of the dispatch's items lasts, one of
//!   each walk at least whatever it costs ([`turn`]); else it and the rest
//!   of its walk go back to the front of the thread's list, in their order,
//!   for the next frame: a query left there is one that came later, as a
//!   slower load's does.
//! - `on_ended`: the per-frame dispatch's walks over: the hold, the line.
//!
//! The per-frame dispatch makes everything at once, as the game, unless a
//! match is shown, and also while a thread waits for a gun cook, with
//! SKHID_DISPATCH_LOG=unpaced, and once the frame thread was kept behind
//! HOLD lately ([`held_after`]: what bounds how much later a join's install
//! can be). Every other dispatch is the game's (a wait loop's, a match's
//! load, the lobby, another thread's, the exit's). Nothing a match computes
//! changes: a joiner's place is installed when its cook ends, an event the
//! server orders.
//!
//! SKHID_DISPATCH_LOG: `on` writes a line for each per-frame dispatch of a
//! shown match with items (made and ended, their µs, the largest, how many
//! left, the hold); `unpaced` the same lines with everything made at once,
//! as before this patch.

#![forbid(unsafe_code)]

use crate::vostok::bake_gpu::{Ms, Stamp};
use crate::vostok::dispatch::{self, Item, Walk};
use crate::vostok::gun_cook;
use crate::vostok::log::{line, Piece};
use crate::vostok::renderer::get_environment;
use crate::vostok::world::match_shown;
use crate::vostok::{Context, DispatchPaceOnCreateExit, DispatchPaceOnReadyExit, Flow, Lock, NoExit, Thread};

/// A frame's time for its dispatch's items while a match is shown, from its
/// first item (a model's surfaces are 1.5 ms on average in a match's load,
/// up to 89 ms; an effect's compile is one item too). One of each walk goes
/// whatever it costs: no item is ever split.
const BUDGET: Ms = Ms::new(2.0);
/// The most the frame thread is kept behind lately, µs: past it every item
/// goes at once.
const HOLD: u32 = 1500 * 1000;
/// The hold comes back at one µs in RETURN of real time.
const RETURN: u32 = 20;

/// SKHID_DISPATCH_LOG, read at its first use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Log {
    Unread,
    Off,
    /// A line for each per-frame dispatch of a shown match with items.
    On,
    /// The lines, and every item at once, as the game.
    Unpaced,
}

/// How a per-frame dispatch's items go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pace {
    /// While BUDGET lasts, one of each walk at least; the rest wait.
    Budget,
    /// Every one now, as the game.
    All(Why),
}

/// Why a per-frame dispatch is the game's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    /// No match shown (the lobby, a match's load behind its screen).
    Unshown,
    /// A thread waits for a gun cook, whose models this thread makes.
    Awaited,
    /// SKHID_DISPATCH_LOG=unpaced.
    Unpaced,
    /// The frame thread was kept behind HOLD lately.
    Held,
}

/// Whether the last per-frame dispatch left items in its lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Behind {
    Level,
    Left,
}

/// An item's turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Now,
    /// Back in its list with the rest of its walk, for the next frame.
    Later,
}

/// How a per-frame dispatch's items go: as the game, but while a match is
/// shown with nothing waiting on this thread's work and hold to spare.
fn pace(shown: bool, awaited: bool, log: Log, held: u32) -> Pace {
    if !shown {
        Pace::All(Why::Unshown)
    } else if awaited {
        Pace::All(Why::Awaited)
    } else if log == Log::Unpaced {
        Pace::All(Why::Unpaced)
    } else if held >= HOLD {
        Pace::All(Why::Held)
    } else {
        Pace::Budget
    }
}

/// An item's turn: `done` items of its walk went in this dispatch, `spent`
/// since its first item.
fn turn(pace: Pace, done: u32, spent: Ms) -> Turn {
    match pace {
        Pace::Budget if done > 0 && spent >= BUDGET => Turn::Later,
        Pace::Budget | Pace::All(_) => Turn::Now,
    }
}

/// The hold, µs, after `elapsed` µs from one per-frame dispatch's end to
/// the next's: grown by it when the first left items (they waited that
/// long more), less RETURN's part of it. With the hold spent nothing is
/// left, so in any span T the frame thread is kept behind at most
/// HOLD + T / RETURN, and one frame more.
fn held_after(held: u32, elapsed: u32, behind: Behind) -> u32 {
    let grown = match behind {
        Behind::Left => elapsed,
        Behind::Level => 0,
    };
    held.saturating_add(grown).saturating_sub(elapsed / RETURN)
}

/// A walk's items in a dispatch: gone, their µs, left.
#[derive(Clone, Copy, Debug, Default)]
struct Tally {
    done: u32,
    us: u32,
    left: u32,
}

/// The per-frame dispatch's walks under way.
struct Slice {
    pace: Pace,
    /// Its first item's start.
    began: Stamp,
    /// The item under way: its walk and its start.
    under: Option<(Walk, Stamp)>,
    create: Tally,
    end: Tally,
    /// The longest item, µs.
    largest: u32,
}

impl Slice {
    fn tally(&mut self, walk: Walk) -> &mut Tally {
        match walk {
            Walk::Create => &mut self.create,
            Walk::End => &mut self.end,
        }
    }

    /// The item under way over at `now`: its time to its walk.
    fn close(&mut self, thread: &Thread, now: Stamp) {
        if let Some((walk, since)) = self.under.take() {
            let us = since.ms_to(now, thread).micros();
            let tally = self.tally(walk);
            tally.us = tally.us.saturating_add(us);
            self.largest = self.largest.max(us);
        }
    }
}

/// The one owner: the log's mode, the walks under way, the hold.
struct Pacer {
    log: Log,
    /// The per-frame dispatch's walks, from its first item to its end.
    walks: Option<Slice>,
    /// µs the frame thread was kept behind lately ([`held_after`]).
    held: u32,
    /// The last per-frame dispatch's end, and whether it left items.
    last: Option<(Stamp, Behind)>,
}

static PACER: Lock<Pacer> = Lock::new(Pacer { log: Log::Unread, walks: None, held: 0, last: None });

impl Pacer {
    fn log(&mut self, thread: &Thread) -> Log {
        if self.log == Log::Unread {
            self.log = read_log(thread);
        }
        self.log
    }

    /// An item of `walk` at `now`: its turn (counted when it goes now).
    fn item(&mut self, thread: &Thread, walk: Walk, now: Stamp, shown: bool, awaited: bool) -> Turn {
        let (log, held) = (self.log(thread), self.held);
        let slice = self.walks.get_or_insert_with(|| Slice {
            pace: pace(shown, awaited, log, held),
            began: now,
            under: None,
            create: Tally::default(),
            end: Tally::default(),
            largest: 0,
        });
        slice.close(thread, now);
        let turn = turn(slice.pace, slice.tally(walk).done, slice.began.ms_to(now, thread));
        if turn == Turn::Now {
            slice.tally(walk).done += 1;
            slice.under = Some((walk, now));
        }
        turn
    }

    /// `count` items of `walk` left in its list.
    fn left(&mut self, walk: Walk, count: u32) {
        if let Some(slice) = self.walks.as_mut() {
            slice.tally(walk).left += count;
        }
    }

    /// The per-frame dispatch's walks over at `now`: what they did (none
    /// when they had no item), the hold counted.
    fn ended(&mut self, thread: &Thread, now: Stamp) -> Option<Slice> {
        let mut slice = self.walks.take();
        if let Some(slice) = slice.as_mut() {
            slice.close(thread, now);
        }
        let behind = match &slice {
            Some(s) if s.create.left + s.end.left > 0 => Behind::Left,
            _ => Behind::Level,
        };
        if let Some((at, was)) = self.last {
            self.held = held_after(self.held, at.ms_to(now, thread).micros(), was);
        }
        self.last = Some((now, behind));
        slice
    }
}

/// An item of the per-frame dispatch: now, or left with the rest of its
/// walk (the hook then leaves by `left`).
fn item(thread: &Thread, item: Item<'_>) -> Turn {
    let walk = item.walk();
    let (now, shown, awaited) = (Stamp::now(thread), match_shown(thread), gun_cook::awaited(thread));
    let turn = PACER.with(thread, |p| p.item(thread, walk, now, shown, awaited));
    if turn == Turn::Later {
        let count = item.leave();
        PACER.with(thread, |p| p.left(walk, count));
    }
    turn
}

/// `resources.create_next`: create_resources at a query.
pub fn on_create(ctx: &mut Context<'_>) -> Flow<DispatchPaceOnCreateExit> {
    let ctx: &Context<'_> = ctx;
    match Item::at_create(ctx).map(|it| item(ctx.thread(), it)) {
        Some(Turn::Later) => Flow::Exit(DispatchPaceOnCreateExit::Left),
        Some(Turn::Now) | None => Flow::Continue,
    }
}

/// `resources.query_ready`: the finished queries' walk at one.
pub fn on_ready(ctx: &mut Context<'_>) -> Flow<DispatchPaceOnReadyExit> {
    let ctx: &Context<'_> = ctx;
    match Item::at_end(ctx).map(|it| item(ctx.thread(), it)) {
        Some(Turn::Later) => Flow::Exit(DispatchPaceOnReadyExit::Left),
        Some(Turn::Now) | None => Flow::Continue,
    }
}

/// `resources.queries_ended`: the per-frame dispatch's walks over.
pub fn on_ended(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if !dispatch::frame_walks_ended(ctx) {
        return Flow::Continue;
    }
    let thread = ctx.thread();
    let now = Stamp::now(thread);
    let (slice, held, log) = PACER.with(thread, |p| (p.ended(thread, now), p.held, p.log(thread)));
    if let (Some(slice), Log::On | Log::Unpaced) = (slice, log)
        && slice.pace != Pace::All(Why::Unshown)
    {
        log_slice(thread, &slice, now, held);
    }
    Flow::Continue
}

/// SKHID_DISPATCH_LOG: `on` or `1`, `unpaced`; anything else off.
fn read_log(thread: &Thread) -> Log {
    let mut room = [0u8; 12];
    let len = get_environment(thread, c"SKHID_DISPATCH_LOG", &mut room);
    let value = room.get(..len).unwrap_or(&[]);
    let log = if value.eq_ignore_ascii_case(b"on") || value == b"1" {
        Log::On
    } else if value.eq_ignore_ascii_case(b"unpaced") {
        Log::Unpaced
    } else {
        Log::Off
    };
    match log {
        Log::On => line(&[Piece::Text("dispatch_pace: SKHID_DISPATCH_LOG on: a line a frame with resources made")]),
        Log::Unpaced => line(&[Piece::Text("dispatch_pace: SKHID_DISPATCH_LOG unpaced: a line a frame with resources \
                                            made; every one at once")]),
        Log::Off | Log::Unread => {}
    }
    log
}

/// A per-frame dispatch's line: its µs from its first item, the resources
/// made and the queries ended (their µs, how many left in their lists), the
/// longest item, the hold, and how it went.
fn log_slice(thread: &Thread, slice: &Slice, now: Stamp, held: u32) {
    use Piece::{Dec, Text};
    let how = match slice.pace {
        Pace::Budget => "paced",
        Pace::All(Why::Unpaced) => "unpaced",
        Pace::All(Why::Held) => "held",
        Pace::All(Why::Awaited) => "awaited",
        Pace::All(Why::Unshown) => "unshown",
    };
    line(&[Text("dispatch frame: us "), Dec(slice.began.ms_to(now, thread).micros()),
           Text(", made "), Dec(slice.create.done), Text(" us "), Dec(slice.create.us),
           Text(" left "), Dec(slice.create.left), Text(", ended "), Dec(slice.end.done), Text(" us "),
           Dec(slice.end.us), Text(" left "), Dec(slice.end.left), Text(", largest us "), Dec(slice.largest),
           Text(", held ms "), Dec(held / 1000), Text(", "), Text(how)]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shown_match_paces_unless_awaited_unpaced_or_held() {
        assert_eq!(pace(true, false, Log::Off, 0), Pace::Budget);
        assert_eq!(pace(true, false, Log::On, HOLD - 1), Pace::Budget);
        assert_eq!(pace(false, false, Log::On, 0), Pace::All(Why::Unshown), "the lobby, a load: the game's");
        assert_eq!(pace(true, true, Log::Off, 0), Pace::All(Why::Awaited));
        assert_eq!(pace(true, false, Log::Unpaced, 0), Pace::All(Why::Unpaced));
        assert_eq!(pace(true, false, Log::Off, HOLD), Pace::All(Why::Held));
    }

    #[test]
    fn a_walk_goes_while_the_budget_lasts_one_at_least() {
        let ms = Ms::new;
        assert_eq!(turn(Pace::Budget, 0, ms(0.0)), Turn::Now);
        assert_eq!(turn(Pace::Budget, 0, ms(50.0)), Turn::Now, "a walk's first, whatever was spent");
        assert_eq!(turn(Pace::Budget, 3, ms(1.9)), Turn::Now);
        assert_eq!(turn(Pace::Budget, 1, BUDGET), Turn::Later);
        for why in [Why::Unshown, Why::Awaited, Why::Unpaced, Why::Held] {
            assert_eq!(turn(Pace::All(why), 100, ms(500.0)), Turn::Now);
        }
    }

    #[test]
    fn the_hold_grows_while_items_wait_and_comes_back_slowly() {
        assert_eq!(held_after(0, 33_000, Behind::Left), 33_000 - 33_000 / RETURN);
        assert_eq!(held_after(0, 33_000, Behind::Level), 0);
        assert_eq!(held_after(HOLD, 20_000, Behind::Level), HOLD - 1_000);
        assert_eq!(held_after(u32::MAX - 5, 1_000, Behind::Left), u32::MAX - 50);
    }

    /// Frames `frame_us` apart, items left behind each one while paced: the
    /// time kept behind in `seconds` of frames, and the frames paced.
    fn behind(frame_us: u32, seconds: u32) -> (u32, u32) {
        let (mut held, mut kept, mut paced) = (0u32, 0u32, 0u32);
        let mut was = Behind::Level;
        for _ in 0..seconds * 1_000_000 / frame_us {
            held = held_after(held, frame_us, was);
            if was == Behind::Left {
                kept += frame_us;
            }
            was = match pace(true, false, Log::Off, held) {
                Pace::Budget => {
                    paced += 1;
                    Behind::Left
                }
                Pace::All(_) => Behind::Level,
            };
        }
        (kept, paced)
    }

    #[test]
    fn a_backlog_that_never_ends_is_kept_behind_hold_and_a_twentieth_at_most() {
        for (frame_us, seconds) in [(33_333, 15), (33_333, 25), (16_667, 15), (100_000, 60)] {
            let (kept, paced) = behind(frame_us, seconds);
            let bound = HOLD + seconds * 1_000_000 / RETURN + frame_us;
            assert!(kept <= bound, "{frame_us} us frames, {seconds} s: kept {kept} us, bound {bound}");
            assert!(paced > 0);
        }
        let (kept, _) = behind(33_333, 15);
        assert!(kept >= HOLD, "it paces until the hold is spent: {kept}");
    }
}
