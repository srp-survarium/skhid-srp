//! `srp_demo late` (#5076): in the zone light is slow. Everybody in it is seen where they stood a moment ago, the
//! further away the longer ago, up to about half a second. Who stands still looks as always; who runs is ahead of
//! their own picture.
//!
//! What of a person was drawn is kept here for a second: the bones where they were in the world, and the held item's.
//! mt_draw's bones are then those of an earlier moment, blended between the two kept beside it, so the body, its shadow,
//! what it holds and the muzzle go together. Only the draw's own arrays and the renderer's copy of the model's place
//! are written: the match, its hits and everything sent know nothing of it.
//!
//! The picture never runs backwards and never jumps, whatever the zone or the eye does: how late somebody is seen is
//! limited in space ([`SlowLight::lateness`]) and changes only so fast in time ([`eased`]).

#![forbid(unsafe_code)]

use core::f32::math::sqrt;

use weapon_modules::Affine;

use super::{Demo, STATE, Shown};
use crate::artefact_carry;
use crate::vostok::demo_people::{HeldBones, Shelf};
use crate::vostok::draw::{self, DrawnBones};
use crate::vostok::types::GameTime;
use crate::vostok::world::{ItemId, Player, PlayerId, match_shown};
use crate::vostok::{Context, DemoZoneOnCullExit, DemoZoneOnPostBonesExit, Flow, Lock, NoExit, PLACES, Thread};

type Vec3 = [f32; 3];

/// Seconds the light takes through the zone's whole width at strength 1.
const ACROSS: f32 = 0.5;
/// The slowest light, metres a second, whatever the strength: twice a sprint, so nobody outruns it.
const SLOWEST: f32 = 12.0;
/// The lateness ends at the zone's edge: a person d metres inside is at most d / this seconds late.
const LET_GO: f32 = 10.0;
/// The latest anybody is seen, seconds.
const LONGEST: f32 = 1.0;
/// How much a picture may fall behind in a second, and how much it may catch up: it runs at a quarter of life's pace at
/// the least and at two and a half times it at the most.
const FALL_BEHIND: f32 = 0.75;
const CATCH_UP: f32 = 1.5;

/// Moments are kept this far apart, ms.
const SPACING_MS: u32 = 25;
/// The moments kept of a person: [`LONGEST`] and a few to spare.
const MOMENTS: usize = 44;
/// The matrices of a moment: a body's (69 or 70, at most 80) and its held item's.
const MATRICES: usize = 128;
/// Frames shown without a person before what is kept of them is let go: they left the match.
const UNSEEN: u32 = 600;

/// Light in the zone.
#[derive(Clone, Copy, Debug, PartialEq)]
struct SlowLight {
    centre: Vec3,
    radius: f32,
    /// Metres a second.
    speed: f32,
}

impl SlowLight {
    fn new(centre: Vec3, radius: f32, strength: f32) -> SlowLight {
        SlowLight { centre, radius, speed: (2.0 * radius / (ACROSS * strength)).max(SLOWEST) }
    }

    fn on(thread: &Thread) -> Option<SlowLight> {
        let Shown { strength, centre, radius, .. } = STATE.read(thread).shown().filter(|shown| matches!(shown.demo, Demo::Late(_)))?;
        Some(SlowLight::new(centre, radius, strength))
    }

    /// How long ago, seconds, what is seen from `eye` at `there` was: the way of its light inside the zone over the
    /// light's speed. 0 outside the zone, and near its edge no more than lets it reach 0 there.
    fn lateness(&self, eye: Vec3, there: Vec3) -> f32 {
        let from_centre = minus(there, self.centre);
        let deep = self.radius - length(from_centre);
        if deep <= 0.0 {
            return 0.0;
        }
        let way = minus(eye, there);
        let distance = length(way);
        if distance == 0.0 {
            return 0.0;
        }
        // From inside the ball towards the eye, up to the eye or to where the way leaves the ball.
        let along = dot(from_centre, way) / distance;
        let leaves = sqrt(along * along + self.radius * self.radius - dot(from_centre, from_centre)) - along;
        (distance.min(leaves) / self.speed).min(deep / LET_GO).min(LONGEST)
    }
}

