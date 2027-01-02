//! A bullet from its shot to its end (0.26g `bullet`, 0x32BA60 to 0x32EE90). Its path is made of stretches: one from the
//! shot, and one from every wall it goes through or off. Along a stretch the air takes from its speed and gravity bends it,
//! until most of the speed is gone; from then on it only falls.
//!
//! A tick looks along the path in straight pieces, each as long as a straight line is close enough to the path, for what the
//! bullet meets there: it goes through it, glances off it or stops. What is there is the match's to say ([`Match`]).
//!
//! The order of every sum here is the game's: another order is another last bit.

use core::f32::consts::{FRAC_PI_2, TAU};

use engine_math::trig::angle;
use engine_math::{GameTime, Vec3};

/// Less than this is nothing.
const NOTHING: f32 = 1.0e-5;
/// How far from its path a straight piece of it may be, m.
const STRAIGHT: f32 = 0.05;
/// How far on it is put past what it went through, m.
const PAST: f32 = 0.001;
/// How many stretches a bullet has, and how many of them may end in a ricochet.
const STRETCHES: u32 = 30;
const RICOCHETS: u8 = 2;
/// How much of a trail is still in the barrel after the shot, m. How much of a bullet's way its trail shows is a setting of
/// the game's, which the match hands in ([`Match::trail`]).
const BARREL: f32 = 3.0;

fn root(value: f32) -> f32 {
    core::f32::math::sqrt(value)
}

/// The length of a vector whose squares are summed in this order.
fn length([first, second, third]: [f32; 3]) -> f32 {
    root(first * first + second * second + third * third)
}

/// A bullet's path from the shot, or from the last wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub start: Vec3,
    pub velocity: Vec3,
    /// What the air takes, as a share of the start's speed a second.
    pub drag: f32,
}

/// The speeds between which a bullet's damage falls: over `most` it is whole, under `least` it is the least.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Falloff {
    pub most: f32,
    pub least: f32,
}

impl Stretch {
    /// How long the air slows it, s.
    fn slows_for(&self) -> f32 {
        let time = 1.0 / (self.drag * 1.1);
        if 0.0 > time { 0.0 } else { time }
    }

    /// Whether it goes straight up or down: the game counts no air then.
    fn upright(&self) -> bool {
        NOTHING > (self.velocity.z * self.velocity.z + self.velocity.x * self.velocity.x).abs()
    }

    /// Where it is while the air slows it.
    fn slowed_position(&self, gravity: Vec3, time: f32) -> Vec3 {
        let half = time * time * 0.5;
        let along = self.start + self.velocity * time;
        let along = if self.upright() { along } else { along + self.velocity * -self.drag * half };
        along + gravity * half
    }

    fn slowed_velocity(&self, gravity: Vec3, time: f32) -> Vec3 {
        let along = if self.upright() {
            self.velocity
        } else {
            let left = 1.0 - self.drag * time;
            self.velocity * if 0.0 > left { 0.0 } else { left }
        };
        along + gravity * time
    }

    /// Where it is `time` seconds after the start.
    pub fn position(&self, gravity: Vec3, time: f32) -> Vec3 {
        let slowed = self.slows_for();
        let falls = time - slowed;
        if 0.0 > falls {
            return self.slowed_position(gravity, time);
        }
        let (start, velocity) = (self.slowed_position(gravity, slowed), self.slowed_velocity(gravity, slowed));
        start + velocity * falls + gravity * (falls * falls * 0.5)
    }

    pub fn velocity(&self, gravity: Vec3, time: f32) -> Vec3 {
        let slowed = self.slows_for();
        let falls = time - slowed;
        if 0.0 > falls {
            return self.slowed_velocity(gravity, time);
        }
        self.slowed_velocity(gravity, slowed) + gravity * falls
    }

