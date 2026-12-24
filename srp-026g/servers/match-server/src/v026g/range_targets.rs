//! The shooting range's targets (`MatchKind::ShootingRange`): the server's places on team 1 that stand at posts, crouch
//! there, or walk loops, and never do anything else.
//!
//! **What a target can send.** Its keys are a [`Keys`] (stand, crouch, walk), made into an actions mask in one function
//! ([`Keys::bits`]): `FORWARD`, `CROUCH` or nothing. Besides them an input carries at most a yaw turn ([`Turn`]), never
//! a pitch. Nothing else in this module makes a mask, so no target fires, aims, throws, uses or switches anything,
//! whatever happens.
//!
//! **Roles belong to stations** ([`survarium::v026g::shooting_range`]), not to places: after every (re)spawn a target's
//! station is the one nearest to where a world first shows it alive. At a post it stands, holding `CROUCH` on a crouched
//! post, and never turns. On a loop it walks the corners in order, steered by yaw turns; a loop that has a walker already
//! takes no second one: the newcomer stands where it is. A walker a world shows not moving while it walks (blocked)
//! stops and stands until its death. A target a world shows dead, or does not show, lets every key go at once, so it
//! never walks off its spawn point after a respawn.
//!
//! **What it knows of the world**: by place, from the worlds the match trusts (`Game::observe_driven`), alive or not,
//! the feet, the yaw (`rotation_y`), the horizontal speed and the body's spawn time, at the world's time. Between worlds
//! a walker is reckoned along its heading at the speed the last world showed (a guess until one shows it walking),
//! turned by its own turns at their ticks, and set right by every world. The conventions (`bots/kin.rs`): a body at yaw
//! `y` faces the ground direction `(x, z) = (-sin y, cos y)`; the yaw that faces `(dx, dz)` is `atan2(-dx, dz)`; an
//! input's turn is added to the view's yaw at the input's tick.
//!
//! **The input rules** (`drive.rs`): one input a tick at most, on the 50 ms grid, its tick 50 to 100 ms ahead of the
//! clock, a turn under π, sent only when the keys change or there is a turn.
//!
//! No map data, no walk grid, no sight: the stations and the worlds are all it reads.

#![forbid(unsafe_code)]

use std::f32::consts::PI;
use std::time::Duration;

use survarium::v026g::match_msgs::{PlayerInput, TICK_MS, WireTime};
use survarium::v026g::shooting_range::{Point, Stance, Stations};

use super::drive::{half_bits, half_value, key};

/// An input's tick is this far past the clock's present tick: 50 to 100 ms ahead of the clock.
const LEAD_TICKS: u32 = 2;
/// A walker's speed until a world shows it walking, m/s: about the unsprinted forward speed [GUESS for the targets'
/// kit, which changes it: a world's own speed replaces it].
const WALK_GUESS: f32 = 3.7;
/// A world's horizontal speed under this, m/s, says nothing of the walk's speed (the body had stopped or just begun).
const WALKING_SPEED: f32 = 0.5;
/// A walker has reached its corner within this, metres.
const ARRIVE: f32 = 0.6;
/// A walker whose heading is off its corner's by more than this, radians, turns.
const SLACK: f32 = 0.03;
/// The largest turn an input makes, radians: under π.
const MAX_TURN: f32 = 3.1;
/// A walker that held `FORWARD` between two worlds at least this far apart, ms, and moved less than [`BLOCKED_MOVE`]
/// metres between them, is blocked.
const BLOCKED_AFTER_MS: u32 = 1_000;
const BLOCKED_MOVE: f32 = 0.5;
/// While a target waits to see its body (entered and not shown alive), a world at least this often.
const WAITING_REFRESH: Duration = Duration::from_secs(1);

/// A point on the ground: `(x, z)`.
type Flat = [f32; 2];

fn flat(point: Point) -> Flat {
    [point[0], point[2]]
}

fn distance(a: Flat, b: Flat) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The ground direction a body at `yaw` faces.
fn facing(yaw: f32) -> Flat {
    [-yaw.sin(), yaw.cos()]
}

/// The yaw that faces from `from` to `to`.
fn yaw_to(from: Flat, to: Flat) -> f32 {
    (-(to[0] - from[0])).atan2(to[1] - from[1])
}

