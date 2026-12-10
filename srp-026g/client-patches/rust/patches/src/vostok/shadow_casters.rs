//! A sun cascade's casters split for the cascade's cache, as
//! stage_shadow_direct::execute does it (r_use_csm_scrolling, the loop
//! 0x173250..0x1732D9; renderer-026g.md 4.5), at `shadow_direct.split`
//! (patch 326). The render thread's.
//!
//! Each frame, for each cascade i, the loop empties the cascade's static (A,
//! stage +94h + 800Ch x i) and moving (B, +200C4h) lists, then walks the
//! cascade's casters of this frame (C, +400F4h) in order: a caster that
//! is_cached_caster (0x172BF0) refuses goes to B; a cached one is searched in
//! the cascade's casters of the frame before (D, +60124h) by `find`
//! (0x1762E0: the first caster of D whose surface is this one's, a dword
//! compare) and is left out when that one did not cross the cascade's edge
//! (its byte +4 is 0), else it goes to A. Each list is a
//! fixed_vector<caster_model,4096> (begin, end, capacity end, the room),
//! pushed by the game's push_back (0x176000).
//!
//! While the loop walks one cascade only A and B are written (by push_back),
//! each at most as long as C, which fits its room: neither reaches C or D,
//! and is_cached_caster writes neither. So C and D stay as the walk found
//! them.
//!
//! Every field is fields_026g.tsv's, the site sites_026g.tsv's.

use core::marker::PhantomData;

use super::context::{Context, Reg};
use super::hook::Thread;
use super::world::read;
use crate::raw;

/// A caster's surface as `find` compares it: the dword of the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceKey(u32);

impl SurfaceKey {
    /// The key spread over 32 bits (Fibonacci hashing): its top bits pick a
    /// slot of a table of a power of two.
    pub fn spread(self) -> u32 {
        // 2^32 / the golden ratio, odd
        const GOLDEN: u32 = 0x9E37 << 16 | 0x79B1;
        self.0.wrapping_mul(GOLDEN)
    }

    #[cfg(test)]
    pub fn test(value: u32) -> SurfaceKey {
        SurfaceKey(value)
    }
}

/// A caster of the frame before (D's): its surface and whether it crossed
/// the cascade's edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Before {
    pub surface: SurfaceKey,
    pub crosses_edge: bool,
}

/// A caster of this frame (C's).
#[derive(Clone, Copy, Debug)]
pub struct Caster {
    entry: raw::CasterModel,
}

/// Where the walk puts a caster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    /// A: drawn into the map and copied into the cache this frame.
    Static,
    /// B: drawn every frame after the cache.
    Moving,
}

/// The most casters a list holds (fixed_vector<caster_model,4096>).
pub const ROOM: usize = 4096;

/// A list's casters: its begin and how many follow it.
#[derive(Clone, Copy)]
struct Casters {
    first: raw::CasterModel,
    end: raw::CasterModel,
    count: usize,
}

impl Casters {
    /// # Safety
    /// `list` is one of the stage's lists.
    unsafe fn of(list: raw::CasterModelList) -> Option<Casters> {
        // SAFETY: the caller's: the list's begin and end words.
        let (first, end) = unsafe { (list.first()?, list.end()?) };
        let count = end.index_from(first)?;
        (count <= ROOM).then_some(Casters { first, end, count })
    }

    fn at(self, index: usize) -> raw::CasterModel {
        debug_assert!(index < self.count);
        // SAFETY: `of` measured the list: `count` casters from its begin,
        // inside its room.
        unsafe { self.first.at(index) }
    }
}

/// One cascade's lists at `shadow_direct.split`, before the walk.
pub struct Split<'t> {
    cascade: u32,
    casters: Casters,
    previous: Casters,
    statics: raw::CasterModelList,
    movings: raw::CasterModelList,
    frame: raw::ShadowSplitFrame,
    _thread: PhantomData<&'t Thread>,
}

