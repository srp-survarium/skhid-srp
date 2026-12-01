//! Applied mouse turns reach the third-person model over one simulation
//! tick. Rendering and damage use the same timeline, including on restore.
#![forbid(unsafe_code)]

use ::ragdoll::math::sin_cos;
use srp_validate::world::turn::{HISTORY_MS, TurnRecord, WINDOW_MS};
use crate::vostok::{Context, Flow, Lock, NoExit};
use crate::vostok::carry_runtime::{self, Key, PlayerSite};
use crate::vostok::draw::DrawnBones;
use crate::vostok::Thread;
use crate::vostok::observer_turn as game;
use crate::vostok::types::GameTime;
use crate::vostok::ray_test::{HitPose, Step};
use crate::vostok::ObserverTurnOnStepStartExit;

enum Shapes { Start(HitPose), Ready(HitPose, HitPose) }
struct SampledStep { life: Key, step: Step, shapes: Shapes }

// Only the roster's currently equipped kit participates in a bullet job.
static STEPS: [Lock<Option<SampledStep>>; 20] = [const { Lock::new(None) }; 20];

pub fn on_step_start(ctx: &mut Context<'_>) -> Flow<ObserverTurnOnStepStartExit> {
    if let Some((life, step, pose)) = crate::vostok::ray_test::step_start(ctx) {
        STEPS[life.index / 3].with(ctx.thread(), |slot| {
            *slot = Some(SampledStep { life, step, shapes: Shapes::Start(pose) });
        });
    }
    Flow::Continue
}

pub fn on_step_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(player) = crate::vostok::ray_test::step_end(ctx)
        && let Some(life) = player.carry_key() {
        let slot = &STEPS[life.index / 3];
        let now = GameTime(player.carry_time().0);
        let matches = |s: &SampledStep| s.life == life && s.step.from().after(s.step.ms()) == now;
        let pending = slot.with(ctx.thread(), |s| s.as_ref().is_some_and(|s| matches(s) && matches!(s.shapes, Shapes::Start(_))));
        if pending && let Some(end) = crate::vostok::ray_test::damage_pose(&player) {
            slot.with(ctx.thread(), |s| {
                if let Some(s) = s && matches(s) && let Shapes::Start(start) = s.shapes {
                    s.shapes = Shapes::Ready(start, end);
                }
            });
        }
    }
    Flow::Continue
}

pub fn endpoints<R>(thread: &Thread, key: Key, step: Step, read: impl FnOnce(&HitPose, &HitPose) -> R) -> Option<R> {
    STEPS[key.index / 3].with(thread, |slot| {
        let s = slot.as_ref()?;
        if s.life != key || s.step != step { return None }
        match &s.shapes {
            Shapes::Ready(a, b) => Some(read(a, b)),
            Shapes::Start(_) => None,
        }
    })
}

#[derive(Clone, Copy, Default)]
struct Sample { time: GameTime, radians: f32 }

struct History {
    samples: [Sample; HISTORY_MS as usize],
    len: usize,
}

impl History {
    const EMPTY: Self = Self {
        samples: [Sample { time: GameTime(0), radians: 0.0 }; HISTORY_MS as usize], len: 0,
    };

    fn record(&mut self, time: GameTime, radians: f32) {
        if radians == 0.0 { return }
        // A corrected application can revisit an earlier time between saves.
        // Discard the superseded future before pruning against the new clock.
        self.len = self.samples[..self.len].partition_point(|s| s.time.not_after(time));
        let samples = &mut self.samples[..self.len];
        if let Some(last) = samples.last_mut() && last.time == time {
            last.radians += radians;
            return
        }
        let expired = samples.partition_point(|s| time.since(s.time) >= HISTORY_MS);
        samples.copy_within(expired.., 0);
        self.len -= expired;
        self.samples[self.len] = Sample { time, radians };
        self.len += 1;
    }

    fn iter(&self) -> impl Iterator<Item = Sample> + '_ {
        self.samples[..self.len].iter().copied()
    }

    /// The difference from the native end heading to the visible heading
    /// at a crossing up to one tick earlier. Future turns contribute their
    /// entire signed delta until their input time.
    fn residual(&self, end: GameTime, before_ms: f32) -> f32 {
        self.iter().map(|s| {
            let age = end.since(s.time);
            if age >= HISTORY_MS { return 0.0 }
            let remaining = (WINDOW_MS as f32 - age as f32 + before_ms).clamp(0.0, WINDOW_MS as f32);
            s.radians * (remaining / WINDOW_MS as f32)
        }).sum()
    }
}

struct Life { key: Key, history: History }
static LIVES: [Lock<Option<Life>>; 60] = [const { Lock::new(None) }; 60];

fn residual(thread: &Thread, key: Key, end: GameTime, before_ms: f32) -> f32 {
    LIVES[key.index].with(thread, |life| {
        life.as_ref().filter(|l| l.key == key).map_or(0.0, |l| l.history.residual(end, before_ms))
    })
}

/// Difference between the visible headings at the two times, expressed as
/// a correction from the step-end damage pose in the game's coordinate frame.
pub fn crossing_turn(thread: &Thread, key: Key, end: GameTime, before_ms: f32) -> f32 {
    LIVES[key.index].with(thread, |life| {
        life.as_ref().filter(|l| l.key == key).map_or(0.0, |l|
            l.history.residual(end, before_ms) - l.history.residual(end, 0.0))
    })
}