/// How late a person is seen `seconds` after they were seen `late`, on the way to `wanted`.
fn eased(late: f32, wanted: f32, seconds: f32) -> f32 {
    wanted.max(late - CATCH_UP * seconds).min(late + FALL_BEHIND * seconds)
}

/// Bones that are drawn.
trait Skin {
    fn count(&self) -> usize;
    fn get(&self, index: usize) -> Affine;
    fn set(&self, index: usize, bone: &Affine);
}

impl Skin for DrawnBones<'_> {
    fn count(&self) -> usize {
        DrawnBones::count(self) as usize
    }
    fn get(&self, index: usize) -> Affine {
        Affine::from_matrix(&DrawnBones::get(self, index as u32).expect("below the count"))
    }
    fn set(&self, index: usize, bone: &Affine) {
        DrawnBones::set(self, index as u32, bone.matrix());
    }
}

impl Skin for HeldBones<'_> {
    fn count(&self) -> usize {
        HeldBones::count(self)
    }
    fn get(&self, index: usize) -> Affine {
        HeldBones::get(self, index)
    }
    fn set(&self, index: usize, bone: &Affine) {
        HeldBones::set(self, index, bone);
    }
}

/// A moment kept of a person.
#[derive(Clone, Copy)]
struct Moment {
    time: GameTime,
    /// The person's transform.
    stood: Affine,
    /// What they held and how many bones it has.
    held: Option<(ItemId, usize)>,
}

/// The last moments of a person, and each one's matrices: the body's in the world, then the held item's in its own space.
struct Kept {
    moments: Shelf<Moment>,
    matrices: Shelf<Affine>,
    newest: usize,
    count: usize,
}

/// A time between two moments kept.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Between {
    older: usize,
    /// None: the frame's own.
    newer: Option<usize>,
    /// How much of the newer one there is in it.
    share: f32,
}

impl Kept {
    fn make() -> Option<Kept> {
        let nothing = Moment { time: GameTime(0), stood: Affine::IDENTITY, held: None };
        Some(Kept {
            moments: Shelf::new(MOMENTS, nothing)?,
            matrices: Shelf::new(MOMENTS * MATRICES, Affine::IDENTITY)?,
            newest: 0,
            count: 0,
        })
    }

    /// The `n`th newest's slot.
    fn back(&self, n: usize) -> usize {
        (self.newest + MOMENTS - n) % MOMENTS
    }

    /// The frame's moment kept, when the newest is old enough: its slot.
    fn keep(&mut self, moment: Moment) -> Option<usize> {
        if self.count > 0 && moment.time.since(self.moments[self.newest].time) < SPACING_MS {
            return None;
        }
        self.newest = (self.newest + 1) % MOMENTS;
        self.count = (self.count + 1).min(MOMENTS);
        self.moments[self.newest] = moment;
        Some(self.newest)
    }

    /// `ago` ms before `now`. Before the first moment kept it is that one.
    fn between(&self, now: GameTime, ago: f32) -> Between {
        let (mut newer, mut newer_ago) = (None, 0.0);
        for slot in (0..self.count).map(|n| self.back(n)) {
            let older_ago = now.since(self.moments[slot].time) as f32;
            if older_ago >= ago {
                let span = older_ago - newer_ago;
                return Between { older: slot, newer, share: if span > 0.0 { (older_ago - ago) / span } else { 1.0 } };
            }
            (newer, newer_ago) = (Some(slot), older_ago);
        }
        Between { older: newer.unwrap_or(self.newest), newer, share: 0.0 }
    }

    fn matrix(&self, slot: usize, index: usize) -> Affine {
        self.matrices[slot * MATRICES + index]
    }

