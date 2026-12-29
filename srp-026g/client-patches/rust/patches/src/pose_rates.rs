//! Patch 563. Optional half-rate local poses for small, off-axis players.
//! Leave time, simulation and damage queries alone. The remainder of mt_draw
//! still places the body, adjusts the weapon and solves IK every frame.

#![forbid(unsafe_code)]

use alloc::vec::Vec;
use core::mem;
use core::sync::atomic::{AtomicBool, Ordering};

use animation::matrix::Matrix;
use engine_math::Vec3;

use crate::vostok::camera::Director;
use crate::vostok::memory_profile::environment;
use crate::vostok::pose::{Draw, DrawFrame, LocalBones};
use crate::vostok::types::{GameTime, Place};
use crate::vostok::{Context, Flow, Lock, NoExit};

const BODY: f32 = 1.8;
const MAX_STEP_MS: u32 = 17;
const _: () = assert!(Place::COUNT <= u32::BITS as usize);

/// Read once at startup. Disabled costs one relaxed load on a local query.
static ENABLED: AtomicBool = AtomicBool::new(false);
static SCENE: Lock<Scene> = Lock::new(Scene::new());

#[derive(Clone, Copy)]
struct Eye {
    at: Vec3,
    forward: Vec3,
    focal: f32,
}

impl Eye {
    fn of(view: [f32; 16], projection: [f32; 16]) -> Option<Self> {
        let focal = projection[5];
        let forward = Vec3::new(view[8], view[9], view[10]);
        let at = Vec3::new(view[12], view[13], view[14]);
        if focal.is_finite()
            && focal > 0.0
            && at.to_array().iter().all(|x| x.is_finite())
            && (0.99..=1.01).contains(&forward.dot(forward))
        {
            Some(Self { at, forward: forward * (1.0 / forward.length()), focal })
        } else {
            None
        }
    }

    fn distant(self, feet: [f32; 3], already: bool) -> bool {
        let to = Vec3::from_array(feet) + Vec3::Y * (BODY * 0.5) - self.at;
        let depth = to.dot(self.forward);
        // Screen height is BODY * focal / (2 * depth). Enter at 1/14,
        // leave at 1/12. Full rate inside a two-metre corridor around aim.
        let threshold = if already { 12.0 } else { 14.0 };
        // Avoid subtracting two large nearly equal squares at long range.
        let across = to.cross(self.forward);
        let squared = across.dot(across);
        squared.is_finite() && squared > 4.0 && depth > BODY * 0.5 * self.focal * threshold
    }
}

/// One bit per eligible place. Only a pose actually evaluated last frame
/// can be reused. Select at most half, rounding up. With a stable roster
/// the complementary group is selected on the following frame.
#[derive(Default)]
struct Roster {
    prior: u32,
    allowed: u32,
    seen: u32,
    fresh: u32,
}

impl Roster {
    fn following(&self) -> Self {
        let mut allowed = self.fresh;
        let limit = self.seen.count_ones().div_ceil(2);
        while allowed.count_ones() > limit {
            allowed &= allowed - 1;
        }
        Self { prior: self.seen, allowed, ..Self::default() }
    }

    fn permit(&mut self, bit: u32) -> bool {
        self.seen |= bit;
        self.allowed & bit != 0
    }
}

struct Frame {
    world: DrawFrame,
    eye: Eye,
    roster: Roster,
}

type Written = Vec<(usize, Matrix)>;

struct Slot {
    sample: Option<Draw>,
    matrices: Written,
}

impl Slot {
    const fn new() -> Self {
        Self { sample: None, matrices: Vec::new() }
    }
}

struct Scene {
    camera: Option<Eye>,
    frame: Option<Frame>,
    slots: [Slot; Place::COUNT],
}

enum Job {
    Mix(Written),
    Reuse(Written),
}

fn continuous(last: GameTime, now: GameTime, moved: Vec3) -> bool {
    (1..=MAX_STEP_MS).contains(&now.since(last)) && moved.dot(moved) < 0.25 * 0.25
}

impl Scene {
    const fn new() -> Self {
        Self { camera: None, frame: None, slots: [const { Slot::new() }; Place::COUNT] }
    }

