//! Patch 563 (off unless `SKHID_DISTANT_POSES` says how much): less of a far player's pose is worked out. Who gets how much
//! and what is shown of it are the rules of `animation::detail`; here they are told what the game has, and their answer is
//! put where the game wants it.
//!
//! The one decision about a body is made where mt_draw is about to ask for its bones, on the thread that draws it, and that
//! thread is marked with it until mt_draw has them. The question of its bones, which comes on the same thread between the
//! two, finds the mark. A question of anybody else, and one of what a bullet hits, finds none and is answered whole.

#![forbid(unsafe_code)]

use core::mem;
use core::sync::atomic::{AtomicU8, Ordering};

use animation::detail::{Body, Crowd, Due, Eye, Less};
use animation::matrix::Matrix;
use animation::skeleton::BoneSet;

use crate::vostok::camera::Director;
use crate::vostok::ik::Fingers;
use crate::vostok::memory_profile::environment;
use crate::vostok::pose::{Asked, BodyKey, LocalBones, Picture, frame_step};
use crate::vostok::types::Place;
use crate::vostok::{Context, Flow, Lock, NoExit, ThreadId};

/// How much the player lets us leave out, by its number (0: nothing). Read once at the start; a frame takes it as it is
/// then, so a setting may store another at any time.
static MOST: AtomicU8 = AtomicU8::new(0);
static DRAWN: Lock<Drawn> = Lock::new(Drawn::new());

fn most() -> Option<Less> {
    match MOST.load(Ordering::Relaxed) {
        0 => None,
        1 => Some(Less::Small),
        2 => Some(Less::Half),
        _ => Some(Less::Quarter),
    }
}

/// The bodies of the match, and those being drawn at this moment.
struct Drawn {
    crowd: Crowd<BodyKey, { Place::COUNT }>,
    marks: [Option<Mark>; Place::COUNT],
}

/// A thread that draws a body with less, from before mt_draw asks for its bones until it has them.
struct Mark {
    thread: ThreadId,
    place: Place,
    key: BodyKey,
    work: Work,
}

enum Work {
    Due(Due),
    Posed(Body),
}

impl Drawn {
    const fn new() -> Self {
        Self { crowd: Crowd::new(), marks: [const { None }; Place::COUNT] }
    }

    fn mark(&mut self, thread: ThreadId, Picture { place, key, clips_at, feet }: Picture) {
        self.marks[place.index()] =
            self.crowd.draw(place.index(), key, clips_at, feet).map(|due| Mark { thread, place, key, work: Work::Due(due) });
    }

    /// The mark of the body whose picture this thread asks for, taken off while it is posed.
    fn due(&mut self, thread: ThreadId, asked: &Asked<'_>) -> Option<Mark> {
        let is_theirs =
            |mark: &mut Mark| mark.thread == thread && matches!(mark.work, Work::Due(_)) && asked.is_picture_of(mark.key);
        self.marks.iter_mut().find_map(|mark| mark.take_if(is_theirs))
    }

    /// This thread has drawn: what it posed is there for the next frame.
    fn unmark(&mut self, thread: ThreadId) {
        let mark = self.marks.iter_mut().find_map(|mark| mark.take_if(|mark| mark.thread == thread));
        if let Some(Mark { place, key, work: Work::Posed(body), .. }) = mark {
            self.crowd.drawn(place.index(), key, body);
        }
    }
}

pub fn on_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let most = match environment(ctx.thread(), b"SKHID_DISTANT_POSES\0", &mut [0; 8]) {
        Some(b"1") => 1,
        Some(b"2") => 2,
        Some(b"3" | b"on") => 3,
        _ => 0,
    };
    MOST.store(most, Ordering::Relaxed);
    Flow::Continue
}

pub fn on_camera(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if most().is_some() {
        let eye = Director::at_apply(ctx).and_then(|director| Eye::new(director.view(), director.projection()));
        DRAWN.with(ctx.thread(), |drawn| drawn.crowd.look(eye));
    }
    Flow::Continue
}

pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(most) = most() {
        let step = frame_step(ctx);
        DRAWN.with(ctx.thread(), |drawn| drawn.crowd.begin(step, Some(most)));
    }
    Flow::Continue
}

pub fn on_leave(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if most().is_some() {
        // the memory is given back after the lock
        drop(DRAWN.with(ctx.thread(), |drawn| mem::replace(drawn, Drawn::new())));
    }
    Flow::Continue
}

/// mt_draw is about to ask for a body's bones.
pub fn on_pose(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if most().is_some()
        && let Some(picture) = Picture::at(ctx)
    {
        let thread = ThreadId::current(ctx.thread());
        DRAWN.with(ctx.thread(), |drawn| drawn.mark(thread, picture));
    }
    Flow::Continue
}

/// mt_draw has them.
pub fn on_posed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if most().is_some() {
        let thread = ThreadId::current(ctx.thread());
        DRAWN.with(ctx.thread(), |drawn| drawn.unmark(thread));
    }
    Flow::Continue
}

/// Every bone of an object against its parent (patch 560's question). The clips are mixed and the matrices written outside
/// the lock. No clip is mixed for the fingers around a gun: they are written as the gun has them, and nobody finds there what
/// the last question left.
pub fn answer(ctx: &Context<'_>, LocalBones { asked, fingers, mut out }: LocalBones<'_>) {
    let hands = fingers.as_ref().map(Fingers::bones).unwrap_or_default();
    let mark = most().and_then(|_| {
        let thread = ThreadId::current(ctx.thread());
        DRAWN.with(ctx.thread(), |drawn| drawn.due(thread, &asked))
    });
    if let Some(Mark { thread, place, key, work: Work::Due(due) }) = mark {
        let mix = |left_out: &BoneSet, visit: &mut dyn FnMut(usize, Matrix)| asked.bones(left_out, visit);
        let body = due.pose(&hands, || asked.small(), mix, |at, bone| out.write(at, bone));
        let mark = Mark { thread, place, key, work: Work::Posed(body) };
        DRAWN.with(ctx.thread(), |drawn| drawn.marks[place.index()] = Some(mark));
    } else {
        asked.bones(&hands.on_the_gun, |at, bone| out.write(at, bone));
    }
    if let Some(fingers) = fingers {
        fingers.each_on_the_gun(|at, joint| out.write(at, *joint));
    }
}