    /// The speeds it has, were there no gravity, at the distances its damage begins to fall at and is least from.
    pub fn falloff(&self, round: &Round) -> Falloff {
        let slowed = self.slows_for();
        let Vec3 { x, y, z } = self.slowed_position(Vec3::ZERO, slowed) - self.start;
        let farthest = length([z, y, x]);
        let Vec3 { x, y, z } = self.velocity;
        let speed = length([y, x, z]);
        let speed_after = |distance: f32| {
            let distance = if farthest > distance { distance } else { farthest };
            let time = (1.0 - root(1.0 - distance * self.drag * 2.0 * (1.0 / speed))) * (1.0 / self.drag);
            self.slowed_velocity(Vec3::ZERO, if slowed > time { time } else { slowed })
        };
        let (most, least) = (speed_after(round.falls_from), speed_after(round.falls_to));
        Falloff { most: length([most.x, most.z, most.y]), least: length([least.z, least.y, least.x]) }
    }

    /// How far the straight line between two times is from the path halfway.
    fn bend(&self, gravity: Vec3, from: f32, to: f32) -> f32 {
        let (start, end) = (self.position(gravity, from), self.position(gravity, to));
        let half = self.position(gravity, (from + to) * 0.5) - start;
        let away = length([half.z, half.y, half.x]);
        let half = half * (1.0 / away);
        let whole = end - start;
        let whole = whole * (1.0 / length([whole.z, whole.y, whole.x]));
        let cos = whole.z * half.z + whole.y * half.y + whole.x * half.x;
        let cos = if 1.0 > cos { if -1.0 > cos { -1.0 } else { cos } } else { 1.0 };
        root(1.0 - cos * cos) * away
    }

    /// When it is `left` metres on from where it was at `from`, or `to` if that is sooner, while the air slows it.
    fn slowed_reach(&self, gravity: Vec3, left: f32, from: f32, to: f32) -> f32 {
        let start = self.position(gravity, from);
        nearest(from, to, |time| {
            let (half, end) = (self.position(gravity, (time + from) * 0.5), self.position(gravity, time));
            let (first, second) = (half - start, half - end);
            left > length([first.z, first.y, first.x]) + length([second.z, second.y, second.x])
        })
    }

    /// The same once it only falls.
    fn falling_reach(&self, gravity: Vec3, left: f32, from: f32, to: f32) -> f32 {
        let time = to - from;
        let way = self.velocity * time + gravity * (time * time * 0.5);
        if left >= length([way.z, way.y, way.x]) {
            return to;
        }
        let Vec3 { x, y, z } = self.velocity(gravity, from);
        let (speed, falls) = (length([y, z, x]), -gravity.y);
        let end = (root(speed * speed + falls * left * 2.0) - speed) / falls + from;
        if from >= end {
            from
        } else if to >= end {
            end
        } else {
            to
        }
    }

    /// Up to when it can look from `from` on in one straight piece, at most to `to`, with `left` metres to fly.
    fn next_look(&self, gravity: Vec3, left: f32, from: f32, to: f32) -> f32 {
        let slowed = self.slows_for();
        if from > slowed {
            let end = self.falling_reach(gravity, left, from, to);
            return if to >= end { end } else { to };
        }
        let end = if slowed > to {
            self.slowed_reach(gravity, left, from, to)
        } else if NOTHING > (slowed - from).abs() {
            self.falling_reach(gravity, left, slowed, to)
        } else {
            self.slowed_reach(gravity, left, from, slowed)
        };
        nearest(from, end, |time| STRAIGHT > self.bend(gravity, from, time))
    }
}

/// The last time from `from` to `to` that is still `good`, by halves; `to` is asked about first.
fn nearest(from: f32, to: f32, good: impl Fn(f32) -> bool) -> f32 {
    let (mut known, mut bound, mut time) = (from, to, to);
    loop {
        if NOTHING > (known - bound).abs() {
            return known;
        }
        if good(time) {
            known = time;
        } else {
            bound = time;
        }
        time = (known + bound) * 0.5;
    }
}

