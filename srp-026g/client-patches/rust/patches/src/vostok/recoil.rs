//! What patch 274 (`recoil`) reads and writes of the game: a weapon's
//! `recoil` config as it is made, its recoil calculator (weapon +468h) at a
//! shot and at the weapon's tick, and the run's streak a world saves after
//! the calculator's own fields (the rules: docs/notes/recoil.md).
//! Every value is read here once, typed; the `recoil` crate decides.

use ::recoil::{Aim, Draws, Fired, Gains, Game, GameTime, Keys, Kick, Posture, Range, Shot, Streak};

use game_core::modifiers::{Modifier, Modifiers};

use super::artefact_hunt::RuleReader;
use super::config::ConfigValue;
use super::context::Context;
use super::hook::Thread;
use super::modifiers::KitModifiers;
use super::parse::Reader;
use super::saving::Saving;
use super::second_sight::WeaponId;
use super::world::{floats, read, write_floats};
use crate::raw;

/// A posture's kind (+20h) of a crouch (weapon_core::player_stance 0x2E43B9).
const CROUCH: u32 = 1;

/// The weapon `recoil.loaded` makes, and what its `recoil` table says
/// beyond the game's own keys (a key that is no number: not a number).
pub fn loaded(ctx: &Context<'_>) -> Option<(WeaponId, Keys)> {
    use raw::site::recoil_loaded as site;
    // SAFETY: weapon_core's constructor after the recoil's loader: EBP the
    // weapon's address (identity), ESI its config's `recoil` table, the
    // cook's, alive for the constructor.
    let (weapon, table) = unsafe { (site::weapon(ctx), ConfigValue::read(site::config(ctx)?).ok()?.table().ok()?) };
    let number = |key| table.get(key).ok().flatten().map(|value| value.number().unwrap_or(f32::NAN));
    Some((WeaponId(weapon), Keys {
        compensation_delay: number(c"compensation_delay"),
        recoil_limit: number(c"recoil_limit"),
        side_recoil_limit: number(c"side_recoil_limit"),
        shake_recoil_limit: number(c"shake_recoil_limit"),
        first_shot_recoil_scale: number(c"first_shot_recoil_scale"),
        top_recoil_growth: number(c"top_recoil_growth"),
        top_recoil_growth_limit: number(c"top_recoil_growth_limit"),
        left_recoil_growth: number(c"left_recoil_growth"),
        left_recoil_growth_limit: number(c"left_recoil_growth_limit"),
        right_recoil_growth: number(c"right_recoil_growth"),
        right_recoil_growth_limit: number(c"right_recoil_growth_limit"),
        first_shot_reset_time: number(c"first_shot_reset_time"),
        aimed_recoil_scale: number(c"aimed_recoil_scale"),
        crouch_recoil_scale: number(c"crouch_recoil_scale"),
        kick_time: number(c"kick_time"),
    }))
}

/// A weapon's recoil calculator, alive while the hook that met it runs.
#[derive(Clone, Copy)]
struct Calculator {
    this: raw::RecoilCalculator,
    weapon: raw::Weapon,
}

impl Calculator {
    /// # Safety
    /// `this` is a live weapon's calculator on the hook's thread.
    unsafe fn of(this: raw::RecoilCalculator) -> Option<Calculator> {
        // SAFETY: the caller's; its weapon is the object it lies in.
        Some(Calculator { this, weapon: unsafe { this.weapon() }? })
    }

    fn weapon(&self) -> WeaponId {
        WeaponId(self.weapon.address())
    }

    fn kick(&self) -> Kick {
        // SAFETY: the live weapon's fourteen floats, written by its constructor alone.
        let [left_min, left_max, right_min, right_max, top_min, top_max, shake_min, shake_max, _time_scale, power,
            proportional, integral, derivative, interval_s]: [f32; 14] = unsafe { floats(self.weapon.recoil_parameters()) };
        Kick {
            left: Range { min: left_min, max: left_max },
            right: Range { min: right_min, max: right_max },
            top: Range { min: top_min, max: top_max },
            shake: Range { min: shake_min, max: shake_max },
            power,
            gains: Gains { proportional, integral, derivative },
            interval_s,
        }
    }

