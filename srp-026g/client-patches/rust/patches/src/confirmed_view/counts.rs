//! Patch 324's counters (docs/notes/confirmed-view-trial.md, "What the
//! trial counts"; their bytes `srp_validate::hit_report::confirmed`): what
//! this game showed of the other players against what they finally did, and
//! the rewound hits its player fired or took. Counted only in a match that
//! plays the trial while its hit registration is recorded (patch 286, the
//! launcher's "Measure performance"): in any other match every function here
//! returns at once and the hit report's trial block is "none".
//!
//! - **A grid step's end** ([`ticked`], `core.ticked`): where each place's
//!   living player stands. A step simulated again after a late input writes
//!   its root again: the last one before the world seals it is final. A step
//!   seen first judges the tick the world sealed a tick past: its first
//!   draw against where the player finally was then (over the level, and
//!   how far under), by what he finally did in the 200 ms before it.
//! - **A frame** ([`frame`], `game_world.after_move`): where each other
//!   living player is drawn. The first frame of a grid tick is the tick's
//!   draw; every frame's place goes to his trail, which tells a step beyond
//!   smooth motion from a change of speed. The frames' time is counted to
//!   the level of the age the others are shown at.
//! - **A hit** ([`struck`] at the bullet's test, [`collected`] at
//!   `damage_collector.hit`, [`sealed`] at `hud.world_event_hit`): a hit of
//!   or on the game's player tested at an age over 0 is kept by shooter,
//!   victim and time (a re-simulation makes it again), and counted once the
//!   world past the event horizon has it.
//!
//! Fixed storage: 16 roots, 12 draws and a trail a place, 32 hits.

use core::f32::math::sqrt;

use rewind::{Age, Level, TICK_MS};
use srp_validate::hit_report::Trial as Block;
use srp_validate::hit_report::confirmed::{Class, Counters, Frame, Off, RewoundHit, Side};

use crate::vostok::types::{GameTime, Place};
use crate::vostok::{Lock, Thread};

type Vec3 = [f32; 3];

const PLACES: usize = Place::COUNT;
/// Grid roots kept a place: a tick is judged when the step a tick and the
/// horizon (500 ms) after it ends, with the four ticks before it.
const ROOTS: usize = 16;
/// Ticks' draws kept a place until they are judged.
const SAMPLES: usize = 12;
/// Hits kept until the world seals them.
const HITS: usize = 32;
/// Frames further apart are no step of one motion (a hitch, a player not
/// drawn between them).
const GAP_MS: u32 = 100;
/// Frames further apart than this are no time shown at an age (a pause, a
/// world loaded).
const SHOWN_GAP_MS: u32 = 1_000;
/// Up or down faster than this, m/s: a jump or a fall.
const JUMP: f32 = 1.5;
/// A reversal is a turn by over 120 degrees (its cosine) at over this, m/s,
/// before and after.
const MOVING: f32 = 1.5;
const TURNED: f32 = -0.5;
/// An abrupt stop loses over this, m/s, in one tick.
const STOPPED: f32 = 2.5;

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(v: Vec3) -> f32 {
    sqrt(dot(v, v))
}

/// Metres as whole mm (no number, or under 0: 0).
pub fn mm(metres: f32) -> u32 {
    (metres * 1000.0 + 0.5) as u32
}

fn grid(at: GameTime) -> GameTime {
    GameTime(at.0 - at.0 % TICK_MS)
}

fn ticks_before(at: GameTime, ticks: u32) -> GameTime {
    GameTime(at.0.wrapping_sub(ticks * TICK_MS))
}

fn tick_after(at: GameTime) -> GameTime {
    GameTime(at.0.wrapping_add(TICK_MS))
}

fn slot(at: GameTime, slots: usize) -> usize {
    (at.0 / TICK_MS) as usize % slots
}

/// Where a place's living player stood at a grid step's end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stood {
    pub feet: Vec3,
    pub crouched: bool,
}

#[derive(Clone, Copy)]
struct Root {
    at: GameTime,
    stood: Stood,
}

/// Where a frame drew a place's player, and the life he is in (its spawn).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub at: Vec3,
    pub life: GameTime,
}

/// A tick's draw: where its first frame, `after` ms into it, showed the
/// player at the age `age`, and how far a late input has moved a root he
/// was shown from since.
#[derive(Clone, Copy)]
struct Sample {
    tick: GameTime,
    after: u8,
    age: Age,
    at: Vec3,
    moved_mm: u16,
}

/// The older of the two roots a draw at `now` of the age `age` lies between.
fn root_before(now: GameTime, age: Age) -> GameTime {
    grid(GameTime(now.0.wrapping_sub(age.ms())))
}

impl Sample {
    fn from(&self) -> GameTime {
        root_before(GameTime(self.tick.0.wrapping_add(u32::from(self.after))), self.age)
    }
}

