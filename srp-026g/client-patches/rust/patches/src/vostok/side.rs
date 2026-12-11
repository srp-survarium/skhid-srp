//! Homes for what a patch keeps outside the world (docs/notes/side-state.md).
//!
//! Every world load (game_world_core::deserialize 0x2D2770: each frame's, a rollback's, a server
//! world's, a replay's key frame) puts the engine's own state back, never a patch's. A patch value
//! that a match depends on is therefore one of:
//! - in the world, restored by the patch's own load hook: per player, [`PlayerRecords`];
//! - derived from the world at the end of each load: [`FromWorld`];
//! - kept by match time, so a load of time T reads T's value: [`ByTick`].
//!
//! None of them needs the patch to remember a load. This module owns the one count of loads
//! ([`world_load_began`], at the load's entry, before every other handler of the site), and each
//! home takes what was written before the latest load as gone when it is read: a value no load
//! confirmed is never seen, and a table cannot be forgotten at a load, because it has no load hook
//! of its own.
#![forbid(unsafe_code)]

use super::carry_runtime::Key;
use super::desync::{Load, LoadKind};
use super::types::Tick;
use super::{Context, GameCell, Thread};

/// Which world loads have begun: every load's count, and the count of loads that started a new
/// timeline (a server world, a replay's key frame, a caller not known: anything but this game's
/// own history), so a history kept by tick knows its ticks are another world's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Generation {
    load: u32,
    timeline: u32,
}

impl Generation {
    const FIRST: Generation = Generation { load: 0, timeline: 0 };

    /// The loads begun so far (it wraps): two values written under one count have no load
    /// between them.
    pub fn loads(self) -> u32 {
        self.load
    }

    /// The timelines begun so far (it wraps): two values written under one count are of one
    /// world's ticks, with no server world or key frame loaded between them.
    pub fn timeline(self) -> u32 {
        self.timeline
    }

    /// The generation once a load of `kind` begins (none: a caller the sync log does not know,
    /// taken as another timeline). This game's own history continues the timeline: a frame's
    /// load of the newest state, a rollback's of a kept one, and load_history_state's (0x325270,
    /// on_hash_mismatch's debug compare and dump_game_state), which loads a kept state of this
    /// timeline (0x325291) and then puts the newest back (0x325300): every tick it passes is one
    /// this timeline already ran, so a [`ByTick`] value of it stays that tick's.
    fn next(self, kind: Option<LoadKind>) -> Generation {
        let continues = matches!(kind, Some(LoadKind::Frame | LoadKind::Rollback | LoadKind::History));
        Generation {
            load: self.load.wrapping_add(1),
            timeline: if continues { self.timeline } else { self.timeline.wrapping_add(1) },
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Loads {
    now: Generation,
    last: Option<Load>,
}

static LOADS: GameCell<Loads> = GameCell::new(Loads { now: Generation::FIRST, last: None });

/// `sync.world_load` (0x2D2770's entry), first of the site's chain: a load begins.
pub fn world_load_began(ctx: &Context<'_>) {
    let load = Load::at(ctx);
    LOADS.update(ctx.thread(), |loads| Loads { now: loads.now.next(load.map(|l| l.kind)), last: load });
}

/// The generation now: values written since the latest load began are of it.
pub fn now(thread: &Thread) -> Generation {
    LOADS.get(thread).now
}

/// The latest load (none before the first).
pub fn last_load(thread: &Thread) -> Option<Load> {
    LOADS.get(thread).last
}

/// The end of a world's load (`keeper.world_loaded`, game_world_core::deserialize 0x2D2D5D: every
/// place's current kit and every object loaded), which every load passes, a frame's, a rollback's,
/// a server world's, a replay's key frame and a history load: the one point a [`FromWorld`] is
/// derived at.
pub struct WorldLoaded<'c> {
    thread: &'c Thread,
}

impl<'c> WorldLoaded<'c> {
    /// At `keeper.world_loaded` alone: a patch's own lohook on that site (its chain, with an order).
    pub fn at(ctx: &'c Context<'_>) -> WorldLoaded<'c> {
        WorldLoaded { thread: ctx.thread() }
    }
}

/// A value derived from the world at the end of each load ([`WorldLoaded`], the only way to fill
/// it), by the patch's own reading of it. Every load drops it, a frame's too (game_world_core::move
/// loads the newest state again before each frame's step, 0x2D357A), so a value derived anywhere
/// else (the first tick after a load) would be none during a frame's partial step and in drawing
/// code; derived at the load's end it is there from then until the next load begins. Read before
/// the load's end (the load's own handlers before it), it is none: never the last load's value.
pub struct FromWorld<T: Copy> {
    cell: GameCell<Option<(Generation, T)>>,
}

impl<T: Copy> FromWorld<T> {
    pub const fn new() -> FromWorld<T> {
        FromWorld { cell: GameCell::new(None) }
    }