/// An angle in `[-π, π)`.
fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(2.0 * PI) - PI
}

/// Where along the segment `a` to `b` the point `p` lies (0 at `a`, 1 at `b`, unclamped), and its distance from the
/// segment.
fn along(p: Flat, a: Flat, b: Flat) -> (f32, f32) {
    let d = [b[0] - a[0], b[1] - a[1]];
    let length = d[0] * d[0] + d[1] * d[1];
    let t = if length > 0.0 { ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / length } else { 0.0 };
    let c = t.clamp(0.0, 1.0);
    (t, distance(p, [a[0] + c * d[0], a[1] + c * d[1]]))
}

/// The keys a target holds: all it ever presses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Keys {
    /// Nothing pressed.
    Stand,
    Crouch,
    Walk,
}

impl Keys {
    /// The actions mask of the keys: the one place a target's mask is made. `FORWARD`, `CROUCH` or nothing.
    pub(crate) const fn bits(self) -> u32 {
        match self {
            Self::Stand => 0,
            Self::Crouch => key::CROUCH,
            Self::Walk => key::FORWARD,
        }
    }
}

/// A turn of the view's yaw an input makes: a half float, not 0, under π.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Turn(u16);

impl Turn {
    /// A turn of `radians` (taken as an angle: the short way), held to [`MAX_TURN`]; none if it rounds to nothing.
    fn of(radians: f32) -> Option<Self> {
        let bits = half_bits(wrap(radians).clamp(-MAX_TURN, MAX_TURN));
        (half_value(bits) != 0.0).then_some(Self(bits))
    }

    /// The turn as the games apply it.
    pub(crate) fn radians(self) -> f32 {
        half_value(self.0)
    }
}

/// An input of a target, at its tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TargetInput {
    pub place: usize,
    /// Its tick's time on the match clock.
    pub time: u32,
    pub keys: Keys,
    pub turn: Option<Turn>,
}

impl TargetInput {
    /// The input as relayed: the keys' mask and the yaw turn, no pitch.
    pub(crate) fn input(self) -> PlayerInput {
        let mut rotation = [0; 4];
        rotation[..2].copy_from_slice(&self.turn.map_or(0, |turn| turn.0).to_le_bytes());
        PlayerInput {
            time: WireTime::tick(self.time),
            rotation,
            actions: self.keys.bits(),
        }
    }
}

/// A place as a trusted world shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Shown {
    /// Not in the world, or its body not read.
    Unseen,
    Dead,
    Alive(Body),
}

/// A living body in a world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Body {
    /// The feet, in the map's frame.
    pub feet: Point,
    /// `rotation_y`.
    pub yaw: f32,
    /// The keys held, as an input has them.
    pub keys: u32,
    /// `linear_horizontal_speed`, m/s, where read.
    pub speed: Option<f32>,
    /// When the body was spawned (`m_inserted_time_in_ms`): one value a life.
    pub life: u32,
}

/// What a target living does: its station's role.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Role {
    /// At post `post` of the stations, standing or crouched.
    Post { post: usize, stance: Stance },
    /// Nearest to loop `lp`, which had its walker: stands where it is.
    Spare { lp: usize },
    /// Loop `lp`'s walker.
    Walker { lp: usize, walk: Walk },
}

/// A walker's state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Walk {
    Walking(Track),
    /// A world showed it not moving while it walked: it stands until its death.
    Blocked,
}

/// Where a walker is reckoned to be and where it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Track {
    /// The loop's corner it walks to.
    toward: usize,
    /// Its feet and heading at `time`.
    at: Flat,
    heading: f32,
    time: u32,
    /// Its walking speed, m/s.
    speed: f32,
    /// The newest world that showed it: its time and the feet.
    fix: (u32, Flat),
}

impl Track {
    /// On to `time`, walking or not.
    fn advance(&mut self, time: u32, walking: bool) {
        if time <= self.time {
            return;
        }
        if walking {
            let step = self.speed * (time - self.time) as f32 / 1000.0;
            let [dx, dz] = facing(self.heading);
            self.at = [self.at[0] + dx * step, self.at[1] + dz * step];
        }
        self.time = time;
    }
}

