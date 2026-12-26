//! What a shot's lens and light make of the picture beside the camera's place: what is in focus and how soft the
//! rest is, the shot's own lamp, and the breath of a camera that a man holds.

use mission_rule::tables::Tables;
use mission_rule::{Breath, Focus, LampAt, Shot, Soft};
use ragdoll::math::{PI, Vec3, sin_cos};

use crate::path::soft;
use crate::pose::{Man, Moment, Pose, point};

/// The height of the film that the lens is thought to stand before, in metres (a cinema camera's).
const FILM_HIGH_M: f32 = 0.0187;
/// Nothing is focused on nearer than this.
const NEAREST_M: f32 = 0.35;
/// How long a focus takes to pass where the shot does not say.
const PASS_MS: u32 = 600;
/// So near to a man the camera breathes.
const BREATHES_WITHIN_M: f32 = 4.0;

/// How sharp the picture is. What stands `focus` metres along the camera's way is sharp; a thing `d` metres away
/// is blurred over a circle whose radius is `aperture * |1/focus - 1/d|` of the picture's height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Optics {
    pub focus: f32,
    pub aperture: f32,
}

/// The lamp of the shot, where it is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub position: Vec3,
    /// Linear red, green and blue, with its strength.
    pub colour: [f32; 3],
    pub radius: f32,
}

/// The lens's opening as the number that a camera's lens has; none for one that keeps all sharp.
fn number(soft: Soft) -> Option<f32> {
    match soft {
        Soft::Sharp => None,
        Soft::Less => Some(4.0),
        Soft::Usual => Some(2.0),
        Soft::More => Some(1.3),
    }
}

/// The circle's radius for each diopter off the focus, at a lens of `fov` degrees.
fn aperture(soft: Soft, fov: f32) -> f32 {
    let (sin, cos) = sin_cos(fov * (PI / 360.0));
    let tan = sin / cos;
    number(soft).map_or(0.0, |number| FILM_HIGH_M / (8.0 * number * tan * tan))
}

/// How sharp the picture of `shot` is at the moment `when`, from `pose`: none where all of it is.
pub fn optics(
    shot: &Shot,
    tables: &Tables,
    when: Moment,
    pose: &Pose,
    followed: Option<Man>,
    looked_at: Option<Man>,
) -> Option<Optics> {
    let target = |focus: Focus| -> Option<Vec3> {
        match focus {
            Focus::Look => match shot.look {
                mission_rule::Look::AtMan(_) => looked_at.map(Man::eyes_at),
                mission_rule::Look::At(row) => point(tables, row),
            },
            Focus::Followed => followed.map(Man::eyes_at),
            Focus::LookedAt => looked_at.map(Man::eyes_at),
            Focus::Point(row) => point(tables, row),
        }
    };
    // the plane that is sharp stands square to the camera's way
    let far = |focus: Focus| target(focus).map(|at| (at - pose.eye).dot(pose.forward).max(NEAREST_M));
    let film = &shot.film;
    let mut focus = far(film.focus)?;
    if let Some(then) = film.then.and_then(far) {
        let over = match film.then_over.ms() {
            0 => PASS_MS,
            over => over,
        };
        let passed = soft(when.gone_ms.saturating_sub(film.then_at.ms()) as f32 / over as f32);
        // by diopters, as a focus puller's ring turns: it does not race through the far places
        focus = 1.0 / (1.0 / focus + (1.0 / then - 1.0 / focus) * passed);
    }
    let aperture = aperture(film.soft, pose.fov);
    (aperture > 0.0).then_some(Optics { focus, aperture })
}

/// The lamp of `shot` at the moment `when`, where the men have it: it comes on, goes out and moves as the shot
/// says. None while it is out.
pub fn light(
    shot: &Shot,
    tables: &Tables,
    when: Moment,
    followed: Option<Man>,
    looked_at: Option<Man>,
) -> Option<Light> {
    let lamp = shot.film.lamp?;
    let mut position = match lamp.at {
        LampAt::Point(row) => point(tables, row)?,
        LampAt::Followed(beside) => followed?.at(beside),
        LampAt::LookedAt(beside) => looked_at?.at(beside),
    };
    if let Some(to) = lamp.to {
        let way = soft(when.gone_ms as f32 / when.lasts_ms.max(1) as f32);
        position = position.lerp(point(tables, to)?, way);
    }
    let fade = lamp.fade.ms().max(1) as f32;
    let since = |from: u32| (when.gone_ms.saturating_sub(from) as f32 / fade).min(1.0);
    let risen = match lamp.on.ms() {
        0 => 1.0,
        on => since(on),
    };
    let fallen = match lamp.off.ms() {
        0 => 0.0,
        off => since(off),
    };
    let lit = soft(risen) * (1.0 - soft(fallen));
    // a screen's colour is about the square of the light's
    let colour = lamp.colour.map(|part| {
        let part = f32::from(part) / 255.0;
        part * part * lamp.strength() * lit
    });
    (lit > 0.0).then_some(Light { position, colour, radius: lamp.radius_m() })
}

/// One slow wave of a period that goes into a minute a whole number of times, so it has no step where the minutes
/// meet.
fn wave(now: u32, period_ms: u32) -> f32 {
    sin_cos((now % period_ms) as f32 / period_ms as f32 * (2.0 * PI)).0
}

/// The pose as a camera holds it that a man has in his hands: a slow, small sway of its place and of its way. The
/// horizon stays level.
pub(crate) fn breathe(shot: &Shot, pose: Pose, now: u32, followed: Option<Man>, looked_at: Option<Man>) -> Pose {
    let near = |man: Option<Man>| man.is_some_and(|man| (man.eyes_at() - pose.eye).length() <= BREATHES_WITHIN_M);
    let breathes = match shot.film.breath {
        Breath::Still => false,
        Breath::Held => true,
        Breath::Near => near(followed) || near(looked_at),
    };
    if !breathes {
        return pose;
    }
    // about a sixth of a degree at the most, less through a long lens
    let turn = 0.0022 * (pose.fov / 45.0);
    let yaw = turn * (wave(now, 7_500) + 0.45 * wave(now, 2_400));
    let pitch = turn * (0.8 * wave(now, 4_000) + 0.3 * wave(now, 1_500));
    let right = Vec3::new(pose.forward.z, 0.0, -pose.forward.x).direction_or(Vec3::X);
    let forward = (pose.forward + right * yaw + Vec3::Y * pitch).direction_or(pose.forward);
    let eye = pose.eye + Vec3::Y * (0.006 * wave(now, 4_000)) + right * (0.004 * wave(now, 6_000));
    Pose { eye, forward, ..pose }
}

#[cfg(test)]
mod tests;