/// A direction across this one.
fn across(Vec3 { x, y, z }: Vec3) -> Vec3 {
    Vec3::new(y * 0.0 - z, z * 0.0 - x * 0.0, x - y * 0.0)
}

/// The unit vector along this one, or `other` when it has no length.
fn unit(vector: Vec3, other: Vec3) -> Vec3 {
    let Vec3 { x, y, z } = vector;
    let long = length([y, x, z]);
    let larger = if y.abs() > z.abs() { y.abs() } else { z.abs() };
    let largest = if x.abs() > larger { x.abs() } else { larger };
    let short = if long > largest { false } else { largest == 0.0 || 1.0e-7 > long / largest };
    if short { other } else { vector * (1.0 / long) }
}

/// A turn about an axis: where it puts each of the three axes.
struct Turn {
    x: Vec3,
    y: Vec3,
    z: Vec3,
}

impl Turn {
    fn about(axis: Vec3, Wave { sin, cos }: Wave) -> Turn {
        let Vec3 { x, y, z } = axis;
        let rest = 1.0 - cos;
        let (xy, xz, yz) = (y * x * rest, z * x * rest, z * y * rest);
        let own = |axis: f32| (1.0 - axis * axis) * cos + axis * axis;
        Turn {
            x: Vec3::new(own(x), xy - z * sin, y * sin + xz),
            y: Vec3::new(z * sin + xy, own(y), yz - x * sin),
            z: Vec3::new(xz - y * sin, x * sin + yz, own(z)),
        }
    }

    /// What each part of `vector` is turned into; their sum is the vector turned.
    fn parts(&self, vector: Vec3) -> [Vec3; 3] {
        [self.x * vector.x, self.y * vector.y, self.z * vector.z]
    }
}

/// The sine and the cosine of an angle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wave {
    pub sin: f32,
    pub cos: f32,
}

/// The next number of the match's own chance, from 0 to under 1.
pub fn draw(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(0x0808_8405).wrapping_add(1);
    (*seed >> 12) as f32 * (1.0 / 1_048_576.0)
}

/// What a gun changes of the rounds it fires.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Barrel {
    pub pierce: f32,
    /// What is left of that at the least.
    pub least: f32,
    pub falls_from: f32,
    pub falls_to: f32,
}

impl Barrel {
    /// A blow with the gun itself: its numbers are whole already.
    pub const BLOW: Barrel = Barrel { pierce: 1.0, least: 1.0, falls_from: 1.0, falls_to: 1.0 };
}

/// How something is glanced off: a round's own, or a surface's share of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ricochet {
    /// The steepest angle it is possible at, rad.
    pub angle: f32,
    pub chance: f32,
    /// How far at most the way turns, rad.
    pub scatter: f32,
}

/// A round as its gun fires it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    pub drag: f32,
    pub pierce: f32,
    pub least_pierce: f32,
    /// How far at most its way turns in what it goes through, rad, times the surface's.
    pub scatter: f32,
    pub ricochet: Ricochet,
    /// How far it flies, m.
    pub reach: f32,
    /// The distances its damage begins to fall at and is least from, m.
    pub falls_from: f32,
    pub falls_to: f32,
}

impl Round {
    /// `self` is the round's own numbers.
    pub fn from(self, barrel: &Barrel) -> Round {
        Round {
            pierce: self.pierce * barrel.pierce,
            least_pierce: self.least_pierce * (barrel.least * barrel.pierce),
            falls_from: self.falls_from * barrel.falls_from,
            falls_to: self.falls_to * barrel.falls_to,
            ..self
        }
    }
}

/// What a material does to bullets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub armour: f32,
    /// Its share of a round's `scatter`, and of its ricochet.
    pub scatter: f32,
    pub ricochet: Ricochet,
    /// What it takes of the speed of what glances off it at the steepest angle.
    pub slows: f32,
}