pub fn on_input(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some((key, time, delta)) = game::applied(ctx) && delta != 0.0 {
        LIVES[key.index].with(ctx.thread(), |slot| {
            if slot.as_ref().is_none_or(|life| life.key != key) {
                *slot = Some(Life { key, history: History::EMPTY });
            }
            if let Some(life) = slot { life.history.record(time, delta); }
        });
    }
    Flow::Continue
}

pub fn on_construct(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let object = carry_runtime::constructed(ctx);
    for slot in &STEPS {
        slot.with(ctx.thread(), |s| { if s.as_ref().is_some_and(|s| s.life.object == object) { *s = None; } });
    }
    for slot in &LIVES {
        slot.with(ctx.thread(), |life| {
            if life.as_ref().is_some_and(|l| l.key.object == object) { *life = None; }
        });
    }
    Flow::Continue
}

pub fn on_save(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(player) = carry_runtime::player(ctx, PlayerSite::Save)
        && player.alive() && let Some(key) = player.carry_key() {
        let mut bytes = [0; TurnRecord::MAX_BYTES];
        let time = player.carry_time().0;
        let len = LIVES[key.index].with(ctx.thread(), |slot| {
            let Some(life) = slot.as_ref().filter(|l| l.key == key) else { return 0 };
            TurnRecord::encode(time, life.history.iter().map(|s| (s.time.0, s.radians)), &mut bytes).len()
        });
        crate::vostok::second_sight::write(ctx, &bytes[..len]);
    }
    Flow::Continue
}

pub fn on_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let key = carry_runtime::player(ctx, PlayerSite::Load).and_then(|p| p.carry_key());
    game::load(ctx, |record| {
        if let Some(key) = key {
            STEPS[key.index / 3].with(ctx.thread(), |s| *s = None);
            LIVES[key.index].with(ctx.thread(), |slot| {
                *slot = record.map(|r| {
                    let mut history = History::EMPTY;
                    for (t, delta) in r.samples() { history.record(GameTime(t), delta); }
                    Life { key, history }
                });
            });
        }
    });
    Flow::Continue
}

/// Reduce very large signed angles without a CRT dependency in the i686 arena.
pub fn phase(angle: f32) -> f32 {
    let mut magnitude = angle.abs();
    if magnitude <= core::f32::consts::TAU { return angle }
    if !magnitude.is_finite() { return 0.0 }
    let mut span = core::f32::consts::TAU;
    while span <= magnitude * 0.5 { span *= 2.0; }
    while span >= core::f32::consts::TAU {
        if magnitude >= span { magnitude -= span; }
        span *= 0.5;
    }
    magnitude.copysign(angle)
}

fn body_angle(bones: &DrawnBones<'_>) -> f32 {
    let player = bones.player();
    if !player.alive() { return 0.0 }
    let Some(key) = player.carry_key() else { return 0.0 };
    phase(residual(player.thread(), key, GameTime(player.carry_time().0), 0.0))
}

/// The render attachment is submitted before the skeleton. Give its hand
/// the same model-space rotation as the upcoming render-bones hook.
pub fn attached_hand(bones: &DrawnBones<'_>, hand: ::ragdoll::math::Pose) -> ::ragdoll::math::Pose {
    use ::ragdoll::math::{Pose, Quat, Vec3};
    if !bones.renders_world_clips() { return hand }
    let angle = body_angle(bones);
    if angle == 0.0 { return hand }
    Pose::new(Quat::from_axis_angle(Vec3::Y, angle), Vec3::ZERO).then(hand)
}

fn pose(bones: DrawnBones<'_>) {
    let angle = body_angle(&bones);
    if angle == 0.0 { return }
    let (sin, cos) = sin_cos(angle);
    for i in 0..bones.count() {
        if bones.computed(i) && let Some(mut matrix) = bones.get(i) {
            // Rotate the basis vectors and translation about the model's Y
            // axis. Preserve authored bone scale, handedness and padding.
            for row in matrix.chunks_exact_mut(4) {
                let (x, z) = (row[0], row[2]);
                row[0] = cos * x + sin * z;
                row[2] = cos * z - sin * x;
            }
            bones.set(i, matrix);
        }
    }
}

pub fn on_draw(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(bones) = DrawnBones::at(ctx) && bones.renders_world_clips() { pose(bones); }
    Flow::Continue
}

pub fn on_damage(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(bones) = DrawnBones::at_damage(ctx) { pose(bones); }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reversal_restore_and_fractional_crossing_across_wrap() {
        let start = GameTime(u32::MAX - 15);
        let mut h = History::EMPTY;
        h.record(start, 1.5);
        h.record(start, 0.5);
        h.record(start.after(25), -1.0);
        assert_eq!(h.residual(start.after(25), 0.0), 0.0);
        assert!((h.residual(start.after(50), 12.5) + 0.25).abs() < 1e-6);
        let mut bytes = [0; TurnRecord::MAX_BYTES];
        let saved = TurnRecord::encode(start.after(25).0, h.iter().map(|s| (s.time.0, s.radians)), &mut bytes);
        let mut restored = History::EMPTY;
        for (t, radians) in TurnRecord::prefix(saved).unwrap().0.samples() {
            restored.record(GameTime(t), radians);
        }
        for ms in 25..=100 {
            assert_eq!(h.residual(start.after(ms), 0.0), restored.residual(start.after(ms), 0.0));
        }
    }

    #[test]
    fn dense_input_and_long_idle() {
        let mut h = History::EMPTY;
        for t in 0..300 { h.record(GameTime(t), 1.0); }
        assert_eq!(h.len, 100);
        assert!((h.residual(GameTime(299), 0.0) - 25.5).abs() < 1e-4);
        h.record(GameTime(800), -1.0);
        assert_eq!(h.len, 1);
    }
}