/// A target's life as the worlds show it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Life {
    /// Not entered: it sends nothing.
    Out,
    /// Entered, and not shown alive since its last death (or ever): it holds nothing.
    Down,
    /// Shown alive, in the life spawned at `life`.
    Up { life: u32, role: Role },
}

/// What a target sent, as its next input needs it.
#[derive(Clone, Debug, PartialEq)]
struct Sent {
    /// The keys of its last input (none sent: nothing held).
    keys: Keys,
    /// The last tick decided (ticks are decided in order, once).
    handled: Option<u32>,
    /// Since which tick the keys sent have been [`Keys::Walk`] without a break.
    walk_since: Option<u32>,
    /// The newest world's time it was shown in.
    world: Option<u32>,
    /// The keys in force at that world.
    keys_at_world: Keys,
    /// Its inputs for ticks after that world: tick, keys, turn in radians.
    after_world: Vec<(u32, Keys, f32)>,
}

/// One target.
#[derive(Clone, Debug, PartialEq)]
struct Target {
    life: Life,
    sent: Sent,
}

/// The nearest station to a point.
enum Nearest {
    Post(usize),
    /// A loop, and the corner that ends its nearest segment.
    Loop { lp: usize, toward: usize },
}

/// The targets of a range match.
pub(crate) struct RangeTargets {
    id: u32,
    stations: &'static Stations,
    /// By roster place: a target, or none (the player's place).
    targets: Vec<Option<Target>>,
}

impl RangeTargets {
    /// The targets of match `id` on `stations`: a target at each place `targets` marks.
    pub(crate) fn new(id: u32, stations: &'static Stations, targets: impl IntoIterator<Item = bool>) -> Self {
        let fresh = || Target {
            life: Life::Out,
            sent: Sent {
                keys: Keys::Stand,
                handled: None,
                walk_since: None,
                world: None,
                keys_at_world: Keys::Stand,
                after_world: Vec::new(),
            },
        };
        Self {
            id,
            stations,
            targets: targets.into_iter().map(|target| target.then(fresh)).collect(),
        }
    }

    /// The target at `place` entered (its 0xE9): from now on it waits to see its body.
    pub(crate) fn entered(&mut self, place: usize) {
        if let Some(Some(target)) = self.targets.get_mut(place)
            && target.life == Life::Out
        {
            target.life = Life::Down;
        }
    }

    /// Whether a target waits to see its body: entered, and not shown alive.
    pub(crate) fn need_world(&self) -> bool {
        self.targets.iter().flatten().any(|target| target.life == Life::Down)
    }

    /// Whether a target plays: shown alive.
    pub(crate) fn any_up(&self) -> bool {
        self.targets.iter().flatten().any(|target| matches!(target.life, Life::Up { .. }))
    }

    /// The period of the world requests with the targets in the match: `every` (the match's own), at most `playing`
    /// (`timing.pvb_world`) while a target plays, and at most [`WAITING_REFRESH`] while one waits to see its body: the
    /// fighting bots' rule (`game/driven.rs`, `world_period`).
    pub(crate) fn world_period(&self, every: Duration, playing: Duration) -> Duration {
        if self.need_world() {
            every.min(WAITING_REFRESH).min(playing)
        } else if self.any_up() {
            every.min(playing)
        } else {
            every
        }
    }

    /// The role of the target at `place`, while it is shown alive.
    #[cfg(test)]
    pub(crate) fn role(&self, place: usize) -> Option<Role> {
        match self.targets.get(place)?.as_ref()?.life {
            Life::Up { role, .. } => Some(role),
            Life::Out | Life::Down => None,
        }
    }

    /// The station nearest to `at`.
    fn nearest(&self, at: Flat) -> Nearest {
        let mut best = (f32::INFINITY, Nearest::Post(0));
        for (post, station) in self.stations.posts().iter().enumerate() {
            let d = distance(at, flat(station.position));
            if d < best.0 {
                best = (d, Nearest::Post(post));
            }
        }
        for (lp, station) in self.stations.loops().iter().enumerate() {
            let corners = station.corners();
            for from in 0..corners.len() {
                let toward = (from + 1) % corners.len();
                let (_, d) = along(at, flat(corners[from]), flat(corners[toward]));
                if d < best.0 {
                    best = (d, Nearest::Loop { lp, toward });
                }
            }
        }
        best.1
    }