impl Surface {
    /// What a bullet of this piercing keeps going through it; nothing or less when it does not get through.
    fn leaves(&self, pierce: f32) -> f32 {
        if self.armour == 0.0 {
            return 1.0;
        }
        let share = self.armour / pierce;
        if share >= 1.0 {
            return 1.0 - share;
        }
        1.0 - (1.0 - share + 1.0) * share * share * share
    }
}

/// The times of a look along a stretch, s: what it looks through, and where the tick ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub start: f32,
    pub end: f32,
    pub tick_end: f32,
}

/// A straight look along a bullet's way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub from: Vec3,
    /// Of length 1.
    pub direction: Vec3,
    pub length: f32,
    pub span: Span,
}

/// What a look met, and where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Met<T> {
    pub point: Vec3,
    pub normal: Vec3,
    pub thing: T,
}

/// Which side of a surface it met.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Front,
    Back,
}

/// What it did to a surface, for the marks, sounds and sparks there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Enters,
    Leaves,
    Glances,
    Stops,
}

/// The match a bullet flies in.
pub trait Match {
    /// What can be met there.
    type Thing: Copy;

    /// The first thing on the way.
    fn meets(&mut self, bullet: &Bullet, look: &Look) -> Option<Met<Self::Thing>>;
    /// Whether it is somebody's or something's that hits are told to: the walls are not.
    fn takes_hits(&self, thing: Self::Thing) -> bool;
    /// Whether the place is in the world.
    fn holds(&mut self, place: Vec3) -> bool;
    /// What was struck, which the bullet keeps.
    fn strikes(&mut self, bullet: &Bullet, thing: Self::Thing) -> Surface;
    /// Hits it, unless it takes none or is the shooter's own. Whether it is a player.
    fn hits(&mut self, bullet: &mut Bullet, met: &Met<Self::Thing>, side: Side) -> bool;
    /// It went through.
    fn pierced(&mut self, bullet: &Bullet, thing: Self::Thing);
    /// Pushes what was met by the speed the bullet lost there.
    fn pushes(&mut self, bullet: &Bullet, met: &Met<Self::Thing>, lost: Vec3);
    fn marks(&mut self, bullet: &Bullet, met: &Met<Self::Thing>, direction: Vec3, mark: Mark);
    /// The end of its trail: `length` metres back along `direction`.
    fn trails(&mut self, bullet: &Bullet, direction: Vec3, length: f32);
    /// How many seconds of its way a bullet's trail shows: the game's setting, read when it is asked.
    fn trail(&self) -> f32;
    /// The damage of its gun and round, and the least it falls to.
    fn damage(&mut self) -> f32;
    fn least_damage(&mut self) -> f32;
    /// The next of the match's own chance ([`draw`]).
    fn draw(&mut self) -> f32;
    /// Of an angle of any size.
    fn wave(&self, angle: f32) -> Wave;
}

/// What a tick's look came to.
enum Looked {
    /// Nothing is in its way.
    Free,
    /// A new stretch began.
    Turned,
    /// It stays where it struck, or left the world.
    Ended,
}

/// What of a bullet changes on its way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bullet {
    pub stretch: Stretch,
    /// When the stretch began.
    pub born: GameTime,
    /// How far along the stretch it is, s, and where that is.
    pub life: f32,
    pub position: Vec3,
    pub velocity: Vec3,
    /// How far it went in all, m.
    pub flown: f32,
    pub damage: f32,
    pub pierce: f32,
    pub falloff: Falloff,
    /// How many stretches are behind it, and how many of them ended in a ricochet.
    pub turns: u32,
    pub ricochets: u8,
}

impl Bullet {
    pub fn shot(round: &Round, damage: f32, start: Vec3, velocity: Vec3, now: GameTime) -> Bullet {
        let stretch = Stretch { start, velocity, drag: round.drag };
        Bullet {
            stretch,
            born: now,
            life: 0.0,
            position: start,
            velocity,
            flown: 0.0,
            damage,
            pierce: round.pierce,
            falloff: stretch.falloff(round),
            turns: 0,
            ricochets: 0,
        }
    }