    /// Its recoil since its reset, the run at `streak` (the patch's own).
    fn fired(&self, streak: Streak) -> Option<Fired> {
        // SAFETY: the live calculator's own fields.
        unsafe {
            let shot = read(self.this.last_shot());
            (shot != u32::MAX).then(|| Fired {
                shot: GameTime(shot),
                at: floats(self.this.recoil()),
                speed: floats(self.this.speed()),
                error: floats(self.this.error()),
                integral: floats(self.this.integral()),
                streak,
            })
        }
    }

    /// The game's fields of `fired` (its streak is the patch's to keep).
    fn set(&self, fired: Fired) {
        // SAFETY: the live calculator's own fields, the game's thread's to write in its shot and tick.
        unsafe {
            self.this.last_shot().write(fired.shot.0);
            write_floats(self.this.recoil(), fired.at);
            write_floats(self.this.speed(), fired.speed);
            write_floats(self.this.error(), fired.error);
            write_floats(self.this.integral(), fired.integral);
        }
    }

    /// A weapon that has not fired.
    fn forget(&self) {
        self.set(Fired { shot: GameTime::NEVER, at: [0.0; 3], speed: [0.0; 3], error: [0.0; 3], integral: [0.0; 3], streak: Streak::FIRST });
    }
}

/// A shot at `recoil.shot`, the calculator's shot's start.
pub struct Shooting<'t> {
    calculator: Calculator,
    kit: KitModifiers<'t>,
    at: GameTime,
}

impl<'t> Shooting<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<Shooting<'t>> {
        use raw::site::recoil_shot as site;
        // SAFETY: the site's EDI is the firing weapon's calculator, EAX the shot's time; a weapon that fires has a user.
        unsafe {
            let calculator = Calculator::of(site::calculator(ctx)?)?;
            let kit = KitModifiers::of_player(calculator.weapon.user()?, ctx.thread());
            Some(Shooting { calculator, kit, at: GameTime(site::time(ctx)) })
        }
    }

    pub fn weapon(&self) -> WeaponId {
        self.calculator.weapon()
    }

    pub fn kick(&self) -> Kick {
        self.calculator.kick()
    }

    pub fn before(&self, streak: Streak) -> Option<Fired> {
        self.calculator.fired(streak)
    }

    /// The shot: its draws taken from the calculator's generator, the
    /// weapon's aim and its user's posture now.
    pub fn shot(&mut self) -> Shot {
        let weapon = self.calculator.weapon;
        // SAFETY: the live weapon and its calculator: the generator's seed
        // (the shot's to advance), the weapon's last tick, its m_aimed and
        // its clip set's posture.
        unsafe {
            let mut seed = read(self.calculator.this.random());
            let draws = Draws::next(&mut seed);
            self.calculator.this.random().write(seed);
            let ticked = read(weapon.last_tick());
            let crouched = weapon.user_animations().and_then(|clips| clips.posture())
                .is_some_and(|posture| read(posture.kind()) == CROUCH);
            Shot {
                at: self.at,
                ticked: (ticked != u32::MAX).then_some(GameTime(ticked)),
                draws,
                aim: if read(weapon.aimed()) != 0 { Aim::Aimed } else { Aim::Hip },
                posture: if crouched { Posture::Crouched } else { Posture::Standing },
            }
        }
    }

    pub fn finish(self, fired: Fired) {
        self.calculator.set(fired);
    }
}

impl Game for Shooting<'_> {
    fn pow(&self, base: f32, exponent: f32) -> f32 {
        // SAFETY: the game's own power function, two floats in, one out.
        unsafe { raw::engine_pow(base, exponent) }
    }

    fn modified(&self, kick: f32) -> f32 {
        self.kit.applied(Modifier::Recoil, kick)
    }
}

