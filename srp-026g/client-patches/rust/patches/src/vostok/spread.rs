//! A gun's spread in the game's memory, for patch 481 (spread): each gun has its own, ticked and shot on the match's own
//! thread.

use engine_math::{GameTime, Vec3};
use game_core::scatter::{Draws, Eyes};
use game_core::spread::{Character, Eased, Gun, Influence, Movement, Rules, Shooter, Spread, Stance};

use super::context::Context;
use super::hook::Thread;
use super::modifiers::KitModifiers;
use super::parse::Reader;
use super::saving::Saving;
use super::world::{floats, read, write_floats};
use super::{second_sight, stamina, technical};
use crate::raw::{self, site};
use crate::second_sights;

/// A gun in its user's hands, and all its spread comes from.
struct InHand<'t> {
    raw: raw::DispersionCalculator,
    weapon: raw::Weapon,
    gun: &'t Gun,
    character: &'t Character,
    influence: &'t Influence,
    kit: KitModifiers<'t>,
}

impl<'t> InHand<'t> {
    /// # Safety
    /// `raw` is of a live gun with a user, on the thread that ticks it.
    unsafe fn of(raw: Option<raw::DispersionCalculator>, thread: &'t Thread) -> Self {
        let raw = raw.expect("spread: whose");
        // SAFETY: the caller's; a gun's user gives it the numbers of the player's config, which outlive them.
        unsafe {
            let weapon = raw.weapon().expect("spread: a gun");
            InHand {
                raw,
                weapon,
                gun: gun(weapon),
                character: numbers(raw.character().expect("spread: the shooter's numbers").postures()),
                influence: numbers(raw.influence().expect("spread: the shooter's skill").postures()),
                kit: KitModifiers::of_player(weapon.user().expect("spread: a shooter"), thread),
            }
        }
    }

    fn rules(&self) -> Rules<'_, KitModifiers<'t>> {
        Rules { gun: self.gun, character: self.character, influence: self.influence, kit: &self.kit }
    }

    fn state(&self) -> Spread {
        // SAFETY: `of`'s contract.
        unsafe { state(self.raw) }
    }

    fn become_state(&self, state: &Spread) {
        // SAFETY: `of`'s contract.
        unsafe { write_state(self.raw, state) };
    }

    /// The gun's user, as the call says they are.
    fn shooter(&self, thread: &Thread, told: Told) -> Shooter {
        // SAFETY: `of`'s contract.
        let aims = unsafe { read(self.weapon.aimed()) } != 0 && !self.lowered(thread);
        Shooter {
            stance: told.stance,
            movement: told.movement,
            aims,
            broken_arms: told.broken_arms,
            // SAFETY: `of`'s contract.
            double_handed: unsafe { read(self.weapon.double_handed()) } != 0,
            low_stamina: told.low_stamina,
        }
    }

    /// Whether a switch of its sights has it off the eye.
    fn lowered(&self, thread: &Thread) -> bool {
        // SAFETY: `of`'s contract.
        unsafe { second_sight::holder(thread, self.weapon) }.is_some_and(|(holder, now)| second_sights::lowered(thread, &holder, now))
    }
}

/// What a gun's user does.
struct Told {
    stance: Stance,
    movement: Movement,
    broken_arms: u8,
    low_stamina: f32,
}

/// The game's numbers for how a player stands. The original tells two apart, 0 and 1, and takes every other posture alike
/// (0x331498..0x3314AA, 0x331566..0x331582): the dead one's, and those a match never has, as the lobby's character's.
pub(super) fn stance(raw: u32) -> Stance {
    match raw {
        0 => Stance::Standing,
        1 => Stance::Crouching,
        _ => Stance::Dead,
    }
}

/// and moves.
pub(super) fn movement(raw: u32) -> Movement {
    [Movement::Idle, Movement::CrouchWalk, Movement::Walk, Movement::Sprint, Movement::Jump][raw as usize]
}

/// # Safety
/// `raw` is a live gun's.
unsafe fn state(raw: raw::DispersionCalculator) -> Spread {
    // SAFETY: the caller's.
    unsafe { Spread { character: read_eased(raw.body()), shots: read_eased(raw.shots()), influence: read(raw.skill()) } }
}