    fn begin(&mut self, world: Option<DrawFrame>) {
        let previous = self.frame.take();
        let Some((eye, world)) = self.camera.take().zip(world) else { return };
        if !(1..=MAX_STEP_MS).contains(&world.elapsed) {
            return;
        }
        let roster = match previous {
            Some(old) if old.world.game == world.game && old.world.local == world.local => old.roster.following(),
            _ => Roster::default(),
        };
        self.frame = Some(Frame { world, eye, roster });
    }

    fn take(&mut self, draw: Draw) -> Option<Job> {
        let frame = self.frame.as_mut()?;
        let bit = 1 << draw.place.index();
        if frame.world.local == Some(draw.place)
            || frame.roster.seen & bit != 0
            || !frame.eye.distant(draw.feet, frame.roster.prior & bit != 0)
        {
            return None;
        }
        let slot = &mut self.slots[draw.place.index()];
        let matrices = mem::take(&mut slot.matrices);
        let last = slot.sample.take();
        if frame.roster.permit(bit)
            && last.is_some_and(|last| {
                last.key == draw.key
                    && continuous(last.time, draw.time, Vec3::from_array(draw.feet) - Vec3::from_array(last.feet))
            })
        {
            Some(Job::Reuse(matrices))
        } else {
            Some(Job::Mix(matrices))
        }
    }

    /// The world joins all player jobs before advancing or leaving the scene.
    fn finish(&mut self, draw: Draw, job: Job) {
        let slot = &mut self.slots[draw.place.index()];
        slot.matrices = match job {
            Job::Reuse(matrices) => matrices,
            Job::Mix(matrices) => {
                if let Some(frame) = &mut self.frame {
                    frame.roster.fresh |= 1 << draw.place.index();
                    slot.sample = Some(draw);
                }
                matrices
            }
        };
    }
}

pub fn on_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let choice = environment(ctx.thread(), b"SKHID_DISTANT_POSES\0", &mut [0; 8]) == Some(b"on");
    ENABLED.store(choice, Ordering::Relaxed);
    Flow::Continue
}

pub fn on_camera(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if ENABLED.load(Ordering::Relaxed) {
        let eye = Director::at_apply(ctx).and_then(|d| Eye::of(d.view(), d.projection()));
        SCENE.with(ctx.thread(), |scene| scene.camera = eye);
    }
    Flow::Continue
}

pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if ENABLED.load(Ordering::Relaxed) {
        let frame = DrawFrame::at(ctx);
        SCENE.with(ctx.thread(), |scene| scene.begin(frame));
    }
    Flow::Continue
}

pub fn on_leave(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if ENABLED.load(Ordering::Relaxed) {
        // Free the detached vectors outside the lock.
        drop(SCENE.with(ctx.thread(), |scene| mem::replace(scene, Scene::new())));
    }
    Flow::Continue
}

