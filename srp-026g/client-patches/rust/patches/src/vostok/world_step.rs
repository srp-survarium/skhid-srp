//! The world of a match as it goes on, for patch 522 (world_step). On the match's own thread.

use engine_math::GameTime;
use game_core::statistics::Place;
use game_core::step::{Places, Steps, Stop};

use super::cell::GameCell;
use super::context::Context;
use super::{command_line, console, departed};
use super::hook::{Handle, Thread};
use super::physics_world::TickedWorld;
use super::presence::{self, Change};
use super::ticks::{self, Step, TickList};
use super::types::Tick;
use super::world::read;
use super::world_state::State;
use crate::raw::{self, site};

/// The world of a match.
#[derive(Clone, Copy)]
pub struct MatchWorld<'t> {
    pub(super) core: raw::CoreWorld,
    pub(super) thread: &'t Thread,
}

impl<'t> MatchWorld<'t> {
    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    pub fn now(&self) -> GameTime {
        // SAFETY: a live match's, as every other of this type.
        GameTime(unsafe { read(self.core.time()) })
    }

    pub(super) fn places(&self) -> Places {
        // SAFETY: as `now`.
        Places(unsafe { read(self.core.active_places()) })
    }

    pub(super) fn set_places(&self, places: Places) {
        // SAFETY: as `now`.
        unsafe { self.core.active_places().write(places.0) }
    }

    /// The match's rules, in the order they joined it.
    pub(super) fn rules(&self) -> impl Iterator<Item = raw::MatchRule> + use<> {
        // SAFETY: as `now`; the rules join a match before it begins and leave it after its end.
        unsafe {
            let first = self.core.rules_begin().expect("a match's rules");
            let count = self.core.rules_end().and_then(|end| end.index_from(first)).expect("a match's rules");
            (0..count).map(move |which| first.at(which).rule().expect("a rule"))
        }
    }

    /// A place's entry.
    ///
    /// # Safety
    /// The match has the place.
    pub(super) unsafe fn place(&self, place: usize) -> raw::CorePlace {
        // SAFETY: the caller's.
        unsafe { self.core.places().expect("a match's places").at(place) }
    }

    /// It goes on to a time that is no farther than the end of the step it is in: everything that goes by its time is called.
    pub fn pass(&self, end: GameTime) {
        let step = Step { elapsed: end.elapsed(self.now()), end, is_whole: end.0.is_multiple_of(Tick::MS) };
        // SAFETY: as `now`.
        unsafe {
            for list in 0..TickList::COUNT {
                ticks::call(self.core, list, step);
            }
            self.core.time().write(end.0);
            self.core.maximum_time().write(read(self.core.maximum_time()).max(end.0));
        }
    }

    /// Somebody comes into the match.
    fn comes(&self, place: usize, time: GameTime) {
        // SAFETY: as `now`; an input is of a place of the match, whose node is in no list while they are not in it.
        unsafe {
            presence::change(self.core, Change::Comes, place, time);
            if let Some(turn) = departed::Turn::of(self.thread, self.core, place as u32) {
                crate::departed::entered(&turn);
            }
            self.set_places(self.places().with(place));
            ticks::join(self.core, self.place(place).node(), TickList::Players);
            for rule in self.rules() {
                raw::engine_rule_comes(Some(rule), place as u32, time.0);
            }
        }
    }

    /// Somebody leaves it. The rules are told while they are in it still.
    fn leaves(&self, place: usize, time: GameTime) {
        // SAFETY: as `comes`.
        unsafe {
            presence::change(self.core, Change::Leaves, place, time);
            for rule in self.rules() {
                raw::engine_rule_leaves(Some(rule), place as u32, time.0);
            }
            if let Some(turn) = departed::Turn::of(self.thread, self.core, place as u32) {
                crate::departed::left(&turn);
            }
            self.set_places(self.places().without(place));
            ticks::leave(self.core, self.place(place).node());
        }
    }
}

/// A world that is to go on to a time.
pub struct Run<'t> {
    pub world: MatchWorld<'t>,
    /// The kept state it was at last.
    state: raw::HistoryItem,
    /// What the players' inputs change next.
    change: Option<raw::InputEvent>,
    pub until: GameTime,
}

/// Those who come and leave are bits of the first word of what a place's input changes.
const COMES: u8 = 1;
const LEAVES: u8 = 2;