/// # Safety
/// `raw` is a live gun's, on the thread that ticks it.
unsafe fn write_state(raw: raw::DispersionCalculator, state: &Spread) {
    // SAFETY: the caller's.
    unsafe {
        write_eased(raw.body(), &state.character);
        write_eased(raw.shots(), &state.shots);
        raw.skill().write(state.influence);
    }
}

/// A gun's own numbers: eight floats its constructor wrote, which nothing writes again.
///
/// # Safety
/// `weapon` is a live gun, and stays so for `'t`.
unsafe fn gun<'t>(weapon: raw::Weapon) -> &'t Gun {
    // SAFETY: the caller's.
    unsafe { numbers(weapon.spread_parameters()) }
}

/// The numbers of a config where they lie: the rule's types are laid out as the game has them (game-core's spread.rs says
/// so, and its test), so nothing is copied at a tick. A gun has eight, a player's `dispersion` fifteen and its
/// `skill_influence` thirteen.
///
/// # Safety
/// `at` leads to as many floats as `T` is made of, which are alive and not written for `'t`: a config's, loaded once.
unsafe fn numbers<'t, T>(at: *mut f32) -> &'t T {
    let at = at.cast::<T>();
    assert!(at.is_aligned(), "spread: a config's numbers lie on a word");
    // SAFETY: the caller's; it is aligned.
    unsafe { &*at }
}

/// # Safety
/// `raw` is a live gun's.
pub(super) unsafe fn read_eased(raw: raw::TransitionHelper) -> Eased {
    // SAFETY: the caller's.
    unsafe {
        let [value, from, to, lasts] = floats(raw.values());
        Eased { value, from, to, lasts, began: GameTime(read(raw.began())) }
    }
}

/// # Safety
/// As [`read_eased`].
pub(super) unsafe fn write_eased(raw: raw::TransitionHelper, eased: &Eased) {
    // SAFETY: the caller's.
    unsafe {
        write_floats(raw.values(), [eased.value, eased.from, eased.to, eased.lasts]);
        raw.began().write(eased.began.0);
    }
}

/// # Safety
/// `weapon` is a live gun in the hands of a player, on the thread that ticks them.
unsafe fn told(weapon: raw::Weapon, broken_arms: u8) -> Told {
    // SAFETY: the caller's.
    unsafe {
        let posture = weapon.user_animations().and_then(|clips| clips.posture()).expect("spread: how its user stands");
        Told {
            stance: stance(read(posture.kind())),
            movement: movement(read(posture.motion())),
            broken_arms,
            low_stamina: stamina::lack(weapon.user().expect("spread: a shooter").stamina()),
        }
    }
}

/// A gun comes into its user's hands, or its user into a life.
///
/// # Safety
/// As [`tick`].
pub(super) unsafe fn start(weapon: raw::Weapon, broken_arms: u8, thread: &Thread, now: GameTime) {
    // SAFETY: the caller's.
    unsafe {
        let gun = InHand::of(Some(weapon.spread()), thread);
        let shooter = gun.shooter(thread, told(weapon, broken_arms));
        gun.become_state(&Spread::start(&gun.rules(), &shooter, now));
    }
}

/// A tick of its user, who lives: what of its spread is not its own now.
///
/// # Safety
/// `weapon` is a live gun in the hands of a live player, on the thread that ticks them.
pub(super) unsafe fn tick(weapon: raw::Weapon, broken_arms: u8, thread: &Thread, now: GameTime) -> f32 {
    // SAFETY: the caller's.
    unsafe {
        let gun = InHand::of(Some(weapon.spread()), thread);
        let shooter = gun.shooter(thread, told(weapon, broken_arms));
        let mut spread = gun.state();
        spread.tick(&gun.rules(), &shooter, now);
        gun.become_state(&spread);
        spread.shots.value + spread.character.value
    }
}

/// A shot widens it.
///
/// # Safety
/// As [`tick`].
pub(super) unsafe fn fire(weapon: raw::Weapon, thread: &Thread, now: GameTime) {
    // SAFETY: the caller's.
    unsafe {
        let gun = InHand::of(Some(weapon.spread()), thread);
        let mut spread = gun.state();
        spread.fire(&gun.rules(), now);
        gun.become_state(&spread);
    }
}

