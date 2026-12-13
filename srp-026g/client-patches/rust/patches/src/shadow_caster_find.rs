//! Patch 326: a sun cascade's cached casters found in the frame before's
//! casters by a table, not by a walk of that list for each one
//! (docs/notes/client_patch.md section 3.142, renderer-026g.md 4.5).
//!
//! stage_shadow_direct::execute splits each cascade's casters for its cache
//! (r_use_csm_scrolling, on): every caster the cache keeps is searched in the
//! cascade's casters of the frame before with `find` (0x1762E0), a walk from
//! the start of that list to the first caster of the same surface. A caster
//! new to the cascade walks the whole list, so a frame costs about the
//! cached casters times the casters of the frame before: 0.9 ms of the
//! render thread at 16 players. Here the walk of one cascade is the game's,
//! step for step (is_cached_caster's question and the same calls of
//! push_back, in the same order, with the same casters; the question's
//! answer from what the push kept in the caster: vostok::shadow_casters),
//! but each search is a look-up in a table made once from the frame
//! before's list: by surface, the first of that list with it, which is what
//! `find` returns. A caster is left out of the static list exactly when
//! `find`'s caster did not cross the cascade's edge; every other answer is
//! the game's own.

#![forbid(unsafe_code)]

use core::num::NonZeroU16;

use crate::vostok::shadow_casters::{self, Before, Caster, Draw, Split, SurfaceKey, ROOM};
use crate::vostok::{Context, Flow, ShadowCasterFindOnSplitExit};

/// The table's most slots: twice the most casters, so it is at most half full.
const SLOTS: usize = 2 * ROOM;
const MOST_BITS: u32 = SLOTS.trailing_zeros();
const LEAST_BITS: u32 = 4;

/// The table's room: 16 KiB, on the stack of the walk of one cascade (the
/// arena has no room for it; frames over a page are probed a page at a time,
/// the i686 target's inline stack probes).
type Room = [Option<NonZeroU16>; SLOTS];

/// The frame before's casters by surface: for each surface the place of the
/// first caster of the list with it, as `find` answers.
struct FirstMatches<'r> {
    /// Open addressing, linear probing, 2^n of the room's slots: 1 + a
    /// caster's place in the list.
    slots: &'r mut [Option<NonZeroU16>],
}

impl<'r> FirstMatches<'r> {
    /// The table of `cascade`'s frame before in `room` (as made: all None);
    /// None for more than ROOM casters.
    fn of(room: &'r mut Room, cascade: &impl Cascade) -> Option<FirstMatches<'r>> {
        let count = cascade.previous_count();
        if count > ROOM {
            return None;
        }
        let bits = (2 * count).next_power_of_two().trailing_zeros().clamp(LEAST_BITS, MOST_BITS);
        let table = FirstMatches { slots: &mut room[..1 << bits] };
        for (place, before) in cascade.previous().take(count).enumerate() {
            let mut slot = table.home(before.surface);
            loop {
                match table.slots[slot] {
                    None => {
                        table.slots[slot] = NonZeroU16::new(place as u16 + 1);
                        break;
                    }
                    // a surface already in the table: the first stays
                    Some(held) if surface_at(cascade, held) == Some(before.surface) => break,
                    Some(_) => slot = table.next(slot),
                }
            }
        }
        Some(table)
    }

    /// The first caster of the list whose surface is `surface`, as `find`
    /// returns it, or None when the list has none.
    fn first(&self, cascade: &impl Cascade, surface: SurfaceKey) -> Option<Before> {
        let mut slot = self.home(surface);
        loop {
            let before = cascade.previous_at(usize::from(self.slots[slot]?.get()) - 1)?;
            if before.surface == surface {
                return Some(before);
            }
            slot = self.next(slot);
        }
    }

    fn home(&self, surface: SurfaceKey) -> usize {
        (surface.spread() >> (32 - self.slots.len().trailing_zeros())) as usize
    }

    fn next(&self, slot: usize) -> usize {
        (slot + 1) & (self.slots.len() - 1)
    }
}

/// The surface of the list's caster a slot holds.
fn surface_at(cascade: &impl Cascade, held: NonZeroU16) -> Option<SurfaceKey> {
    cascade.previous_at(usize::from(held.get()) - 1).map(|before| before.surface)
}

/// Where the game's split puts a caster: B when the cache does not keep it;
/// left out when the frame before's first caster of its surface did not
/// cross the cascade's edge; else A.
fn place(cached: bool, before: Option<Before>) -> Option<Draw> {
    match (cached, before) {
        (false, _) => Some(Draw::Moving),
        (true, Some(Before { crosses_edge: false, .. })) => None,
        (true, _) => Some(Draw::Static),
    }
}

/// A cascade being split: the game's (vostok's `Split`) or a test's.
trait Cascade {
    type Caster: Copy;
    fn previous(&self) -> impl Iterator<Item = Before>;
    fn previous_count(&self) -> usize;
    fn previous_at(&self, place: usize) -> Option<Before>;
    fn casters(&self) -> impl Iterator<Item = Self::Caster>;
    fn key(&self, caster: Self::Caster) -> SurfaceKey;
    fn is_cached(&self, caster: Self::Caster) -> bool;
    fn push(&self, to: Draw, caster: Self::Caster);
}

impl Cascade for Split<'_> {
    type Caster = Caster;
    fn previous(&self) -> impl Iterator<Item = Before> {
        Split::previous(self)
    }
    fn previous_count(&self) -> usize {
        Split::previous_count(self)
    }
    fn previous_at(&self, place: usize) -> Option<Before> {
        Split::previous_at(self, place)
    }
    fn casters(&self) -> impl Iterator<Item = Caster> {
        Split::casters(self)
    }
    fn key(&self, caster: Caster) -> SurfaceKey {
        Split::key(self, caster)
    }
    fn is_cached(&self, caster: Caster) -> bool {
        Split::is_cached(self, caster)
    }
    fn push(&self, to: Draw, caster: Caster) {
        Split::push(self, to, caster)
    }
}

