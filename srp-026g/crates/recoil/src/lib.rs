//! A weapon's recoil: the kick of each shot and its way back (client patch
//! 274; the rules: `docs/notes/recoil.md`).
//!
//! The game's own rule (0.26g `recoil_calculator`: the shot 0x331C50, the
//! tick 0x331A50, its controller 0x3321E0) with two things changed and a
//! weapon's own [`Tuning`] over it:
//! - a shot's kick arrives whole, whenever in a tick the shot falls (the
//!   game ran it only from the tick that handled the shot to the shot's
//!   time plus the shot interval, and so lost up to a tick of it);
//! - the way back starts [`Tuning::delay_ms`] after the weapon could have
//!   fired again, not in what is left of a tick after a kick has arrived
//!   (which held most automatic weapons at a few degrees of climb).
//!
//! No pointer into the game, no static, no allocation: the client patch
//! and the match server's bots run this same code.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

pub mod pattern;

/// A unit of top kick in the config's numbers (0xA707C8): a unit is the
/// whole look range up.
pub const TOP_PER_UNIT: f32 = 63.735;
/// The same of the side kick (0xA707C4).
pub const SIDE_PER_UNIT: f32 = 21.48;

/// Simulation milliseconds: the game's u32 clock (a weapon's last tick, a
/// shot's time), wrapping. Its arithmetic is here alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct GameTime(pub u32);

impl GameTime {
    pub const fn after(self, ms: u32) -> GameTime {
        GameTime(self.0.wrapping_add(ms))
    }

    /// Milliseconds from `earlier` to this, negative when this is the
    /// earlier one.
    pub const fn since(self, earlier: GameTime) -> i32 {
        self.0.wrapping_sub(earlier.0) as i32
    }

    fn later(self, other: GameTime) -> GameTime {
        if self.since(other) >= 0 { self } else { other }
    }
}

/// The three kicks of a shot, each run the same way: across (right is
/// positive), up, and the hip's camera shake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Side,
    Top,
    Shake,
}

impl Axis {
    pub const ALL: [Axis; 3] = [Axis::Side, Axis::Top, Axis::Shake];

    fn clamp(self, value: f32) -> f32 {
        match self {
            Axis::Side | Axis::Top => value.clamp(-1.0, 1.0),
            Axis::Shake => value.clamp(0.0, 1.0),
        }
    }
}

/// A value of each [`Axis`], in its order.
pub type Axes = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub min: f32,
    pub max: f32,
}

impl Range {
    /// Its value at `draw` of the way from its least to its most.
    pub fn at(self, draw: f32) -> f32 {
        self.min + (self.max - self.min) * draw
    }
}

/// The controller's gains (`compensation_proportional_gain`,
/// `_integral_gain`, `_derivational_gain`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gains {
    pub proportional: f32,
    pub integral: f32,
    pub derivative: f32,
}

/// A weapon's `recoil` block as the game loads it (0x331840): the kicks in
/// units (the config's numbers over [`SIDE_PER_UNIT`] and [`TOP_PER_UNIT`];
/// the shake's as they are).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kick {
    pub left: Range,
    pub right: Range,
    pub top: Range,
    pub shake: Range,
    /// `recoil_power`: a kick is times `1 - x^power`, x the kick so far
    /// over its axis's [`Limit`].
    pub power: f32,
    pub gains: Gains,
    /// 60 / `rounds_per_minute`, seconds.
    pub interval_s: f32,
}

/// A weapon's `recoil` block and rate of fire as its config has them (the
/// kicks in the config's numbers).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    pub left: Range,
    pub right: Range,
    pub top: Range,
    pub shake: Range,
    pub power: f32,
    pub gains: Gains,
    pub rounds_per_minute: f32,
}

impl Kick {
    /// `config` as the game's loader takes it (0x331840).
    pub fn loaded(config: Config) -> Kick {
        let over = |range: Range, unit: f32| Range { min: range.min / unit, max: range.max / unit };
        Kick {
            left: over(config.left, SIDE_PER_UNIT),
            right: over(config.right, SIDE_PER_UNIT),
            top: over(config.top, TOP_PER_UNIT),
            shake: config.shake,
            power: config.power,
            gains: config.gains,
            interval_s: 60.0 / config.rounds_per_minute,
        }
    }
}

