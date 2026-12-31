//! The intervals of a clip, for game code that writes an expression of it and for a world that names them by number
//! (patch 565): `animation_lexeme_parameters`' three makers of intervals, by the one rule of `animation::lexeme`.

use core::sync::atomic::{AtomicU32, Ordering};

use animation::clip::Clip;
use animation::lexeme::Interval;

use super::context::{Context, Reg};
use super::pose::PinnedClip;
use super::world::read;
use crate::raw::{self, site};

/// What an interval has for the number of its clip when nobody gave it one.
const NO_NUMBER: u16 = 0xFFFF;

/// # Safety
/// The clip is live.
unsafe fn held(clip: Option<raw::ManagedResource>) -> Option<raw::ManagedResource> {
    // SAFETY: the caller's. The reference is the interval's this is written into.
    clip.inspect(|clip| unsafe {
        AtomicU32::from_ptr(clip.references()).fetch_add(1, Ordering::AcqRel);
    })
}

/// # Safety
/// `at` is room for an interval, which has nothing yet; the clips are live.
unsafe fn write(
    at: raw::AnimationInterval,
    clip: Option<raw::ManagedResource>,
    besides: Option<raw::ManagedResource>,
    id: u32,
    interval: Interval,
) {
    // SAFETY: the caller's.
    unsafe {
        at.set_clip(held(clip));
        at.set_held(held(besides));
        at.id().write(id);
        at.start().write(interval.start);
        at.length().write(interval.length);
    }
}

/// # Safety
/// The clip is live.
unsafe fn pinned(clip: Option<raw::ManagedResource>) -> PinnedClip {
    // SAFETY: the caller's.
    unsafe { PinnedClip::from_clip(clip.expect("intervals: a clip")) }
}

/// 0x395070: how many a clip has.
pub fn count(ctx: &mut Context<'_>) {
    // SAFETY: at the function's start: the live clip of who asks.
    let clip = unsafe { pinned(site::clip_intervals_count::clips(ctx).expect("intervals: whose").clip()) };
    ctx.set_reg(Reg::Eax, Interval::of(Clip::new(clip.as_ref())).len() as u32);
}

/// 0x394E20: all of them, for a lexeme of an expression. The parameters say already that it starts with the first.
pub fn make(ctx: &mut Context<'_>) {
    // SAFETY: at the function's start: a lexeme's parameters with the count of its intervals, room for them in the
    // expression's buffer and the two clips.
    unsafe {
        let args = site::clip_intervals_make::arguments(ctx).expect("intervals: the arguments");
        let parameters = args.parameters().expect("intervals: a lexeme's parameters");
        let clips = args.clips().expect("intervals: a lexeme's clips");
        let buffer = parameters.buffer().expect("intervals: an expression's buffer");
        let pin = pinned(clips.clip());
        let intervals = Interval::of(Clip::new(pin.as_ref()));
        let (count, first) = (intervals.len(), buffer.next().expect("intervals: room in the buffer"));
        assert!(count == read(parameters.count()) as usize, "intervals: as many as were counted");
        for (at, interval) in intervals.enumerate() {
            write(first.at(at), clips.clip(), clips.besides(), u32::MAX, interval);
        }
        buffer.set_next(Some(first.at(count)));
        let left = buffer.left();
        left.write(read(left).wrapping_sub((count * raw::AnimationInterval::SIZE) as u32));
    }
}

/// One of a clip's.
///
/// # Safety
/// `at` is room for it; the clips are live.
unsafe fn one(
    at: raw::AnimationInterval,
    clip: Option<raw::ManagedResource>,
    besides: Option<raw::ManagedResource>,
    which: u32,
    number: u16,
) {
    // SAFETY: the caller's.
    unsafe {
        let pin = pinned(clip);
        let mut intervals = Interval::of(Clip::new(pin.as_ref()));
        // a clip that is played whole is asked for whatever a world says
        let which = if intervals.len() == 1 { 0 } else { which as usize };
        let interval = intervals.nth(which).expect("intervals: one of a clip's");
        match number {
            NO_NUMBER => write(at, clip, besides, u32::MAX, interval),
            number => write(at, clip, None, u32::from(number), interval),
        }
    }
}

/// 0x395100, for an expression of a jump.
pub fn of_pair(ctx: &mut Context<'_>) {
    use site::clip_intervals_of_pair as at;
    // SAFETY: at the function's start: two live clips and room for an interval.
    let made = unsafe {
        let clips = at::clips(ctx).expect("intervals: the clips");
        let made = at::made(ctx).expect("intervals: room for one");
        let args = at::arguments(ctx).expect("intervals: the arguments");
        one(made, clips.clip(), clips.besides(), read(args.which()), read(args.number()) as u16);
        made
    };
    ctx.set_reg(Reg::Eax, made.address());
}

/// 0x3952A0, for a tree that a world brought: both clips are the one its number makes.
pub fn of_world(ctx: &mut Context<'_>) {
    use site::clip_intervals_of_world as at;
    let (which, number) = (ctx.reg(Reg::Ecx), ctx.reg(Reg::Eax) as u16);
    // SAFETY: at the function's start: a live clip and room for an interval.
    let made = unsafe {
        let args = at::arguments(ctx).expect("intervals: the arguments");
        let clip = args.clips().expect("intervals: the clip").clip();
        let made = args.made().expect("intervals: room for one");
        one(made, clip, clip, which, number);
        made
    };
    ctx.set_reg(Reg::Eax, made.address());
}