/// The game's walk of one cascade, its search a look-up; false, nothing
/// done, when the frame before's list does not fit the table.
fn walk(cascade: &impl Cascade) -> bool {
    let mut room: Room = [None; SLOTS];
    let Some(first) = FirstMatches::of(&mut room, cascade) else { return false };
    for caster in cascade.casters() {
        let cached = cascade.is_cached(caster);
        let before = if cached { first.first(cascade, cascade.key(caster)) } else { None };
        if let Some(to) = place(cached, before) {
            cascade.push(to, caster);
        }
    }
    true
}

/// `shadow_direct.split`: one cascade's walk, then the loop's step to the
/// next cascade.
pub fn on_split(ctx: &mut Context<'_>) -> Flow<ShadowCasterFindOnSplitExit> {
    let Some(split) = shadow_casters::split(ctx) else { return Flow::Continue };
    if !walk(&split) {
        return Flow::Continue;
    }
    split.walked().leave(ctx);
    Flow::Exit(ShadowCasterFindOnSplitExit::Split)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::vec::Vec;

    /// A caster of a test's C: its surface, whether the cache keeps it.
    #[derive(Clone, Copy, Debug)]
    struct Made {
        surface: u32,
        cached: bool,
    }

    struct Fake {
        previous: Vec<Before>,
        casters: Vec<Made>,
        pushed: RefCell<Vec<(Draw, usize)>>,
        asked: RefCell<Vec<usize>>,
    }

    impl Cascade for Fake {
        type Caster = usize;
        fn previous(&self) -> impl Iterator<Item = Before> {
            self.previous.iter().copied()
        }
        fn previous_count(&self) -> usize {
            self.previous.len()
        }
        fn previous_at(&self, place: usize) -> Option<Before> {
            self.previous.get(place).copied()
        }
        fn casters(&self) -> impl Iterator<Item = usize> {
            0..self.casters.len()
        }
        fn key(&self, caster: usize) -> SurfaceKey {
            SurfaceKey::test(self.casters[caster].surface)
        }
        fn is_cached(&self, caster: usize) -> bool {
            self.asked.borrow_mut().push(caster);
            self.casters[caster].cached
        }
        fn push(&self, to: Draw, caster: usize) {
            self.pushed.borrow_mut().push((to, caster));
        }
    }

    /// The game's loop as it reads (0x173275..0x1732C4), `find` a walk.
    fn stock(previous: &[Before], casters: &[Made]) -> (Vec<(Draw, usize)>, Vec<usize>) {
        let (mut pushed, mut asked) = (Vec::new(), Vec::new());
        for (i, caster) in casters.iter().enumerate() {
            asked.push(i);
            if !caster.cached {
                pushed.push((Draw::Moving, i));
                continue;
            }
            let found = previous.iter().find(|before| before.surface == SurfaceKey::test(caster.surface));
            if !matches!(found, Some(before) if !before.crosses_edge) {
                pushed.push((Draw::Static, i));
            }
        }
        (pushed, asked)
    }

    /// A small linear congruential generator: the same cases every run.
    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self) -> u32 {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) as u32
        }
        fn below(&mut self, n: u32) -> u32 {
            self.next() % n
        }
    }

    /// A surface from one of a few kinds: few distinct (many repeats),
    /// pointer-like (heap addresses, 16 apart), one hash bucket (multiples of
    /// a large power of two), 0 (no surface: in D only, never searched).
    fn surface(lcg: &mut Lcg, kind: u32, pool: u32) -> u32 {
        match kind {
            0 => 0x1000_0000 + 0x40 * lcg.below(pool.max(1)),
            1 => 0x0A00_0000 + 16 * lcg.below(pool.max(1) * 8),
            2 => lcg.below(pool.max(1)) << 20,
            _ => lcg.next(),
        }
    }

    fn check(previous: Vec<Before>, casters: Vec<Made>) {
        let fake = Fake { previous, casters, pushed: RefCell::new(Vec::new()), asked: RefCell::new(Vec::new()) };
        assert!(walk(&fake));
        let mut room: Room = [None; SLOTS];
        let first = FirstMatches::of(&mut room, &fake).expect("fits");
        let (pushed, asked) = stock(&fake.previous, &fake.casters);
        assert_eq!(*fake.pushed.borrow(), pushed);
        assert_eq!(*fake.asked.borrow(), asked);
        for caster in &fake.casters {
            let key = SurfaceKey::test(caster.surface);
            assert_eq!(first.first(&fake, key), fake.previous.iter().copied().find(|before| before.surface == key));
        }
    }

    #[test]
    fn every_split_is_the_games() {
        let mut lcg = Lcg(0x5EED);
        for case in 0..3000 {
            let kind = case % 4;
            let pool = 1 + lcg.below(600);
            let n_before = match case % 7 {
                0 => 0,
                1 => ROOM,
                _ => lcg.below(700) as usize,
            };
            let n_now = match case % 5 {
                0 => 0,
                1 => ROOM,
                _ => lcg.below(700) as usize,
            };
            let previous = (0..n_before)
                .map(|_| {
                    let s = if lcg.below(50) == 0 { 0 } else { surface(&mut lcg, kind, pool) };
                    Before { surface: SurfaceKey::test(s), crosses_edge: lcg.below(3) == 0 }
                })
                .collect();
            let casters = (0..n_now)
                .map(|_| Made { surface: surface(&mut lcg, kind, pool).max(4), cached: lcg.below(4) != 0 })
                .collect();
            check(previous, casters);
        }
    }

    #[test]
    fn the_first_of_a_repeated_surface_answers() {
        let s = |v, crosses_edge| Before { surface: SurfaceKey::test(v), crosses_edge };
        // inside first, across later: left out; across first, inside later: drawn
        let previous = std::vec![s(0x10, false), s(0x20, true), s(0x10, true), s(0x20, false)];
        let casters = std::vec![Made { surface: 0x10, cached: true }, Made { surface: 0x20, cached: true }];
        check(previous.clone(), casters);
        let fake = Fake { previous, casters: Vec::new(), pushed: RefCell::new(Vec::new()), asked: RefCell::new(Vec::new()) };
        let mut room: Room = [None; SLOTS];
        let first = FirstMatches::of(&mut room, &fake).expect("fits");
        assert_eq!(first.first(&fake, SurfaceKey::test(0x10)), Some(s(0x10, false)));
        assert_eq!(first.first(&fake, SurfaceKey::test(0x20)), Some(s(0x20, true)));
    }

    #[test]
    fn a_full_list_of_one_bucket_and_empty_lists() {
        let previous: Vec<Before> =
            (0..ROOM as u32).map(|i| Before { surface: SurfaceKey::test(i << 19), crosses_edge: i % 2 == 0 }).collect();
        let casters = (0..ROOM as u32).rev().map(|i| Made { surface: (i << 19) + (i % 3) * 8, cached: true }).collect();
        check(previous.clone(), casters);
        check(Vec::new(), (1..40).map(|i| Made { surface: i * 16, cached: i % 2 == 0 }).collect());
        check(previous, Vec::new());
        check(Vec::new(), Vec::new());
    }

    #[test]
    fn a_list_over_its_room_is_left_to_the_game() {
        let previous = (0..=ROOM as u32).map(|i| Before { surface: SurfaceKey::test(i * 16), crosses_edge: false }).collect();
        let fake = Fake { previous, casters: Vec::new(), pushed: RefCell::new(Vec::new()), asked: RefCell::new(Vec::new()) };
        assert!(!walk(&fake));
        assert!(fake.asked.borrow().is_empty() && fake.pushed.borrow().is_empty());
    }

    #[test]
    fn the_places() {
        let before = |crosses_edge| Some(Before { surface: SurfaceKey::test(16), crosses_edge });
        assert_eq!(place(false, None), Some(Draw::Moving));
        assert_eq!(place(false, before(false)), Some(Draw::Moving));
        assert_eq!(place(true, None), Some(Draw::Static));
        assert_eq!(place(true, before(true)), Some(Draw::Static));
        assert_eq!(place(true, before(false)), None);
    }
}