/// What a player finally did around a tick: where he stood at its end and at
/// the four before it, newest first (none: not alive then).
fn class(stood: &[Option<Stood>; 5]) -> Class {
    // his velocity over each step, m/s, newest first
    let velocity: [Option<Vec3>; 4] = core::array::from_fn(|step| {
        let (to, from) = (stood[step]?, stood[step + 1]?);
        Some(sub(to.feet, from.feet).map(|metres| metres * (1000.0 / TICK_MS as f32)))
    });
    let level = |v: Vec3| [v[0], 0.0, v[2]];
    let speed = |v: Vec3| length(level(v));
    if velocity.iter().flatten().any(|v| v[1] > JUMP || v[1] < -JUMP) {
        return Class::JumpOrFall;
    }
    let reversed = velocity.iter().enumerate().any(|(step, newer)| {
        velocity[step + 1..].iter().any(|older| {
            let (Some(newer), Some(older)) = (*newer, *older) else { return false };
            let (after, before) = (speed(newer), speed(older));
            after > MOVING && before > MOVING && dot(level(newer), level(older)) < TURNED * after * before
        })
    });
    if reversed {
        return Class::Reversal;
    }
    let stopped = velocity.windows(2).any(|steps| match (steps[0], steps[1]) {
        (Some(newer), Some(older)) => speed(older) - speed(newer) > STOPPED,
        _ => false,
    });
    if stopped {
        return Class::Stop;
    }
    // the age is 150 ms at most: the tick and the three before it
    let mut crouches = stood[..4].iter().flatten().map(|stood| stood.crouched);
    match crouches.next() {
        Some(first) if crouches.any(|crouched| crouched != first) => Class::Crouch,
        _ => Class::Rest,
    }
}

/// A drawn place at a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Point {
    at: GameTime,
    life: GameTime,
    place: Vec3,
}

/// How far the step from `b` to `c` went beyond smooth motion, mm: its
/// velocity's distance from the velocities of the steps either side and all
/// between them, over its time. A change of speed or direction is none (the
/// velocity goes from the one to the other); a place that jumps is its jump.
fn beyond(a: Point, b: Point, c: Point, d: Point) -> u32 {
    let velocity = |from: Point, to: Point| {
        let ms = to.at.since(from.at) as f32;
        sub(to.place, from.place).map(|metres| metres / ms)
    };
    let (before, step, after) = (velocity(a, b), velocity(b, c), velocity(c, d));
    let along = sub(after, before);
    let square = dot(along, along);
    let share = if square > 0.0 { (dot(sub(step, before), along) / square).clamp(0.0, 1.0) } else { 0.0 };
    let nearest: Vec3 = core::array::from_fn(|axis| before[axis] + along[axis] * share);
    mm(length(sub(step, nearest)) * c.at.since(b.at) as f32)
}

/// A player's last drawn places, oldest first.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Trail {
    Unseen,
    One(Point),
    Two(Point, Point),
    /// And what happened in the newest one's frame.
    Three(Point, Point, Point, Frame),
}

impl Trail {
    /// The one transition: drawn at `next` in a frame of `frame`. With both
    /// its neighbours known, the step of the frame before: its frame's kind
    /// and how far it went beyond smooth motion, mm. A frame at the same ms
    /// is no new place; one long after, or of another life, starts anew.
    fn drawn(self, next: Point, frame: Frame) -> (Trail, Option<(Frame, u32)>) {
        let last = match self {
            Trail::Unseen => return (Trail::One(next), None),
            Trail::One(last) | Trail::Two(_, last) | Trail::Three(_, _, last, _) => last,
        };
        let gap = next.at.since(last.at);
        if gap == 0 && next.life == last.life {
            return (self, None);
        }
        if gap > GAP_MS || next.life != last.life {
            return (Trail::One(next), None);
        }
        match self {
            Trail::Unseen => (Trail::One(next), None),
            Trail::One(a) => (Trail::Two(a, next), None),
            Trail::Two(a, b) => (Trail::Three(a, b, next, frame), None),
            Trail::Three(a, b, c, kind) => (Trail::Three(b, c, next, frame), Some((kind, beyond(a, b, c, next)))),
        }
    }
}

/// What is kept of a place's player.
#[derive(Clone, Copy)]
struct Track {
    roots: [Option<Root>; ROOTS],
    /// The roots a late input moved since the last frame, a bit a slot.
    moved: u16,
    samples: [Option<Sample>; SAMPLES],
    trail: Trail,
}

impl Track {
    const EMPTY: Track = Track { roots: [None; ROOTS], moved: 0, samples: [None; SAMPLES], trail: Trail::Unseen };

    fn root(&self, at: GameTime) -> Option<Stood> {
        self.roots[slot(at, ROOTS)].filter(|root| root.at == at).map(|root| root.stood)
    }

    /// The step to `at` ended with the player at `stood` (none: not alive,
    /// or nobody in the place). A step that ended before with him elsewhere
    /// was moved by a late input.
    fn stepped(&mut self, at: GameTime, stood: Option<Stood>) {
        let index = slot(at, ROOTS);
        if let (Some(before), Some(now)) = (self.root(at), stood)
            && before.feet != now.feet
        {
            let by = mm(length(sub(now.feet, before.feet))).min(u32::from(u16::MAX)) as u16;
            self.moved |= 1 << index;
            for sample in self.samples.iter_mut().flatten() {
                let from = sample.from();
                if from == at || tick_after(from) == at {
                    sample.moved_mm = sample.moved_mm.max(by);
                }
            }
        }
        self.roots[index] = stood.map(|stood| Root { at, stood });
    }

