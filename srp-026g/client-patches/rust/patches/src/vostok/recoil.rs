//! What patch 274 (`recoil`) reads and writes of the game: a weapon's
//! `recoil` config as it is made, its recoil calculator (weapon +468h) at a
//! shot and at the weapon's tick, and the run's streak a world saves after
//! the calculator's own fields (the rules: docs/notes/recoil.md).
//! Every value is read here once, typed; the `recoil` crate decides.

use ::recoil::{Aim, Draws, Fired, Gains, Game, GameTime, Keys, Kick, Posture, Range, Shot, Streak};

use super::config::ConfigValue;
use super::context::Context;
use super::medical::kit_modifiers;
use super::second_sight::WeaponId;
use super::world::{floats, read, write_floats};
use crate::raw;

/// The kit's recoil modifier (apply_modifier's index at 0x331D95).
const RECOIL: u32 = 18;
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

    fn view(&self, thread: &super::Thread, at: GameTime) -> (Aim, f32) {
        let w = self.weapon;
        // SAFETY: this is the live calculator's weapon on the simulation
        // thread. Read only the simulated sights and the equipped optic.
        let (progress, sight, factor) = unsafe {
            let sight = super::second_sight::sight_at(thread, w, second_sight::GameTime(at.0));
            let factor = match (sight.map(|v| v.shown()), w.optics()) {
                (Some(second_sight::Sight::Second), _) | (_, None) => read(w.own_fov_factor()),
                (_, Some(optic)) => read(optic.fov_factor()),
            };
            (read(w.aim_progress()), sight, factor)
        };
        let progress = sight.map_or(progress, |v| v.effective_aim(progress));
        if (progress - 1.0).abs() <= 0.00001 {
            (Aim::Aimed, factor.recip())
        } else {
            (Aim::Hip, 1.0)
        }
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

    fn has_fired(&self) -> bool {
        // SAFETY: the live calculator's own field.
        unsafe { read(self.this.last_shot()) != u32::MAX }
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
}

pub(crate) fn sin_cos(angle: f32) -> (f32,f32) {
    // SAFETY: the two engine math routines have only scalar arguments and results.
    unsafe { (raw::engine_sin(angle),raw::engine_cos(angle)) }
}

/// A shot at `recoil.shot`, the calculator's shot's start.
pub struct Shooting {
    calculator: Calculator,
    at: GameTime,
}

impl Shooting {
    pub fn at(ctx: &Context<'_>) -> Option<Shooting> {
        use raw::site::recoil_shot as site;
        // SAFETY: the site's EDI is the firing weapon's calculator, EAX the shot's time.
        unsafe { Some(Shooting { calculator: Calculator::of(site::calculator(ctx)?)?, at: GameTime(site::time(ctx)) }) }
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

    /// 0.69 uses two draws to select a uniform point in the disk.
    pub fn pattern_shot(&mut self, thread: &super::Thread) -> ::recoil::pattern::Shot {
        let (aim, zoom) = self.calculator.view(thread, self.at);
        // SAFETY: the live calculator's seed belongs to this shot.
        let [angle, area] = unsafe {
            let random = self.calculator.this.random();
            let mut seed = read(random);
            let pair = Draws::pair(&mut seed);
            random.write(seed);
            pair
        };
        let radians = core::f32::consts::TAU * angle;
        let radius = core::f32::math::sqrt(area);
        // SAFETY: scalar math functions with a finite angle in radians.
        let (x, y) = unsafe { (raw::engine_cos(radians), raw::engine_sin(radians)) };
        let jitter = ::recoil::pattern::Jitter { x: x * radius, y: y * radius };
        ::recoil::pattern::Shot { at: self.at, aim, zoom, jitter }
    }

    /// The native fire state invokes dispersion_calculator::fire immediately
    /// after recoil (0x2e2564..0x2e2573). It consumes this row once, through
    /// the regular modifier, cap and recovery. V1 switches restore the base.
    pub fn spread(&self, value: f32) {
        // SAFETY: the simulation owns this live weapon through the shot.
        // The second of its eight dispersion floats is read at 0x33117d.
        unsafe { self.calculator.weapon.dispersion().add(1).write(value) }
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

impl Game for Shooting {
    fn pow(&self, base: f32, exponent: f32) -> f32 {
        // SAFETY: the game's own power function, two floats in, one out.
        unsafe { raw::engine_pow(base, exponent) }
    }

    fn modified(&self, kick: f32) -> f32 {
        // SAFETY: the firing weapon's user and that player's current kit's modifiers.
        let modifiers = unsafe { self.calculator.weapon.user() }.and_then(kit_modifiers);
        match modifiers {
            // SAFETY: the live kit's modifiers; index 18 with weight 1, as the game's shot asks.
            Some(modifiers) => unsafe { raw::engine_apply_modifier(Some(modifiers), RECOIL, kick, 1.0) },
            None => kick,
        }
    }
}

/// A weapon's tick at `recoil.tick`, the calculator's tick's start.
pub struct Ticking {
    calculator: Calculator,
    pub from: GameTime,
    pub now: GameTime,
}

impl Ticking {
    pub fn aim(&self, thread: &super::Thread) -> Aim {
        self.calculator.view(thread, self.now).0
    }

    pub fn at(ctx: &Context<'_>) -> Option<Ticking> {
        use raw::site::recoil_tick as site;
        // SAFETY: the site's ESI is the ticked weapon's calculator, EAX the
        // time since its last tick, the entry's first argument the time now.
        unsafe {
            let now = GameTime(read(site::frame(ctx)?.now()));
            let from = GameTime(now.0.wrapping_sub(site::elapsed(ctx)));
            Some(Ticking { calculator: Calculator::of(site::calculator(ctx)?)?, from, now })
        }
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

/// A weapon's recoil being saved, at `recoil.saved`: its calculator's own
/// fields written.
pub struct Saving {
    calculator: Calculator,
    writer: raw::BufferWriter,
}

impl Saving {
    pub fn at(ctx: &Context<'_>) -> Option<Saving> {
        use raw::site::recoil_saved as site;
        // SAFETY: the site's EDI is the saved weapon's calculator, ESI serialize's writer.
        unsafe { Some(Saving { calculator: Calculator::of(site::calculator(ctx)?)?, writer: site::writer(ctx)? }) }
    }

    pub fn weapon(&self) -> WeaponId {
        self.calculator.weapon()
    }

    /// `streak` after the shot's fields; nothing for a weapon not fired
    /// since its reset (the game wrote no shot).
    pub fn finish(self, streak: Streak) {
        if !self.calculator.has_fired() {
            return;
        }
        let byte = streak.byte();
        // SAFETY: serialize's live writer, the game's own byte writer, as the fields before it.
        unsafe {
            raw::engine_write_u8((&raw const byte).cast(), Some(self.writer), c"recoil".as_ptr().cast(), 274,
                c"serialize".as_ptr().cast(), c"streak".as_ptr().cast());
        }
    }
}

/// A weapon's recoil being loaded, at `recoil.world_loaded`: a shot's fields
/// read, the streak next.
pub struct Loading {
    calculator: Calculator,
    reader: raw::BufferReader,
}

impl Loading {
    pub fn at(ctx: &Context<'_>) -> Option<Loading> {
        use raw::site::recoil_world_loaded as site;
        // SAFETY: the site's EAX is the loaded weapon's calculator, ECX deserialize's reader.
        unsafe { Some(Loading { calculator: Calculator::of(site::calculator(ctx)?)?, reader: site::reader(ctx)? }) }
    }

    pub fn weapon(&self) -> WeaponId {
        self.calculator.weapon()
    }

    /// The streak after the shot's fields: every current game writes it with each shot, and the
    /// match server's upload check reads every weapon to its end (world_validation.rs, the kits).
    /// The game's own check (patch 87) does not read the inventory.
    pub fn streak(self) -> Streak {
        let [byte] = super::carry_runtime::read_bytes::<1>(self.reader).expect("the server's upload check read the streak");
        Streak::saved(byte)
    }
}