/// What a weapon's `recoil` block may say beyond the game's own keys, as
/// its config has it (`None`: the key is not there).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Keys {
    /// `compensation_delay`, seconds.
    pub compensation_delay: Option<f32>,
    /// `recoil_limit`, in the top kick's numbers.
    pub recoil_limit: Option<f32>,
    /// `side_recoil_limit`, in the side kick's numbers.
    pub side_recoil_limit: Option<f32>,
    /// `shake_recoil_limit`, in the shake's numbers.
    pub shake_recoil_limit: Option<f32>,
    /// `first_shot_recoil_scale`.
    pub first_shot_recoil_scale: Option<f32>,
    /// `top_recoil_growth`, `top_recoil_growth_limit`.
    pub top_recoil_growth: Option<f32>,
    pub top_recoil_growth_limit: Option<f32>,
    /// `left_recoil_growth`, `left_recoil_growth_limit`.
    pub left_recoil_growth: Option<f32>,
    pub left_recoil_growth_limit: Option<f32>,
    /// `right_recoil_growth`, `right_recoil_growth_limit`.
    pub right_recoil_growth: Option<f32>,
    pub right_recoil_growth_limit: Option<f32>,
    /// `first_shot_reset_time`, seconds.
    pub first_shot_reset_time: Option<f32>,
    /// `aimed_recoil_scale`.
    pub aimed_recoil_scale: Option<f32>,
    /// `crouch_recoil_scale`.
    pub crouch_recoil_scale: Option<f32>,
    /// `kick_time`, seconds.
    pub kick_time: Option<f32>,
}

/// A key of [`Keys`] whose value cannot be one (not a number; negative but
/// for a growth; a growth's limit without a growth).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvalidKey {
    CompensationDelay,
    RecoilLimit,
    SideRecoilLimit,
    ShakeRecoilLimit,
    FirstShotRecoilScale,
    TopRecoilGrowth,
    TopRecoilGrowthLimit,
    LeftRecoilGrowth,
    LeftRecoilGrowthLimit,
    RightRecoilGrowth,
    RightRecoilGrowthLimit,
    FirstShotResetTime,
    AimedRecoilScale,
    CrouchRecoilScale,
    KickTime,
}

impl InvalidKey {
    pub const fn name(self) -> &'static str {
        match self {
            InvalidKey::CompensationDelay => "compensation_delay",
            InvalidKey::RecoilLimit => "recoil_limit",
            InvalidKey::SideRecoilLimit => "side_recoil_limit",
            InvalidKey::ShakeRecoilLimit => "shake_recoil_limit",
            InvalidKey::FirstShotRecoilScale => "first_shot_recoil_scale",
            InvalidKey::TopRecoilGrowth => "top_recoil_growth",
            InvalidKey::TopRecoilGrowthLimit => "top_recoil_growth_limit",
            InvalidKey::LeftRecoilGrowth => "left_recoil_growth",
            InvalidKey::LeftRecoilGrowthLimit => "left_recoil_growth_limit",
            InvalidKey::RightRecoilGrowth => "right_recoil_growth",
            InvalidKey::RightRecoilGrowthLimit => "right_recoil_growth_limit",
            InvalidKey::FirstShotResetTime => "first_shot_reset_time",
            InvalidKey::AimedRecoilScale => "aimed_recoil_scale",
            InvalidKey::CrouchRecoilScale => "crouch_recoil_scale",
            InvalidKey::KickTime => "kick_time",
        }
    }
}

/// An axis's taper: how far along it a kick has shrunk to nothing. Either
/// way the axis stops at its clip's range ([`Axis::clamp`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Limit {
    /// A kick is times `1 - x^power`, x how far the axis is over this many
    /// units (more than 0), at most 1. Above 1 (the clip's range) a kick
    /// shrinks less, and never to nothing.
    Tapers(f32),
    /// Every kick whole (a config's 0).
    Off,
}

impl Limit {
    /// What is left of a kick with the axis `so_far` along.
    fn left_of_kick(self, so_far: f32, power: f32, game: &impl Game) -> f32 {
        match self {
            Limit::Tapers(units) => 1.0 - game.pow((so_far / units).min(1.0), power),
            Limit::Off => 1.0,
        }
    }
}

/// How a run's kicks grow (or shrink) on an axis: its shot n (0 the first)
/// draws times `first_shot_scale + n × per_shot` (`per_shot` not 0), stopped
/// at `limit` (growing: never above it, shrinking: never below; none: not
/// stopped), and never below 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Growth {
    pub per_shot: f32,
    pub limit: Option<f32>,
}

impl Growth {
    fn at(self, first_shot_scale: f32, streak: Streak) -> f32 {
        let grown = first_shot_scale + f32::from(streak.0) * self.per_shot;
        let stopped = match self.limit {
            None => grown,
            Some(limit) if self.per_shot > 0.0 => grown.min(limit),
            Some(limit) => grown.max(limit),
        };
        stopped.max(0.0)
    }
}

/// Each drawn kick's growth over a run (the shake has none).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Growths {
    pub top: Option<Growth>,
    pub left: Option<Growth>,
    pub right: Option<Growth>,
}

/// Where in its run a shot is: 0 a run's first (the first since the
/// weapon's reset, or one [`Tuning::first_shot_after_ms`] or more after the
/// one before it), n the n-th after that. A world saves it as a byte (exe
/// patch 274 after the recoil's own fields): it stops at 255.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Streak(u8);

