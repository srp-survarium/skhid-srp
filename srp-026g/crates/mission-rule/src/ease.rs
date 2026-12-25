//! A man who begins a motion that is drawn for an exact place and heading, and stands a little off them, is eased onto
//! them as it begins ([`Command::Ease`](crate::Command::Ease)): a few centimetres and degrees, evenly over a short time.
//! Farther off than that he plays from where he is.
//!
//! Each game moves the body itself, at the command's tick and the ticks after it: what the rule keeps is where to and
//! since when, and each step is taken from where the body is by then. So a game that goes back, or loads the world in
//! the middle of it, ends where the others do.
//!
//! A command has no room for a whole place, so a spot says each coordinate only within half a metre: it is read right
//! by a man who is still near it, which the server sees to before it commands.

use core::f32::consts::{PI, TAU};

use crate::Place;
use crate::state::State;

/// How long the way onto the place takes.
pub const EASE_MS: u32 = 250;
/// How far off over the ground, metres, a man is still eased (a choice).
pub const EASE_REACH_M: f32 = 0.10;
/// How far off his heading, radians, a man is still eased (a choice): 10 degrees.
pub const EASE_TURN_RAD: f32 = 10.0 * PI / 180.0;
/// Two bodies whose feet are nearer than this over the ground, at about one height, touch: nobody is eased into that.
const TOUCH_M: f32 = 0.6;
const ONE_HEIGHT_M: f32 = 1.8;

/// A coordinate is told in steps of two millimetres within a span far wider than the reach, and read as the nearest
/// such to where the man is.
const COORDINATE_BITS: u32 = 8;
const STEP_M: f32 = 0.002;
/// A heading is told in so many parts of the circle.
const TURN_BITS: u32 = 9;
const TURN_STEP_RAD: f32 = TAU / (1 << TURN_BITS) as f32;

/// The place and the heading onto which a man is eased, as a command carries them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    x: u16,
    z: u16,
    yaw: u16,
}

/// What is left of the way of a man to his spot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Off {
    /// Metres along x and along z.
    pub over: [f32; 2],
    /// Radians, the shorter way round.
    pub turn: f32,
}

/// Where a man stands and looks after one step of his way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eased {
    pub feet: [f32; 3],
    pub yaw: f32,
}

fn nearest_whole(value: f32) -> i32 {
    (if value < 0.0 { value - 0.5 } else { value + 0.5 }) as i32
}

/// Which of the `1 << bits` steps of `step` that repeat without end `value` is nearest to.
fn part(value: f32, step: f32, bits: u32) -> u16 {
    nearest_whole(value / step).rem_euclid(1 << bits) as u16
}

/// How far `told` is from `value`, both in steps of `step`, by the nearest of all that `told` can mean.
fn short_of(told: u16, value: f32, step: f32, bits: u32) -> f32 {
    let span = (1 << bits) as f32 * step;
    let short = (f32::from(told) * step - value) % span;
    match short {
        _ if short > span / 2.0 => short - span,
        _ if short < -span / 2.0 => short + span,
        _ => short,
    }
}

impl Spot {
    pub(crate) const BITS: u32 = 2 * COORDINATE_BITS + TURN_BITS;

    /// The spot with these feet, `x` and `z`, looking along `yaw`.
    pub fn at([x, z]: [f32; 2], yaw: f32) -> Spot {
        let coordinate = |value| part(value, STEP_M, COORDINATE_BITS);
        Spot { x: coordinate(x), z: coordinate(z), yaw: part(yaw, TURN_STEP_RAD, TURN_BITS) }
    }

    /// How a man whose feet are at `feet`, looking along `yaw`, is off the spot. None: farther than he is eased from.
    pub fn off(self, feet: [f32; 3], yaw: f32) -> Option<Off> {
        let over = [(self.x, feet[0]), (self.z, feet[2])].map(|(told, value)| short_of(told, value, STEP_M, COORDINATE_BITS));
        let turn = short_of(self.yaw, yaw, TURN_STEP_RAD, TURN_BITS);
        let within_reach = over[0] * over[0] + over[1] * over[1] <= EASE_REACH_M * EASE_REACH_M;
        (within_reach && turn.abs() <= EASE_TURN_RAD).then_some(Off { over, turn })
    }