    fn set_matrix(&mut self, slot: usize, index: usize, matrix: Affine) {
        self.matrices[slot * MATRICES + index] = matrix;
    }
}

/// How a person's model is drawn this frame: where it stands in the scene, and what turns a bone in the player's own
/// space into one in the model's there.
#[derive(Clone, Copy)]
struct Drawn {
    stands: Affine,
    from_player: Affine,
}

/// Whose moments are kept: a player in one life.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Life {
    player: PlayerId,
    spawned: u32,
}

/// A person seen late, or about to be.
struct Person {
    life: Life,
    bones: usize,
    kept: Kept,
    /// The last frame's time, and how late the person was seen in it, seconds.
    time: GameTime,
    late: f32,
    drawn: Option<Drawn>,
    /// Where the person really is: the feet, and the height.
    mark: [f32; 4],
    /// Frames shown since the last one the person was drawn in.
    unseen: u32,
}

impl Person {
    fn new(life: Life, bones: usize, time: GameTime) -> Option<Person> {
        Some(Person { life, bones, kept: Kept::make()?, time, late: 0.0, drawn: None, mark: [0.0; 4], unseen: 0 })
    }

    /// Whether what is kept leads up to a frame: the same life, no clock turned back, no long gap.
    fn goes_on(&self, life: Life, bones: usize, now: GameTime) -> bool {
        self.life == life && self.bones == bones && now.since(self.time) <= (LONGEST * 1000.0) as u32
    }

    /// A frame at `now`, `stood` the player's transform: `body` and `held` become those of the moment seen, `body` in
    /// the player's space as it was.
    fn draw(&mut self, now: GameTime, wanted: f32, stood: &Affine, body: &impl Skin, held: Option<(ItemId, &impl Skin)>) {
        self.late = eased(self.late, wanted, now.since(self.time) as f32 * 0.001);
        self.time = now;
        self.drawn = None;
        let count = body.count();
        let held = held.filter(|(_, skin)| count + skin.count() <= MATRICES);
        let (Some(into_player), true) = (stood.inverse(), count <= MATRICES) else { return };
        let kept = &mut self.kept;
        let new = kept.keep(Moment { time: now, stood: *stood, held: held.map(|(item, skin)| (item, skin.count())) });
        let Between { older, newer, share } = kept.between(now, self.late * 1000.0);
        for index in 0..count {
            let world = body.get(index).then(stood);
            if let Some(slot) = new {
                kept.set_matrix(slot, index, world);
            }
            let to = newer.map_or(world, |slot| kept.matrix(slot, index));
            body.set(index, &blend(&kept.matrix(older, index), &to, share).then(&into_player));
        }
        if let Some((item, skin)) = held {
            // What is held is the frame's own item; of another one before it nothing is taken.
            let same = |kept: &Kept, slot: usize| kept.moments[slot].held == Some((item, skin.count()));
            for index in 0..skin.count() {
                let own = skin.get(index);
                if let Some(slot) = new {
                    kept.set_matrix(slot, count + index, own);
                }
                let to = newer.filter(|&slot| same(kept, slot)).map_or(own, |slot| kept.matrix(slot, count + index));
                let from = if same(kept, older) { kept.matrix(older, count + index) } else { to };
                skin.set(index, &blend(&from, &to, share));
            }
        }
        let was = kept.moments[older].stood;
        let is = newer.map_or(*stood, |slot| kept.moments[slot].stood);
        // Any rigid place near the bones will do: the renderer looks there whether the model can be seen.
        let stands = Affine { t: mix(was.t, is.t, share), ..was };
        self.drawn = stands.inverse().map(|into| Drawn { stands, from_player: stood.then(&into) });
    }
}

/// Between two matrices, their moments close together: each number on its own.
fn blend(from: &Affine, to: &Affine, share: f32) -> Affine {
    Affine { x: mix(from.x, to.x, share), y: mix(from.y, to.y, share), z: mix(from.z, to.z, share), t: mix(from.t, to.t, share) }
}