    /// The value the world just loaded gives.
    pub fn derived(&self, loaded: &WorldLoaded<'_>, value: T) {
        self.cell.set(loaded.thread, Some((now(loaded.thread), value)));
    }

    /// The value derived since the latest load began, if it was.
    pub fn get(&self, thread: &Thread) -> Option<T> {
        self.cell.get(thread).filter(|(written, _)| written.load == now(thread).load).map(|(_, value)| value)
    }
}

impl<T: Copy> Default for FromWorld<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// How a [`PlayerRecords`] gives each player its slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// One record a place, owned by the kit and life that wrote it last.
    Place,
    /// One record a place's kit.
    Kit,
}

/// One slot of a [`PlayerRecords`]: whose record, written in which generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Record<T> {
    written: Generation,
    key: Key,
    value: T,
}

impl<T: Copy> Record<T> {
    /// The value, for `key` at `now`: only one the latest load gave or a tick wrote since.
    fn of(this: Option<Self>, key: Key, now: Generation) -> Option<T> {
        this.filter(|r| r.key == key && r.written.load == now.load).map(|r| r.value)
    }
}

/// Records of the players, saved in each player's state (its tail) and loaded from it: what a
/// world holds of them, by [`Key`] (the player object, its world, its life, its place and kit).
/// A record is seen only when the latest load gave it (`loaded`, at the player's load), or a tick
/// wrote it since (`set`): a record no load confirmed (a kit the world did not load, a place it
/// omits, a world before the load) is gone.
pub struct PlayerRecords<T: Copy, const N: usize> {
    slot: Slot,
    cells: [GameCell<Option<Record<T>>>; N],
}

impl<T: Copy, const N: usize> PlayerRecords<T, N> {
    /// `N` is the places (`Slot::Place`, 20) or the places' kits (`Slot::Kit`, 60).
    pub const fn new(slot: Slot) -> PlayerRecords<T, N> {
        PlayerRecords { slot, cells: [const { GameCell::new(None) }; N] }
    }

    fn cell(&self, key: Key) -> Option<&GameCell<Option<Record<T>>>> {
        let at = match self.slot {
            Slot::Place => key.index / srp_validate::KITS,
            Slot::Kit => key.index,
        };
        self.cells.get(at)
    }

    /// What the player's state in the world being loaded holds (none: no record).
    pub fn loaded(&self, thread: &Thread, key: Key, value: Option<T>) {
        if let Some(cell) = self.cell(key) {
            cell.set(thread, value.map(|value| Record { written: now(thread), key, value }));
        }
    }

    /// What a tick makes the player's record.
    pub fn set(&self, thread: &Thread, key: Key, value: T) {
        self.loaded(thread, key, Some(value));
    }

    /// The player's record, when the latest load gave it or a tick wrote it since.
    pub fn get(&self, thread: &Thread, key: Key) -> Option<T> {
        Record::of(self.cell(key)?.get(thread), key, now(thread))
    }

    /// A player object is made (at an address another may have had): nothing of the earlier one.
    pub fn constructed(&self, thread: &Thread, object: u32) {
        for cell in &self.cells {
            if cell.get(thread).is_some_and(|r| r.key.object == object) {
                cell.set(thread, None);
            }
        }
    }
}

/// A tick [`ByTick::at`] has no value for: what it holds instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Missing {
    pub tick: Tick,
    /// The oldest and newest ticks it holds of this timeline (none: empty).
    pub held: Option<(Tick, Tick)>,
}

/// Values kept by match time: a load of time T (a rollback) reads T's, the value its last run
/// wrote. `N` must cover the game's history: (max_ping_time_in_ms + 250) / 50 + 1 items
/// (0x2CBFDC), 11 by default and 26 at most; a tick older than the oldest held is [`Missing`], an
/// error with its facts, never another tick's value. A load that starts another timeline (a server
/// world, a replay's key frame) leaves nothing of this one; this game's own history (a frame, a
/// rollback, a history load) keeps it ([`Generation::next`]).
pub struct ByTick<T: Copy, const N: usize> {
    ring: GameCell<Ring<T, N>>,
}

#[derive(Clone, Copy, Debug)]
struct Ring<T: Copy, const N: usize> {
    timeline: u32,
    /// Oldest first, the first `len` of them.
    items: [Option<(Tick, T)>; N],
    len: usize,
}

impl<T: Copy, const N: usize> Ring<T, N> {
    const EMPTY: Self = Ring { timeline: 0, items: [None; N], len: 0 };

