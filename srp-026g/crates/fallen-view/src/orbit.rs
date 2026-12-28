//! Where the camera stands about a body that lies: a direction from a point over the body and a distance along it,
//! moved slowly, never through a surface and never into the body.

use ragdoll::math::{PI, Vec3, abs, atan2, clamp, exp_neg, max, min, sin_cos};

use crate::{Level, View};

/// The point the camera turns about is this far over the body's middle, m.
const LIFT_M: f32 = 0.35;
/// The camera's usual distance from it.
pub(crate) const FULL_M: f32 = 3.2;
/// A direction with so much room is taken at once, without looking further.
const GOOD_M: f32 = 2.4;
/// A direction with less room than this is left for a better one.
const ENOUGH_M: f32 = 1.9;
/// The camera's room to every surface about it.
pub(crate) const CLEAR_M: f32 = 0.25;
/// And to the body's middle line: further than any gear sticks out.
pub(crate) const OFF_BODY_M: f32 = 0.55;
/// A body is not longer than this from head to feet.
const LONGEST_M: f32 = 1.7;
/// The elevations tried, in order, rad.
const RISES: [f32; 6] = [0.61, 0.87, 0.38, 1.13, 0.17, 1.40];
/// And the turns off the wanted direction, in order, rad.
const TURNS: [f32; 8] = [0.0, 0.61, -0.61, 1.22, -1.22, 2.09, -2.09, PI];
const TURN_PER_S: f32 = 1.0;
const RISE_PER_S: f32 = 0.7;
const AWAY_M_PER_S: f32 = 1.0;
/// The elevations the mouse may set, rad: -10 and 60 degrees.
pub(crate) const LOWEST: f32 = -PI / 18.0;
pub(crate) const HIGHEST: f32 = PI / 3.0;
/// Where the mouse points with less room than this, the camera goes higher.
const SQUEEZED_M: f32 = 1.0;
/// By steps of so much, rad, as far as almost straight over.
const HIGHER: f32 = 0.3;
const STEEPEST: f32 = 1.4;
/// And it gets there, and back to the mouse's elevation, this fast.
const YIELD_PER_S: f32 = 3.0;
/// The body's own motion is followed within about this long.
const FOLLOW_MS: f32 = 150.0;
/// A search for a better direction waits so long after the last one.
const SEARCH_EVERY_MS: u32 = 300;
/// A direction that is far from the wanted one is looked at anew so often.
const BACK_EVERY_MS: u32 = 1500;

/// How far the mouse turned the look since the last frame, rad: the player's sensitivity and inverted axis are in it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mouse {
    pub right: f32,
    pub up: f32,
}

impl Mouse {
    fn moved(self) -> bool {
        self.right != 0.0 || self.up != 0.0
    }
}

/// A body that lies or gets up, as far as the camera cares: its head and its feet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub head: Vec3,
    pub feet: Vec3,
}

impl Body {
    /// Feet that are told farther from the head than a man is long (a body thrown from where it died) are pulled in.
    fn bounded(self) -> Body {
        let along = self.feet - self.head;
        let length = along.length();
        if length > LONGEST_M { Body { head: self.head, feet: self.head + along * (LONGEST_M / length) } } else { self }
    }

    fn middle(self) -> Vec3 {
        self.head.lerp(self.feet, 0.45)
    }

    /// The nearest point of the line from head to feet to `point`.
    fn nearest(self, point: Vec3) -> Vec3 {
        let along = self.feet - self.head;
        let share = (point - self.head).dot(along) / max(along.length_squared(), 1e-6);
        self.head + along * clamp(share, 0.0, 1.0)
    }
}

/// A direction from the point over the body: `turn` about the level's up (0 along +Z), `rise` above the level.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Aim {
    turn: f32,
    rise: f32,
}

impl Aim {
    fn direction(self) -> Vec3 {
        let (ts, tc) = sin_cos(self.turn);
        let (rs, rc) = sin_cos(self.rise);
        Vec3::new(rc * ts, rs, rc * tc)
    }
}

/// The angle within -PI..PI.
fn wrapped(angle: f32) -> f32 {
    if angle > PI {
        angle - 2.0 * PI
    } else if angle < -PI {
        angle + 2.0 * PI
    } else {
        angle
    }
}