fn mix(from: Vec3, to: Vec3, share: f32) -> Vec3 {
    core::array::from_fn(|k| from[k] * (1.0 - share) + to[k] * share)
}

fn minus(a: Vec3, b: Vec3) -> Vec3 {
    core::array::from_fn(|k| a[k] - b[k])
}

fn dot(a: Vec3, b: Vec3) -> f32 {
    (0..3).map(|k| a[k] * b[k]).sum()
}

fn length(a: Vec3) -> f32 {
    sqrt(dot(a, a))
}

/// The people seen late, by their place in the match. mt_draw may draw each on a thread of its own.
static PEOPLE: [Lock<Option<Person>>; PLACES] = [const { Lock::new(None) }; PLACES];
/// Where the last frame was seen from.
static EYE: Lock<Option<Vec3>> = Lock::new(None);

fn place_of<'a>(player: &Player<'_>) -> Option<&'a Lock<Option<Person>>> {
    PEOPLE.get(usize::from(player.place()))
}

/// How late the zone has this person seen, seconds: never the one the camera is on.
fn wanted(thread: &Thread, player: &Player<'_>) -> f32 {
    let Some(light) = SlowLight::on(thread).filter(|_| match_shown(thread) && !player.has_view()) else { return 0.0 };
    let Some(eye) = EYE.with(thread, |eye| *eye) else { return 0.0 };
    let [x, y, z] = player.feet();
    light.lateness(eye, [x, y + 0.9, z])
}

/// `player_draw.cull`: who is seen late is posed whatever the renderer saw of them, or their moments would have a gap.
pub(crate) fn on_cull(ctx: &mut Context<'_>) -> Flow<DemoZoneOnCullExit> {
    let thread = ctx.thread();
    let late = draw::culled_player(ctx).is_some_and(|player| {
        wanted(thread, &player) > 0.0 || place_of(&player).is_some_and(|person| person.with(thread, |person| person.is_some()))
    });
    if late { draw::draw_anyway(ctx) } else { Flow::Continue }
}

/// `player_draw.bones`, once every other patch has posed the body: the pose becomes the one seen.
pub(crate) fn on_bones(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(body) = DrawnBones::at(ctx) else { return Flow::Continue };
    let player = body.player();
    let Some(place) = place_of(&player) else { return Flow::Continue };
    let wanted = wanted(thread, &player);
    let (life, now) = (Life { player: player.id(), spawned: player.spawned() }, GameTime(player.time()));
    let stood = Affine::from_matrix(&player.transform());
    let held = HeldBones::at(ctx);
    // An artefact in the hand goes with the hand.
    let artefact = artefact_carry::in_hand(ctx, &player).and_then(|artefact| {
        let hand = body.skeleton().bone_index("RightHand")?.checked_sub(1)? as usize;
        Some((artefact, hand, Skin::get(&body, hand)))
    });
    let late = place.with(thread, |slot| {
        if slot.as_ref().is_some_and(|person| !person.goes_on(life, Skin::count(&body), now)) {
            *slot = None;
        }
        if slot.is_none() && wanted > 0.0 {
            *slot = Person::new(life, Skin::count(&body), now);
        }
        let person = slot.as_mut()?;
        person.draw(now, wanted, &stood, &body, held.as_ref().map(|held| (held.item, held)));
        let [x, y, z] = player.feet();
        person.mark = [x, y, z, player.eye_transform()[13] - y + 0.12];
        person.unseen = 0;
        let late = person.late;
        if late == 0.0 && wanted == 0.0 {
            *slot = None;
        }
        Some(late)
    });
    if late.is_some_and(|late| late > 0.0)
        && let Some((artefact, hand, was)) = artefact
        && let Some(back) = was.then(&stood).inverse()
    {
        artefact.draw_moved(ctx, &player, &back.then(&Skin::get(&body, hand).then(&stood)));
    }
    Flow::Continue
}

