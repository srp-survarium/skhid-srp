//! A gun's breath in the game's memory, for patches 482 (breath) and 177 (breath_hit). A gun's
//! breath_vibration_calculator (+288h) ticks only while the gun is aimed (weapon_core::tick 0x2E0A23). Its way to breathe is
//! one of three states made by initialize_logic (0x31D450), in the order of [`Breathing`]: the game keeps the hold's sound
//! in the second. The rule is game-core's.

use core::iter::successors;
use core::marker::PhantomData;

use game_core::breath::{Breath, Breathing, Gun, Lungs, Shooter, Told};

use super::drug::AppliedHit;
use super::hook::Thread;
use super::modifiers::KitModifiers;
use super::parse::Reader;
use super::saving::Saving;
use super::world::{floats, read, write_floats};
use super::{ActionMask, stamina, technical};
use crate::raw;

/// The gun's state for a way to breathe.
///
/// # Safety
/// `raw` is a live gun's.
unsafe fn state_of(raw: raw::BreathVibrationCalculator, breathing: Breathing) -> raw::BreathState {
    // SAFETY: the caller's: the three states live as long as the gun.
    unsafe { successors(raw.first_state(), |state| state.next()) }.nth(breathing as usize).expect("breath: three states")
}

/// # Safety
/// `raw` is a live gun's, at the eye once at least.
unsafe fn read_breath(raw: raw::BreathVibrationCalculator) -> Breath {
    // SAFETY: the caller's.
    unsafe {
        let now = raw.state();
        let breathing = [Breathing::Normal, Breathing::Holding, Breathing::Short].into_iter().find(|&way| now == Some(state_of(raw, way)));
        parse(breathing.expect("breath: one of its states"), floats(raw.numbers()))
    }
}

/// The eight numbers as the game keeps and saves them.
fn parse(breathing: Breathing, numbers: [f32; 8]) -> Breath {
    let [phase, across, up, amplitude, reserve, speed, penalty, delay] = numbers;
    Breath { breathing, phase, sway: [across, up], amplitude, reserve, speed, penalty, delay }
}

/// # Safety
/// `raw` is a live gun's, on the thread that ticks it.
unsafe fn write_breath(raw: raw::BreathVibrationCalculator, breath: &Breath) {
    let &Breath { breathing, phase, sway: [across, up], amplitude, reserve, speed, penalty, delay } = breath;
    // SAFETY: the caller's.
    unsafe {
        raw.set_state(Some(state_of(raw, breathing)));
        write_floats(raw.numbers(), [phase, across, up, amplitude, reserve, speed, penalty, delay]);
    }
}

/// A time of the game's, ms, in seconds.
fn seconds(ms: u32) -> f32 {
    ms as f32 * 0.001
}

/// # Safety
/// `player` is live.
unsafe fn lungs(player: raw::Player) -> Lungs {
    // SAFETY: the caller's: nine floats of the player's config.
    let [
        max_breath_holding_time,
        base_time_to_hold_breath,
        time_to_speed_up_after_breath_holding,
        penalty_for_shortbreathing,
        time_to_get_penalty_for_shortbreathing,
        time_to_recover_after_shortbreathing,
        dispersion_to_amplitude_ratio,
        dispersion_to_speed_ratio,
        dispersion_to_time_to_hold_breath_ratio,
    ] = unsafe { floats(player.breath_parameters()) };
    Lungs {
        max_breath_holding_time,
        base_time_to_hold_breath,
        time_to_speed_up_after_breath_holding,
        penalty_for_shortbreathing,
        time_to_get_penalty_for_shortbreathing,
        time_to_recover_after_shortbreathing,
        dispersion_to_amplitude_ratio,
        dispersion_to_speed_ratio,
        dispersion_to_time_to_hold_breath_ratio,
    }
}

/// A gun comes to the eye,
///
/// # Safety
/// `weapon` is a live gun in the hands of a live player, on the thread that ticks them.
pub(super) unsafe fn start(weapon: raw::Weapon, thread: &Thread) {
    // SAFETY: the caller's.
    unsafe {
        let player = weapon.user().expect("breath: a shooter");
        write_breath(weapon.breath(), &Breath::start(&lungs(player), &KitModifiers::of_player(player, thread)));
    }
}

/// sways there, `spread` what of its spread is not its own,
///
/// # Safety
/// As [`start`]; it is at the eye.
pub(super) unsafe fn tick(weapon: raw::Weapon, thread: &Thread, spread: f32, elapsed_ms: u32) {
    // SAFETY: the caller's.
    unsafe {
        let player = weapon.user().expect("breath: a shooter");
        let [base_horizontal_amplitude, base_vertical_amplitude, base_period] = floats(weapon.sway_parameters());
        let gun = Gun { base_horizontal_amplitude, base_vertical_amplitude, base_period };
        let keys = ActionMask::HOLD_BREATH.union(ActionMask::AIM).bits();
        let shooter = Shooter {
            lungs: &lungs(player),
            kit: &KitModifiers::of_player(player, thread),
            holds: read(player.actions()) & keys == keys,
            keeps: seconds(read(raw::image::breath_setting().not_holding_delay())),
            tired: read(player.stamina().tired()) != 0,
        };
        let mut breath = read_breath(weapon.breath());
        let told = breath.tick(&gun, &shooter, spread, seconds(elapsed_ms));
        let steady = technical::steady(player);
        breath.sway = breath.sway.map(|sway| sway * steady);
        write_breath(weapon.breath(), &breath);
        tell(weapon, thread, told);
    }
}