    /// A frame at `now` drew him at `at`, at the age `age`: the draw of its
    /// tick, if it is the tick's first.
    fn sample(&mut self, now: GameTime, age: Age, at: Vec3) {
        let tick = grid(now);
        let kept = &mut self.samples[slot(tick, SAMPLES)];
        if kept.is_none_or(|sample| sample.tick != tick) {
            *kept = Some(Sample { tick, after: now.since(tick) as u8, age, at, moved_mm: 0 });
        }
    }

    /// `tick` and the tick after it are final: its draw's class, and how far
    /// from where he was then (between the two roots, by the frame's ms):
    /// over the level, under him, and how far the root he was shown from
    /// moved. None: not drawn in that tick, or not alive at both its ends.
    fn judge(&mut self, tick: GameTime) -> Option<(Class, Off)> {
        let sample = self.samples[slot(tick, SAMPLES)].take_if(|sample| sample.tick == tick)?;
        let (from, to) = (self.root(tick)?, self.root(tick_after(tick))?);
        let share = f32::from(sample.after) / TICK_MS as f32;
        let was: Vec3 = core::array::from_fn(|axis| from.feet[axis] + (to.feet[axis] - from.feet[axis]) * share);
        let around: [Option<Stood>; 5] = core::array::from_fn(|back| self.root(ticks_before(tick, back as u32)));
        let [x, y, z] = sub(sample.at, was);
        let off = Off { level_mm: mm(length([x, 0.0, z])), under_mm: mm(-y), moved_mm: u32::from(sample.moved_mm) };
        Some((class(&around), off))
    }

    /// The frame's kind for a draw lying on the root of `from` and the next,
    /// after the last frame's draw `last`; the moved roots are taken.
    fn frame_kind(&mut self, from: GameTime, age: Age, last: Option<Draw>) -> Frame {
        let moved = core::mem::take(&mut self.moved);
        let used = 1 << slot(from, ROOTS) | 1 << slot(tick_after(from), ROOTS);
        match last {
            _ if moved & used != 0 => Frame::Late,
            Some(last) if last.age != age => Frame::Age,
            Some(last) if last.from != from => Frame::Knot,
            _ => Frame::Other,
        }
    }
}

/// A frame's draw of the others: its time, the age, and the older of the two
/// roots it lay between.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Draw {
    at: GameTime,
    from: GameTime,
    age: Age,
}

/// A hit of or on the game's player as its bullet's test placed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tested {
    pub shooter: Place,
    pub target: Place,
    pub hit: RewoundHit,
}

/// A hit the game made, until the world seals it.
#[derive(Clone, Copy)]
struct Made {
    tested: Tested,
    time: u32,
}

/// A recorded trial match's counting.
struct Counting {
    counters: Counters,
    /// The world timeline the roots are of (`side::Generation::timeline`).
    timeline: u32,
    /// The newest grid step that has ended.
    newest: Option<GameTime>,
    tracks: [Track; PLACES],
    last: Option<Draw>,
    /// The frames' ms not yet a second of an age level.
    shown_ms: u32,
    /// The game's player (in a replay the watched one), as the last frame found it.
    player: Option<Place>,
    /// The newest bullet test's hit, until its hit is made.
    tested: Option<Tested>,
    made: [Option<Made>; HITS],
    next: usize,
}

impl Counting {
    fn new() -> Counting {
        Counting {
            counters: Counters::EMPTY,
            timeline: 0,
            newest: None,
            tracks: [Track::EMPTY; PLACES],
            last: None,
            shown_ms: 0,
            player: None,
            tested: None,
            made: [None; HITS],
            next: 0,
        }
    }

    /// A grid step ends at `at`, the world's event horizon `horizon` ms, on
    /// the timeline `timeline`: each place's living player at `stood`.
    /// Another timeline's world (a server's, a key frame's) is not the one
    /// the kept draws were of: they go.
    fn stepped(&mut self, at: GameTime, horizon: u32, timeline: u32, stood: &[Option<Stood>; PLACES]) {
        if timeline != self.timeline {
            self.tracks = [Track::EMPTY; PLACES];
            (self.timeline, self.newest, self.last, self.tested, self.made) = (timeline, None, None, None, [None; HITS]);
        }
        let first = self.newest.is_none_or(|newest| !at.not_after(newest));
        // a step seen first: the world is sealed to `horizon` before it, so
        // the tick a tick before that has both its roots final
        if first && let Some(tick) = at.0.checked_sub(horizon.saturating_add(TICK_MS)).map(GameTime) {
            for track in &mut self.tracks {
                if let Some((class, off)) = track.judge(tick) {
                    self.counters.shown(class, off);
                }
            }
        }
        for (track, stood) in self.tracks.iter_mut().zip(stood) {
            track.stepped(at, *stood);
        }
        if first {
            self.newest = Some(at);
        }
    }