    pub(crate) fn bits(self) -> u32 {
        u32::from(self.x) | u32::from(self.z) << COORDINATE_BITS | u32::from(self.yaw) << (2 * COORDINATE_BITS)
    }

    pub(crate) fn of_bits(bits: u32) -> Option<Spot> {
        let at = |shift: u32, width: u32| (bits >> shift & ((1 << width) - 1)) as u16;
        let spot = Spot { x: at(0, COORDINATE_BITS), z: at(COORDINATE_BITS, COORDINATE_BITS), yaw: at(2 * COORDINATE_BITS, TURN_BITS) };
        (bits >> Self::BITS == 0).then_some(spot)
    }
}

/// Whether a way from `from` to `to` leads a body into another: one whose feet are at one of `others` and whom the man
/// comes nearer to than bodies can be.
pub fn runs_into(from: [f32; 3], to: [f32; 2], others: impl IntoIterator<Item = [f32; 3]>) -> bool {
    others.into_iter().any(|other| {
        let apart = |x: f32, z: f32| (other[0] - x) * (other[0] - x) + (other[2] - z) * (other[2] - z);
        let after = apart(to[0], to[1]);
        (other[1] - from[1]).abs() < ONE_HEIGHT_M && after < TOUCH_M * TOUCH_M && after < apart(from[0], from[2])
    })
}

/// How much of what is left of an even way is made by a step of `step_ms`, after which `left_ms` of the way's time
/// remain.
pub fn share(left_ms: u32, step_ms: u32) -> f32 {
    step_ms as f32 / (left_ms + step_ms).max(1) as f32
}

/// A man's way onto his spot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ease {
    pub(crate) to: Spot,
    pub(crate) since: u32,
}

/// Set in the first four bytes of a way that there is.
const IS_ONE: u32 = 1 << 31;

impl Ease {
    pub(crate) const BYTES: usize = 8;

    pub(crate) fn encode(ease: Option<Ease>) -> [u8; Self::BYTES] {
        let mut out = [0; Self::BYTES];
        if let Some(Ease { to, since }) = ease {
            out[..4].copy_from_slice(&(to.bits() | IS_ONE).to_le_bytes());
            out[4..].copy_from_slice(&since.to_le_bytes());
        }
        out
    }

    /// None for bytes that [`encode`](Self::encode) does not write.
    pub(crate) fn decode([a, b, c, d, e, f, g, h]: [u8; Self::BYTES]) -> Option<Option<Ease>> {
        let (to, since) = (u32::from_le_bytes([a, b, c, d]), u32::from_le_bytes([e, f, g, h]));
        match to {
            0 if since == 0 => Some(None),
            _ if to & IS_ONE == 0 => None,
            _ => Some(Some(Ease { to: Spot::of_bits(to & !IS_ONE)?, since })),
        }
    }
}

impl State {
    /// Where the man at `place` stands and looks after the step of `step_ms` that ends at `now`, if he is being eased:
    /// `feet` and `yaw` are his before it. None: he is not, or he has been taken too far off to be.
    pub fn eased(&self, place: Place, now: u32, step_ms: u32, feet: [f32; 3], yaw: f32) -> Option<Eased> {
        let Ease { to, since } = self.eases[usize::from(place.get())]?;
        let into = now.checked_sub(since)?;
        // The last step is the first that reaches the end of the way's time.
        if into >= EASE_MS + step_ms {
            return None;
        }
        let off = to.off(feet, yaw)?;
        let share = share(EASE_MS.saturating_sub(into), step_ms);
        let [x, y, z] = feet;
        Some(Eased { feet: [x + off.over[0] * share, y, z + off.over[1] * share], yaw: yaw + off.turn * share })
    }
}

#[cfg(test)]
mod tests;