fn turn_of(v: Vec3) -> Option<f32> {
    let level = v.reject(Vec3::Y);
    (level.length_squared() > 0.01).then(|| atan2(level.x, level.z))
}

fn toward(from: f32, to: f32, most: f32) -> f32 {
    from + clamp(wrapped(to - from), -most, most)
}

/// How far the camera can be along `aim` from `anchor`.
fn room(level: &mut impl Level, anchor: Vec3, aim: Aim, body: Body) -> f32 {
    let direction = aim.direction();
    let reach = FULL_M + CLEAR_M;
    let mut free = match level.first_hit(anchor, anchor + direction * reach) {
        Some(share) => clamp(share * reach - CLEAR_M, 0.0, FULL_M),
        None => FULL_M,
    };
    // the camera would stand in the body: no room this way
    let at = anchor + direction * free;
    if (at - body.nearest(at)).length() < OFF_BODY_M {
        free = min(free, 0.3);
    }
    free
}

/// The camera's state about the body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Orbit {
    body: Body,
    aim: Aim,
    wanted: Aim,
    /// The mouse has moved: `wanted` is the player's own, and nothing turns it but the mouse.
    own: bool,
    distance: f32,
    searched_ms: u32,
}

impl Orbit {
    /// The orbit of a body first seen at `now_ms`, wanted on the side away from `mate`, so that whoever comes is seen
    /// beyond the body; with no mate, behind the head.
    pub(crate) fn new(level: &mut impl Level, body: Body, mate: Option<Vec3>, now_ms: u32) -> Orbit {
        let body = body.bounded();
        let turn = preferred(body, mate).unwrap_or(0.0);
        let over = anchor(level, body);
        let aim = search(level, over, body, turn);
        let distance = room(level, over, aim, body);
        Orbit { body, aim, wanted: aim, own: false, distance, searched_ms: now_ms }
    }

    /// The camera `dt_ms` after the last frame.
    pub(crate) fn step(
        &mut self,
        level: &mut impl Level,
        body: Body,
        mate: Option<Vec3>,
        mouse: Mouse,
        now_ms: u32,
        dt_ms: u32,
    ) -> View {
        let body = body.bounded();
        let near = 1.0 - exp_neg(dt_ms as f32 / FOLLOW_MS);
        self.body = Body { head: self.body.head.lerp(body.head, near), feet: self.body.feet.lerp(body.feet, near) };
        let anchor = anchor(level, self.body);
        let dt = dt_ms as f32 / 1000.0;
        if mouse.moved() {
            self.turn_by(mouse);
        }
        if self.own {
            self.aim.turn = self.wanted.turn;
            let rise = reachable(level, anchor, self.wanted, self.body);
            self.aim.rise = toward(self.aim.rise, rise, YIELD_PER_S * dt);
        } else {
            self.follow(level, anchor, mate, now_ms, dt);
        }
        let free = room(level, anchor, self.aim, self.body);
        // in at once, out slowly
        self.distance = min(free, self.distance + AWAY_M_PER_S * dt);
        let eye = cleared(level, anchor, anchor + self.aim.direction() * self.distance);
        look(eye, self.body, self.distance)
    }

    /// The mouse takes the camera where it stands, and turns it.
    fn turn_by(&mut self, mouse: Mouse) {
        if !self.own {
            self.own = true;
            self.wanted = self.aim;
        }
        let turn = wrapped(self.wanted.turn + mouse.right);
        // looking up is the camera going down
        let rise = clamp(self.wanted.rise - mouse.up, LOWEST, HIGHEST);
        self.aim.rise += rise - self.wanted.rise;
        self.wanted = Aim { turn, rise };
    }