    /// A frame at `now`: each other living player drawn at `shown`, at the
    /// age `age`; the game's player is `player`.
    fn frame(&mut self, now: GameTime, age: Age, player: Option<Place>, shown: &[Option<Shown>; PLACES]) {
        self.player = player;
        // the time since the last frame, at this frame's age: whole seconds to its level
        if let Some(gap) = self.last.map(|last| now.since(last.at)).filter(|&gap| gap <= SHOWN_GAP_MS) {
            self.shown_ms += gap;
            while self.shown_ms >= 1000 {
                self.shown_ms -= 1000;
                self.counters.second(Level::at_least(age));
            }
        }
        let from = root_before(now, age);
        for (track, shown) in self.tracks.iter_mut().zip(shown) {
            let kind = track.frame_kind(from, age, self.last);
            let Some(shown) = shown else {
                track.trail = Trail::Unseen;
                continue;
            };
            track.sample(now, age, shown.at);
            let (trail, step) = track.trail.drawn(Point { at: now, life: shown.life, place: shown.at }, kind);
            track.trail = trail;
            if let Some((kind, mm)) = step {
                self.counters.step(kind, mm);
            }
        }
        self.last = Some(Draw { at: now, from, age });
    }

    fn watches(&self, tested: &Tested) -> bool {
        self.player.is_some_and(|player| player == tested.shooter || player == tested.target)
    }

    /// A bullet's test ended: the hit it placed on a player, if it is of or
    /// on the game's player at an age over 0.
    fn struck(&mut self, tested: Option<Tested>) {
        self.tested = tested.filter(|tested| self.watches(tested));
    }

    /// A bullet's hit of `shooter` on `victim` at `time` is made: the test
    /// before it was its own. Made again by a re-simulation, the newer one's
    /// numbers.
    fn collected(&mut self, shooter: Place, victim: u8, time: u32) {
        let Some(tested) = self.tested.take().filter(|t| t.shooter == shooter && t.target.get() == victim) else { return };
        let made = Some(Made { tested, time });
        let same = |kept: &Made| kept.time == time && kept.tested.shooter == shooter && kept.tested.target == tested.target;
        match self.made.iter_mut().find(|kept| kept.as_ref().is_some_and(same)) {
            Some(kept) => *kept = made,
            None => {
                self.made[self.next] = made;
                self.next = (self.next + 1) % HITS;
            }
        }
    }

    /// The world past the event horizon has the hit of `shooter` on `victim`
    /// at `time`: counted, once (a shotgun's pellets of one time are one).
    fn sealed(&mut self, shooter: Place, victim: Place, time: u32) {
        let same = |kept: &Made| kept.time == time && kept.tested.shooter == shooter && kept.tested.target == victim;
        let Some(made) = self.made.iter_mut().find(|kept| kept.as_ref().is_some_and(same)).and_then(Option::take) else { return };
        let side = if self.player == Some(shooter) { Side::Shooting } else { Side::Hit };
        self.counters.rewound(side, made.tested.hit);
    }
}

/// The match's counting: none unless it plays the trial and is recorded.
/// The logic thread and the bullet manager's reach it.
static COUNTING: Lock<Option<Counting>> = Lock::new(None);

/// A match's options are read: it is `counted` when it plays the trial and
/// its hit registration is recorded.
pub fn start(thread: &Thread, counted: bool) {
    COUNTING.with(thread, |counting| *counting = counted.then(Counting::new));
}

/// The recording ended: nothing more is counted.
pub fn stop(thread: &Thread) {
    start(thread, false);
}

/// Whether this match is counted.
pub fn counting(thread: &Thread) -> bool {
    COUNTING.with(thread, |counting| counting.is_some())
}

/// The game's player, in a match that is counted.
pub fn watching(thread: &Thread) -> Option<Place> {
    COUNTING.with(thread, |counting| counting.as_ref()?.player)
}

pub fn ticked(thread: &Thread, at: GameTime, horizon: u32, timeline: u32, stood: &[Option<Stood>; PLACES]) {
    COUNTING.with(thread, |counting| {
        if let Some(counting) = counting {
            counting.stepped(at, horizon, timeline, stood);
        }
    });
}

pub fn frame(thread: &Thread, now: GameTime, age: Age, player: Option<Place>, shown: &[Option<Shown>; PLACES]) {
    COUNTING.with(thread, |counting| {
        if let Some(counting) = counting {
            counting.frame(now, age, player, shown);
        }
    });
}

pub fn struck(thread: &Thread, tested: Option<Tested>) {
    COUNTING.with(thread, |counting| {
        if let Some(counting) = counting {
            counting.struck(tested);
        }
    });
}

pub fn collected(thread: &Thread, shooter: Place, victim: u8, time: u32) {
    COUNTING.with(thread, |counting| {
        if let Some(counting) = counting {
            counting.collected(shooter, victim, time);
        }
    });
}

pub fn sealed(thread: &Thread, shooter: Place, victim: Place, time: u32) {
    COUNTING.with(thread, |counting| {
        if let Some(counting) = counting {
            counting.sealed(shooter, victim, time);
        }
    });
}