impl<'t> Run<'t> {
    pub fn of(ctx: &'t Context<'_>) -> Run<'t> {
        use site::world_step_run as at;
        // SAFETY: at tick_events' start EAX is a state the live core keeps, and the rest is on the stack.
        unsafe {
            let told = at::arguments(ctx).expect("step: tick_events' arguments");
            Run {
                world: MatchWorld { core: told.core().expect("step: a world"), thread: ctx.thread() },
                state: at::state(ctx).expect("step: the state it is at"),
                change: told.change(),
                until: GameTime(read(told.until())),
            }
        }
    }

    /// Once it is at the newest state it keeps, nothing of what it did is to be done again.
    pub fn is_up_to_date(&self) {
        // SAFETY: `of`'s contract.
        unsafe {
            if self.state.newer().is_none() {
                self.world.core.again_from().write(u32::MAX);
            }
        }
    }

    pub fn next_stop(&self) -> Stop {
        // SAFETY: `of`'s contract.
        unsafe {
            let steps = Steps { first: read(self.world.core.tick_ms()), each: Tick::MS };
            steps.next_stop(self.world.now(), self.change.map(|change| GameTime(read(change.time()))), self.until)
        }
    }

    /// Who comes and who leaves by the next of the players' inputs. What else those change, each player's own tick takes.
    pub fn take_change(&mut self) {
        let change = self.change.expect("step: a stop where something changes");
        // SAFETY: `of`'s contract; an event has an entry for each place.
        unsafe {
            let time = GameTime(read(change.time()));
            for place in 0..Place::COUNT {
                let kinds = change.changes().at(place).kinds();
                if read(kinds) & COMES != 0 {
                    self.world.comes(place, time);
                }
                if read(kinds) & LEAVES != 0 {
                    self.world.leaves(place, time);
                }
            }
            self.change = change.next();
        }
    }

    /// What the world is now is kept in the state after the one it was at last, a new one if that was the newest.
    pub fn keep(&mut self, save: impl FnOnce(&MatchWorld<'t>, &State)) {
        let core = self.world.core;
        // SAFETY: `of`'s contract; the core's states are linked from the oldest to the newest.
        unsafe {
            let next = self.state.newer();
            let state = next.unwrap_or_else(|| raw::engine_new_state(Some(core)).expect("step: room for a state"));
            save(&self.world, &State(state));
            if next.is_none() {
                core.states().write(read(core.states()).wrapping_add(1));
                state.set_newer(None);
                state.set_older(core.newest_state());
                match core.oldest_state() {
                    Some(_) => core.newest_state().expect("step: the newest state").set_newer(Some(state)),
                    None => core.set_oldest_state(Some(state)),
                }
                core.set_newest_state(Some(state));
            }
            self.state = state;
        }
    }
}

/// Whether the game was started with `-dump_hashes`: every stop of a world's way then says in the game's log what the world
/// is there, as a number (tick_events 0x2D2233, 0x2D2432). Two games that play one replay are compared by those lines.
pub fn says_hashes(thread: &Thread) -> bool {
    static ASKED: GameCell<Option<bool>> = GameCell::new(None);
    ASKED.get(thread).unwrap_or_else(|| {
        let said = command_line::read(thread).split(|&byte| byte == b' ').any(|word| word == b"-dump_hashes");
        ASKED.set(thread, Some(said));
        said
    })
}

/// `hash : <s>.<ms> 0x<hash>` and its zero, as the game's format `hash : %d.%03d 0x%08x` writes it.
fn hash_line(time: GameTime, hash: u32) -> [u8; 40] {
    let mut line = [0; 40];
    let mut at = 0;
    let mut put = |byte: u8| {
        line[at] = byte;
        at += 1;
    };
    b"hash : ".iter().for_each(|&byte| put(byte));
    let seconds = time.0 / 1000;
    let mut digits = [0; 10];
    let mut count = 0;
    let mut rest = seconds;
    loop {
        digits[count] = b'0' + (rest % 10) as u8;
        count += 1;
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    digits[..count].iter().rev().for_each(|&digit| put(digit));
    put(b'.');
    let ms = time.0 % 1000;
    [ms / 100, ms / 10 % 10, ms % 10].iter().for_each(|&digit| put(b'0' + digit as u8));
    b" 0x".iter().for_each(|&byte| put(byte));
    (0..8).rev().for_each(|nibble| put(b"0123456789abcdef"[((hash >> (4 * nibble)) & 15) as usize]));
    line
}

impl<'t> Run<'t> {
    /// What the world is now, said as a number in the game's log (`-dump_hashes`; tick_events 0x2D2432..0x2D254C). As the
    /// original it lays the world into a state that is nobody's, on the stack, and says that state's hash with its time.
    #[cold]
    #[inline(never)]
    pub fn say_hash(&self, save: impl FnOnce(&MatchWorld<'t>, &State)) {
        let mut room = core::mem::MaybeUninit::<raw::HistoryItemStorage>::uninit();
        let scratch = raw::HistoryItemStorage::unwritten(&mut room);
        let now = self.world.now();
        // SAFETY: `of`'s contract; the room is a state's, made before anything is laid into it and ended before it goes.
        let hash = unsafe {
            raw::engine_state_make(Some(scratch));
            save(&self.world, &State(scratch));
            scratch.time().write(now.0);
            let hash = raw::engine_state_hash(Some(scratch), Some(self.world.core.presence()));
            raw::engine_state_end(Some(scratch));
            hash
        };
        let line = hash_line(now, hash);
        console::step_line(self.world.thread, core::ffi::CStr::from_bytes_until_nul(&line).expect("step: a line that ends"));
    }
}

/// The bodies of the world go their step.
pub fn physics<'t>(ctx: &'t Context<'_>) -> (TickedWorld<'t>, u32, GameTime) {
    use site::world_step_physics as at;
    // SAFETY: at the delegate's start ECX is a live core, and the step is on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("step: a step");
        let world = TickedWorld::from_raw(ctx.thread(), at::core(ctx).expect("step: whose bodies").physics());
        (world.expect("step: a world with bodies"), read(told.elapsed()), GameTime(read(told.time())))
    }
}

/// The world's own effects, which are no player's, go on to the step's end.
pub fn effects(ctx: &Context<'_>) {
    use site::world_step_effects as at;
    // SAFETY: as in `physics`.
    unsafe {
        let effects = at::core(ctx).expect("step: whose effects").effects();
        raw::engine_effects_tick(Some(effects), read(at::arguments(ctx).expect("step: a step").time()));
        raw::engine_effects_update(Some(effects));
    }
}
