//! Rendering and damage share a third-person turn trajectory reconstructed
//! from applied inputs, including on restore.
#![forbid(unsafe_code)]

use ::ragdoll::math::{Pose, Quat, Vec3};
use srp_validate::world::turn::{HISTORY_MS, TURN_MS, TurnRecord};
use crate::ragdoll::pose_of;
use crate::vostok::{Context, Flow, Lock, NoExit};
use crate::vostok::carry_runtime::{self, Key, PlayerSite};
use crate::vostok::draw::DrawnBones;
use crate::vostok::observer_turn as game;
use crate::vostok::types::GameTime;
use crate::vostok::world::Player;
use crate::vostok::ObserverTurnOnStepStartExit;

/// A whole step's start (`freeze.player_tick`): the native hit pose's cache told stale, so the
/// step's bullets pose the player at its end (patch 266 posed every living player here for
/// fractional crossings that never took the pose; it no longer poses).
pub fn on_step_start(ctx: &mut Context<'_>) -> Flow<ObserverTurnOnStepStartExit> {
    crate::vostok::ray_test::reset_pose_cache(ctx);
    Flow::Continue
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

    fn save<'a>(&self, now: GameTime, bytes: &'a mut [u8; TurnRecord::MAX_BYTES]) -> &'a [u8] {
        TurnRecord::encode(now.0, self.iter().filter(|s| s.time.not_after(now)).map(|s| (s.time.0, s.radians)), bytes)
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
    for slot in &LIVES {
        slot.with(ctx.thread(), |life| {
            if life.as_ref().is_some_and(|l| l.key.object == object) { *life = None; }
        });
    }
    Flow::Continue
}

/// Drops any pending visual turn residual for `player` (called after a mission teleport/ease).
pub fn clear_for(player: &Player<'_>) {
    if let Some(key) = player.carry_key() {
        LIVES[key.index].with(player.thread(), |slot| {
            if slot.as_ref().is_some_and(|life| life.key == key) {
                *slot = None;
            }
        });
    }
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

/// The stock rig stands behind the player's axis: standing, running and
/// sprinting the pelvis and the chest are 18 to 24 cm behind the middle of
/// the capsule (22.2 over the stances; docs/notes/standing-turn.md), so a
/// turn swings the whole body around a point in front of it. Drawn and hit,
/// the body stands this far forward: on the axis.
const ON_AXIS: Vec3 = Vec3::new(0.0, 0.0, 0.22);

/// What a draw or a hit test adds to the authored pose: the body on the
/// player's axis, turned back by the part of a turn still to come.
fn correction(bones: &DrawnBones<'_>) -> Pose {
    let player = bones.player();
    let time = GameTime(player.carry_time().0);
    let pending = player.carry_key().filter(|_| player.alive()).map_or(0.0, |key| {
        LIVES[key.index].with(player.thread(), |slot| {
            slot.as_ref().filter(|life| life.key == key).map_or(0.0, |life| life.history.residual(time, 0.0))
        })
    });
    let turn = Quat::from_axis_angle(Vec3::Y, phase(pending)).normalized();
    Pose::new(turn, turn.rotate(ON_AXIS))
}

/// Render attachments are submitted before the skeleton. Take the identical
/// correction from the authored matrices before either is transformed. What
/// is put there after [`draw`] reads a [`Posed`] man's bones instead: they
/// have the correction already.
pub fn attached_hand(bones: &DrawnBones<'_>, hand: Pose) -> Pose {
    if !bones.renders_world_clips() { return hand }
    correction(bones).then(hand)
}

fn pose(bones: &DrawnBones<'_>) {
    let pose = correction(bones);
    for index in 0..bones.count() {
        if !bones.computed(index) { continue }
        let Some(mut m) = bones.get(index) else { continue };
        for (i, row) in m.chunks_exact_mut(4).enumerate() {
            let mut v = pose.rotation.rotate(Vec3::new(row[0], row[1], row[2]));
            if i == 3 { v += pose.position; }
            row[..3].copy_from_slice(&[v.x, v.y, v.z]);
        }
        bones.set(index, m);
    }
}

/// A man's bones as this frame draws them, the correction in them. It gives no
/// way to [`attached_hand`], which would put the correction in a second time.
pub struct Posed<'a, 't>(&'a DrawnBones<'t>);

impl<'t> Posed<'_, 't> {
    pub fn player(&self) -> Player<'t> {
        self.0.player()
    }

    /// Where the bone of this name is drawn, in the player's model space.
    pub fn bone(&self, name: &str) -> Option<Pose> {
        let at = self.0.skeleton().bone_index(name)?.checked_sub(1)?;
        pose_of(&self.0.get(at)?)
    }
}

/// mt_draw's bones, after the held artefact took its hand from the authored
/// pose and before a corpse's ragdoll reads the pose that is drawn.
pub fn draw<'a, 't>(bones: &'a DrawnBones<'t>) -> Posed<'a, 't> {
    if bones.renders_world_clips() { pose(bones); }
    Posed(bones)
}

pub fn on_damage(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(bones) = DrawnBones::at_damage(ctx) { pose(&bones); }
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
    fn dense_input_and_long_idle() {
        let mut h = History::EMPTY;
        for t in 0..300 { h.record(GameTime(t), 1.0); }
        assert_eq!(h.len, HISTORY_MS as usize);
        assert!((h.residual(GameTime(299), 0.0) - (88.0 - 6.0_f32.to_radians())).abs() < 1e-4);
        h.record(GameTime(800), -1.0);
        assert_eq!(h.len, 1);
    }
}
