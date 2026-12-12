//! Patch 360: renderer::sort_models (0x13C160) in the same order, without its per-compare
//! calls and reference counts (#3622).
//!
//! The game builds a 24-byte entry per surface (a reference-counted pixel shader, the
//! hardware pixel shader, the sort factor, ...), sorts them with STLport's introsort and a
//! predicate called per compare (sort_surfaces_predicate 0x13C090) that orders by the
//! hardware pixel shader, then by res_texture_list::compare (0x3D8960) of the two texture
//! lists, then by the factor, the larger first; then writes the surfaces back in that order.
//! Here each surface's keys are read once, the distinct texture lists are ranked once by the
//! same order, and the same introsort (the same depth limit, median of three, partition,
//! heap sort and final insertion sort) runs on (shader, rank, factor): every compare gives
//! the game's answer, so the order is the game's, ties included.
//!
//! The game's own function runs instead while one of the console's sort switches is on (they
//! order by other keys), for a factor that is NaN (the predicate is then no strict weak
//! order), for a surface whose look-up meets a null, and when no room can be had.
//! check_model_sort_026g.py runs both in the original and the build.

#![forbid(unsafe_code)]

use crate::vostok::memory_profile::{Room, reserve};
use crate::vostok::model_sort::{self, ModelList, Pass};
use crate::vostok::{Lock, OrigSortModels, Thread};

/// `model_sort.gbuffer`: stage_gbuffer::execute's list.
pub fn on_gbuffer_sort(sort: &OrigSortModels, list: &mut ModelList, stage: u32, lod: u32) {
    on_sort(sort, list, stage, lod);
}

/// `model_sort.shadow`: a sun shadow cascade's casters.
pub fn on_shadow_sort(sort: &OrigSortModels, list: &mut ModelList, stage: u32, lod: u32) {
    on_sort(sort, list, stage, lod);
}

/// The stage's list sorted here, or by the game.
fn on_sort(sort: &OrigSortModels, list: &mut ModelList, stage: u32, lod: u32) {
    let thread = list.thread();
    let sorted = !model_sort::switched(thread) && SCRATCH.with(thread, |s| s.sort(thread, list, Pass::of(stage, lod)));
    if !sorted {
        sort.call(list, stage, lod);
    }
}

/// A surface as the sort moves it: its keys and its place in the list.
#[derive(Clone, Copy, Default)]
struct Entry {
    /// The hardware pixel shader above, the texture list's rank below.
    key: u64,
    factor: f32,
    index: u32,
}

fn before(a: &Entry, b: &Entry) -> bool {
    a.key < b.key || (a.key == b.key && b.factor > a.factor)
}

/// A distinct texture list: its textures' place in `Scratch::textures`, and its rank.
#[derive(Clone, Copy, Default)]
struct Distinct {
    start: u32,
    len: u32,
    rank: u32,
}

/// A slot of the texture lists' table: a list (by its address, 0 none) and its `Distinct`.
#[derive(Clone, Copy, Default)]
struct Slot {
    list: u32,
    distinct: u32,
}

static SCRATCH: Lock<Scratch> = Lock::new(Scratch {
    entries: Grown::new(),
    table: Grown::new(),
    distinct: Grown::new(),
    textures: Grown::new(),
    order: Grown::new(),
});

struct Scratch {
    entries: Grown<Entry>,
    table: Grown<Slot>,
    distinct: Grown<Distinct>,
    textures: Grown<u32>,
    order: Grown<u32>,
}

impl Scratch {
    /// The list in the game's order; false, the list untouched, when the game's sort must run.
    fn sort(&mut self, thread: &Thread, list: &mut ModelList, pass: Pass) -> bool {
        self.sorted(thread, list, pass).is_some()
    }

    fn sorted(&mut self, thread: &Thread, list: &mut ModelList, pass: Pass) -> Option<()> {
        let n = list.count()?;
        let distinct = self.keyed(thread, list, pass, n)?;
        let Scratch { entries, distinct: lists, textures, order, .. } = self;
        let textures = textures.at_least(thread, 0)?;
        let lists = &mut lists.at_least(thread, distinct)?[..distinct];
        let ranked = &mut order.at_least(thread, n.max(distinct))?[..distinct];
        rank(lists, textures, ranked);
        let entries = &mut entries.at_least(thread, n)?[..n];
        for entry in entries.iter_mut() {
            entry.key = (entry.key >> 32 << 32) | u64::from(lists[entry.key as u32 as usize].rank);
        }
        sort(entries, before);
        let order = &mut order.at_least(thread, n)?[..n];
        for (place, entry) in order.iter_mut().zip(entries.iter()) {
            *place = entry.index;
        }
        list.reorder(order).ok()
    }