    /// Puts it where its stretch has it: a world keeps only how far along it is.
    pub fn placed(self, gravity: Vec3) -> Bullet {
        Bullet {
            position: self.stretch.position(gravity, self.life),
            velocity: self.stretch.velocity(gravity, self.life),
            ..self
        }
    }

    /// Ends it: a stretch without a speed is of a bullet that is over.
    fn end(&mut self) {
        self.stretch.velocity = Vec3::ZERO;
    }

    /// Flies on to `now`.
    pub fn fly(&mut self, game: &mut impl Match, round: &Round, gravity: Vec3, now: GameTime) {
        let mut from = self.life;
        let mut tick_end = now.elapsed(self.born) as f32 * 0.001;
        loop {
            let Vec3 { x, y, z } = self.velocity;
            if 1.0 > x * x + y * y + z * z || self.turns >= STRETCHES {
                return self.end();
            }
            if from == tick_end {
                return;
            }
            let end = self.stretch.next_look(gravity, round.reach - self.flown, from, tick_end);
            if from == end {
                return self.end();
            }
            let mut span = Span { start: from, end, tick_end };
            if let Looked::Ended = self.looks(game, round, gravity, &mut span) {
                return self.end();
            }
            if span.end != 0.0 && !self.moves(game, round, gravity, span.end) {
                return self.end();
            }
            if NOTHING > (span.end - span.tick_end).abs() {
                return self.leaves_trail(game);
            }
            (from, tick_end) = (span.end, span.tick_end);
        }
    }

    /// Looks where it will be at the span's end, and through what it can go. After a turn the span's times are the new
    /// stretch's.
    fn looks(&mut self, game: &mut impl Match, round: &Round, gravity: Vec3, span: &mut Span) -> Looked {
        let way = self.stretch.position(gravity, span.end) - self.position;
        let mut left = length([way.z, way.y, way.x]);
        if NOTHING > left.abs() {
            return Looked::Free;
        }
        let direction = way * (1.0 / left);
        let mut from = self.position;
        loop {
            let Some(met) = game.meets(self, &Look { from, direction, length: left, span: *span }) else { return Looked::Free };
            let normal = met.normal;
            let against = normal.z * direction.z + normal.y * direction.y + normal.x * direction.x;
            let side = if 0.0 > against { Side::Front } else { Side::Back };
            let way = met.point - from;
            let distance = length([way.z, way.y, way.x]);
            if side == Side::Back && !game.takes_hits(met.thing) {
                game.marks(self, &met, direction, Mark::Leaves);
                from = met.point + direction * PAST;
                left -= distance + PAST;
                if 0.0 >= left {
                    return Looked::Free;
                }
                continue;
            }
            let time = (span.end - span.start) / left * distance + span.start;
            if !self.moves(game, round, gravity, time) {
                return Looked::Ended;
            }
            let surface = game.strikes(self, met.thing);
            let mark = if self.pierces(game, round, &surface, &met, direction, side) {
                game.pierced(self, met.thing);
                if side == Side::Front { Mark::Enters } else { Mark::Leaves }
            } else if side == Side::Back {
                return Looked::Ended;
            } else if self.glances(game, round, &surface, &met, direction) {
                Mark::Glances
            } else {
                game.pushes(self, &met, self.velocity);
                game.marks(self, &met, direction, Mark::Stops);
                return Looked::Ended;
            };
            game.marks(self, &met, direction, mark);
            *span = Span { start: 0.0, end: 0.0, tick_end: span.tick_end - time };
            return Looked::Turned;
        }
    }