/// `player_draw.post_bones`, what is held drawn and the bones about to be given to the renderer: the model stands where
/// the person was, so the renderer looks there whether it can be seen, and the bones are told from there.
pub(crate) fn on_post_bones(ctx: &mut Context<'_>) -> Flow<DemoZoneOnPostBonesExit> {
    let Some(body) = DrawnBones::at_post_bones(ctx) else { return Flow::Continue };
    let player = body.player();
    if let Some(Drawn { stands, from_player }) = drawn(&player) {
        for index in 0..Skin::count(&body) {
            Skin::set(&body, index, &Skin::get(&body, index).then(&from_player));
        }
        player.place_model(&stands);
    }
    Flow::Continue
}

fn drawn(player: &Player<'_>) -> Option<Drawn> {
    place_of(player)?.with(player.thread(), |person| person.as_ref()?.drawn)
}

/// A bone made after [`on_post_bones`] in the player's space, for the renderer: a helmet beside its corpse.
pub(crate) fn for_renderer(player: &Player<'_>, bone: [f32; 16]) -> [f32; 16] {
    drawn(player).map_or(bone, |drawn| Affine::from_matrix(&bone).then(&drawn.from_player).matrix())
}

/// The frame about to be drawn is seen from `eye`.
pub(super) fn seen_from(thread: &Thread, eye: Vec3) {
    EYE.with(thread, |slot| *slot = Some(eye));
}

/// A frame is shown: whoever was not drawn for long left the match, and nothing of them is kept.
pub(super) fn frame_shown(thread: &Thread) {
    for person in &PEOPLE {
        person.with(thread, |slot| {
            if let Some(person) = slot {
                person.unseen += 1;
            }
            if slot.as_ref().is_some_and(|person| person.unseen > UNSEEN) {
                *slot = None;
            }
        });
    }
}

/// Where the people seen late really are, as zone.h's `demo_person` has them (a height of 0: nobody).
pub(super) fn marks(thread: &Thread) -> [[f32; 4]; PLACES] {
    PEOPLE.each_ref().map(|person| person.with(thread, |slot| slot.as_ref().map(|person| person.mark)).unwrap_or([0.0; 4]))
}

