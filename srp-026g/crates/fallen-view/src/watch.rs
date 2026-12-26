//! The view from the fall to the standing: from the game's own view out to the orbit and back, with no cut.

use ragdoll::math::{Vec3, clamp};

use crate::orbit::{Body, Mouse, Orbit, cleared};
use crate::{Level, View};

/// How long the camera takes from the eyes out, ms.
const OUT_MS: u32 = 900;
/// And back into them.
const BACK_MS: u32 = 700;
/// The way out goes over: this far above its start, so that it leaves the body upward.
const OVER_M: f32 = 0.9;
/// A game's view farther than this from ours is another place (a new life): it is cut to.
const ELSEWHERE_M: f32 = 8.0;
/// The head is drawn once the camera is this far from it: nearer, the camera would see the inside of it.
const HEAD_DRAWN_M: f32 = 0.45;
/// A frame later than this after the last one counts as this long.
const LONGEST_FRAME_MS: u32 = 100;

/// One who lies or gets up, as this frame has him.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fallen {
    pub body: Body,
    /// Where the nearest mate who stands is.
    pub mate: Option<Vec3>,
    /// The mouse's turn since the last frame.
    pub mouse: Mouse,
}

/// The picture of a frame that is not the game's own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub view: View,
    /// Whether the player's own head is to be drawn.
    pub head: bool,
}

/// The camera on its way out, and about the body.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Away {
    /// When the way out began, and the view it began at.
    since_ms: u32,
    from: View,
    orbit: Orbit,
    /// The last frame's time and view.
    at_ms: u32,
    last: View,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    /// The game's own view; the last one, from which a fall starts.
    Game { last: Option<View> },
    Out(Away),
    /// On the way back into the game's own view: since when, from which view, and the last one shown.
    Back { since_ms: u32, from: View, last: View },
}

/// The view's way from a fall to the standing again, frame by frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Watch(State);

impl Default for Watch {
    fn default() -> Watch {
        Watch::NEW
    }
}

fn soft(share: f32) -> f32 {
    let s = clamp(share, 0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

/// A point `share` of the way from `from` to `to`, by way of `over`.
fn arc(from: Vec3, to: Vec3, over: Vec3, share: f32) -> Vec3 {
    from.lerp(over, share).lerp(over.lerp(to, share), share)
}

impl Watch {
    pub const NEW: Watch = Watch(State::Game { last: None });

    /// One frame. `game`: the view the game would draw now. `fallen`: the player, while he lies or gets up. None: the
    /// game's own view is to be drawn.
    pub fn step(&mut self, now_ms: u32, game: View, fallen: Option<Fallen>, level: &mut impl Level) -> Option<Shown> {
        let (next, shown) = match (self.0, fallen) {
            (State::Game { .. }, None) => (State::Game { last: Some(game) }, None),
            (State::Game { last }, Some(fallen)) => set_out(level, now_ms, last.unwrap_or(game), fallen),
            (State::Out(away), Some(fallen)) => out(level, now_ms, away, fallen),
            // down again while the view was on its way back: out from where it is
            (State::Back { last, .. }, Some(fallen)) => set_out(level, now_ms, last, fallen),
            (State::Out(away), None) => back(level, now_ms, now_ms, away.last, game),
            (State::Back { since_ms, from, .. }, None) => back(level, now_ms, since_ms, from, game),
        };
        self.0 = next;
        shown
    }

    /// The game's camera is somebody else's now (a scene, another match): nothing of ours goes on.
    pub fn reset(&mut self) {
        *self = Watch::NEW;
    }
}

/// The first frame of the way out, which begins at the view `from`.
fn set_out(level: &mut impl Level, now_ms: u32, from: View, fallen: Fallen) -> (State, Option<Shown>) {
    let orbit = Orbit::new(level, fallen.body, fallen.mate, now_ms);
    // what the mouse turned before the fall is not the camera's
    let fallen = Fallen { mouse: Mouse::default(), ..fallen };
    out(level, now_ms, Away { since_ms: now_ms, from, orbit, at_ms: now_ms, last: from }, fallen)
}

fn out(level: &mut impl Level, now_ms: u32, mut away: Away, fallen: Fallen) -> (State, Option<Shown>) {
    let dt_ms = now_ms.wrapping_sub(away.at_ms).min(LONGEST_FRAME_MS);
    let target = away.orbit.step(level, fallen.body, fallen.mate, fallen.mouse, now_ms, dt_ms);
    let share = soft(now_ms.wrapping_sub(away.since_ms) as f32 / OUT_MS as f32);
    let head = fallen.body.head;
    let view = if share < 1.0 {
        let over = cleared(level, head, away.from.eye + Vec3::Y * OVER_M);
        let eye = arc(away.from.eye, target.eye, over, share);
        away.from.turned(&target, share, cleared(level, head, eye))
    } else {
        target
    };
    if !view.is_finite() {
        return (State::Game { last: None }, None);
    }
    (away.at_ms, away.last) = (now_ms, view);
    (State::Out(away), Some(shown(view, head)))
}

fn shown(view: View, head: Vec3) -> Shown {
    Shown { view, head: (view.eye - head).length() > HEAD_DRAWN_M }
}

/// On the way back into the game's own view, which moves as it likes meanwhile.
fn back(level: &mut impl Level, now_ms: u32, since_ms: u32, from: View, game: View) -> (State, Option<Shown>) {
    let share = soft(now_ms.wrapping_sub(since_ms) as f32 / BACK_MS as f32);
    if share >= 1.0 || (game.eye - from.eye).length() > ELSEWHERE_M {
        return (State::Game { last: Some(game) }, None);
    }
    let over = cleared(level, game.eye, game.eye + Vec3::Y * OVER_M);
    let eye = arc(from.eye, game.eye, over, share);
    let view = from.turned(&game, share, cleared(level, game.eye, eye));
    // the game's own view here is his eyes: the head is where it looks from
    (State::Back { since_ms, from, last: view }, Some(shown(view, game.eye)))
}

#[cfg(test)]
mod tests;