    /// Moves it along its stretch; false when it is out of the world or has flown as far as it can.
    fn moves(&mut self, game: &mut impl Match, round: &Round, gravity: Vec3, time: f32) -> bool {
        let position = self.stretch.position(gravity, time);
        if !game.holds(position) {
            return false;
        }
        let way = position - self.position;
        self.flown += length([way.z, way.y, way.x]);
        if self.flown >= round.reach {
            self.flown = round.reach;
            return false;
        }
        self.velocity = self.stretch.velocity(gravity, time);
        let Vec3 { x, y, z } = self.velocity;
        if NOTHING > (x * x + y * y + z * z).abs() {
            return false;
        }
        (self.position, self.life) = (position, time);
        let Falloff { most, least } = self.falloff;
        let share = (length([x, z, y]) - least) / (most - least);
        let share = if 0.0 >= share {
            0.0
        } else if 1.0 >= share {
            share
        } else {
            1.0
        };
        let (most, least) = (game.damage(), game.least_damage());
        self.damage = at_most(self.damage, (most - least) * share + least);
        true
    }

    /// Goes through what it met, if it can, and hits it either way.
    fn pierces<G: Match>(
        &mut self,
        game: &mut G,
        round: &Round,
        surface: &Surface,
        met: &Met<G::Thing>,
        direction: Vec3,
        side: Side,
    ) -> bool {
        let (damage, pierce) = (self.damage, self.pierce);
        let keeps = if game.hits(self, met, side) {
            // behind a player it is worth its least, never more than it was
            let keeps = game.least_damage() / damage;
            if keeps.is_finite() && keeps > 1.0 { 1.0 } else { keeps }
        } else {
            surface.leaves(pierce)
        };
        if 0.0 >= keeps {
            return false;
        }
        (self.damage, self.pierce) = (keeps * damage, keeps * pierce);
        let Vec3 { x, y, z } = self.velocity;
        let speed = length([y, z, x]) * keeps;
        let aside = across(direction);
        let aside = aside * (1.0 / length([aside.z, aside.y, aside.x]));
        let about = game.draw() * TAU;
        let [x, y, z] = Turn::about(direction, game.wave(about)).parts(aside);
        let aside = z + y + x;
        let angle = round.scatter * surface.scatter * game.draw();
        let [x, y, z] = Turn::about(aside, game.wave(angle)).parts(direction);
        let velocity = Vec3::new(y.x + z.x + x.x, x.y + y.y + z.y, x.z + y.z + z.z) * speed;
        game.pushes(self, met, self.velocity - velocity);
        self.turns_to(met.point + direction * PAST, velocity);
        true
    }

    /// Glances off what it met, if the angle and its luck allow.
    fn glances<G: Match>(&mut self, game: &mut G, round: &Round, surface: &Surface, met: &Met<G::Thing>, direction: Vec3) -> bool {
        if self.ricochets >= RICOCHETS {
            return false;
        }
        let normal = met.normal;
        let cos = normal.y * direction.y + normal.z * direction.z + direction.x * normal.x;
        let cos = if -1.0 >= cos {
            -1.0
        } else if 1.0 >= cos {
            cos
        } else {
            1.0
        };
        let steep = angle::acos(f64::from(cos)) as f32 - FRAC_PI_2;
        let steepest = round.ricochet.angle * surface.ricochet.angle;
        let steepest = if FRAC_PI_2 > steepest { steepest } else { FRAC_PI_2 };
        if steep > steepest {
            return false;
        }
        let steepest = 1.0 / steepest;
        if (1.0 - round.ricochet.chance * surface.ricochet.chance) * steepest * steep >= game.draw() {
            return false;
        }
        let mirrored = direction + normal * 2.0 * -cos;
        let turned = |[x, y, z]: [Vec3; 3]| Vec3::new(z.x + y.x + x.x, x.y + z.y + y.y, x.z + z.z + y.z);
        let aside = across(mirrored);
        let aside = aside * (1.0 / length([aside.x, aside.z, aside.y]));
        let about = game.draw() * TAU;
        let aside = turned(Turn::about(mirrored, game.wave(about)).parts(aside));
        let angle = game.draw() * (surface.ricochet.scatter * round.ricochet.scatter);
        let mirrored = turned(Turn::about(aside, game.wave(angle)).parts(mirrored));
        let Vec3 { x, y, z } = self.velocity;
        let speed = length([x, z, y]) * (1.0 - surface.slows * steepest * steep);
        let velocity = mirrored * speed;
        game.pushes(self, met, self.velocity - velocity);
        self.turns_to(met.point - direction * PAST, velocity);
        self.ricochets = self.ricochets.wrapping_add(1);
        self.damage = at_most(self.damage, game.least_damage());
        self.pierce = at_most(self.pierce, round.least_pierce);
        true
    }