/// The demos are off.
pub(super) fn forget(thread: &Thread) {
    for person in &PEOPLE {
        drop(person.with(thread, Option::take));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::RefCell;
    use std::vec::Vec;

    /// Bones a test looks at after the draw.
    struct Bones(RefCell<Vec<Affine>>);

    impl Bones {
        fn new(bones: &[Affine]) -> Bones {
            Bones(RefCell::new(bones.to_vec()))
        }
        fn at(&self, index: usize) -> Affine {
            self.0.borrow()[index]
        }
    }

    impl Skin for Bones {
        fn count(&self) -> usize {
            self.0.borrow().len()
        }
        fn get(&self, index: usize) -> Affine {
            self.at(index)
        }
        fn set(&self, index: usize, bone: &Affine) {
            self.0.borrow_mut()[index] = *bone;
        }
    }

    const LIFE: fn() -> Life = || Life { player: PlayerId::for_test(1), spawned: 7 };

    /// Turned to the left about the vertical by `radians`, at `t`.
    fn standing(radians: f32, t: Vec3) -> Affine {
        let (sin, cos) = radians.sin_cos();
        Affine { x: [cos, 0.0, -sin], y: [0.0, 1.0, 0.0], z: [sin, 0.0, cos], t }
    }

    fn near(a: Vec3, b: Vec3, by: f32) -> bool {
        length(minus(a, b)) <= by
    }

    #[test]
    fn the_light_takes_half_a_second_through_the_zone_and_none_outside() {
        let light = SlowLight::new([0.0; 3], 20.0, 1.0);
        assert_eq!(light.speed, 80.0);
        // From the near edge to the far side, where the edge has no say yet.
        let late = light.lateness([-20.0, 0.0, 0.0], [15.0, 0.0, 0.0]);
        assert!((late - 35.0 / 80.0).abs() < 1e-5, "{late}");
        // An eye outside: only the way inside the ball is slow.
        assert!((light.lateness([-300.0, 0.0, 0.0], [15.0, 0.0, 0.0]) - late).abs() < 1e-4);
        assert!((light.lateness([5.0, 0.0, 0.0], [15.0, 0.0, 0.0]) - 10.0 / 80.0).abs() < 1e-5);
        for there in [[20.0, 0.0, 0.0], [0.0, 30.0, 0.0]] {
            assert_eq!(light.lateness([-20.0, 0.0, 0.0], there), 0.0);
        }
        assert_eq!(light.lateness([1.0, 0.0, 0.0], [1.0, 0.0, 0.0]), 0.0);
        // Twice the strength, twice as late; never slower than somebody can be, never later than is kept.
        assert_eq!(SlowLight::new([0.0; 3], 20.0, 2.0).speed, 40.0);
        let slow = SlowLight::new([0.0; 3], 200.0, 10.0);
        assert_eq!((slow.speed, slow.lateness([-200.0, 0.0, 0.0], [100.0, 0.0, 0.0])), (80.0, LONGEST));
        assert_eq!(SlowLight::new([0.0; 3], 8.0, 10.0).speed, SLOWEST);
    }

    #[test]
    fn nobody_outruns_their_picture() {
        // However somebody at a sprint and an eye at a sprint go: the lateness changes by less than the time that passes.
        for (radius, strength) in [(8.0, 1.0), (8.0, 10.0), (3.0, 2.0), (30.0, 1.0)] {
            let light = SlowLight::new([0.0; 3], radius, strength);
            for eye in [[-radius, 0.0, 0.0], [0.0; 3], [0.0, 0.0, -2.0 * radius]] {
                let step = 0.01;
                let mut x = -radius - 1.0;
                while x < radius + 1.0 {
                    let change = light.lateness(eye, [x + step, 0.0, 0.3]) - light.lateness(eye, [x, 0.0, 0.3]);
                    assert!(change.abs() / step * 5.6 < 0.6, "{radius} {strength} {eye:?} at {x}: {change}");
                    x += step;
                }
            }
        }
        // Whatever is wanted, the moment seen goes on.
        let (mut late, mut seen) = (0.0, -1.0);
        for frame in 0..400 {
            let now = frame as f32 / 100.0;
            late = eased(late, if frame % 120 < 60 { 1.0 } else { 0.0 }, 0.01);
            assert!(now - late > seen, "{frame}");
            seen = now - late;
        }
    }

    /// Somebody who runs 5 m/s along x from 0 and turns 90 degrees a second, drawn at `rate` frames a second and wanted
    /// `wanted` late from the first frame on: at each frame the person, its time in ms, and the bones drawn.
    fn run(rate: u32, wanted: f32, seconds: u32, mut each: impl FnMut(&Person, f32, &Affine, &Bones)) {
        let start = 1000;
        let mut person = Person::new(LIFE(), 2, GameTime(start)).unwrap();
        for frame in 0..seconds * rate {
            let ms = frame * 1000 / rate;
            let stood = stood(ms as f32);
            let bones = Bones::new(&[Affine::translation(0.0, 1.0, 0.0), standing(0.4, [0.3, 1.5, 0.0])]);
            person.draw(GameTime(start + ms), wanted, &stood, &bones, None::<(ItemId, &Bones)>);
            each(&person, ms as f32, &stood, &bones);
        }
    }

    fn stood(ms: f32) -> Affine {
        standing(ms * 0.001 * core::f32::consts::FRAC_PI_2, [ms * 0.005, 2.0, -3.0])
    }

    #[test]
    fn a_runner_is_drawn_where_they_were() {
        for rate in [20, 60, 144, 300] {
            let mut last = f32::MIN;
            run(rate, 0.4, 3, |person, ms, now, bones| {
                let seen = ms - person.late * 1000.0;
                let then = stood(seen.max(0.0));
                for (index, own) in [Affine::translation(0.0, 1.0, 0.0), standing(0.4, [0.3, 1.5, 0.0])].iter().enumerate() {
                    let (drawn, was) = (bones.at(index).then(now), own.then(&then));
                    assert!(near(drawn.t, was.t, 0.004) && near(drawn.x, was.x, 0.02), "{rate}/s, {ms}: {drawn:?} for {was:?}");
                }
                let x = bones.at(0).then(now).t[0];
                assert!(x >= last - 1e-3 && (last == f32::MIN || x - last <= 5.1 / rate as f32 + 0.005), "{rate}/s, {ms}: {last} to {x}");
                last = x;
                if ms > 1000.0 {
                    assert!((person.late - 0.4).abs() < 1e-5);
                }
            });
        }
    }

    #[test]
    fn the_renderer_gets_the_same_bones_from_the_models_place() {
        run(60, 0.4, 2, |person, ms, now, bones| {
            let drawn = person.drawn.unwrap();
            let from_model = bones.at(1).then(&drawn.from_player).then(&drawn.stands);
            assert!(near(from_model.t, bones.at(1).then(now).t, 1e-3), "{ms}");
            let was = stood((ms - person.late * 1000.0).max(0.0));
            assert!(near(drawn.stands.t, was.t, 0.004), "{ms}: the model stands where the runner was");
        });
    }

    #[test]
    fn who_is_not_late_is_drawn_as_they_are() {
        run(60, 0.0, 1, |_, ms, _, bones| {
            assert!(near(bones.at(1).t, [0.3, 1.5, 0.0], 1e-5) && near(bones.at(1).x, standing(0.4, [0.0; 3]).x, 1e-5), "{ms}");
        });
    }

    #[test]
    fn the_item_in_the_hand_is_never_another_ones_bones() {
        let (rifle, pistol) = (ItemId::for_test(1), ItemId::for_test(2));
        let mut person = Person::new(LIFE(), 1, GameTime(0)).unwrap();
        for ms in (0..2000).step_by(10) {
            let (item, base) = if ms < 1000 { (rifle, 0.0) } else { (pistol, 10.0) };
            let slide = |ms: f32| ms.rem_euclid(1000.0) * 0.001;
            let (body, held) = (Bones::new(&[Affine::IDENTITY]), Bones::new(&[Affine::translation(base + slide(ms as f32), 0.0, 0.0)]));
            person.draw(GameTime(ms), 0.2, &Affine::IDENTITY, &body, Some((item, &held)));
            let ago = person.late * 1000.0;
            let x = held.at(0).t[0] - base;
            // Its own earlier moment, and before the first one kept of it that one.
            let was = if ms >= 1000 && (ms as f32 - ago) < 1030.0 { None } else { Some(slide(ms as f32 - ago)) };
            match was {
                Some(was) => assert!((x - was).abs() < 0.002, "{ms}: {x} for {was}"),
                None => assert!((0.0..=slide(ms as f32) + 1e-6).contains(&x), "{ms}: {x}"),
            }
        }
    }

    #[test]
    fn another_life_a_seek_and_a_gap_begin_anew() {
        let person = Person::new(LIFE(), 70, GameTime(5000)).unwrap();
        assert!(person.goes_on(LIFE(), 70, GameTime(5000)) && person.goes_on(LIFE(), 70, GameTime(5300)));
        assert!(!person.goes_on(Life { spawned: 8, ..LIFE() }, 70, GameTime(5010)));
        assert!(!person.goes_on(LIFE(), 69, GameTime(5010)));
        assert!(!person.goes_on(LIFE(), 70, GameTime(4990)), "a replay sought back");
        assert!(!person.goes_on(LIFE(), 70, GameTime(6001)));
    }
}
