//! Both barrels fire on the same animation event. The simulation owns the
//! shot queue. Presentation only needs to know which shot spent a pair.
//! A one-shell fallback in the same selector position looks and sounds
//! exactly like a single.

#![forbid(unsafe_code)]

use crate::vostok::duplet as game;
use crate::vostok::inventory::DictId;
use crate::vostok::second_sight::{self, WeaponId};
use crate::vostok::types::{GameTime, Place};
use crate::vostok::{Context, DupletOnFlashExit, DupletOnFollowExit, DupletOnPoseExit,
    DupletOnShotExit, Flow, Lock, NoExit, Thread, trig};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gun {
    Toz34,
    Toz66,
    Lancaster,
    Ashot,
}

impl Gun {
    pub(crate) fn from_item(id: DictId) -> Option<Self> {
        match id {
            DictId(16) => Some(Self::Toz34),
            DictId(17) => Some(Self::Toz66),
            DictId(108) => Some(Self::Lancaster), // MP-27M, izh_27_lancaster in items_dict
            DictId(4509) => Some(Self::Ashot),
            _ => None,
        }
    }

    /// The two bore centres relative to the single barrel_point locator.
    /// The 0.69 models have different centres even on the two over-unders.
    pub(crate) fn muzzles(self, base: Matrix) -> [Matrix; 2] {
        let offsets = match self {
            Self::Toz66 => [(-0.0118, -0.0012), (0.0118, -0.0012)],
            Self::Toz34 => [(0.0, -0.0201), (0.0, 0.0036)],
            Self::Lancaster => [(0.001, -0.0009), (0.001, 0.0309)],
            Self::Ashot => [(0.0, -0.0208), (0.0, 0.0209)],
        };
        offsets.map(|(x, y)| {
            let mut muzzle = base;
            for i in 0..3 {
                muzzle[12 + i] += x * base[i] + y * base[4 + i];
            }
            muzzle
        })
    }
}

/// A trigger pull, identified across the simulation and draw callbacks.
/// A reload resets the gun's last-shot time. A new shot replaces it.
/// This cache never decides whether a shell fires.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Shot {
    pub owner: Place,
    pub weapon: WeaponId,
    pub at: GameTime,
}

static PAIRS: Lock<[Option<Shot>; Place::COUNT]> = Lock::new([None; Place::COUNT]);

pub(crate) fn was_pair(thread: &Thread, shot: Shot) -> bool {
    PAIRS.with(thread, |pairs| pairs[shot.owner.index()] == Some(shot))
}

pub fn on_shot(ctx: &mut Context<'_>) -> Flow<DupletOnShotExit> {
    let Some(shell) = game::SecondShell::after_first(ctx) else { return Flow::Continue };
    if let Some(shot) = shell.shot() {
        PAIRS.with(ctx.thread(), |pairs| pairs[shot.owner.index()] = Some(shot));
    }
    shell.fire_now()
}

pub fn on_destroyed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(weapon) = second_sight::destroyed(ctx) {
        PAIRS.with(ctx.thread(), |pairs| {
            for pair in pairs {
                if pair.is_some_and(|shot| shot.weapon == weapon) {
                    *pair = None;
                }
            }
        });
    }
    Flow::Continue
}

pub fn on_sound(ctx: &mut Context<'_>) -> Flow<NoExit> {
    game::select_report(ctx);
    Flow::Continue
}

pub fn on_flash(ctx: &mut Context<'_>) -> Flow<DupletOnFlashExit> {
    match game::play_flashes(ctx) {
        Some(()) => Flow::Exit(DupletOnFlashExit::Played),
        None => Flow::Continue,
    }
}

pub fn on_follow(ctx: &mut Context<'_>) -> Flow<DupletOnFollowExit> {
    match game::follow_flash(ctx) {
        Some(()) => Flow::Exit(DupletOnFollowExit::Moved),
        None => Flow::Continue,
    }
}

pub fn on_pose(ctx: &mut Context<'_>) -> Flow<DupletOnPoseExit> {
    match game::submit_hammers(ctx) {
        Some(()) => Flow::Exit(DupletOnPoseExit::Submitted),
        None => Flow::Continue,
    }
}

type Matrix = [f32; 16];

/// The TOZ-66 first and second barrel clips both rotate the striking
/// parts about their own X axes, over the same first frame. Read the
/// animated trigger's angle relative to the offset bone. This includes
/// the game's blend into the shot and follows even a slowed replay.
pub(crate) fn drop_hammers(bones: &mut [Matrix; 12]) -> Option<()> {
    let [_, body, right, first, _, _, _, _, _, second, _, _] = bones;
    let dot = |k: usize| (0..3).map(|i| first[4 + i] * body[k + i]).sum::<f32>();
    let (sin, cos) = (dot(8), dot(4));
    let travel = (trig::atan2(sin.abs(), cos)? / 0.819_414).min(1.0).copysign(sin);
    // shot_second_barrel takes peen_r from -0.543357 to 0.137249,
    // advances nab_1 from 0.819414 to 1.144885 and pulls nab_2 too.
    // The first clip already moves peen_l and the first trigger.
    for (bone, delta) in [(right, 0.680_606), (first, 0.325_471), (second, 0.325_470)] {
        let angle = travel * delta;
        let (s, c) = (trig::sin(angle)?, trig::cos(angle)?);
        for i in 0..3 {
            let (y, z) = (bone[4 + i], bone[8 + i]);
            bone[4 + i] = c * y + s * z;
            bone[8 + i] = c * z - s * y;
        }
    }
    Some(())
}