    /// A trusted world of `time`: each place as it shows it, by place.
    pub(crate) fn world(&mut self, time: u32, shown: &[Shown]) {
        for place in 0..self.targets.len() {
            let Some(target) = self.targets[place].as_mut() else {
                continue;
            };
            if target.life == Life::Out || target.sent.world.is_some_and(|seen| seen >= time) {
                continue;
            }
            // The inputs the world has played are behind it.
            let sent = &mut target.sent;
            sent.world = Some(time);
            if let Some(&(_, keys, _)) = sent.after_world.iter().rev().find(|(tick, _, _)| *tick <= time) {
                sent.keys_at_world = keys;
            }
            sent.after_world.retain(|(tick, _, _)| *tick > time);
            let was = target.life;
            let shown = shown.get(place).copied().unwrap_or(Shown::Unseen);
            let life = match (was, shown) {
                (_, Shown::Unseen | Shown::Dead) => {
                    if let Life::Up { role, .. } = was {
                        log::debug!("Match {:#x}: target {place} ({}) is down at {time} ms", self.id, describe(role));
                    }
                    Life::Down
                }
                (Life::Up { life, role }, Shown::Alive(body)) if life == body.life => {
                    Life::Up { life, role: self.follow(place, role, time, body) }
                }
                (_, Shown::Alive(body)) => Life::Up { life: body.life, role: self.assign(place, time, body) },
            };
            if let Some(target) = self.targets[place].as_mut() {
                target.life = life;
            }
        }
    }

    /// The role of the target at `place` first shown alive in a life at `time`: its nearest station's.
    fn assign(&self, place: usize, time: u32, body: Body) -> Role {
        let at = flat(body.feet);
        let role = match self.nearest(at) {
            Nearest::Post(post) => Role::Post { post, stance: self.stations.posts()[post].stance },
            Nearest::Loop { lp, .. } if self.has_walker(lp, place) => Role::Spare { lp },
            Nearest::Loop { lp, toward } => {
                let mut track = Track {
                    toward,
                    at,
                    heading: body.yaw,
                    time,
                    speed: body.speed.filter(|&speed| speed > WALKING_SPEED).unwrap_or(WALK_GUESS),
                    fix: (time, at),
                };
                self.reckon(place, &mut track);
                Role::Walker { lp, walk: Walk::Walking(track) }
            }
        };
        log::info!(
            "Match {:#x}: target {place} shown alive at ({:.1}, {:.1}) at {time} ms: {role}",
            self.id,
            at[0],
            at[1],
            role = describe(role)
        );
        role
    }

    /// The role of a target already playing, after a world of `time` that shows it alive in the same life.
    fn follow(&self, place: usize, role: Role, time: u32, body: Body) -> Role {
        let Role::Walker { lp, walk: Walk::Walking(mut track) } = role else {
            return role;
        };
        let at = flat(body.feet);
        let sent = self.targets[place].as_ref().map(|target| &target.sent);
        let (then, was) = track.fix;
        let walked_through = sent.and_then(|sent| sent.walk_since).is_some_and(|since| since <= then);
        if walked_through && time.saturating_sub(then) >= BLOCKED_AFTER_MS && distance(was, at) < BLOCKED_MOVE {
            log::info!(
                "Match {:#x}: target {place}, loop {lp}'s walker, moved {:.2} m in {} ms while walking: blocked, it stands \
                 until its death",
                self.id,
                distance(was, at),
                time - then
            );
            return Role::Walker { lp, walk: Walk::Blocked };
        }
        if let Some(speed) = body.speed.filter(|&speed| speed > WALKING_SPEED) {
            track.speed = speed;
        }
        track.at = at;
        track.heading = body.yaw;
        track.time = time;
        track.fix = (time, at);
        self.reckon(place, &mut track);
        Role::Walker { lp, walk: Walk::Walking(track) }
    }

    /// `track`, set at its world's time, reckoned on through the inputs sent after it.
    fn reckon(&self, place: usize, track: &mut Track) {
        let Some(sent) = self.targets[place].as_ref().map(|target| &target.sent) else {
            return;
        };
        let mut keys = sent.keys_at_world;
        for &(tick, next, turn) in &sent.after_world {
            track.advance(tick, keys == Keys::Walk);
            track.heading += turn;
            keys = next;
        }
        if let Some(handled) = sent.handled {
            track.advance(handled, keys == Keys::Walk);
        }
    }