    /// Each surface's entry, its texture list's `Distinct` index in the key's low half; the
    /// count of distinct texture lists. None when the game's sort must run.
    fn keyed(&mut self, thread: &Thread, list: &ModelList, pass: Pass, n: usize) -> Option<usize> {
        let size = (2 * n).max(16).next_power_of_two();
        let Scratch { entries, table, distinct, textures, .. } = self;
        let table = &mut table.at_least(thread, size)?[..size];
        table.fill(Slot::default());
        let entries = &mut entries.at_least(thread, n)?[..n];
        let (mut lists, mut words) = (0usize, 0usize);
        for (index, entry) in entries.iter_mut().enumerate() {
            let (keys, held) = list.keys(index, pass)?;
            if keys.factor.is_nan() {
                return None;
            }
            let slot = find(table, keys.list);
            if table[slot].list == 0 {
                let end = words + held.len();
                textures.at_least(thread, end)?[words..end].copy_from_slice(held);
                distinct.at_least(thread, lists + 1)?[lists] =
                    Distinct { start: words as u32, len: held.len() as u32, rank: 0 };
                table[slot] = Slot { list: keys.list, distinct: lists as u32 };
                (lists, words) = (lists + 1, end);
            }
            *entry = Entry {
                key: (u64::from(keys.shader) << 32) | u64::from(table[slot].distinct),
                factor: keys.factor,
                index: index as u32,
            };
        }
        Some(lists)
    }
}

/// The slot of `list` in the table (open addressing): its own, or the empty one it would take.
/// The table is a power of two at least twice the lists, so it has an empty slot.
fn find(table: &[Slot], list: u32) -> usize {
    let mask = table.len() - 1;
    let mut slot = ((list >> 4).wrapping_mul(40_503) ^ (list >> 16)) as usize & mask;
    while table[slot].list != 0 && table[slot].list != list {
        slot = (slot + 1) & mask;
    }
    slot
}

/// Each distinct list's rank: lists with the same textures share one, and the ranks are in
/// res_texture_list::compare's order (the textures' addresses compared one by one, unsigned,
/// a list that is the start of another before it). `order` is room for the lists' order.
fn rank(lists: &mut [Distinct], textures: &[u32], order: &mut [u32]) {
    let held = |d: &Distinct| &textures[d.start as usize..(d.start + d.len) as usize];
    for (i, place) in order.iter_mut().enumerate() {
        *place = i as u32;
    }
    sort(order, |&a, &b| held(&lists[a as usize]) < held(&lists[b as usize]));
    let mut rank = 0;
    for k in 0..order.len() {
        if k > 0 && held(&lists[order[k] as usize]) != held(&lists[order[k - 1] as usize]) {
            rank += 1;
        }
        lists[order[k] as usize].rank = rank;
    }
}

/// Room of our own that grows to what a call needs; it keeps what it held.
struct Grown<T: 'static> {
    room: Option<Room<T>>,
}

impl<T: Copy + Default + 'static> Grown<T> {
    const fn new() -> Grown<T> {
        Grown { room: None }
    }

    /// At least `len` items; None when the room cannot be had.
    fn at_least(&mut self, thread: &Thread, len: usize) -> Option<&mut [T]> {
        let have = self.room.as_mut().map_or(0, |room| room.items().len());
        if have < len || self.room.is_none() {
            let mut grown = reserve(thread, len.max(1024).next_power_of_two())?;
            if let Some(old) = self.room.as_mut() {
                grown.items()[..have].copy_from_slice(old.items());
            }
            self.room = Some(grown);
        }
        self.room.as_mut().map(|room| room.items())
    }
}

// STLport's sort (stl/_algo.c) as the game's instance of it is compiled: introsort_loop
// 0x146E50, unguarded_partition 0x147370, the heap sort 0x1477D0, the final insertion sort
// 0x146FA0.

/// Ranges of up to this many are left to the final insertion sort (0x146E75).
const THRESHOLD: usize = 16;

fn sort<T: Copy>(v: &mut [T], less: impl Fn(&T, &T) -> bool) {
    let n = v.len();
    if n == 0 {
        return;
    }
    // 2 floor(log2 n) (sort_models 0x13C204..0x13C21C)
    let depth = 2 * (usize::BITS - 1 - n.leading_zeros()) as usize;
    introsort_loop(v, 0, n, depth, &less);
    final_insertion_sort(v, &less);
}

fn introsort_loop<T: Copy>(v: &mut [T], first: usize, mut last: usize, mut depth: usize, less: &impl Fn(&T, &T) -> bool) {
    while last - first > THRESHOLD {
        if depth == 0 {
            heap_sort(&mut v[first..last], less);
            return;
        }
        depth -= 1;
        let mid = first + (last - first) / 2;
        let pivot = median(v[first], v[mid], v[last - 1], less);
        let cut = unguarded_partition(v, first, last, pivot, less);
        introsort_loop(v, cut, last, depth, less);
        last = cut;
    }
}