impl Streak {
    pub const FIRST: Streak = Streak(0);

    /// The streak a world saved (every byte is one).
    pub const fn saved(byte: u8) -> Streak {
        Streak(byte)
    }

    /// Its byte in a world.
    pub const fn byte(self) -> u8 {
        self.0
    }

    fn next(self) -> Streak {
        Streak(self.0.saturating_add(1))
    }
}

/// How long a kick takes to arrive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KickTime {
    /// The shot interval (the game's own).
    Interval,
    Ms(u32),
}

/// A weapon's own values over the game's rule. [`Tuning::STOCK`] is a
/// weapon whose config says none of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// From the moment the weapon could have fired again to the start of
    /// the way back.
    pub delay_ms: u32,
    /// The top kick's against the climb (the game's own: 1 unit, the whole
    /// look range).
    pub top_limit: Limit,
    /// The side kick's against how far across the view is (the game's own:
    /// 1 unit).
    pub side_limit: Limit,
    /// The shake's against the shake so far (the game's own: 1).
    pub shake_limit: Limit,
    /// A shot this long after the one before it (or the first since the
    /// weapon was reset) starts a run ([`Streak`]); see [`Tuning::run_scale`].
    pub first_shot_after_ms: u32,
    pub first_shot_scale: f32,
    /// None on an axis: the game's own, a run's first times
    /// `first_shot_scale`, every other times 1.
    pub growth: Growths,
    pub aimed_scale: f32,
    pub crouch_scale: f32,
    pub kick_time: KickTime,
}

fn ms_of(seconds: f32) -> u32 {
    let ms = seconds * 1000.0;
    let whole = ms as u32;
    if (whole as f32) < ms { whole + 1 } else { whole }
}

impl Tuning {
    pub const STOCK: Tuning = Tuning {
        delay_ms: 50,
        top_limit: Limit::Tapers(1.0),
        side_limit: Limit::Tapers(1.0),
        shake_limit: Limit::Tapers(1.0),
        first_shot_after_ms: 300,
        first_shot_scale: 1.0,
        growth: Growths { top: None, left: None, right: None },
        aimed_scale: 1.0,
        crouch_scale: 1.0,
        kick_time: KickTime::Interval,
    };

    /// The tuning `keys` say, each key not there as [`Tuning::STOCK`] has it.
    pub fn parse(keys: Keys) -> Result<Tuning, InvalidKey> {
        // seconds and scales: zero or more; a limit: more than zero, or 0 for none
        let amount = |value: Option<f32>, key| match value {
            Some(value) if value.is_finite() && value >= 0.0 => Ok(Some(value)),
            Some(_) => Err(key),
            None => Ok(None),
        };
        let stock = Tuning::STOCK;
        let limit = |value, key, unit: f32, stock| match amount(value, key)? {
            Some(0.0) => Ok(Limit::Off),
            Some(limit) if limit / unit > 0.0 => Ok(Limit::Tapers(limit / unit)),
            Some(_) => Err(key),
            None => Ok(stock),
        };
        // a growth and its limit: any number; 0 (or none) no growth, and then no limit
        let number = |value: Option<f32>, key| match value {
            Some(value) if value.is_finite() => Ok(Some(value)),
            Some(_) => Err(key),
            None => Ok(None),
        };
        let growth = |per_shot, key, limit, limit_key| match (number(per_shot, key)?, number(limit, limit_key)?) {
            (Some(per_shot), limit) if per_shot != 0.0 => Ok(Some(Growth { per_shot, limit })),
            (_, Some(_)) => Err(limit_key),
            (_, None) => Ok(None),
        };
        Ok(Tuning {
            delay_ms: amount(keys.compensation_delay, InvalidKey::CompensationDelay)?.map_or(stock.delay_ms, ms_of),
            top_limit: limit(keys.recoil_limit, InvalidKey::RecoilLimit, TOP_PER_UNIT, stock.top_limit)?,
            side_limit: limit(keys.side_recoil_limit, InvalidKey::SideRecoilLimit, SIDE_PER_UNIT, stock.side_limit)?,
            shake_limit: limit(keys.shake_recoil_limit, InvalidKey::ShakeRecoilLimit, 1.0, stock.shake_limit)?,
            first_shot_after_ms: amount(keys.first_shot_reset_time, InvalidKey::FirstShotResetTime)?
                .map_or(stock.first_shot_after_ms, ms_of),
            first_shot_scale: amount(keys.first_shot_recoil_scale, InvalidKey::FirstShotRecoilScale)?
                .unwrap_or(stock.first_shot_scale),
            growth: Growths {
                top: growth(keys.top_recoil_growth, InvalidKey::TopRecoilGrowth, keys.top_recoil_growth_limit,
                    InvalidKey::TopRecoilGrowthLimit)?,
                left: growth(keys.left_recoil_growth, InvalidKey::LeftRecoilGrowth, keys.left_recoil_growth_limit,
                    InvalidKey::LeftRecoilGrowthLimit)?,
                right: growth(keys.right_recoil_growth, InvalidKey::RightRecoilGrowth, keys.right_recoil_growth_limit,
                    InvalidKey::RightRecoilGrowthLimit)?,
            },
            aimed_scale: amount(keys.aimed_recoil_scale, InvalidKey::AimedRecoilScale)?.unwrap_or(stock.aimed_scale),
            crouch_scale: amount(keys.crouch_recoil_scale, InvalidKey::CrouchRecoilScale)?.unwrap_or(stock.crouch_scale),
            kick_time: amount(keys.kick_time, InvalidKey::KickTime)?.map_or(stock.kick_time, |s| KickTime::Ms(ms_of(s))),
        })
    }