/// and leaves it.
///
/// # Safety
/// As [`start`].
pub(super) unsafe fn end(weapon: raw::Weapon, thread: &Thread) {
    // SAFETY: the caller's.
    unsafe {
        let player = weapon.user().expect("breath: a shooter");
        let mut breath = read_breath(weapon.breath());
        let told = breath.end(&lungs(player), &KitModifiers::of_player(player, thread));
        write_breath(weapon.breath(), &breath);
        tell(weapon, thread, told);
    }
}

/// # Safety
/// As [`start`].
unsafe fn tell(weapon: raw::Weapon, thread: &Thread, told: Told) {
    // SAFETY: the caller's; the game put the hold's sound in its state.
    unsafe {
        let sound = state_of(weapon.breath(), Breathing::Holding).sound();
        if let Some(held) = told.held && read(sound.vtable()) != 0 {
            raw::engine_call_event_bool(Some(sound), u32::from(held));
        }
        if told.winded {
            stamina::empty(weapon.user().expect("breath: a shooter").stamina(), thread);
        }
    }
}

/// Saves the breath of one with a gun at the eye.
///
/// # Safety
/// As [`tick`].
pub(super) unsafe fn save(weapon: raw::Weapon, to: &Saving<'_>) {
    // SAFETY: the caller's.
    let breath = unsafe { read_breath(weapon.breath()) };
    to.f32(c"m_phase_time", breath.phase);
    to.floats(c"m_vibration", breath.sway);
    to.f32(c"m_amplitude", breath.amplitude);
    to.f32(c"m_breath_holding_reserve", breath.reserve);
    to.f32(c"m_speed_factor", breath.speed);
    to.f32(c"m_penalty_factor", breath.penalty);
    to.f32(c"m_not_holding_breath_delay", breath.delay);
    to.u8(c"state_id", breath.breathing as u8);
}

pub(super) fn saved(from: &mut Reader<'_>) -> Option<Breath> {
    let mut numbers = [0.0; 8];
    for number in &mut numbers {
        *number = from.f32()?;
    }
    let breathing = [Breathing::Normal, Breathing::Holding, Breathing::Short].get(usize::from(from.u8()?)).copied()?;
    Some(parse(breathing, numbers))
}

/// It is as a world has it.
///
/// # Safety
/// As [`start`].
pub(super) unsafe fn load(weapon: raw::Weapon, breath: &Breath) {
    // SAFETY: the caller's.
    unsafe { write_breath(weapon.breath(), breath) };
}

/// It is somebody's now, or nobody's.
///
/// # Safety
/// `weapon` is a live gun, on the thread that ticks it.
pub(super) unsafe fn give(weapon: raw::Weapon, user: Option<raw::Player>) {
    // SAFETY: the caller's: the three states live as long as the gun.
    unsafe {
        weapon.breath().set_user(user);
        successors(weapon.breath().first_state(), |state| state.next()).for_each(|state| state.set_user(user));
    }
}

/// A breath being held: the victim's held gun in the holding state.
pub struct HeldBreath<'h> {
    calculator: raw::BreathVibrationCalculator,
    thread: PhantomData<&'h Thread>,
}

impl AppliedHit<'_> {
    /// The victim's breath, if his held gun is holding it.
    pub fn held_breath(&self) -> Option<HeldBreath<'_>> {
        // SAFETY: the victim is alive for the hook; its held item is read as
        // a gun only once its vtable says it is one; a gun owns its
        // calculator, whose state is one of the three it made, never freed.
        unsafe {
            let held = self.victim().held_item()?;
            if ![raw::image::WEAPON_VTABLE, raw::image::WEAPON_CORE_VTABLE].contains(&read(held.vtable())) {
                return None;
            }
            let calculator = held.weapon().breath();
            let state = calculator.state()?;
            (read(state.vtable()) == raw::image::BREATH_HOLDING_VTABLE)
                .then_some(HeldBreath { calculator, thread: PhantomData })
        }
    }
}

impl HeldBreath<'_> {
    /// Spends the reserve, so the gun's next tick ends the hold as running
    /// out does. The game's own transition does the rest, alike in every
    /// game; two bullet tasks hitting one holder write the same 0.
    pub fn spend(self) {
        // SAFETY: the calculator of the victim's held gun, alive for the hook.
        unsafe { self.calculator.breath_holding_reserve().write_volatile(0.0) }
    }
}