    /// Whether loop `lp` has a living walker other than the target at `place`.
    fn has_walker(&self, lp: usize, place: usize) -> bool {
        self.targets.iter().enumerate().any(|(other, target)| {
            other != place
                && matches!(target, Some(Target { life: Life::Up { role: Role::Walker { lp: its, .. }, .. }, .. }) if *its == lp)
        })
    }

    /// The inputs due with the clock at `clock`: for each target that entered, one for each tick up to
    /// [`LEAD_TICKS`] past the present one whose keys differ from its last sent, or that turns.
    pub(crate) fn due(&mut self, clock: u32) -> Vec<TargetInput> {
        let next = (clock / TICK_MS + 1) * TICK_MS;
        let until = (clock / TICK_MS + LEAD_TICKS) * TICK_MS;
        let stations = self.stations;
        let mut due = Vec::new();
        for (place, slot) in self.targets.iter_mut().enumerate() {
            let Some(target) = slot.as_mut() else {
                continue;
            };
            if target.life == Life::Out {
                continue;
            }
            // A tick already behind the clock is not sent: the games have played it, or are about to.
            let mut time = target.sent.handled.map_or(next, |handled| handled + TICK_MS).max(next);
            while time <= until {
                let (keys, turn) = target.decide(stations, time);
                let sent = &mut target.sent;
                if keys != sent.keys || turn.is_some() {
                    sent.walk_since = match (keys, sent.keys) {
                        (Keys::Walk, Keys::Walk) => sent.walk_since,
                        (Keys::Walk, _) => Some(time),
                        (Keys::Stand | Keys::Crouch, _) => None,
                    };
                    sent.keys = keys;
                    sent.after_world.push((time, keys, turn.map_or(0.0, Turn::radians)));
                    due.push(TargetInput { place, time, keys, turn });
                }
                sent.handled = Some(time);
                time += TICK_MS;
            }
        }
        due
    }
}

impl Target {
    /// The keys and the turn of its input at `time` (the next tick to decide), its track moved on to it and turned.
    fn decide(&mut self, stations: &Stations, time: u32) -> (Keys, Option<Turn>) {
        let walking = self.sent.keys == Keys::Walk;
        match &mut self.life {
            Life::Out | Life::Down => (Keys::Stand, None),
            Life::Up { role, .. } => match role {
                Role::Post { stance: Stance::Standing, .. } => (Keys::Stand, None),
                Role::Post { stance: Stance::Crouched, .. } => (Keys::Crouch, None),
                Role::Spare { .. } | Role::Walker { walk: Walk::Blocked, .. } => (Keys::Stand, None),
                Role::Walker { lp, walk: Walk::Walking(track) } => {
                    track.advance(time, walking);
                    let corners = stations.loops()[*lp].corners();
                    // On to the next corner once this one is reached, or passed along its segment.
                    for _ in 0..corners.len() {
                        let from = flat(corners[(track.toward + corners.len() - 1) % corners.len()]);
                        let to = flat(corners[track.toward]);
                        let (t, _) = along(track.at, from, to);
                        if distance(track.at, to) < ARRIVE || t >= 1.0 {
                            track.toward = (track.toward + 1) % corners.len();
                        } else {
                            break;
                        }
                    }
                    let off = wrap(yaw_to(track.at, flat(corners[track.toward])) - track.heading);
                    let turn = if off.abs() > SLACK { Turn::of(off) } else { None };
                    if let Some(turn) = turn {
                        track.heading += turn.radians();
                    }
                    (Keys::Walk, turn)
                }
            },
        }
    }
}

/// A role, for the log.
fn describe(role: Role) -> String {
    match role {
        Role::Post { post, stance: Stance::Standing } => format!("post {post}, standing"),
        Role::Post { post, stance: Stance::Crouched } => format!("post {post}, crouched"),
        Role::Spare { lp } => format!("loop {lp} has its walker: stands"),
        Role::Walker { lp, .. } => format!("walks loop {lp}"),
    }
}

#[cfg(test)]
mod tests;