    /// Begins a new stretch where it is.
    fn turns_to(&mut self, start: Vec3, velocity: Vec3) {
        self.turns += 1;
        (self.stretch.start, self.stretch.velocity) = (start, velocity);
        (self.position, self.velocity) = (start, velocity);
        let life = 1000.0 * self.life;
        let whole = life as i32;
        let whole = if whole as f32 > life { whole - 1 } else { whole };
        self.born = self.born.after(whole as u32);
        self.life = 0.0;
    }

    fn leaves_trail(&self, game: &mut impl Match) {
        let way = self.position - self.stretch.start;
        let whole = length([way.z, way.y, way.x]);
        let Vec3 { x, y, z } = self.velocity;
        let trail = game.trail();
        let young = trail > self.life;
        let long = if young { self.life } else { trail } * length([y, x, z]);
        let long = match self.turns {
            0 if young => long - BARREL,
            0 => long,
            _ => if long > whole { whole } else { long },
        };
        if long > 0.0 {
            game.trails(self, unit(way, Vec3::new(0.0, 0.0, 1.0)), long);
        }
    }
}

/// The lesser of what it has and `value`.
fn at_most(has: f32, value: f32) -> f32 {
    if value > has { has } else { value }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOWN: Vec3 = Vec3::new(0.0, -9.81, 0.0);

    fn rifle() -> Stretch {
        Stretch { start: Vec3::new(1.0, 2.0, 3.0), velocity: Vec3::new(700.0, 0.0, 100.0), drag: 0.9 }
    }

    fn rifle_round() -> Round {
        Round {
            drag: 0.9,
            pierce: 2.0,
            least_pierce: 1.0,
            scatter: 0.1,
            ricochet: Ricochet { angle: 0.4, chance: 1.0, scatter: 0.1 },
            reach: 900.0,
            falls_from: 50.0,
            falls_to: 200.0,
        }
    }

    #[test]
    fn the_air_slows_a_bullet_until_it_only_falls() {
        let bullet = rifle();
        let speeds = [0.0, 0.3, 0.9, 1.0].map(|time| bullet.velocity(Vec3::ZERO, time).x);
        assert!(speeds.windows(2).all(|pair| pair[0] > pair[1]), "{speeds:?}");
        assert_eq!(bullet.velocity(Vec3::ZERO, 1.5).x, bullet.velocity(Vec3::ZERO, 30.0).x);
        let (before, after) = (bullet.velocity(DOWN, 10.0), bullet.velocity(DOWN, 11.0));
        assert!((before.y - after.y - 9.81).abs() < 1e-3 && before.x == after.x);
    }

    #[test]
    fn a_shot_straight_up_is_not_slowed() {
        let up = Stretch { velocity: Vec3::new(0.0, 50.0, 0.0), ..rifle() };
        assert_eq!(up.velocity(Vec3::ZERO, 0.5), up.velocity);
    }

    #[test]
    fn damage_falls_between_the_speeds_of_its_two_distances() {
        let round = rifle_round();
        let bullet = Bullet::shot(&round, 40.0, Vec3::ZERO, Vec3::new(800.0, 0.0, 0.0), GameTime(5));
        let Falloff { most, least } = bullet.falloff;
        assert!(800.0 > most && most > least && least > 0.0, "{most} {least}");
        let at_50 = bullet.stretch.velocity(Vec3::ZERO, 0.0644).x;
        assert!((at_50 - most).abs() < 5.0, "{at_50} {most}");
    }

    /// A wall across x, and how many of its sides were marked with what.
    struct Wall {
        at: f32,
        surface: Surface,
        seed: u32,
        marks: Vec<Mark>,
    }

    impl Match for Wall {
        type Thing = ();

        fn meets(&mut self, _: &Bullet, look: &Look) -> Option<Met<()>> {
            let away = (self.at - look.from.x) / look.direction.x;
            let normal = Vec3::new(-1.0, 0.0, 0.0);
            (0.0..look.length).contains(&away).then(|| Met { point: look.from + look.direction * away, normal, thing: () })
        }
        fn takes_hits(&self, (): ()) -> bool {
            false
        }
        fn holds(&mut self, _: Vec3) -> bool {
            true
        }
        fn strikes(&mut self, _: &Bullet, (): ()) -> Surface {
            self.surface
        }
        fn hits(&mut self, _: &mut Bullet, _: &Met<()>, _: Side) -> bool {
            false
        }
        fn pierced(&mut self, _: &Bullet, (): ()) {}
        fn pushes(&mut self, _: &Bullet, _: &Met<()>, _: Vec3) {}
        fn marks(&mut self, _: &Bullet, _: &Met<()>, _: Vec3, mark: Mark) {
            self.marks.push(mark);
        }
        fn trails(&mut self, _: &Bullet, _: Vec3, _: f32) {}
        fn trail(&self) -> f32 {
            0.5
        }
        fn damage(&mut self) -> f32 {
            40.0
        }
        fn least_damage(&mut self) -> f32 {
            10.0
        }
        fn draw(&mut self) -> f32 {
            draw(&mut self.seed)
        }
        fn wave(&self, angle: f32) -> Wave {
            Wave { sin: angle.sin(), cos: angle.cos() }
        }
    }

    /// A bullet flown for 50 ms at a wall 10 m away.
    fn flown(velocity: Vec3, armour: f32) -> (Bullet, Vec<Mark>) {
        let ricochet = Ricochet { angle: 1.0, chance: 1.0, scatter: 1.0 };
        let mut wall = Wall { at: 10.0, surface: Surface { armour, scatter: 1.0, ricochet, slows: 0.5 }, seed: 7, marks: Vec::new() };
        let mut bullet = Bullet::shot(&rifle_round(), 40.0, Vec3::ZERO, velocity, GameTime(100));
        bullet.fly(&mut wall, &rifle_round(), DOWN, GameTime(150));
        (bullet, wall.marks)
    }

    #[test]
    fn a_wall_is_gone_through_glanced_off_or_the_end() {
        let ahead = Vec3::new(700.0, 0.0, 0.0);
        let (through, marks) = flown(ahead, 1.0);
        assert_eq!((through.turns, through.ricochets, marks), (1, 0, vec![Mark::Enters]));
        assert!(through.position.x > 20.0 && through.pierce < 2.0 && through.damage < 40.0, "{through:?}");

        let (stopped, marks) = flown(ahead, 3.0);
        assert_eq!((stopped.turns, stopped.stretch.velocity, marks), (0, Vec3::ZERO, vec![Mark::Stops]));

        let (glanced, marks) = flown(Vec3::new(250.0, 0.0, 900.0), 3.0);
        assert_eq!((glanced.turns, glanced.ricochets, marks), (1, 1, vec![Mark::Glances]));
        assert!(glanced.velocity.x < 0.0 && glanced.damage == 10.0 && glanced.pierce == 1.0, "{glanced:?}");
    }

    #[test]
    fn a_strong_round_loses_little_in_a_weak_wall() {
        let ricochet = Ricochet { angle: 0.0, chance: 0.0, scatter: 0.0 };
        let wall = |armour| Surface { armour, scatter: 0.0, ricochet, slows: 0.0 };
        assert_eq!((wall(0.0).leaves(0.0), wall(1.0).leaves(2.0), wall(2.0).leaves(2.0)), (1.0, 0.8125, 0.0));
        assert!(wall(3.0).leaves(2.0) < 0.0);
    }
}