    fn held(&self, timeline: u32) -> impl Iterator<Item = (Tick, T)> + '_ {
        let len = if self.timeline == timeline { self.len } else { 0 };
        self.items[..len].iter().flatten().copied()
    }

    /// `value` at `tick`: a run of `tick` again replaces it and every later one (the replay writes
    /// those anew); the oldest goes when full.
    fn record(mut self, timeline: u32, tick: Tick, value: T) -> Self {
        let mut len = self.held(timeline).take_while(|&(t, _)| t < tick).count();
        self.timeline = timeline;
        if len == N {
            self.items.copy_within(1.., 0);
            len -= 1;
        }
        self.items[len] = Some((tick, value));
        self.len = len + 1;
        self
    }

    fn at(&self, timeline: u32, tick: Tick) -> Result<T, Missing> {
        if let Some((_, value)) = self.held(timeline).find(|&(t, _)| t == tick) {
            return Ok(value);
        }
        let oldest = self.held(timeline).next().map(|(t, _)| t);
        let newest = self.held(timeline).last().map(|(t, _)| t);
        Err(Missing { tick, held: oldest.zip(newest) })
    }
}

impl<T: Copy, const N: usize> ByTick<T, N> {
    pub const fn new() -> ByTick<T, N> {
        ByTick { ring: GameCell::new(Ring::EMPTY) }
    }

    /// What `tick`'s run left (at its save).
    pub fn record(&self, thread: &Thread, tick: Tick, value: T) {
        let timeline = now(thread).timeline;
        self.ring.update(thread, |ring| ring.record(timeline, tick, value));
    }

    /// `tick`'s value, of this timeline.
    pub fn at(&self, thread: &Thread, tick: Tick) -> Result<T, Missing> {
        self.ring.get(thread).at(now(thread).timeline, tick)
    }
}

impl<T: Copy, const N: usize> Default for ByTick<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(index: usize, spawn: u32) -> Key {
        Key { object: 0x100 + index as u32, world: 7, spawn, index }
    }

    #[test]
    fn this_games_history_continues_the_timeline_and_other_loads_start_one() {
        let g = Generation::FIRST;
        assert_eq!(g.next(Some(LoadKind::Frame)), Generation { load: 1, timeline: 0 });
        assert_eq!(g.next(Some(LoadKind::Rollback)), Generation { load: 1, timeline: 0 });
        assert_eq!(g.next(Some(LoadKind::Server)), Generation { load: 1, timeline: 1 });
        assert_eq!(g.next(Some(LoadKind::History)), Generation { load: 1, timeline: 0 });
        assert_eq!(g.next(None), Generation { load: 1, timeline: 1 });
    }

    #[test]
    fn a_record_no_load_confirmed_is_gone() {
        let before = Generation::FIRST;
        let after = before.next(Some(LoadKind::Rollback));
        let a = key(0, 50);
        let written = Some(Record { written: before, key: a, value: 1u8 });
        assert_eq!(Record::of(written, a, before), Some(1));
        assert_eq!(Record::of(written, a, after), None, "the load did not give it again");
        assert_eq!(Record::of(written, key(0, 900), before), None, "another life's");
        assert_eq!(Record::of(written, key(1, 50), before), None, "another kit's");
    }

    #[test]
    fn a_tick_reads_its_own_value_and_a_rerun_replaces_the_later_ones() {
        let mut ring = Ring::<u8, 4>::EMPTY;
        for t in 1..=4 {
            ring = ring.record(0, Tick(t), t as u8);
        }
        assert_eq!(ring.at(0, Tick(2)), Ok(2));
        // A rollback to tick 2 plays 3 again with another outcome: 4 is gone until it runs again.
        ring = ring.record(0, Tick(3), 30);
        assert_eq!(ring.at(0, Tick(3)), Ok(30));
        assert_eq!(ring.at(0, Tick(4)), Err(Missing { tick: Tick(4), held: Some((Tick(1), Tick(3))) }));
        // Full: the oldest goes, and is missing, never another tick's.
        ring = ring.record(0, Tick(4), 40).record(0, Tick(5), 50);
        assert_eq!(ring.at(0, Tick(5)), Ok(50));
        assert_eq!(ring.at(0, Tick(1)), Err(Missing { tick: Tick(1), held: Some((Tick(2), Tick(5))) }));
        // Another timeline (a server world): nothing of this one.
        assert_eq!(ring.at(1, Tick(5)), Err(Missing { tick: Tick(5), held: None }));
        let other = ring.record(1, Tick(9), 9);
        assert_eq!(other.at(1, Tick(9)), Ok(9));
        assert_eq!(other.at(1, Tick(5)), Err(Missing { tick: Tick(5), held: Some((Tick(9), Tick(9))) }));
    }
}
