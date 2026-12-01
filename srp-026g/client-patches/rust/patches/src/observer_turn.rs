//! Rendering, damage and fractional bullet crossings share a third-person
//! turn trajectory reconstructed from applied inputs, including on restore.
#![forbid(unsafe_code)]

use ::ragdoll::math::sin_cos;
use crate::footwork::Transfer;
use srp_validate::world::turn::{FOOT_MS, FootStart};
use crate::standing_turn::{Correction, Motion};
use srp_validate::world::turn::{HISTORY_MS, TURN_MS, TurnRecord};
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
    preceding: Option<Transfer>,
    // Computed at input application. Drawing another frame only samples it.
    latest: Option<Transfer>,
}

impl History {
    const EMPTY: Self = Self {
        samples: [Sample { time: GameTime(0), radians: 0.0 }; HISTORY_MS as usize], len: 0, preceding: None, latest: None,
    };

    fn record(&mut self, time: GameTime, radians: f32) {
        if radians == 0.0 { return }
        // A corrected application can revisit an earlier time between saves.
        // Discard the superseded future before pruning against the new clock.
        let old_len = self.len;
        self.len = self.samples[..self.len].partition_point(|s| s.time.not_after(time));
        let samples = &mut self.samples[..self.len];
        if let Some(last) = samples.last_mut() && last.time == time {
            last.radians += radians;
            self.latest=self.plan_through(time);
            return
        }
        let previous = if self.len == old_len {
            self.latest.or(self.preceding)
        } else {
            samples.iter().filter(|s| s.radians != 0.0).fold(self.preceding, |p,s| Some(Transfer::input(p,s.time,s.radians)))
        };
        let expired = samples.partition_point(|s| time.since(s.time) >= HISTORY_MS);
        for s in samples[..expired].iter().filter(|s| s.radians != 0.0) {
            self.preceding = Some(Transfer::input(self.preceding, s.time, s.radians));
        }
        samples.copy_within(expired.., 0);
        self.len -= expired;
        self.samples[self.len] = Sample { time, radians };
        self.len += 1;
        self.latest = Some(Transfer::input(previous,time,radians));
    }

    fn iter(&self) -> impl Iterator<Item = Sample> + '_ {
        self.samples[..self.len].iter().copied()
    }

    fn plan_through(&self, end: GameTime) -> Option<Transfer> {
        self.iter().take_while(|s| s.time.not_after(end))
            .filter(|s| s.radians != 0.0)
            .fold(self.preceding.filter(|p| p.time.not_after(end)), |plan, s| Some(Transfer::input(plan, s.time, s.radians)))
    }

    fn feet(&self, end: GameTime) -> Option<FootStart> {
        let last = self.latest.or(self.preceding)?;
        let plan = if last.time.not_after(end) { last } else { self.plan_through(end)? };
        (end.since(plan.time) < FOOT_MS).then(|| plan.at(end))
    }

    fn save<'a>(&self, now: GameTime, bytes: &'a mut [u8; TurnRecord::MAX_BYTES]) -> &'a [u8] {
        let mut plan = self.preceding;
        let mut recent = self.iter().filter(|s| s.time.not_after(now) && s.radians != 0.0).peekable();
        while recent.peek().is_some_and(|s| now.since(s.time) >= HISTORY_MS) {
            let s = recent.next().unwrap();
            plan = Some(Transfer::input(plan, s.time, s.radians));
        }
        let first = recent.peek().map_or(now, |s| s.time);
        let seed = plan.filter(|p| first.since(p.time) < FOOT_MS).map(|p| (p.time.0, p.start));
        TurnRecord::encode_with_feet(now.0, recent.map(|s| (s.time.0,s.radians)), seed, bytes)
    }

    /// Reconstruct the translation of an off-axis joint independently of its
    /// facing. Each input changes its two endpoint coordinates. Accumulating
    /// those differences in the final model frame also handles reversals.
    fn motion(&self, end: GameTime) -> Option<Motion> {
        let recent = self.samples[..self.len].iter().rev().filter(|s| end.since(s.time) < TURN_MS);
        let feet = self.feet(end)?;
        if recent.clone().next().is_none() {
            if feet == FootStart::default() { return None }
            return Some(Motion { angle: 0.0, head_path: [1.0, 0.0], feet });
        }
        let (fast,slow) = self.paths(end, 0.0);
        let angle = Self::heading(fast,slow);
        let mix = if fast == slow { 0.0 } else { ((angle-fast)/(slow-fast)).clamp(0.0,1.0) };
        let mut newer = 0.0;
        let mut direction = [1.0,0.0];
        let mut chord = direction;

        for sample in recent {
            let age = end.since(sample.time) as f32;
            let fast_weight = (1.0 - age/50.0).clamp(0.0,1.0);
            let weight = fast_weight + mix*(remaining_turn(age)-fast_weight);
            newer += sample.radians;
            let (s,c) = sin_cos(phase(newer));
            chord[0] += weight*(c-direction[0]);
            chord[1] += weight*(s-direction[1]);
            direction = [c,s];

        }
        Some(Motion { angle, feet, head_path: chord })
    }

    /// The difference from the native end heading to the visible heading
    /// at a crossing up to one tick earlier. Future turns contribute their
    /// entire signed delta until their input time.
    fn residual(&self, end: GameTime, before_ms: f32) -> f32 {
        let (fast, slow) = self.paths(end,before_ms);
        Self::heading(fast,slow)
    }

    fn paths(&self, end: GameTime, before_ms: f32) -> (f32,f32) {
        let mut fast = 0.0;
        let mut slow = 0.0;
        for s in self.iter() {
            let age = end.since(s.time);
            if age >= HISTORY_MS { continue }
            let elapsed = age as f32 - before_ms;
            fast += s.radians * (1.0 - elapsed / 50.0).clamp(0.0, 1.0);
            slow += s.radians * remaining_turn(elapsed);
        }

        (fast,slow)
    }

    fn heading(fast: f32, slow: f32) -> f32 {
        // Combine the two signed paths *after* accumulating inputs. Splitting
        // a turn across input records must not turn a flick into small nudges.
        // Follow the fast path exactly when the two headings are close.
        let lead = slow - fast;
        let magnitude = lead.abs();
        const KNEE: f32 = 3.0_f32.to_radians();
        if magnitude <= KNEE { return fast }
        // Join the identity to a bounded 6-degree lead with matching slopes
        // at both ends. Reversals can cross the knee in either direction.
        let u = (magnitude - KNEE).min(2.0 * KNEE);
        let advance = KNEE + u * (1.0 - u / (4.0 * KNEE));
        slow - advance.copysign(lead)
    }
}

