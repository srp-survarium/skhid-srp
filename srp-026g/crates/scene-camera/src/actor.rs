//! An actor's own body in a scene: what his game presses and turns in each frame so that he walks to where the
//! rule has him and looks where it has him look ([`mission_rule::Direction`]). His body is then moved by the
//! game's own simulation, and every other game sees him walk as they see any player.

use mission_rule::{Aim, Gaze};
use ragdoll::math::{PI, Vec3, atan2, sin_cos};

/// He is at a point once he is this near to it on the ground, metres: his game's press is some hundred
/// milliseconds on its way, and he walks on by as much before he stands.
const THERE_M: f32 = 0.35;
/// One who has been this near and goes away again has passed it, and is there: he does not walk round it.
const PASSED_M: f32 = 0.8;
const PASSING_BY_M: f32 = 0.05;
/// One who is there and then this far off has been set elsewhere, and walks again.
const AWAY_M: f32 = 1.0;
/// He goes only while the point lies this near to straight ahead, radians: nearer to it the nearer he is, this
/// much for each metre, so that he never has a point beside him that his turn cannot reach.
const AHEAD_RAD: f32 = 0.4;
const AHEAD_PER_M: f32 = 0.35;
/// A turn's speed for each radian that is left of it, and at most, radians a second.
const TURN_BY: f32 = 5.0;
const TURN_MOST: f32 = 2.5;
/// Radians in one unit of the input's pitch (docs/notes/mouse-pitch.md).
const PITCH_UNIT: f32 = 1.05;

/// A man as he steers himself: where his feet are, and the way his eyes look (a unit vector).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub feet: Vec3,
    pub ahead: Vec3,
}

/// The point that a walk goes to: its ground and the heading it looks along, radians as the game turns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub position: Vec3,
    pub yaw: f32,
}

/// What one frame's input is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Steer {
    pub forward: bool,
    /// The turn of this frame, as the input takes it: left and down are positive (in the game a positive pitch
    /// tips the look down: an actor who was turned the other way ran his look into its limits, 2026-12-26).
    pub yaw: f32,
    pub pitch: f32,
}

/// Whether a walk has come to its point. One for each game, kept from frame to frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Walker {
    walk: Option<Progress>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Progress {
    of: Aim,
    nearest: f32,
    there: bool,
}

impl Walker {
    /// The input of a frame of `ms` milliseconds for `body`, who is told `aim`. `mark`: the point of a walk; none
    /// if the match has it not.
    pub fn steer(&mut self, aim: Aim, mark: Option<Mark>, body: Body, ms: u32) -> Steer {
        match aim {
            Aim::Stay => {
                self.walk = None;
                Steer::default()
            }
            Aim::Look(gaze) => {
                self.walk = None;
                turn(body.ahead, direction_of(gaze), ms)
            }
            Aim::Walk(_) => {
                let Some(mark) = mark else { return Steer::default() };
                let way = Vec3::new(mark.position.x - body.feet.x, 0.0, mark.position.z - body.feet.z);
                let left = way.length();
                let before = self.walk.filter(|walk| walk.of == aim);
                let nearest = before.map_or(left, |walk| walk.nearest.min(left));
                let there = match before {
                    Some(walk) if walk.there => left <= AWAY_M,
                    _ => left <= THERE_M || (nearest <= PASSED_M && left > nearest + PASSING_BY_M),
                };
                // one who is set far off walks again, and what he had come to is forgotten
                let nearest = if before.is_some_and(|walk| walk.there) && !there { left } else { nearest };
                self.walk = Some(Progress { of: aim, nearest, there });
                if there {
                    return turn(body.ahead, level(mark.yaw), ms);
                }
                let way = way.direction_or(body.ahead);
                let ahead = heading_left(body.ahead, way).abs() < AHEAD_RAD.min(left * AHEAD_PER_M);
                Steer { forward: ahead, ..turn(body.ahead, way, ms) }
            }
        }
    }
}

fn level(yaw: f32) -> Vec3 {
    let (sin, cos) = sin_cos(yaw);
    Vec3::new(-sin, 0.0, cos)
}

fn direction_of(gaze: Gaze) -> Vec3 {
    let (sin, cos) = sin_cos(gaze.pitch_deg() * PI / 180.0);
    level(gaze.yaw_turns() * 2.0 * PI) * cos + Vec3::Y * sin
}

/// How far he has to turn on the level, radians, to the left positive.
fn heading_left(ahead: Vec3, to: Vec3) -> f32 {
    let across = ahead.x * to.z - ahead.z * to.x;
    let along = ahead.x * to.x + ahead.z * to.z;
    let angle = atan2(across.abs(), along);
    if across < 0.0 { -angle } else { angle }
}

/// The turn of a frame of `ms` from looking along `ahead` toward looking along `to`, both unit vectors. Never past it.
fn turn(ahead: Vec3, to: Vec3, ms: u32) -> Steer {
    let seconds = ms as f32 / 1000.0;
    let part = |left: f32| {
        let speed = (left * TURN_BY).clamp(-TURN_MOST, TURN_MOST) * seconds;
        if speed.abs() > left.abs() { left } else { speed }
    };
    Steer {
        forward: false,
        yaw: part(heading_left(ahead, to)),
        pitch: -part(to.y - ahead.y) / PITCH_UNIT,
    }
}

#[cfg(test)]
mod tests;