    /// A drawn kick, times, for where in its run the shot is: with `growth`,
    /// [`Growth`]'s ramp from `first_shot_scale`; without (the game's own),
    /// a run's first `first_shot_scale`, every other 1.
    pub fn run_scale(&self, growth: Option<Growth>, streak: Streak) -> f32 {
        match (growth, streak) {
            (None, Streak::FIRST) => self.first_shot_scale,
            (None, _) => 1.0,
            (Some(growth), streak) => growth.at(self.first_shot_scale, streak),
        }
    }
}

/// A weapon's recoil rule.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weapon {
    pub kick: Kick,
    pub tuning: Tuning,
}

impl Weapon {
    /// The shot interval, whole milliseconds up (as the game's tick took it).
    fn interval_ms(&self) -> u32 {
        ms_of(self.kick.interval_s)
    }

    fn kick_ms(&self) -> u32 {
        match self.tuning.kick_time {
            KickTime::Interval => self.interval_ms(),
            KickTime::Ms(ms) => ms,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aim {
    Hip,
    Aimed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Posture {
    Standing,
    Crouched,
}

/// A shot's four draws, each in [0, 1), in the game's order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draws {
    pub right: f32,
    pub left: f32,
    pub top: f32,
    pub shake: f32,
}

impl Draws {
    /// Every range's middle.
    pub const MIDDLE: Draws = Draws { right: 0.5, left: 0.5, top: 0.5, shake: 0.5 };

    /// The next four of the recoil's own generator `seed` (the game's:
    /// `seed * 0x8088405 + 1`, its top 20 bits a draw).
    pub fn next(seed: &mut u32) -> Draws {
        let [right, left] = Self::pair(seed);
        let [top, shake] = Self::pair(seed);
        Draws { right, left, top, shake }
    }

    /// The pattern controller takes just the angle and radius.
    pub fn pair(seed: &mut u32) -> [f32; 2] {
        let mut draw = || {
            *seed = seed.wrapping_mul(0x0808_8405).wrapping_add(1);
            (*seed >> 12) as f32 * (1.0 / 1_048_576.0)
        };
        [draw(), draw()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    /// The shot's own time (its clip's event, inside a tick).
    pub at: GameTime,
    /// The weapon's last tick: the recoil is run up to there. `None` for a
    /// weapon not ticked since its spawn.
    pub ticked: Option<GameTime>,
    pub draws: Draws,
    pub aim: Aim,
    pub posture: Posture,
}

/// What a shot asks of the game it is fired in.
pub trait Game {
    fn pow(&self, base: f32, exponent: f32) -> f32;
    /// `kick` as the shooter's kit changes it (the game's modifier 18).
    fn modified(&self, kick: f32) -> f32;
}

/// The recoil of a weapon fired since it was last reset (taken in hand,
/// reloaded): what a world saves of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fired {
    /// The last shot.
    pub shot: GameTime,
    pub at: Axes,
    /// A second: a kick on its way, or the way back.
    pub speed: Axes,
    /// The controller's last error and its integral.
    pub error: Axes,
    pub integral: Axes,
    /// Where in its run the last shot was.
    pub streak: Streak,
}

impl Fired {
    /// Where the kick on its way ends, the recoil run up to `ticked`.
    fn heading(&self, weapon: &Weapon, ticked: GameTime) -> Axes {
        let left = self.shot.after(weapon.kick_ms()).since(ticked).max(0) as f32 * 0.001;
        core::array::from_fn(|axis| self.at[axis] + self.speed[axis] * left)
    }

    /// The weapon's tick from `from` to `now`.
    pub fn tick(&mut self, weapon: &Weapon, from: GameTime, now: GameTime) {
        let dt = now.since(from).max(0);
        let arrived = self.shot.after(weapon.kick_ms());
        let back = arrived.later(self.shot.after(weapon.interval_ms()).after(weapon.tuning.delay_ms));
        let kick = arrived.since(from).clamp(0, dt);
        let rest = now.since(from.later(back)).clamp(0, dt);
        let (kick_s, rest_s) = (kick as f32 * 0.001, rest as f32 * 0.001);
        let gains = weapon.kick.gains;
        for axis in Axis::ALL {
            let i = axis as usize;
            self.at[i] += self.speed[i] * kick_s;
            if kick < dt {
                self.speed[i] = 0.0;
            }
            if rest > 0 {
                let error = self.at[i];
                self.integral[i] += error * rest_s;
                let derivative = (error - self.error[i]) / rest_s;
                self.error[i] = error;
                self.speed[i] =
                    -(gains.proportional * error + gains.integral * self.integral[i] + gains.derivative * derivative);
                self.at[i] += self.speed[i] * rest_s;
            }
            self.at[i] = axis.clamp(self.at[i]);
        }
    }

    /// A downward pitch turn `turn` (negative) takes the climb first
    /// (0x2E0FB0): what is left of the turn.
    pub fn turned(&mut self, turn: f32) -> f32 {
        let top = Axis::Top as usize;
        if turn >= 0.0 || self.at[top] <= 0.0 {
            return turn;
        }
        let taken = (-turn).min(self.at[top]);
        self.at[top] -= taken;
        turn + taken
    }
}

/// `shot` of a weapon whose recoil was `before` (`None`: not fired since
/// its reset).
pub fn shot(before: Option<Fired>, weapon: &Weapon, shot: &Shot, game: &impl Game) -> Fired {
    let ticked = shot.ticked.unwrap_or(shot.at);
    let tuning = &weapon.tuning;
    let streak = match before {
        Some(fired) if shot.at.since(fired.shot) < tuning.first_shot_after_ms as i32 => fired.streak.next(),
        _ => Streak::FIRST,
    };
    // a kick's scale with `run` its run's (the game's order of the factors)
    let scaled = |run: f32| {
        run * match shot.aim {
            Aim::Hip => 1.0,
            Aim::Aimed => tuning.aimed_scale,
        } * match shot.posture {
            Posture::Standing => 1.0,
            Posture::Crouched => tuning.crouch_scale,
        }
    };
    let (growth, run) = (tuning.growth, tuning.run_scale(None, streak));
    let at = before.map_or([0.0; 3], |fired| fired.at);
    let heading = before.map_or([0.0; 3], |fired| fired.heading(weapon, ticked));
    let kick = &weapon.kick;
    let target: Axes = core::array::from_fn(|i| {
        let axis = Axis::ALL[i];
        let (right, left) = (kick.right.at(shot.draws.right), kick.left.at(shot.draws.left));
        let (drawn, scale, so_far, limit) = match axis {
            Axis::Side if growth.left.is_none() && growth.right.is_none() => {
                (right - left, scaled(run), heading[i].abs(), tuning.side_limit)
            }
            Axis::Side => {
                let (right, left) = (right * tuning.run_scale(growth.right, streak), left * tuning.run_scale(growth.left, streak));
                (right - left, scaled(1.0), heading[i].abs(), tuning.side_limit)
            }
            Axis::Top => (kick.top.at(shot.draws.top), scaled(tuning.run_scale(growth.top, streak)), heading[i].max(0.0), tuning.top_limit),
            Axis::Shake => (kick.shake.at(shot.draws.shake), scaled(run), heading[i], tuning.shake_limit),
        };
        let shrunk = drawn * limit.left_of_kick(so_far, kick.power, game);
        axis.clamp(heading[i] + game.modified(shrunk * scale))
    });
    let left = shot.at.after(weapon.kick_ms()).since(ticked);
    let (at, speed) = if left > 0 {
        (at, core::array::from_fn(|i| (target[i] - at[i]) / (left as f32 * 0.001)))
    } else {
        (target, [0.0; 3])
    };
    Fired { shot: shot.at, at, speed, error: [0.0; 3], integral: [0.0; 3], streak }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Plain;
    impl Game for Plain {
        fn pow(&self, base: f32, exponent: f32) -> f32 {
            base.powf(exponent)
        }
        fn modified(&self, kick: f32) -> f32 {
            kick
        }
    }

    const TICK: u32 = 50;

    fn weapon(rpm: f32, tuning: Tuning) -> Weapon {
        let same = |value: f32| Range { min: value, max: value };
        Weapon {
            kick: Kick {
                left: same(1.5 / SIDE_PER_UNIT),
                right: same(1.5 / SIDE_PER_UNIT),
                top: same(2.0 / TOP_PER_UNIT),
                shake: same(0.0),
                power: 0.8,
                gains: Gains { proportional: 5.0, integral: 10.0, derivative: 0.0 },
                interval_s: 60.0 / rpm,
            },
            tuning,
        }
    }

    /// `shots` with the trigger held from 0, each handled in the tick its
    /// time falls in (after the weapon's own tick), then `after` ms more:
    /// the climb when each shot is fired, and the recoil at the end.
    fn burst(weapon: &Weapon, shots: u32, after: u32, hold: (Aim, Posture)) -> (Vec<f32>, Option<Fired>) {
        let interval = weapon.kick.interval_s * 1000.0;
        let (mut recoil, mut climbs, mut fired) = (None::<Fired>, Vec::new(), 0);
        let end = ((shots - 1) as f32 * interval) as u32 + after;
        for now in (0..=end.next_multiple_of(TICK)).step_by(TICK as usize) {
            if let (Some(recoil), true) = (recoil.as_mut(), now > 0) {
                recoil.tick(weapon, GameTime(now - TICK), GameTime(now));
            }
            while fired < shots && fired as f32 * interval <= now as f32 {
                climbs.push(recoil.map_or(0.0, |fired| fired.heading(weapon, GameTime(now))[1]));
                let at = GameTime((fired as f32 * interval) as u32);
                let this = Shot { at, ticked: Some(GameTime(now)), draws: Draws::MIDDLE, aim: hold.0, posture: hold.1 };
                recoil = Some(shot(recoil, weapon, &this, &Plain));
                fired += 1;
            }
        }
        (climbs, recoil)
    }

    const HIP: (Aim, Posture) = (Aim::Hip, Posture::Standing);

    #[test]
    fn every_kick_arrives_whole_at_any_rate_of_fire() {
        // the same kicks, so the same climb shot by shot, whether the shots fall on ticks (600) or not
        let on_ticks = burst(&weapon(600.0, Tuning::STOCK), 20, 0, HIP).0;
        for rpm in [650.0, 750.0, 900.0] {
            let climbs = burst(&weapon(rpm, Tuning::STOCK), 20, 0, HIP).0;
            for (shot, (a, b)) in on_ticks.iter().zip(&climbs).enumerate() {
                assert!((a - b).abs() < 1e-4, "{rpm} rpm, shot {shot}: {a} and {b}");
            }
        }
    }

    #[test]
    fn a_held_trigger_climbs_shot_by_shot_and_the_way_back_waits() {
        let weapon = weapon(650.0, Tuning::STOCK);
        let (climbs, _) = burst(&weapon, 30, 0, HIP);
        assert!(climbs.windows(2).all(|pair| pair[1] > pair[0]), "{climbs:?}");
        // 2.0 a shot, shrinking with the climb: over 25 degrees of the config's by the 30th
        assert!(climbs[29] * TOP_PER_UNIT > 25.0, "{}", climbs[29] * TOP_PER_UNIT);

        // 600 a minute: the last of five shots at 400 ms, its kick in at 500, the way back from 550
        let weapon = super::tests::weapon(600.0, Tuning::STOCK);
        let top = |after| burst(&weapon, 5, after, HIP).1.unwrap().at[1];
        let (arrived, waited, started, back) = (top(100), top(150), top(200), top(1500));
        assert_eq!(arrived, waited, "nothing moves between the kick's end and the delay's");
        assert!(started < waited);
        assert!(back.abs() < arrived * 0.05, "{back} of {arrived}");
    }

    #[test]
    fn a_limit_is_where_the_climb_stops() {
        let limit = 10.0;
        let tuning = Tuning::parse(Keys { recoil_limit: Some(limit), ..Keys::default() }).unwrap();
        let (climbs, _) = burst(&weapon(650.0, tuning), 30, 0, HIP);
        let last = climbs[29] * TOP_PER_UNIT;
        assert!(last > 0.8 * limit && last <= limit, "{last}");
    }

    #[test]
    fn a_limit_on_either_axis_is_where_its_kick_has_shrunk_to_nothing() {
        // 10 a shot to the right, 2 up, each kick in at once: where the 30th leaves the view
        let drift = |keys: Keys| {
            let mut weapon = weapon(650.0, Tuning::parse(Keys { kick_time: Some(0.0), ..keys }).unwrap());
            weapon.kick.right = Range { min: 10.0 / SIDE_PER_UNIT, max: 10.0 / SIDE_PER_UNIT };
            weapon.kick.left = Range { min: 0.0, max: 0.0 };
            let at = burst(&weapon, 30, 0, HIP).1.unwrap().at;
            (at[0] * SIDE_PER_UNIT, at[1] * TOP_PER_UNIT)
        };
        let (side, top) = drift(Keys::default());
        assert!(side > 15.0 && side < SIDE_PER_UNIT, "{side}");
        // a side limit under the clip's range: the side stops there
        let (short, _) = drift(Keys { side_recoil_limit: Some(15.0), ..Keys::default() });
        assert!(short > 0.8 * 15.0 && short <= 15.0, "{short}");
        // limits over the clip's range: each kick shrinks less, and the clip's range still stops the view
        let over = Keys { side_recoil_limit: Some(4.0 * SIDE_PER_UNIT), recoil_limit: Some(4.0 * TOP_PER_UNIT), ..Keys::default() };
        let (wide, high) = drift(over);
        assert_eq!(wide, SIDE_PER_UNIT);
        assert!(high > top && high <= TOP_PER_UNIT, "{high} and {top}");
        // none: every kick whole, 2 a shot up to the clip's range
        let (_, unlimited) = drift(Keys { recoil_limit: Some(0.0), ..Keys::default() });
        assert!((unlimited - 60.0).abs() < 1e-3, "{unlimited}");
    }

    #[test]
    fn the_first_shot_the_aim_and_the_crouch_scale_the_kick() {
        let keys = Keys {
            first_shot_recoil_scale: Some(2.0),
            first_shot_reset_time: Some(0.2),
            aimed_recoil_scale: Some(0.5),
            crouch_recoil_scale: Some(0.8),
            ..Keys::default()
        };
        let weapon = weapon(600.0, Tuning::parse(keys).unwrap());
        let unit = 2.0 / TOP_PER_UNIT;
        let second = |hold| burst(&weapon, 2, 0, hold).0[1];
        assert!((second(HIP) - 2.0 * unit).abs() < 1e-6);
        assert!((second((Aim::Aimed, Posture::Standing)) - unit).abs() < 1e-6);
        assert!((second((Aim::Aimed, Posture::Crouched)) - 0.8 * unit).abs() < 1e-6);

        // a shot 200 ms after the last is a first shot again; one sooner is not
        let fired = burst(&weapon, 1, 0, HIP).1;
        let kick_of = |ms| {
            let this = Shot {
                at: GameTime(ms), ticked: Some(GameTime(ms)), draws: Draws::MIDDLE, aim: Aim::Hip, posture: Posture::Standing,
            };
            let mut before = fired.unwrap();
            before.tick(&weapon, GameTime(0), GameTime(ms));
            let after = shot(Some(before), &weapon, &this, &Plain);
            after.heading(&weapon, GameTime(ms))[1] - before.at[1]
        };
        assert!(kick_of(200) > 1.5 * kick_of(150), "{} and {}", kick_of(200), kick_of(150));
    }

    #[test]
    fn a_run_grows_its_kicks_and_a_pause_starts_another() {
        // 2 up a shot, whole (no limit), at once: each kick is the climb's step
        let keys = Keys {
            recoil_limit: Some(0.0), kick_time: Some(0.0), top_recoil_growth: Some(0.5), top_recoil_growth_limit: Some(2.0),
            first_shot_recoil_scale: Some(0.5), ..Keys::default()
        };
        let weapon = weapon(600.0, Tuning::parse(keys).unwrap());
        let (climbs, fired) = burst(&weapon, 6, 0, HIP);
        let steps: Vec<f32> = climbs.windows(2).map(|pair| (pair[1] - pair[0]) * TOP_PER_UNIT / 2.0).collect();
        for (step, want) in steps.iter().zip([0.5, 1.0, 1.5, 2.0, 2.0]) {
            assert!((step - want).abs() < 1e-4, "{steps:?}");
        }
        let fired = fired.unwrap();
        assert_eq!(fired.streak, Streak::saved(5));
        // a shot a reset time after the last: a run's first again
        let mut rested = fired;
        rested.tick(&weapon, GameTime(500), GameTime(800));
        let this = Shot { at: GameTime(800), ticked: Some(GameTime(800)), draws: Draws::MIDDLE, aim: Aim::Hip, posture: Posture::Standing };
        assert_eq!(shot(Some(rested), &weapon, &this, &Plain).streak, Streak::FIRST);
        // a shrinking ramp stops at its limit, and never below 0
        let shrinking = |limit| Growth { per_shot: -0.25, limit };
        let ramp = |growth| [0, 1, 2, 5, 9].map(|n| weapon.tuning.run_scale(Some(growth), Streak::saved(n)));
        assert_eq!(ramp(shrinking(Some(0.25))), [0.5, 0.25, 0.25, 0.25, 0.25]);
        assert_eq!(ramp(shrinking(None)), [0.5, 0.25, 0.0, 0.0, 0.0]);
        // no growth (or 0): the first times its scale, every other 1; a limit without one is no value
        let first_only = Tuning::parse(Keys { first_shot_recoil_scale: Some(2.0), left_recoil_growth: Some(0.0),
            ..Keys::default() }).unwrap();
        assert_eq!((first_only.run_scale(None, Streak::FIRST), first_only.run_scale(None, Streak::saved(200))), (2.0, 1.0));
        assert_eq!(first_only.growth, Growths::default());
        assert_eq!(Tuning::parse(Keys { right_recoil_growth_limit: Some(2.0), ..Keys::default() }),
            Err(InvalidKey::RightRecoilGrowthLimit));
        // the side: right times its ramp, less left times its own
        let sided = Keys { kick_time: Some(0.0), right_recoil_growth: Some(1.0), ..Keys::default() };
        let mut drifting = super::tests::weapon(600.0, Tuning::parse(sided).unwrap());
        drifting.kick.right = Range { min: 1.0 / SIDE_PER_UNIT, max: 1.0 / SIDE_PER_UNIT };
        drifting.kick.left = Range { min: 0.5 / SIDE_PER_UNIT, max: 0.5 / SIDE_PER_UNIT };
        drifting.tuning.side_limit = Limit::Off;
        let side = burst(&drifting, 3, 0, HIP).1.unwrap().at[0] * SIDE_PER_UNIT;
        // (1 - 0.5) + (2 - 0.5) + (3 - 0.5)
        assert!((side - 4.5).abs() < 1e-4, "{side}");
        assert_eq!(Streak::saved(255).next(), Streak::saved(255));
    }

    #[test]
    fn a_kick_time_is_how_long_a_kick_takes() {
        let tuning = Tuning::parse(Keys { kick_time: Some(0.0), ..Keys::default() }).unwrap();
        let fired = burst(&weapon(600.0, tuning), 1, 0, HIP).1.unwrap();
        assert!((fired.at[1] - 2.0 / TOP_PER_UNIT).abs() < 1e-6);
        assert_eq!(fired.speed, [0.0; 3]);
    }

    #[test]
    fn the_way_back_is_the_games_controller() {
        // A kick of 1, long arrived. By hand: 1 - 0.05 (5 + 10 x 0.05) = 0.725, then
        // 0.725 - 0.05 (5 x 0.725 + 10 x 0.08625) = 0.5006; below 0 by 19 % at most, then back.
        let weapon = weapon(650.0, Tuning::STOCK);
        let mut fired = Fired {
            shot: GameTime(0), at: [0.0, 1.0, 0.0], speed: [0.0; 3], error: [0.0; 3], integral: [0.0; 3], streak: Streak::FIRST,
        };
        fired.tick(&weapon, GameTime(1_000), GameTime(1_050));
        assert!((fired.at[1] - 0.725).abs() < 1e-5, "{}", fired.at[1]);
        fired.tick(&weapon, GameTime(1_050), GameTime(1_100));
        assert!((fired.at[1] - 0.500_6).abs() < 1e-4, "{}", fired.at[1]);
        let mut lowest: f32 = 1.0;
        for now in (1_100..4_000).step_by(TICK as usize) {
            fired.tick(&weapon, GameTime(now), GameTime(now + TICK));
            lowest = lowest.min(fired.at[1]);
        }
        assert!((lowest + 0.194).abs() < 2e-3, "{lowest}");
        assert!(fired.at[1].abs() < 0.02, "{}", fired.at[1]);
    }

    #[test]
    fn a_downward_turn_takes_the_climb_first() {
        let mut fired = burst(&weapon(600.0, Tuning::STOCK), 3, 100, HIP).1.unwrap();
        let climb = fired.at[1];
        assert_eq!(fired.turned(0.01), 0.01);
        assert_eq!(fired.turned(-climb / 2.0), 0.0);
        assert!((fired.turned(-climb) + climb / 2.0).abs() < 1e-6);
        assert_eq!(fired.at[1], 0.0);
    }

    #[test]
    fn a_key_that_cannot_be_a_value_is_refused() {
        assert_eq!(Tuning::parse(Keys::default()), Ok(Tuning::STOCK));
        assert_eq!(Tuning::parse(Keys { recoil_limit: Some(-1.0), ..Keys::default() }), Err(InvalidKey::RecoilLimit));
        let none = Tuning::parse(Keys { shake_recoil_limit: Some(0.0), ..Keys::default() });
        assert_eq!(none, Ok(Tuning { shake_limit: Limit::Off, ..Tuning::STOCK }));
        assert_eq!(
            Tuning::parse(Keys { side_recoil_limit: Some(-1.0), ..Keys::default() }),
            Err(InvalidKey::SideRecoilLimit)
        );
        assert_eq!(Tuning::parse(Keys { kick_time: Some(-1.0), ..Keys::default() }), Err(InvalidKey::KickTime));
        assert_eq!(
            Tuning::parse(Keys { aimed_recoil_scale: Some(f32::NAN), ..Keys::default() }),
            Err(InvalidKey::AimedRecoilScale)
        );
    }

    #[test]
    fn the_draws_are_the_games_generator() {
        let mut seed = 1;
        let draws = Draws::next(&mut seed);
        // 1 * 0x8088405 + 1 = 0x8088406, its top 20 bits 0x8088
        assert_eq!(draws.right, 0x8088 as f32 / 1_048_576.0);
        assert!([draws.left, draws.top, draws.shake].iter().all(|draw| (0.0..1.0).contains(draw)));
    }
}