/// Only the decision and the transfer of a buffer happen under the lock.
/// No resource calls, allocations or matrix writes serialize the workers.
pub fn draw(ctx: &Context<'_>) {
    let mut bones = LocalBones::at(ctx);
    let request = ENABLED.load(Ordering::Relaxed).then(|| bones.drawing()).flatten();
    let Some((draw, mut job)) =
        request.and_then(|draw| SCENE.with(ctx.thread(), |scene| scene.take(draw)).map(|job| (draw, job)))
    else {
        bones.mix(|_, _| {});
        return;
    };
    match &mut job {
        Job::Reuse(written) => {
            for &(at, matrix) in written.iter() {
                bones.out.write(at, matrix);
            }
        }
        Job::Mix(written) => {
            written.clear();
            written.reserve(bones.count());
            bones.mix(|at, matrix| written.push((at, matrix)));
        }
    }
    SCENE.with(ctx.thread(), |scene| scene.finish(draw, job));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vostok::pose::DrawKey;
    use crate::vostok::world::MatchId;

    fn eye(zoom: f32) -> Eye {
        Eye { at: Vec3::new(0., 1.6, 0.), forward: Vec3::new(0., 0., 1.), focal: 1.57 * zoom }
    }

    fn frame(ms: u32) -> DrawFrame {
        DrawFrame { game: MatchId::for_test(1), local: None, elapsed: ms }
    }

    fn player(place: u32, time: u32) -> Draw {
        Draw {
            place: Place::new(place).unwrap(),
            time: GameTime(time),
            feet: [6., 0., 35.],
            key: DrawKey::for_test(1234),
        }
    }

    fn begin(scene: &mut Scene, step: u32) {
        scene.camera = Some(eye(1.0));
        scene.begin(Some(frame(step)));
    }

    fn reused(scene: &mut Scene, draw: Draw) -> bool {
        let Some(mut job) = scene.take(draw) else { return false };
        let reuse = match &mut job {
            Job::Mix(matrices) => {
                matrices.clear();
                matrices.push((1, Matrix::IDENTITY));
                false
            }
            Job::Reuse(matrices) => {
                assert_eq!(matrices.as_slice(), &[(1, Matrix::IDENTITY)]);
                true
            }
        };
        scene.finish(draw, job);
        reuse
    }

    #[test]
    fn small_on_screen_only_and_away_from_aim() {
        let e = eye(1.);
        assert!(!e.distant([8., 0., 16.], true));
        assert!(!e.distant([8., 0., 18.], false));
        assert!(e.distant([8., 0., 18.], true));
        assert!(e.distant([8., 0., 25.], false));
        assert!(!eye(4.).distant([8., 0., 60.], true));
        assert!(!e.distant([0., 0., 100.], true));
        assert!(!e.distant([5., 0., -60.], true));
        assert!(!e.distant([5., f32::NAN, 60.], true));
        assert!(Eye::of([0.; 16], [0.; 16]).is_none());
        let mut view = [0.; 16];
        view[10] = 0.996;
        let mut projection = [0.; 16];
        projection[5] = 1.57;
        let eye = Eye::of(view, projection).unwrap();
        assert!(!eye.distant([0., 0., 250.], false));
        assert!(eye.distant([4., 0., 250.], false));
    }

    #[test]
    fn stagger_even_if_every_visible_place_is_even_and_jobs_change_order() {
        for n in 1..=10 {
            let mut scene = Scene::new();
            let mut last = 0;
            let mut counts = [0; 10];
            for index in 0..61 {
                begin(&mut scene, 8);
                let mut skipped = 0u32;
                for i in 0..n {
                    let slot = (i + index) % n;
                    let draw = player(2 * slot, 5000 + 8 * index);
                    if reused(&mut scene, draw) {
                        counts[slot as usize] += 1;
                        skipped |= 1 << slot;
                    }
                }
                if index == 0 {
                    assert_eq!(skipped, 0);
                } else {
                    assert!(n.abs_diff(2 * skipped.count_ones()) <= 1);
                }
                assert_eq!(last & skipped, 0);
                last = skipped;
            }
            assert!(counts[..n as usize].iter().all(|count| *count == 30));
        }
    }

    #[test]
    fn changed_life_clock_position_or_visibility_always_refreshes() {
        let primed = || {
            let mut scene = Scene::new();
            begin(&mut scene, 8);
            assert!(!reused(&mut scene, player(2, 200)));
            scene
        };
        for time in [90, 200, 218, 350] {
            let mut scene = primed();
            begin(&mut scene, 10);
            assert!(!reused(&mut scene, player(2, time)));
        }
        let mut scene = primed();
        begin(&mut scene, 8);
        assert!(!reused(&mut scene, Draw { key: DrawKey::for_test(2222), ..player(2, 208) }));
        let mut scene = primed();
        begin(&mut scene, 8);
        assert!(!reused(&mut scene, Draw { feet: [8., 0., 35.], ..player(2, 208) }));
        let mut scene = primed();
        begin(&mut scene, 8);
        begin(&mut scene, 8);
        assert!(!reused(&mut scene, player(2, 216)));
        for elapsed in [0, 18, 33, 75] {
            let mut scene = primed();
            begin(&mut scene, elapsed);
            assert!(scene.take(player(2, 208)).is_none());
            begin(&mut scene, 8);
            assert!(!reused(&mut scene, player(2, 216)));
        }
        let mut scene = primed();
        scene.begin(Some(frame(8)));
        assert!(scene.take(player(2, 208)).is_none());
        let mut scene = primed();
        scene.camera = Some(eye(1.));
        scene.begin(Some(DrawFrame { local: Place::new(2), ..frame(8) }));
        assert!(scene.take(player(2, 208)).is_none());
        let mut scene = primed();
        scene.camera = Some(eye(1.));
        scene.begin(Some(DrawFrame { game: MatchId::for_test(2), ..frame(8) }));
        assert!(!reused(&mut scene, player(2, 208)));
        assert!(scene.take(player(2, 208)).is_none());
    }
}