/// A weapon's tick.
pub struct Ticking {
    calculator: Calculator,
    pub from: GameTime,
    pub now: GameTime,
}

impl Ticking {
    /// # Safety
    /// `weapon` is live, on the thread that ticks it, while this is.
    pub(super) unsafe fn of(weapon: raw::Weapon, from: GameTime, now: GameTime) -> Ticking {
        // SAFETY: the caller's.
        Ticking { calculator: Calculator { this: unsafe { weapon.recoil_calculator() }, weapon }, from, now }
    }

    pub fn weapon(&self) -> WeaponId {
        self.calculator.weapon()
    }

    pub fn kick(&self) -> Kick {
        self.calculator.kick()
    }

    pub fn fired(&self, streak: Streak) -> Option<Fired> {
        self.calculator.fired(streak)
    }

    pub fn finish(self, fired: Fired) {
        self.calculator.set(fired);
    }
}

/// Saves a weapon's recoil, its run where `streak` says it is.
pub fn save(ctx: &Context<'_>, streak: impl FnOnce(&Thread, WeaponId) -> Streak) {
    use raw::site::recoil_save as site;
    // SAFETY: serialize's EDI is a live weapon's calculator, ESI the writer of the world.
    unsafe {
        let calculator = site::calculator(ctx).and_then(|this| Calculator::of(this)).expect("recoil: whose");
        let to = Saving::of(site::writer(ctx), c"recoil", ctx.thread());
        to.u32(c"m_random.seed()", read(calculator.this.random()));
        let fired = calculator.fired(streak(ctx.thread(), calculator.weapon()));
        to.time(c"m_time_of_last_shot_in_ms", fired.map_or(GameTime::NEVER, |fired| fired.shot));
        if let Some(fired) = fired {
            to.floats(c"m_recoil", fired.at);
            to.floats(c"m_recoil_speed", fired.speed);
            to.floats(c"m_error", fired.error);
            to.floats(c"m_integral", fired.integral);
            to.u8(c"streak", fired.streak.byte());
        }
    }
}

fn parse(from: &mut Reader<'_>) -> Option<(u32, Option<Fired>)> {
    let (random, shot) = (from.u32()?, GameTime(from.u32()?));
    if shot == GameTime::NEVER {
        return Some((random, None));
    }
    let mut axes = || Some([from.f32()?, from.f32()?, from.f32()?]);
    let (at, speed, error, integral) = (axes()?, axes()?, axes()?, axes()?);
    Some((random, Some(Fired { shot, at, speed, error, integral, streak: Streak::saved(from.u8()?) })))
}

/// Loads a weapon's recoil: whose it is and where in its run it is, if it has fired.
pub fn load(ctx: &Context<'_>) -> Option<(WeaponId, Streak)> {
    use raw::site::recoil_load as site;
    // SAFETY: deserialize's EAX is a live weapon's calculator, ECX the reader of its world.
    unsafe {
        let calculator = site::calculator(ctx).and_then(|this| Calculator::of(this)).expect("recoil: whose");
        let (random, fired) = RuleReader::from_raw(ctx.thread(), site::reader(ctx)).parse(parse).expect("recoil: a world that ends in a recoil");
        calculator.this.random().write(random);
        match fired {
            Some(fired) => calculator.set(fired),
            None => calculator.forget(),
        }
        fired.map(|fired| (calculator.weapon(), fired.streak))
    }
}

/// The weapon has not fired since.
///
/// # Safety
/// As [`Ticking::of`].
pub(super) unsafe fn forget(weapon: raw::Weapon) {
    // SAFETY: the caller's.
    Calculator { this: unsafe { weapon.recoil_calculator() }, weapon }.forget();
}

/// The same, asked by the game.
pub fn reset(ctx: &Context<'_>) {
    // SAFETY: reset's EAX is a live weapon's calculator.
    unsafe { raw::site::recoil_reset::calculator(ctx).and_then(|this| Calculator::of(this)) }.expect("recoil: whose").forget();
}