/// The hit report's trial block now: "none" in a match that is not counted.
pub fn block(thread: &Thread) -> Block {
    COUNTING.with(thread, |counting| counting.as_ref().map_or(Block::None, |counting| Block::ConfirmedView(counting.counters)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use srp_validate::hit_report::confirmed::{Lower, Moved};

    const HORIZON: u32 = 500;

    fn at(ms: u32) -> GameTime {
        GameTime(ms)
    }

    fn age(ms: u32) -> Age {
        Age::new(ms).unwrap()
    }

    fn place(n: u32) -> Place {
        Place::new(n).unwrap()
    }

    fn stood(x: f32, y: f32, z: f32) -> Option<Stood> {
        Some(Stood { feet: [x, y, z], crouched: false })
    }

    fn crouched(x: f32) -> Option<Stood> {
        Some(Stood { feet: [x, 0.0, 0.0], crouched: true })
    }

    /// The class of a player whose feet were at these places at five ticks' ends, oldest first.
    fn class_of(oldest_first: [Option<Stood>; 5]) -> Class {
        let mut newest_first = oldest_first;
        newest_first.reverse();
        class(&newest_first)
    }

    #[test]
    fn the_classes_of_what_a_player_did() {
        let run = |n: f32| stood(0.25 * n, 0.0, 0.0);
        // 5 m/s along x, steady
        assert_eq!(class_of([run(0.0), run(1.0), run(2.0), run(3.0), run(4.0)]), Class::Rest);
        assert_eq!(class_of([None, None, None, run(3.0), run(4.0)]), Class::Rest, "just spawned");
        assert_eq!(class_of([None; 5]), Class::Rest);
        // up at 2 m/s (10 cm a tick), down at 1.4 (not a fall)
        assert_eq!(class_of([run(0.0), run(1.0), stood(0.5, 0.1, 0.0), stood(0.75, 0.2, 0.0), run(4.0)]), Class::JumpOrFall);
        assert_eq!(class_of([run(0.0), run(1.0), run(2.0), stood(0.75, -0.07, 0.0), stood(1.0, -0.14, 0.0)]), Class::Rest);
        // 5 m/s one way, then back: a reversal, also with a tick of standing between
        assert_eq!(class_of([run(0.0), run(1.0), run(2.0), run(1.0), run(0.0)]), Class::Reversal);
        assert_eq!(class_of([run(0.0), run(1.0), run(1.0), run(0.5), run(0.0)]), Class::Reversal);
        // a turn by 90 degrees is none: the rest (no speed lost)
        assert_eq!(class_of([run(0.0), run(1.0), run(2.0), stood(0.5, 0.0, 0.25), stood(0.5, 0.0, 0.5)]), Class::Rest);
        // a slow step back and forth (1 m/s) is no reversal
        let slow = |n: f32| stood(0.05 * n, 0.0, 0.0);
        assert_eq!(class_of([slow(0.0), slow(1.0), slow(2.0), slow(1.0), slow(0.0)]), Class::Rest);
        // 5 m/s to nothing in a tick: an abrupt stop; to 3 m/s: none
        assert_eq!(class_of([run(0.0), run(1.0), run(2.0), run(2.0), run(2.0)]), Class::Stop);
        assert_eq!(class_of([run(0.0), run(1.0), run(2.0), stood(0.65, 0.0, 0.0), stood(0.8, 0.0, 0.0)]), Class::Rest);
        // speeding up as fast is no stop
        assert_eq!(class_of([run(0.0), run(0.0), run(0.0), run(1.0), run(2.0)]), Class::Rest);
        // the crouch changed within the tick and the three before it
        assert_eq!(class_of([run(0.0), run(0.0), crouched(0.0), crouched(0.0), crouched(0.0)]), Class::Crouch);
        assert_eq!(class_of([run(0.0), crouched(0.0), crouched(0.0), crouched(0.0), crouched(0.0)]), Class::Rest, "200 ms ago");
        assert_eq!(class_of([crouched(0.0); 5]), Class::Rest);
        // a jump is told before a crouch, a reversal before a stop
        assert_eq!(class_of([run(0.0), crouched(0.0), stood(0.0, 0.2, 0.0), run(0.0), run(0.0)]), Class::JumpOrFall);
    }

    fn point(ms: u32, x: f32) -> Point {
        Point { at: at(ms), life: at(1), place: [x, 0.0, 0.0] }
    }

    /// The steps a trail of drawn places tells, each frame of `kind`.
    fn steps(points: &[Point], kind: Frame) -> std::vec::Vec<(Frame, u32)> {
        let mut trail = Trail::Unseen;
        points
            .iter()
            .filter_map(|&next| {
                let (after, step) = trail.drawn(next, kind);
                trail = after;
                step
            })
            .collect()
    }

    #[test]
    fn a_step_beyond_smooth_motion_is_told_from_a_change_of_speed() {
        // 5 m/s in frames 7 and 6 ms apart: smooth
        let smooth = [point(1000, 0.0), point(1007, 0.035), point(1013, 0.065), point(1020, 0.1), point(1026, 0.13)];
        assert_eq!(steps(&smooth, Frame::Other), [(Frame::Other, 0), (Frame::Other, 0)]);
        // a stop dead, a start and a reversal change the velocity from one to another: no step
        let stop = [point(1000, 0.0), point(1010, 0.05), point(1020, 0.1), point(1030, 0.1), point(1040, 0.1)];
        assert_eq!(steps(&stop, Frame::Other), [(Frame::Other, 0), (Frame::Other, 0)]);
        let back = [point(1000, 0.0), point(1010, 0.05), point(1020, 0.1), point(1030, 0.05), point(1040, 0.0)];
        assert_eq!(steps(&back, Frame::Other), [(Frame::Other, 0), (Frame::Other, 0)]);
        // the same run with the place jumping 6 cm in one frame: that frame's step is the jump
        let jump = [point(1000, 0.0), point(1010, 0.05), point(1020, 0.16), point(1030, 0.21), point(1040, 0.26)];
        assert_eq!(steps(&jump, Frame::Knot), [(Frame::Knot, 60), (Frame::Knot, 0)]);
        // a jump with a change of speed after it (a knot crossed while he speeds up): the jump less the change
        let knot = [point(1000, 0.0), point(1010, 0.05), point(1020, 0.16), point(1030, 0.22), point(1040, 0.28)];
        assert_eq!(steps(&knot, Frame::Knot), [(Frame::Knot, 50), (Frame::Knot, 0)]);
        // standing, moved 4 cm by a late input
        let late = [point(1000, 0.0), point(1010, 0.0), point(1020, 0.04), point(1030, 0.04)];
        assert_eq!(steps(&late, Frame::Late), [(Frame::Late, 40)]);
    }

    #[test]
    fn a_trail_starts_anew_after_a_gap_or_a_life() {
        let a = point(1000, 0.0);
        assert_eq!(Trail::Unseen.drawn(a, Frame::Other), (Trail::One(a), None));
        // the same ms again: no new place
        assert_eq!(Trail::One(a).drawn(point(1000, 0.5), Frame::Other), (Trail::One(a), None));
        // a hitch, or the time gone back (a world loaded): anew
        let late = point(1010 + GAP_MS + 1, 9.0);
        assert_eq!(Trail::Two(a, point(1010, 0.1)).drawn(late, Frame::Other), (Trail::One(late), None));
        let earlier = point(900, 9.0);
        assert_eq!(Trail::One(a).drawn(earlier, Frame::Other), (Trail::One(earlier), None));
        // another life, 10 m away
        let reborn = Point { life: at(1005), ..point(1010, 10.0) };
        assert_eq!(Trail::One(a).drawn(reborn, Frame::Other), (Trail::One(reborn), None));
        // the kind kept is the frame's whose step is told
        let (b, c, d) = (point(1010, 0.0), point(1020, 0.0), point(1030, 0.0));
        let three = Trail::Two(a, b).drawn(c, Frame::Age).0;
        assert_eq!(three.drawn(d, Frame::Knot), (Trail::Three(b, c, d, Frame::Knot), Some((Frame::Age, 0))));
    }

    /// One other player in place 2, in a counting of place 0's game.
    fn all(stood: Option<Stood>) -> [Option<Stood>; PLACES] {
        let mut places = [None; PLACES];
        places[2] = stood;
        places
    }

    fn drawn(x: f32) -> [Option<Shown>; PLACES] {
        let mut places = [None; PLACES];
        places[2] = Some(Shown { at: [x, 0.0, 0.0], life: at(1) });
        places
    }

    /// A runner at 5 m/s along x: his root at the grid time `ms`.
    fn runner(ms: u32) -> Option<Stood> {
        stood(ms as f32 * 0.005, 0.0, 0.0)
    }

    #[test]
    fn a_ticks_first_draw_is_judged_against_the_final_place_once_sealed() {
        let mut c = Counting::new();
        for ms in (1000..=1200).step_by(50) {
            c.stepped(at(ms), HORIZON, 0, &all(runner(ms)));
        }
        // the first frame of the tick 1200, 10 ms into it: drawn 3 cm behind where he was then
        c.frame(at(1210), age(90), Some(place(0)), &drawn(6.02));
        // a later frame of the same tick is not the tick's draw
        c.frame(at(1220), age(90), Some(place(0)), &drawn(0.0));
        for ms in (1250..=1700).step_by(50) {
            c.stepped(at(ms), HORIZON, 0, &all(runner(ms)));
            assert_eq!(c.counters.shown_of(Class::Rest).ticks(), 0, "not sealed at {ms}");
        }
        // 1750: the world is sealed to 1250, the tick 1200 and the one after it are final
        c.stepped(at(1750), HORIZON, 0, &all(runner(1750)));
        let rest = c.counters.shown_of(Class::Rest);
        assert_eq!((rest.bins(), rest.sum_mm(), c.counters.greatest_mm()), ([1, 0, 0, 0, 0], 30, 30));
        assert_eq!((c.counters.moved(), c.counters.under()), (Moved::default(), [0; 3]));
        // the same step again (a re-simulation) judges nothing again
        c.stepped(at(1750), HORIZON, 0, &all(runner(1750)));
        c.stepped(at(1800), HORIZON, 0, &all(runner(1800)));
        assert_eq!(c.counters.shown_of(Class::Rest).ticks(), 1);
    }

    #[test]
    fn a_late_input_moves_a_root_the_final_place_and_the_frame() {
        let mut c = Counting::new();
        for ms in (1000..=1200).step_by(50) {
            c.stepped(at(ms), HORIZON, 0, &all(runner(ms)));
        }
        // drawn at 1210 at an age of 90: between the roots of 1100 and 1150
        c.frame(at(1210), age(90), Some(place(0)), &drawn(6.05));
        // a late input: he had stopped at 1100 (the steps from 1150 on run again)
        for ms in (1150..=1250).step_by(50) {
            c.stepped(at(ms), HORIZON, 0, &all(stood(5.5, 0.0, 0.0)));
        }
        assert_eq!(c.tracks[2].moved.count_ones(), 2, "the roots of 1150 and 1200 moved; 1250 is new");
        for ms in (1300..=1750).step_by(50) {
            c.stepped(at(ms), HORIZON, 0, &all(stood(5.5, 0.0, 0.0)));
        }
        // shown 55 cm past where he finally was, from a root that moved 25 cm; he had stopped
        let stop = c.counters.shown_of(Class::Stop);
        assert_eq!((stop.bins(), c.counters.greatest_mm()), ([0, 0, 0, 0, 1], 550));
        assert_eq!(c.counters.moved(), Moved { ticks: 1, sum_cm: 25 });
    }

    #[test]
    fn a_place_shown_under_the_final_one_is_counted_apart_from_the_level() {
        // he landed at 1150 and stands on the floor (y 2); drawn still falling, 30 cm under it and 4 cm aside
        let mut c = Counting::new();
        for (ms, y) in [(1000, 2.6), (1050, 2.4), (1100, 2.2), (1150, 2.0), (1200, 2.0)] {
            c.stepped(at(ms), HORIZON, 0, &all(stood(1.0, y, 0.0)));
        }
        let mut shown = [None; PLACES];
        shown[2] = Some(Shown { at: [1.04, 1.7, 0.0], life: at(1) });
        c.frame(at(1200), age(90), Some(place(0)), &shown);
        // and a tick later drawn 15 cm over it: not under
        shown[2] = Some(Shown { at: [1.0, 2.15, 0.0], life: at(1) });
        c.frame(at(1250), age(90), Some(place(0)), &shown);
        for ms in (1250..=1800).step_by(50) {
            c.stepped(at(ms), HORIZON, 0, &all(stood(1.0, 2.0, 0.0)));
        }
        let fall = c.counters.shown_of(Class::JumpOrFall);
        assert_eq!((fall.bins(), fall.sum_mm(), c.counters.under()), ([2, 0, 0, 0, 0], 40, [0, 1, 0]));
    }

    #[test]
    fn the_frames_time_goes_to_the_level_of_the_age_shown() {
        let mut c = Counting::new();
        let me = Some(place(0));
        // nothing declared for 2.5 s of frames 10 ms apart, then an age of 80 (a cap between levels) for 1.5 s
        for ms in (1000..=3500).step_by(10) {
            c.frame(at(ms), age(0), me, &[None; PLACES]);
        }
        for ms in (3510..=5000).step_by(10) {
            c.frame(at(ms), age(80), me, &[None; PLACES]);
        }
        assert_eq!(c.counters.seconds(), [2, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0], "the second in which the age rose is the new age's");
        // a pause of two seconds is no time shown
        c.frame(at(7000), age(80), me, &[None; PLACES]);
        assert_eq!(c.counters.seconds().iter().sum::<u16>(), 4);
    }

    #[test]
    fn a_frames_kind_is_what_happened_to_the_draw() {
        let mut c = Counting::new();
        for ms in (1000..=1200).step_by(50) {
            c.stepped(at(ms), HORIZON, 0, &all(stood(0.0, 0.0, 0.0)));
        }
        let me = Some(place(0));
        // standing, drawn where he is, five frames; then the shown time crosses a knot (1250 - 90 over 1150)
        for ms in [1210, 1220, 1230, 1239] {
            c.frame(at(ms), age(90), me, &drawn(0.0));
        }
        assert_eq!(c.tracks[2].trail, Trail::Three(point(1220, 0.0), point(1230, 0.0), point(1239, 0.0), Frame::Other));
        c.stepped(at(1250), HORIZON, 0, &all(stood(0.0, 0.0, 0.0)));
        c.frame(at(1240), age(90), me, &drawn(0.07));
        assert!(matches!(c.tracks[2].trail, Trail::Three(_, _, _, Frame::Knot)));
        // the age changes
        c.frame(at(1245), age(105), me, &drawn(0.07));
        assert!(matches!(c.tracks[2].trail, Trail::Three(_, _, _, Frame::Age)));
        // a late input moves the root the draw lies on (1250 - 105: 1100 and 1150), and one it does not (1250)
        c.stepped(at(1150), HORIZON, 0, &all(stood(0.2, 0.0, 0.0)));
        c.frame(at(1250), age(105), me, &drawn(0.07));
        assert!(matches!(c.tracks[2].trail, Trail::Three(_, _, _, Frame::Late)));
        c.stepped(at(1250), HORIZON, 0, &all(stood(0.3, 0.0, 0.0)));
        c.frame(at(1255), age(105), me, &drawn(0.07));
        assert!(matches!(c.tracks[2].trail, Trail::Three(_, _, _, Frame::Knot)), "1150 crossed; 1250 is not drawn from");
        c.frame(at(1260), age(105), me, &drawn(0.07));
        // the frames judged so far: four steps, the knot's 7 cm among them
        let steps = c.counters.steps();
        assert_eq!((steps.of(Frame::Knot), steps.of(Frame::Other), steps.of(Frame::Late)), ([0, 1, 0], [0, 0, 0], [0, 0, 0]));
        // not drawn in a frame (dead, or the camera's): his trail ends
        c.frame(at(1270), age(105), me, &[None; PLACES]);
        assert_eq!(c.tracks[2].trail, Trail::Unseen);
    }

    #[test]
    fn another_timelines_world_drops_what_was_kept() {
        let mut c = Counting::new();
        c.stepped(at(1200), HORIZON, 0, &all(runner(1200)));
        c.frame(at(1210), age(90), Some(place(0)), &drawn(6.0));
        c.stepped(at(5000), HORIZON, 1, &all(runner(5000)));
        assert!(c.tracks[2].samples.iter().all(Option::is_none) && c.tracks[2].trail == Trail::Unseen);
        assert_eq!(c.tracks[2].root(at(1200)), None);
        assert_eq!(c.tracks[2].root(at(5000)), runner(5000));
    }

    fn hit(level_ms: u32, off_mm: u32) -> RewoundHit {
        let level = Level::of_ms(level_ms).unwrap();
        RewoundHit { level, declared: level.age(), off_mm, behind_cover: off_mm > 100, target_lower: false }
    }

    #[test]
    fn a_rewound_hit_is_counted_once_the_world_seals_it() {
        let mut c = Counting::new();
        let (me, other, third) = (place(0), place(2), place(5));
        c.frame(at(1000), age(90), Some(me), &[None; PLACES]);
        // my hit on 2, tested 4 cm off; made again by a re-simulation, 12 cm off behind cover
        c.struck(Some(Tested { shooter: me, target: other, hit: hit(90, 40) }));
        c.collected(me, 2, 1010);
        c.struck(Some(Tested { shooter: me, target: other, hit: hit(90, 120) }));
        c.collected(me, 2, 1010);
        // 2's hit on me; a hit between two others is not kept; a test with no hit made after it is dropped
        c.struck(Some(Tested { shooter: other, target: me, hit: hit(150, 300) }));
        c.collected(other, 0, 1020);
        c.struck(Some(Tested { shooter: other, target: third, hit: hit(150, 300) }));
        c.collected(other, 5, 1020);
        c.struck(Some(Tested { shooter: me, target: third, hit: hit(30, 0) }));
        c.struck(None);
        c.collected(me, 5, 1030);
        // a hit made whose test was another pair's
        c.struck(Some(Tested { shooter: me, target: third, hit: hit(30, 0) }));
        c.collected(me, 2, 1040);
        assert_eq!(c.made.iter().flatten().count(), 2);
        assert_eq!(c.counters.rewound_of(Side::Shooting).hits(), 0, "nothing sealed yet");
        // sealed: each once (a shotgun's second pellet event of the same time is the same hit)
        c.sealed(me, other, 1010);
        c.sealed(me, other, 1010);
        c.sealed(other, me, 1020);
        c.sealed(other, third, 1020);
        c.sealed(me, third, 1030);
        let shooting = c.counters.rewound_of(Side::Shooting);
        assert_eq!((shooting.hits(), shooting.by_level()[5], shooting.bins(), shooting.behind_cover()), (1, 1, [0, 0, 1, 0, 0], 1));
        let taken = c.counters.rewound_of(Side::Hit);
        assert_eq!((taken.hits(), taken.by_level()[9], taken.bins(), taken.lower()), (1, 1, [0, 0, 0, 1, 0], Lower::default()));
        assert!(c.made.iter().all(Option::is_none));
    }

    #[test]
    fn the_oldest_hit_is_overwritten_and_the_block_is_the_counters() {
        let mut c = Counting::new();
        let (me, other) = (place(0), place(2));
        c.frame(at(1000), age(90), Some(me), &[None; PLACES]);
        for time in 0..HITS as u32 + 1 {
            c.struck(Some(Tested { shooter: me, target: other, hit: hit(90, 40) }));
            c.collected(me, 2, time);
        }
        c.sealed(me, other, 0);
        assert_eq!(c.counters.rewound_of(Side::Shooting).hits(), 0, "the first was overwritten");
        c.sealed(me, other, 1);
        assert_eq!(c.counters.rewound_of(Side::Shooting).hits(), 1);
        // what a report carries is a block the server's parse reads
        let summary = srp_validate::hit_report::Summary::new(
            srp_validate::hit_report::When::Ended,
            srp_validate::hit_report::Counts::default(),
            Block::ConfirmedView(c.counters),
        )
        .unwrap();
        let (bytes, len) = srp_validate::report::Report::Hits(summary).part(7, 0).unwrap();
        let carrier = srp_validate::report::Carrier::parse(&bytes[..len]).unwrap();
        assert_eq!(carrier.body, srp_validate::report::Body::Hits(summary));
    }
}