    /// Without the mouse the camera keeps the wanted side and looks for room.
    fn follow(&mut self, level: &mut impl Level, anchor: Vec3, mate: Option<Vec3>, now_ms: u32, dt: f32) {
        let preferred = preferred(self.body, mate).unwrap_or(self.wanted.turn);
        let waited = now_ms.wrapping_sub(self.searched_ms);
        let cramped = room(level, anchor, self.wanted, self.body) < ENOUGH_M;
        let stale = abs(wrapped(self.wanted.turn - preferred)) > 1.05 && waited >= BACK_EVERY_MS;
        if (cramped && waited >= SEARCH_EVERY_MS) || stale {
            self.wanted = search(level, anchor, self.body, preferred);
            self.searched_ms = now_ms;
        } else if abs(wrapped(self.wanted.turn - preferred)) < 1.05 {
            // a mate who walks is followed, as long as the way stays open
            let turned = Aim { turn: preferred, ..self.wanted };
            if room(level, anchor, turned, self.body) >= ENOUGH_M {
                self.wanted = turned;
            }
        }
        self.aim.turn = wrapped(toward(self.aim.turn, self.wanted.turn, TURN_PER_S * dt));
        self.aim.rise = toward(self.aim.rise, self.wanted.rise, RISE_PER_S * dt);
        let free = room(level, anchor, self.aim, self.body);
        // the way round is shut (a post, a door frame): go over at once rather than sit against it
        if free < 1.0 && room(level, anchor, self.wanted, self.body) > free {
            self.aim = self.wanted;
        }
    }
}

/// The elevation for the mouse's direction: the mouse's own, or as little higher as has room.
fn reachable(level: &mut impl Level, anchor: Vec3, wanted: Aim, body: Body) -> f32 {
    let mut best = (wanted.rise, -1.0);
    let mut rise = wanted.rise;
    loop {
        let free = room(level, anchor, Aim { rise, ..wanted }, body);
        if free >= SQUEEZED_M {
            return rise;
        }
        if free > best.1 {
            best = (rise, free);
        }
        if rise >= STEEPEST {
            return best.0;
        }
        rise = min(rise + HIGHER, STEEPEST);
    }
}

/// The point over the body that the camera turns about, under whatever is over him.
fn anchor(level: &mut impl Level, body: Body) -> Vec3 {
    let middle = body.middle();
    let reach = LIFT_M + CLEAR_M;
    let lift = match level.first_hit(middle, middle + Vec3::Y * reach) {
        Some(share) => max(share * reach - CLEAR_M, 0.0),
        None => LIFT_M,
    };
    middle + Vec3::Y * lift
}

fn preferred(body: Body, mate: Option<Vec3>) -> Option<f32> {
    mate.and_then(|mate| turn_of(body.middle() - mate)).or_else(|| turn_of(body.head - body.feet))
}

/// The first direction with good room, in the order of liking; else the roomiest.
fn search(level: &mut impl Level, anchor: Vec3, body: Body, turn: f32) -> Aim {
    let mut best = (Aim { turn, rise: RISES[0] }, -1.0);
    for rise in RISES {
        for off in TURNS {
            let aim = Aim { turn: wrapped(turn + off), rise };
            let free = room(level, anchor, aim, body);
            if free >= GOOD_M {
                return aim;
            }
            if free > best.1 {
                best = (aim, free);
            }
        }
    }
    best.0
}

/// `eye` kept off the surfaces beside, under and over it, and on the body's side of every wall.
pub(crate) fn cleared(level: &mut impl Level, anchor: Vec3, eye: Vec3) -> Vec3 {
    let mut eye = pulled(level, anchor, eye);
    let ahead = (anchor - eye).direction_or(Vec3::Z);
    let right = Vec3::Y.cross(ahead).direction_or(Vec3::X);
    for side in [right, -right, -Vec3::Y, Vec3::Y] {
        if let Some(share) = level.first_hit(eye, eye + side * CLEAR_M) {
            eye -= side * ((1.0 - share) * CLEAR_M);
        }
    }
    pulled(level, anchor, eye)
}

/// `eye`, or the place short of the first surface on the way to it from `anchor`.
pub(crate) fn pulled(level: &mut impl Level, anchor: Vec3, eye: Vec3) -> Vec3 {
    let way = eye - anchor;
    let length = way.length();
    match level.first_hit(anchor, eye) {
        Some(share) if length > 0.0 => anchor + way * (max(share * length - CLEAR_M, 0.0) / length),
        _ => eye,
    }
}

/// From `eye` over the body to the ground a little past it: the body low in the picture, the way beyond it open.
fn look(eye: Vec3, body: Body, distance: f32) -> View {
    let middle = body.middle();
    let past = (middle - eye).reject(Vec3::Y).direction_or(Vec3::Z) * min(distance * 0.4, 1.2);
    View::level(eye, middle + past - eye)
}