/// The median of three (0x146EAB..0x146EFE).
fn median<T: Copy>(a: T, b: T, c: T, less: &impl Fn(&T, &T) -> bool) -> T {
    if less(&a, &b) {
        if less(&b, &c) {
            b
        } else if less(&a, &c) {
            c
        } else {
            a
        }
    } else if less(&a, &c) {
        a
    } else if less(&b, &c) {
        c
    } else {
        b
    }
}

fn unguarded_partition<T: Copy>(v: &mut [T], mut first: usize, mut last: usize, pivot: T, less: &impl Fn(&T, &T) -> bool) -> usize {
    loop {
        while less(&v[first], &pivot) {
            first += 1;
        }
        last -= 1;
        while less(&pivot, &v[last]) {
            last -= 1;
        }
        if first >= last {
            return first;
        }
        v.swap(first, last);
        first += 1;
    }
}

fn final_insertion_sort<T: Copy>(v: &mut [T], less: &impl Fn(&T, &T) -> bool) {
    if v.len() > THRESHOLD {
        insertion_sort(&mut v[..THRESHOLD], less);
        for i in THRESHOLD..v.len() {
            unguarded_linear_insert(v, i, v[i], less);
        }
    } else {
        insertion_sort(v, less);
    }
}

fn insertion_sort<T: Copy>(v: &mut [T], less: &impl Fn(&T, &T) -> bool) {
    for i in 1..v.len() {
        let value = v[i];
        if less(&value, &v[0]) {
            v.copy_within(0..i, 1);
            v[0] = value;
        } else {
            unguarded_linear_insert(v, i, value, less);
        }
    }
}

fn unguarded_linear_insert<T: Copy>(v: &mut [T], mut last: usize, value: T, less: &impl Fn(&T, &T) -> bool) {
    let mut next = last - 1;
    while less(&value, &v[next]) {
        v[last] = v[next];
        last = next;
        next -= 1;
    }
    v[last] = value;
}

/// partial_sort(first, last, last): make_heap, then sort_heap (0x1477D0).
fn heap_sort<T: Copy>(v: &mut [T], less: &impl Fn(&T, &T) -> bool) {
    let len = v.len();
    if len >= 2 {
        let mut parent = (len - 2) / 2;
        loop {
            adjust_heap(v, parent, len, v[parent], less);
            if parent == 0 {
                break;
            }
            parent -= 1;
        }
    }
    for last in (2..=len).rev() {
        let value = v[last - 1];
        v[last - 1] = v[0];
        adjust_heap(v, 0, last - 1, value, less);
    }
}

fn adjust_heap<T: Copy>(v: &mut [T], mut hole: usize, len: usize, value: T, less: &impl Fn(&T, &T) -> bool) {
    let top = hole;
    let mut second = 2 * hole + 2;
    while second < len {
        if less(&v[second], &v[second - 1]) {
            second -= 1;
        }
        v[hole] = v[second];
        hole = second;
        second = 2 * (second + 1);
    }
    if second == len {
        v[hole] = v[second - 1];
        hole = second - 1;
    }
    while hole > top {
        let parent = (hole - 1) / 2;
        if !less(&v[parent], &value) {
            break;
        }
        v[hole] = v[parent];
        hole = parent;
    }
    v[hole] = value;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(seed: u32, n: usize) -> [Entry; 600] {
        let mut out = [Entry::default(); 600];
        let mut x = seed;
        for (i, e) in out.iter_mut().take(n).enumerate() {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
            *e = Entry { key: u64::from(x >> 29), factor: ((x >> 8) % 5) as f32, index: i as u32 };
        }
        out
    }

    #[test]
    fn sorts_every_length_and_keeps_every_entry() {
        for n in [0, 1, 2, 16, 17, 100, 600] {
            let mut v = entries(n as u32 + 7, n);
            sort(&mut v[..n], before);
            assert!(v[..n].windows(2).all(|w| !before(&w[1], &w[0])));
            let mut seen = [false; 600];
            v[..n].iter().for_each(|e| seen[e.index as usize] = true);
            assert!(seen[..n].iter().all(|&s| s));
        }
    }

    #[test]
    fn the_heap_sort_sorts() {
        let mut v = entries(3, 600);
        heap_sort(&mut v, &before);
        assert!(v.windows(2).all(|w| !before(&w[1], &w[0])));
    }

    #[test]
    fn equal_texture_lists_share_a_rank_in_compare_order() {
        let textures = [5, 1, 5, 1, 2, 5];
        let mut lists = [
            Distinct { start: 0, len: 1, rank: 9 },
            Distinct { start: 1, len: 1, rank: 9 },
            Distinct { start: 2, len: 1, rank: 9 },
            Distinct { start: 3, len: 2, rank: 9 },
            Distinct { start: 0, len: 0, rank: 9 },
        ];
        rank(&mut lists, &textures, &mut [0; 5]);
        assert_eq!(lists.map(|d| d.rank), [3, 1, 3, 2, 0]);
    }
}