/// The gun's own spread with the ammunition it has.
///
/// # Safety
/// `weapon` is a live gun.
unsafe fn own(weapon: raw::Weapon) -> f32 {
    // SAFETY: the caller's; a gun keeps the ammunition it names.
    unsafe {
        let ammunition = weapon.retained_ammo().map_or(1.0, |item| read(item.ammo_data().spread()));
        gun(weapon).base_dispersion * ammunition
    }
}

/// What the crosshair asks: the gun's own part.
pub fn base(ctx: &mut Context<'_>) {
    // SAFETY: at get_base_dispersion's start ECX is a live gun's calculator; the answer goes back in XMM0.
    let own = unsafe { own(site::spread_base::calculator(ctx).and_then(|raw| raw.weapon()).expect("spread: a gun")) };
    ctx.set_xmm_f32(0, own);
}

/// Where a shot goes.
///
/// # Safety
/// As [`tick`].
pub(super) unsafe fn shot(weapon: raw::Weapon, thread: &Thread, eyes: &Eyes) -> Vec3 {
    // SAFETY: the caller's.
    unsafe {
        let mut aim = read(weapon.aim_progress());
        if let Some((holder, now)) = second_sight::holder(thread, weapon) {
            aim = second_sights::effective_aim(thread, &holder, now, aim);
        }
        let steady = technical::steady(weapon.user().expect("spread: a shooter"));
        let spread = state(weapon.spread()).of_shot(own(weapon), aim == 1.0) * steady;
        // the game reads its setting at each shot: its startup.cfg may have another than the exe
        let sigma = read(raw::image::shot_settings().bullet_sigma());
        draw(weapon, |draws| draws.shot(eyes, spread, sigma))
    }
}

/// Where a pellet of it goes.
///
/// # Safety
/// As [`tick`], for a gun with ammunition.
pub(super) unsafe fn pellet(weapon: raw::Weapon, shot: Vec3) -> Vec3 {
    // SAFETY: the caller's.
    unsafe {
        let apart = read(weapon.retained_ammo().expect("spread: ammunition").ammo_data().pellet_spread());
        let spread = (apart != 0.0).then(|| gun(weapon).base_dispersion * apart);
        let sigma = read(raw::image::shot_settings().buckshot_sigma());
        draw(weapon, |draws| draws.pellet(shot, spread, sigma))
    }
}

/// Draws from a gun's own numbers.
///
/// # Safety
/// `weapon` is a live gun on the thread that shoots it.
unsafe fn draw<T>(weapon: raw::Weapon, by: impl FnOnce(&mut Draws) -> T) -> T {
    // SAFETY: the caller's.
    unsafe {
        let mut draws = Draws(read(weapon.random_state()));
        let drawn = by(&mut draws);
        weapon.random_state().write(draws.0);
        drawn
    }
}

pub(super) fn save_eased(to: &Saving<'_>, eased: &Eased) {
    to.f32(c"m_current_value", eased.value);
    to.f32(c"m_start_value", eased.from);
    to.f32(c"m_target_value", eased.to);
    to.f32(c"m_transition_time", eased.lasts);
    to.time(c"m_start_transition_time_in_ms", eased.began);
}

pub(super) fn saved_eased(from: &mut Reader<'_>) -> Option<Eased> {
    Some(Eased { value: from.f32()?, from: from.f32()?, to: from.f32()?, lasts: from.f32()?, began: GameTime(from.u32()?) })
}

/// Saves a gun's.
///
/// # Safety
/// As [`tick`].
pub(super) unsafe fn save(weapon: raw::Weapon, to: &Saving<'_>) {
    // SAFETY: the caller's.
    let spread = unsafe { state(weapon.spread()) };
    save_eased(to, &spread.character);
    save_eased(to, &spread.shots);
    to.f32(c"m_skill_influence", spread.influence);
}

pub(super) fn saved(from: &mut Reader<'_>) -> Option<Spread> {
    Some(Spread { character: saved_eased(from)?, shots: saved_eased(from)?, influence: from.f32()? })
}

/// It is as a world has it.
///
/// # Safety
/// As [`tick`].
pub(super) unsafe fn load(weapon: raw::Weapon, spread: &Spread) {
    // SAFETY: the caller's.
    unsafe { write_state(weapon.spread(), spread) };
}
