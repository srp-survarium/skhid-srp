//! Patch 605: a mission's own traps (docs/notes/bear_traps.md, "A mission's own traps"). Every game of
//! a mission has 24 of the game's bear traps in its world, in a set that is in nobody's pocket. The
//! rule's commands lay them and take them away (patch 600), and the match's tables say where one lies
//! and whom it lets pass. What the game hears of a trap that has no owner is nobodys_trap.rs's.
#![forbid(unsafe_code)]

use ::mission_rule::{TrapRow, tables::Point};

use crate::mission_rule;
use crate::vostok::clock;
use crate::vostok::gun_cook::{self, Cooked, Gun};
use crate::vostok::log::{self, Piece::Text};
use crate::vostok::mission_traps::{Set, WorldStart};
use crate::vostok::nobodys_trap::Step;
use crate::vostok::{Context, Flow, Lock, NoExit, Thread};

/// The set of the match that is played, from its world's start to its world's end.
static SET: Lock<Option<Gun>> = Lock::new(None);

/// How long a world's start waits for the set. The loading screen is up meanwhile.
const LONGEST_WAIT_MS: u32 = 20_000;

fn set(thread: &Thread) -> Option<Set<'_>> {
    let id = SET.with(thread, |set| set.as_ref().map(Gun::id))?;
    Set::made(thread, id)
}

/// The world of a mission's match starts. Its form has the traps in it, so a game that cannot make
/// them cannot play the match: it stops here and not at the first world it is sent.
pub fn on_places_bound(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(start) = WorldStart::at(ctx).filter(|start| mission_rule::running(start.thread())) else {
        return Flow::Continue;
    };
    let thread = start.thread();
    let cook = match start.cook_traps() {
        Ok(cook) => cook,
        Err(refusal) => panic!("mission traps: not asked for: {}", refusal.text()),
    };
    wait_for(thread, &cook);
    let Some(set) = Set::made(thread, cook.id()) else { panic!("mission traps: the set was not made") };
    start.bind(&set);
    SET.with(thread, |now| now.replace(cook));
    Flow::Continue
}

/// Runs the game's own callbacks until the cook is over, or for [`LONGEST_WAIT_MS`]. No lock is held:
/// they reach our hooks.
fn wait_for(thread: &Thread, cook: &Gun) {
    let _awaiting = gun_cook::Awaiting::begin(thread);
    let begun = clock::milliseconds(thread);
    while matches!(gun_cook::cooked(thread, cook.id()), Cooked::Cooking { .. })
        && clock::milliseconds(thread).wrapping_sub(begun) < LONGEST_WAIT_MS
    {
        gun_cook::dispatch_callbacks(thread);
    }
}

/// What the rule's commands of a tick, played at `now`, change about `trap`: it lies at a point from
/// now on, or nowhere.
pub fn change(thread: &Thread, trap: TrapRow, lies: Option<Point>, now: u32) {
    let Some(set) = set(thread) else { return };
    match lies {
        Some(point) if !set.lay(trap, point.position(), point.yaw(), now) => {
            log::refusal(thread, &[Text("mission traps: no ground at a trap's point, so it lies nowhere")]);
        }
        Some(_) => {}
        None => set.take(trap),
    }
}

/// The match is unloaded: the traps leave the world as every pocket's do.
pub fn on_unload(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(set) = set(ctx.thread()) {
        set.clear();
    }
    Flow::Continue
}

/// The world is gone, and with it the lists that named the traps.
pub fn on_world_destroyed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let gone = SET.with(ctx.thread(), Option::take);
    // Freed outside the lock: the inventory's own teardown.
    drop(gone);
    Flow::Continue
}

/// Whether a trap of the mission lets the player pass who has stepped on it.
pub fn lets_pass(thread: &Thread, step: &Step) -> bool {
    let trap = set(thread).and_then(|set| set.which(step));
    trap.zip(step.victim).is_some_and(|(trap, victim)| mission_rule::lets_pass(thread, trap, victim))
}