/// The cascade at `shadow_direct.split`, or None where the walk is left to
/// the game: a frame not as the loop keeps it (EBX not the stage's B end of
/// the cascade, a cascade over 3), a list longer than its room or out of
/// order (only after an assert of push_back let through), or a caster of C
/// with no surface (is_cached_caster would read through it).
pub fn split<'t>(ctx: &'t Context<'_>) -> Option<Split<'t>> {
    // SAFETY: the site's ESP is the split loop's frame (its [esp+1Ch] the
    // cascade, [esp+20h] the stage, as the loop reads them at 0x173275 and
    // 0x173234); the stage is alive for execute's call, its lists its rooms,
    // reached once the cascade is one of its four.
    let (frame, stage, cascade) = unsafe {
        let frame = raw::site::shadow_direct_split::frame(ctx)?;
        (frame, frame.stage()?, *frame.cascade())
    };
    if cascade > 3 {
        return None;
    }
    let at = cascade as usize;
    // SAFETY: as above: the stage's four rooms of each list.
    let (statics, movings, casters, previous) = unsafe {
        (stage.static_casters().at(at), stage.dynamic_casters().at(at), stage.casters().at(at), stage.previous_casters().at(at))
    };
    if ctx.reg(Reg::Ebx) != movings.address().wrapping_add(4) {
        return None;
    }
    // SAFETY: two of the stage's lists.
    let (casters, previous) = unsafe { (Casters::of(casters)?, Casters::of(previous)?) };
    // SAFETY: a caster of C (`Casters::at`), its surface word.
    if (0..casters.count).any(|i| unsafe { casters.at(i).surface() }.is_none()) {
        return None;
    }
    Some(Split { cascade, casters, previous, statics, movings, frame, _thread: PhantomData })
}

impl Split<'_> {
    /// D's casters (the frame before's), in order.
    pub fn previous(&self) -> impl Iterator<Item = Before> + '_ {
        (0..self.previous.count).filter_map(|place| self.previous_at(place))
    }

    /// D's caster at `place`, None past its end.
    pub fn previous_at(&self, place: usize) -> Option<Before> {
        if place >= self.previous.count {
            return None;
        }
        let entry = self.previous.at(place);
        // SAFETY: a caster of D (inside its count), its two fields.
        Some(unsafe { Before { surface: key(entry), crosses_edge: read(entry.crosses_edge()) != 0 } })
    }

    /// How many casters D has.
    pub fn previous_count(&self) -> usize {
        self.previous.count
    }

    /// C's casters (this frame's), in order.
    pub fn casters(&self) -> impl Iterator<Item = Caster> + '_ {
        (0..self.casters.count).map(|i| Caster { entry: self.casters.at(i) })
    }

    /// A caster's surface as `find` compares it.
    pub fn key(&self, caster: Caster) -> SurfaceKey {
        // SAFETY: a caster of C, its surface word.
        unsafe { key(caster.entry) }
    }

    /// Whether the cascade's cache keeps the caster (is_cached_caster
    /// 0x172BF0, as the loop calls it at 0x17327D).
    pub fn is_cached(&self, caster: Caster) -> bool {
        // SAFETY: the game's own call: the caster's surface (not 0: `split`
        // checked every caster of C) and the cascade, on the render thread.
        unsafe { raw::engine_shadow_caster_cached(caster.entry.surface(), self.cascade) != 0 }
    }

    /// Pushes the caster to A or B (push_back 0x176000, as the loop calls it
    /// at 0x1732B8: ESI the list, EDI the caster).
    pub fn push(&self, to: Draw, caster: Caster) {
        let list = match to {
            Draw::Static => self.statics,
            Draw::Moving => self.movings,
        };
        // SAFETY: the stage's list and a caster of C, on the render thread;
        // A and B each get at most C's count, inside their rooms.
        unsafe { raw::engine_shadow_caster_push(Some(list), Some(caster.entry)) }
    }

    /// The walk done: what the loop leaves for its step to the next cascade.
    pub fn walked(self) -> Walked {
        Walked { frame: self.frame, end: self.casters.end }
    }
}

/// The machine as the loop leaves a walked cascade, for its step to the next
/// (`split`, 0x1732C6).
pub struct Walked {
    frame: raw::ShadowSplitFrame,
    end: raw::CasterModel,
}

impl Walked {
    /// EBP and [esp+28h] at C's end, as the loop's walk leaves them.
    pub fn leave(self, ctx: &mut Context<'_>) {
        // SAFETY: the split loop's frame (`split`), its [esp+28h] the loop's
        // own word for C's end.
        unsafe { self.frame.set_casters_end(Some(self.end)) };
        ctx.set_reg(Reg::Ebp, self.end.address());
    }
}

/// # Safety
/// `entry` is a caster inside one of the stage's lists.
unsafe fn key(entry: raw::CasterModel) -> SurfaceKey {
    // SAFETY: the caller's.
    SurfaceKey(unsafe { entry.surface() }.map_or(0, |surface| surface.address()))
}