/// Fraction still unapplied on the long path. Integrate a constant turn
/// speed with 20 ms of acceleration and deceleration at each end.
pub(crate) fn remaining_turn(elapsed: f32) -> f32 {
    const RAMP: f32 = 20.0;
    const END: f32 = TURN_MS as f32;
    const TRAVEL: f32 = END - RAMP;
    if elapsed <= 0.0 { return 1.0 }
    if elapsed >= END { return 0.0 }
    if elapsed < RAMP { return 1.0 - elapsed * elapsed / (2.0 * RAMP * TRAVEL) }
    let left = END - elapsed;
    if left < RAMP { return left * left / (2.0 * RAMP * TRAVEL) }
    (left - RAMP * 0.5) / TRAVEL
}

struct Life { key: Key, history: History }
static LIVES: [Lock<Option<Life>>; 60] = [const { Lock::new(None) }; 60];

/// Sample both signed corrections from the same history and step-end pose.
pub fn crossing_turns(thread: &Thread, key: Key, step: Step, crossed: f32) -> (f32, f32) {
    LIVES[key.index].with(thread, |life| {
        let Some(life) = life.as_ref().filter(|l| l.key == key) else { return (0.0, 0.0) };
        let end = step.from().after(step.ms());
        let duration = step.ms() as f32;
        let reference = life.history.residual(end, 0.0);
        (life.history.residual(end, duration) - reference,
         life.history.residual(end, crossed * duration) - reference)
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
            life.history.save(GameTime(time), &mut bytes).len()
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
                    history.preceding = r.feet().map(|(time,start)| Transfer { time: GameTime(time), start });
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

fn correction(bones: &DrawnBones<'_>) -> Option<Correction> {
    let player = bones.player();
    if !player.alive() { return None }
    let key=player.carry_key()?;
    let time=GameTime(player.carry_time().0);
    let motion=LIVES[key.index].with(player.thread(), |slot| {
        slot.as_ref().filter(|life| life.key==key)?.history.motion(time)
    })?;
    Some(Correction::from_bones(bones,motion))
}

/// Render attachments are submitted before the skeleton. Take the identical
/// chest correction from the authored matrices before either is transformed.
pub fn attached_hand(bones: &DrawnBones<'_>, hand: ::ragdoll::math::Pose) -> ::ragdoll::math::Pose {
    if !bones.renders_world_clips() { return hand }
    correction(bones).map_or(hand, |p| p.hand().then(hand))
}

fn pose(bones: DrawnBones<'_>) {
    if let Some(p) = correction(&bones) { p.apply(&bones); }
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
        let at_reversal = h.residual(start.after(25), 0.0);
        let mut before = History::EMPTY;
        before.record(start, 2.0);
        assert!((at_reversal - (before.residual(start.after(25), 0.0) - 1.0)).abs() < 1e-6);
        for ms in [1.25, 12.5, 35.75] {
            let same_time = h.residual(start.after(50), ms);
            assert!((same_time - h.residual(start.after(51), ms + 1.0)).abs() < 1e-6);
        }
        let mut bytes = [0; TurnRecord::MAX_BYTES];
        let saved = TurnRecord::encode(start.after(25).0, h.iter().map(|s| (s.time.0, s.radians)), &mut bytes);
        let mut restored = History::EMPTY;
        for (t, radians) in TurnRecord::prefix(saved).unwrap().0.samples() {
            restored.record(GameTime(t), radians);
        }
        for ms in 25..=HISTORY_MS {
            assert_eq!(h.residual(start.after(ms), 0.0), restored.residual(start.after(ms), 0.0));
        }
    }

    #[test]
    fn small_corrections_and_large_flicks_at_render_times() {
        let start = GameTime(500);
        let mut small = History::EMPTY;
        small.record(start, 2.0_f32.to_radians());
        assert!((small.residual(start.after(25), 0.0).to_degrees() - 1.0).abs() < 1e-5);
        assert_eq!(small.residual(start.after(50), 0.0), 0.0);
        let flick = 94.0_f32.to_radians();
        let mut whole = History::EMPTY;
        whole.record(start, flick);
        let mut split = History::EMPTY;
        split.record(start, flick * 0.5);
        split.record(start, flick * 0.5);
        for ms in 0..=TURN_MS {
            let t = start.after(ms);
            let now = whole.residual(t, 0.0);
            assert_eq!(now, split.residual(t, 0.0));
            let later = whole.residual(t.after(22), 0.0);
            assert!(later <= now && (now - later).to_degrees() < 14.0);
        }
        assert_eq!(whole.residual(start.after(TURN_MS), 0.0), 0.0);
        assert!(whole.residual(start.after(TURN_MS), 50.0) > 0.0);
    }

    #[test]
    fn head_path_survives_the_signed_half_turn_boundary() {
        for degrees in [-720.0_f32, -360.0, -180.0, -135.0, -90.0, 3.0, 90.0, 135.0, 180.0, 360.0, 720.0] {
            let mut h = History::EMPTY;
            let start = GameTime(u32::MAX-100);
            let d = degrees.to_radians();
            h.record(start, d);
            let (sa,ca) = sin_cos(phase(d));
            let mut last = [ca,sa];
            for t in 0..TURN_MS {
                let motion = h.motion(start.after(t)).unwrap();
                let w = h.residual(start.after(t),0.0)/d;
                assert!((motion.head_path[0]-(1.0+(ca-1.0)*w)).abs() < 2e-5);
                assert!((motion.head_path[1]-sa*w).abs() < 2e-5);
                assert!((motion.head_path[0]-last[0]).abs() < 0.05);
                assert!(motion.feet.yaw.iter().all(|v| v.is_finite()));
                last = motion.head_path;
            }
            assert!(h.motion(start.after(FOOT_MS)).is_none());
        }
    }

    #[test]
    fn planted_glance_and_interrupted_transfers_survive_save_and_restore() {
        let start = GameTime(u32::MAX-420);
        let mut h = History::EMPTY;
        let glance = 94.0_f32.to_radians();
        h.record(start, glance);
        for ms in [0,50,175,250] {
            let at = h.feet(start.after(ms)).unwrap();
            assert!((at.yaw[0]-glance).abs()<2e-6 && (at.yaw[1]-glance).abs()<2e-6);
            assert_eq!(at.lift,[0.0;2]);
        }
        h.record(start.after(250),-glance);
        for ms in [250,310,500,700,860,1100] {
            let at=h.feet(start.after(ms)).unwrap();
            assert!(at.yaw.iter().all(|d| d.abs()<2e-6));
            assert!(at.lift.iter().all(|d| d.abs()<2e-6));
        }
        let mut h=History::EMPTY;
        for (t,d) in [(0,180.0_f32),(470,-60.),(490,15.),(490,-15.),(540,45.)] {
            h.record(start.after(t),d.to_radians());
        }
        for snapshot in [540,570,740,766,900,1200,1550] {
            let now=start.after(snapshot);
            let mut out=[0;TurnRecord::MAX_BYTES];
            let encoded=h.save(now,&mut out);
            let mut restored=History::EMPTY;
            if !encoded.is_empty() {
                let (r,size)=TurnRecord::prefix(encoded).expect("a native foot record");
                assert_eq!(size,encoded.len());
                assert_eq!(TurnRecord::strip_end(encoded),Some(&[][..]));
                restored.preceding=r.feet().map(|(time,start)|Transfer{time:GameTime(time),start});
                for (time,delta) in r.samples(){restored.record(GameTime(time),delta);}
            }
            for dt in 0..=1000 {
                let t=now.after(dt);
                assert_eq!(h.feet(t).unwrap_or_default(),restored.feet(t).unwrap_or_default());
                assert_eq!(h.residual(t,0.0),restored.residual(t,0.0));
            }
        }
    }

    #[test]
    fn dense_input_and_long_idle() {
        let mut h = History::EMPTY;
        for t in 0..300 { h.record(GameTime(t), 1.0); }
        assert_eq!(h.len, HISTORY_MS as usize);
        assert!((h.residual(GameTime(299), 0.0) - (88.0 - 6.0_f32.to_radians())).abs() < 1e-4);
        h.record(GameTime(800), -1.0);
        assert_eq!(h.len, 1);
    }
}
