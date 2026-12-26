//! The camera of one game from frame to frame: the black's ease, the man it follows, and when it cuts.
//!
//! The rule says what the players see; a game gets there by its own frames. A black comes over the picture that
//! was, and the camera changes its place for the next shot only once that black is whole. A game that comes in
//! while a scene runs is at once where the others are.

use mission_rule::tables::Tables;
use mission_rule::{FADE_MS, Place, ShotRow, View};
use ragdoll::math::{Vec3, exp_neg};

use crate::pose::{Man, Pose, at};

/// How long the camera takes to come two thirds of the way after a man: a body that late inputs set elsewhere does
/// not shake the picture.
const FOLLOW_MS: f32 = 300.0;

/// What this game's picture is while a scene runs, or fades out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    at_ms: u32,
    black: f32,
    shown: Option<Shown>,
    cut: bool,
    eyes: bool,
}

/// A shot's picture, and the men it is taken by as the camera follows them.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    shot: ShotRow,
    followed: Option<Man>,
    looked_at: Option<Man>,
    pose: Pose,
}

impl Camera {
    /// The camera at the world's time `now`, after `before` at the last frame. `held`: what the rule has the players
    /// see and since when. `man`: who is at a place. None once there is nothing of a scene to draw.
    pub fn step(
        before: Option<Camera>,
        held: Option<(View, u32)>,
        tables: &Tables,
        now: u32,
        man: impl Fn(Place) -> Option<Man>,
    ) -> Option<Camera> {
        let (view, since) = held.unwrap_or((View::OWN, now));
        let gone = now.saturating_sub(since);
        let passed = before.map_or(0, |camera| now.saturating_sub(camera.at_ms));
        let fade = |ms: u32| ms as f32 / FADE_MS as f32;
        // a black runs from when it was ordered, however long the last frame took; once they are free again nothing
        // says since when
        let fading = fade(if held.is_some() { passed.min(gone) } else { passed });
        let black = match before {
            Some(camera) if view.black => camera.black + fading,
            Some(camera) => camera.black - fading,
            // a game that comes in is as far as the others
            None if view.black => fade(gone),
            None => 0.0,
        };
        let black = black.clamp(0.0, 1.0);
        let last = before.and_then(|camera| camera.shown);
        let showing = view.shot.filter(|_| !view.black || black >= 1.0);
        let shown = match showing {
            Some(showing) => {
                // a shot that waits behind the black is at its beginning
                let share = if view.black { 0.0 } else { gone as f32 / showing.lasts.ms() as f32 };
                let same = last.filter(|last| last.shot == showing.shot);
                let follow = |place: Option<Place>, old: Option<Man>| follow(old, place.and_then(&man), passed);
                let followed = follow(showing.men.followed, same.and_then(|last| last.followed));
                let looked_at = follow(showing.men.looked_at, same.and_then(|last| last.looked_at));
                let pose = tables.shot(showing.shot).and_then(|shot| at(&shot, tables, share, followed, looked_at));
                pose.map(|pose| Shown { shot: showing.shot, followed, looked_at, pose })
            }
            // the black comes over what was, and hides the camera once it is whole
            // and before a shot through the eyes the camera goes home behind it
            None if view.black && !(view.eyes && black >= 1.0) => last,
            None => None,
        };
        let cut = shown.is_some_and(|shown| last.is_none_or(|last| last.shot != shown.shot));
        (held.is_some() || black > 0.0).then_some(Camera { at_ms: now, black, shown, cut, eyes: view.eyes })
    }

    /// How black the picture is, 0 to 1.
    pub fn black(&self) -> f32 {
        self.black
    }

    /// Where the camera is; none while each player has his own picture.
    pub fn pose(&self) -> Option<Pose> {
        self.shown.map(|shown| shown.pose)
    }

    /// Whether the scene is seen through each player's own eyes now: no camera, and the scene's picture still.
    pub fn through_eyes(&self) -> bool {
        self.eyes
    }

    /// Whether the camera has gone to another shot at this frame: what carries over from the picture before is to
    /// be forgotten.
    pub fn cut(&self) -> bool {
        self.cut
    }
}

/// A man as the camera takes him, `ms` after it took him so: on the way to where he `is`. One who is not there stays
/// where he was seen last.
fn follow(before: Option<Man>, is: Option<Man>, ms: u32) -> Option<Man> {
    let (Some(before), Some(is)) = (before, is) else {
        return is.or(before);
    };
    let near = 1.0 - exp_neg(ms as f32 / FOLLOW_MS);
    let ahead = before.ahead.lerp(is.ahead, near).direction_or(is.ahead);
    let feet: Vec3 = before.feet.lerp(is.feet, near);
    Some(Man { feet, ahead })
}

#[cfg(test)]
mod tests;
