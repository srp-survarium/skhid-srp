//! Patch 419 native engine boundary: true pressure (Tikhar, Flamethrower),
//! electromagnetic capacitor (Railgun / Hellbreath), and clockwork spring +
//! twin-barrel spin/heat (Gatling) mechanisms.
//!
//! All per-weapon state is stored in [`MECHANISMS`] keyed by weapon address
//! (`weapon_core` `this`) and serialized inline immediately after
//! `m_current_ammo_id` (3 bytes `[pressure, spin, heat]`) for weapons whose
//! config sets `parameters/mechanism_kind` in `1..=3`.
//!
//! Every simulation step is stateless over clock-grid quotients (`now / period
//! - prev / period`), ensuring 100% rollback and late-join parity across all
//! clients and matching `srp-validate::world::weapon::MechanismState`.

use ragdoll::math::sin_cos;

use super::carry_runtime::{read_bytes, write_bytes};
use super::config::ConfigValue;
use super::context::{Context, Reg};
use super::draw::MAX_BONES;
use super::hook::Thread;
use super::input::{Action, ActionMask, InputHandler};
use super::world::read;
use super::Lock;
use crate::raw;

/// Maximum number of mechanism-equipped weapon instances tracked simultaneously.
const SLOTS: usize = 256;

/// Mechanism archetype parsed from `parameters/mechanism_kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MechanismKind {
    /// Tikhar (`4510`) and Flamethrower (`4513`): pneumatic tank pressure.
    Pneumatic = 1,
    /// Railgun / Hellbreath (`4511`): self-charging capacitor + dynamo crank.
    Capacitor = 2,
    /// Clockwork Gatling (`4514`): spring tension + barrel spin + barrel heat.
    Clockwork = 3,
}

impl MechanismKind {
    pub const fn parse(raw: u32) -> Option<Self> {
        match raw {
            1 => Some(Self::Pneumatic),
            2 => Some(Self::Capacitor),
            3 => Some(Self::Clockwork),
            _ => None,
        }
    }

    pub const fn initial_pressure(self) -> u8 {
        match self {
            Self::Pneumatic => 200,
            Self::Capacitor => 204,
            Self::Clockwork => 204,
        }
    }

    pub const fn default_pump_gain(self) -> u8 {
        match self {
            Self::Pneumatic => 44,
            Self::Capacitor => 64,
            Self::Clockwork => 55,
        }
    }
}

/// Static per-weapon configuration parsed once at `sights.made`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MechanismSpec {
    pub kind: MechanismKind,
    pub hip_only: bool,
    pub is_flamethrower: bool,
    pub shot_cost: u8,
    pub pump_gain: u8,
}

/// Synchronized 3-byte mechanism state (matches `srp_validate::world::weapon::MechanismState`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MechanismState {
    pub pressure: u8,
    pub spin: u8,
    pub heat: u8,
}

impl MechanismState {
    pub const fn initial(kind: MechanismKind) -> Self {
        Self { pressure: kind.initial_pressure(), spin: 0, heat: 0 }
    }

    pub const fn to_bytes(self) -> [u8; 3] {
        [self.pressure, self.spin, self.heat]
    }

    pub const fn from_bytes(kind: MechanismKind, bytes: [u8; 3]) -> Self {
        match kind {
            MechanismKind::Clockwork => Self { pressure: bytes[0], spin: bytes[1], heat: bytes[2] },
            MechanismKind::Pneumatic | MechanismKind::Capacitor => {
                Self { pressure: bytes[0], spin: 0, heat: 0 }
            }
        }
    }
}

/// Snapshot returned to presentation layers (`metro_ammo`, `metro_loop_audio`, `metro_flamethrower`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MechanismSnapshot {
    pub spec: MechanismSpec,
    pub state: MechanismState,
}

#[derive(Clone, Copy)]
struct Entry {
    weapon: u32,
    spec: MechanismSpec,
    state: MechanismState,
}

#[repr(C, u32)]
#[derive(Clone, Copy)]
enum Slot {
    Free = 0,
    Taken(Entry),
}

struct Table([Slot; SLOTS]);

impl Table {
    const NEW: Self = Self([Slot::Free; SLOTS]);

    fn find(&self, weapon: u32) -> Option<&Entry> {
        self.0.iter().find_map(|slot| match slot {
            Slot::Taken(e) if e.weapon == weapon => Some(e),
            _ => None,
        })
    }

    fn find_mut(&mut self, weapon: u32) -> Option<&mut Entry> {
        self.0.iter_mut().find_map(|slot| match slot {
            Slot::Taken(e) if e.weapon == weapon => Some(e),
            _ => None,
        })
    }

    fn insert(&mut self, entry: Entry) {
        if let Some(existing) = self.find_mut(entry.weapon) {
            *existing = entry;
            return;
        }
        if let Some(free) = self.0.iter_mut().find(|s| matches!(s, Slot::Free)) {
            *free = Slot::Taken(entry);
        }
    }

    fn remove(&mut self, weapon: u32) {
        for slot in &mut self.0 {
            if matches!(slot, Slot::Taken(e) if e.weapon == weapon) {
                *slot = Slot::Free;
                break;
            }
        }
    }
}

static MECHANISMS: Lock<Table> = Lock::new(Table::NEW);

/// Visual-only Gatling continuous gear phase, damped tension needle, and Tikhar 6-chamber
/// rotary magazine state (presentation only, never serialized).
#[derive(Clone, Copy)]
struct GearPhase {
    weapon: u32,
    phase: f32,
    display_pressure: f32,
    rotor_angle: f32,
    rotor_target: f32,
    shots_mod3: u8,
    prev_last_shot: u32,
    prev_loaded: u8,
    last_ms: u32,
}

static GEAR_PHASES: Lock<[Option<GearPhase>; 32]> = Lock::new([None; 32]);

/// Pure-math helper: ballistic speed/damage/pierce scale from mechanism kind and pressure.
/// Uses a steep quadratic pneumatic/capacitor curve below green (`204`) so low pressure hits
/// noticeably softer and drops sharply, while rewarding red-zone overpressure (`204..255`).
pub fn ballistic_scale(kind: MechanismKind, pressure: u8) -> f32 {
    match kind {
        MechanismKind::Pneumatic => {
            if pressure <= 204 {
                let u = f32::from(pressure) / 204.0;
                0.12 + 0.88 * u * (0.20 + 0.80 * u)
            } else {
                1.0 + 0.20 * (f32::from(pressure - 204) / 51.0)
            }
        }
        MechanismKind::Capacitor => {
            if pressure <= 204 {
                let u = f32::from(pressure) / 204.0;
                0.15 + 0.85 * u * (0.30 + 0.70 * u)
            } else {
                1.0 + 0.25 * (f32::from(pressure - 204) / 51.0)
            }
        }
        MechanismKind::Clockwork => 1.0,
    }
}

/// Pure-math helper: Gatling overheat hysteresis using only `(heat, spin)` (zero extra state).
pub const fn clockwork_overheated(heat: u8, spin: u8) -> bool {
    heat >= 240 || (heat >= 210 && spin == 0)
}

/// Pure-math helper: Gatling dynamic minimum interval between rounds in ms (`150 -> 400 -> 600 RPM`).
pub const fn clockwork_interval_ms(spin: u8, pressure: u8) -> u32 {
    // At full spin (255) & healthy spring: 100 ms (600 RPM).
    // At spool threshold (115): ~265 ms (~225 RPM); low spring (< 64) adds up to +135 ms drag (~150 RPM).
    let spin_gap = (255u32.saturating_sub(spin as u32) * 300) / 255;
    let spring_drag = if pressure < 64 {
        ((64u32 - pressure as u32) * 135) / 64
    } else {
        0
    };
    100 + spin_gap + spring_drag
}

/// Pure-math helper: Gatling movement speed multiplier while spinning (`1.0` down to `0.65`).
pub fn clockwork_speed_factor(spin: u8) -> f32 {
    1.0 - 0.35 * (f32::from(spin) / 255.0)
}

/// Stateless grid step count crossed between `prev_ms` and `now_ms` at interval `period_ms`.
pub const fn grid_steps(prev_ms: u32, now_ms: u32, period_ms: u32) -> u32 {
    if period_ms == 0 || now_ms <= prev_ms {
        return 0;
    }
    (now_ms / period_ms).saturating_sub(prev_ms / period_ms)
}

/// Pure-math stateless mechanism tick (deterministic across rollbacks & resimulations).
pub fn step_mechanism(
    spec: MechanismSpec,
    mut state: MechanismState,
    prev_ms: u32,
    now_ms: u32,
    actions: ActionMask,
) -> MechanismState {
    if now_ms <= prev_ms || prev_ms == u32::MAX {
        return state;
    }
    let fire_held = actions.intersection(ActionMask::FIRE) != ActionMask::NONE;
    let aim_held = actions.intersection(ActionMask::AIM) != ActionMask::NONE;

    match spec.kind {
        MechanismKind::Pneumatic => {
            // Red-zone overpressure bleeds slowly down to 204 (-1 per 400 ms).
            if state.pressure > 204 {
                let bleed = grid_steps(prev_ms, now_ms, 400).min(u32::from(state.pressure - 204)) as u8;
                state.pressure = state.pressure.saturating_sub(bleed);
            }
            state.spin = 0;
            state.heat = 0;
        }
        MechanismKind::Capacitor => {
            if state.pressure < 204 {
                // Passive auto-recharge +1 per 18 ms (~2.88 s recovery from shot_cost=160)
                // up to 80% green cap (204); manual dynamo pump (+85 in 1.05 s) is faster
                // and unlocks red-zone 500 V overcharge (> 204).
                let gain = grid_steps(prev_ms, now_ms, 18).min(u32::from(204 - state.pressure)) as u8;
                state.pressure = state.pressure.saturating_add(gain);
            } else if state.pressure > 204 {
                // Overcharge (> 80%) slowly decays back to 204 (-1 per 400 ms).
                let bleed = grid_steps(prev_ms, now_ms, 400).min(u32::from(state.pressure - 204)) as u8;
                state.pressure = state.pressure.saturating_sub(bleed);
            }
            state.spin = 0;
            state.heat = 0;
        }
        MechanismKind::Clockwork => {
            let steps50 = grid_steps(prev_ms, now_ms, 50);
            let want_spin = (fire_held || aim_held)
                && state.pressure > 0
                && !clockwork_overheated(state.heat, state.spin);
            if steps50 > 0 {
                if want_spin {
                    let delta = steps50.saturating_mul(23).min(255) as u8;
                    state.spin = state.spin.saturating_add(delta);
                } else {
                    let delta = steps50.saturating_mul(18).min(255) as u8;
                    state.spin = state.spin.saturating_sub(delta);
                }
                // Passive barrel cooling when not actively firing (-2 per 50 ms).
                if !fire_held || state.spin < 115 || state.pressure == 0 || state.heat >= 240 {
                    let cool = steps50.saturating_mul(2).min(255) as u8;
                    state.heat = state.heat.saturating_sub(cool);
                }
            }
            // Dry pre-spinning (RMB held without firing) slowly spends spring tension (-1 per 250 ms).
            if aim_held && !fire_held && state.spin > 0 {
                let drain = grid_steps(prev_ms, now_ms, 250).min(u32::from(state.pressure)) as u8;
                state.pressure = state.pressure.saturating_sub(drain);
            }
        }
    }
    state
}

/// Queries the current mechanism snapshot of `weapon_addr` (returns `None` for stock weapons).
pub fn snapshot(thread: &Thread, weapon_addr: u32) -> Option<MechanismSnapshot> {
    MECHANISMS.with(thread, |t| {
        t.find(weapon_addr).map(|e| MechanismSnapshot { spec: e.spec, state: e.state })
    })
}

/// Resets a weapon's mechanism state for a fresh spawn or pickup transfer.
pub(super) fn reset_weapon(thread: &Thread, weapon_addr: u32, donor_pressure: Option<u8>) {
    MECHANISMS.with(thread, |t| {
        if let Some(e) = t.find_mut(weapon_addr) {
            let p = donor_pressure.unwrap_or_else(|| e.spec.kind.initial_pressure());
            e.state = MechanismState { pressure: p, spin: 0, heat: 0 };
        }
    });
}

/// Commits one pump/crank stroke at the `reload_commit` apex on State 314 Bank 1.
pub(super) fn commit_pump(thread: &Thread, weapon_addr: u32) {
    MECHANISMS.with(thread, |t| {
        if let Some(e) = t.find_mut(weapon_addr) {
            e.state.pressure = e.state.pressure.saturating_add(e.spec.pump_gain);
        }
    });
}

/// Returns whether `weapon` currently requests a State 314 Bank 1 pump/crank stroke.
pub(super) unsafe fn wants_pump(thread: &Thread, weapon: raw::Weapon) -> bool {
    let Some(snap) = snapshot(thread, weapon.address()) else { return false };
    if snap.state.pressure == 255 {
        return false;
    }
    // SAFETY: live weapon on game thread during reload predicate / clip pick.
    let (actions, loaded, cap, reserve) = unsafe {
        let Some(user) = weapon.user() else { return false };
        let actions = ActionMask::from_bits(read(user.actions()));
        let loaded = read(weapon.loaded());
        let cap = read(weapon.capacity());
        let reserve = weapon.retained_ammo().map_or(0u16, |a| read(a.count()));
        (actions, loaded, cap, reserve)
    };
    if actions.intersection(ActionMask::PUMP) != ActionMask::NONE
        && actions.intersection(ActionMask::QUICK_USE) == ActionMask::NONE
    {
        return true;
    }
    if snap.spec.is_flamethrower && actions.intersection(ActionMask::AIM) != ActionMask::NONE {
        return true;
    }
    if actions.intersection(ActionMask::RELOAD) != ActionMask::NONE && (loaded >= cap || reserve == 0) {
        return true;
    }
    false
}

/// Returns whether a weapon is a mechanism weapon in high-pressure pump zone (`>= 180`).
pub(super) fn pump_high_pressure(thread: &Thread, weapon_addr: u32) -> bool {
    snapshot(thread, weapon_addr).is_some_and(|s| s.state.pressure >= 180)
}

/// Hook on `weapon.shot_sound` (`0x297D31`, `order = 1`):
/// - For `Kind::Shot` on Tikhar (`Pneumatic && !is_flamethrower`), switches to slot `1`
///   (`metro_tikhar_overpump`) when `pressure > 204` (red overpressure crack).
/// - For `Kind::Other` (State 314 Bank 1 pump/charge/crank beat `index == 2`), upgrades to
///   slot `3` (high-pressure) when `pump_high_pressure()` is true.
pub fn select_pump_sound(ctx: &Context<'_>) {
    use super::shot_sound;
    use raw::site::weapon_shot_sound as site;
    // SAFETY: ESI is the weapon's sound effect; weapon and both emitter arrays are live.
    unsafe {
        let Some(effect) = site::effect(ctx) else { return };
        let kind = shot_sound::kind(effect);
        let Some(first_n) = effect.first_begin().and_then(|b| effect.first_end()?.index_from(b)) else {
            return;
        };
        let Some(third_n) = effect.third_begin().and_then(|b| effect.third_end()?.index_from(b)) else {
            return;
        };
        let Some(gun) = effect.gun() else { return };
        if kind == shot_sound::Kind::Shot {
            if read(effect.index()) == 0
                && first_n >= 2
                && third_n >= 2
                && let Some(snap) = snapshot(ctx.thread(), gun.address())
                && snap.spec.kind == MechanismKind::Pneumatic
                && !snap.spec.is_flamethrower
                && snap.state.pressure > 204
            {
                *effect.index() = 1;
            }
            return;
        }
        if kind != shot_sound::Kind::Other || read(effect.index()) != 2 {
            return;
        }
        if first_n < 4 || third_n < 4 {
            return;
        }
        if pump_high_pressure(ctx.thread(), gun.address()) {
            *effect.index() = 3;
        }
    }
}

/// Parses `parameters/mechanism_kind` and optional mechanism flags from weapon config root.
///
/// # Safety
/// `root` is a live weapon config root during `weapon_core::weapon_core`.
unsafe fn parse_spec(root: raw::EngineCfg) -> Option<MechanismSpec> {
    let root_tbl = unsafe { ConfigValue::read(root) }.ok()?.table().ok()?;
    let params = root_tbl.get(c"parameters").ok().flatten()?.table().ok()?;
    let int_key = |k| params.get(k).ok().flatten().and_then(|v| v.integer().ok());
    let kind = MechanismKind::parse(int_key(c"mechanism_kind")?)?;
    let is_flamethrower = int_key(c"flamethrower").unwrap_or(0) != 0;
    let hip_only = int_key(c"hip_only").unwrap_or(0) != 0
        || is_flamethrower
        || kind == MechanismKind::Clockwork;
    let default_cost = match kind {
        MechanismKind::Pneumatic => if is_flamethrower { 4 } else { 14 },
        MechanismKind::Capacitor => 64,
        MechanismKind::Clockwork => 3,
    };
    let shot_cost = int_key(c"shot_pressure_cost")
        .and_then(|v| u8::try_from(v).ok())
        .unwrap_or(default_cost);
    let pump_gain = int_key(c"pump_pressure_gain")
        .and_then(|v| u8::try_from(v).ok())
        .unwrap_or_else(|| kind.default_pump_gain());
    Some(MechanismSpec { kind, hip_only, is_flamethrower, shot_cost, pump_gain })
}

// --- Native hook entry helpers ---

pub fn on_weapon_made(ctx: &Context<'_>) {
    // SAFETY: `sights.made` entry frame holds weapon address and live config root.
    unsafe {
        let Some(frame) = raw::site::sights_made::frame(ctx) else { return };
        let weapon = read(frame.weapon());
        let Some(root) = frame.config() else { return };
        let Some(spec) = parse_spec(root) else { return };
        let entry = Entry { weapon, spec, state: MechanismState::initial(spec.kind) };
        MECHANISMS.with(ctx.thread(), |t| t.insert(entry));
    }
}

pub fn on_weapon_destroyed(ctx: &Context<'_>) {
    // SAFETY: `sights.destroyed` entry frame holds weapon address (identity only).
    let Some(weapon) = (unsafe { raw::site::sights_destroyed::frame(ctx).map(|f| read(f.weapon())) }) else {
        return;
    };
    MECHANISMS.with(ctx.thread(), |t| t.remove(weapon));
    GEAR_PHASES.with(ctx.thread(), |phases| {
        for slot in phases.iter_mut() {
            if slot.is_some_and(|p| p.weapon == weapon) {
                *slot = None;
            }
        }
    });
}

pub fn on_weapon_deactivate(ctx: &Context<'_>) {
    // SAFETY: `sights.deactivate` ECX is the live weapon being holstered.
    let Some(weapon) = (unsafe { raw::site::sights_deactivate::weapon(ctx) }) else { return };
    MECHANISMS.with(ctx.thread(), |t| {
        if let Some(e) = t.find_mut(weapon.address()) {
            e.state.spin = 0;
        }
    });
}

pub fn on_serialize(ctx: &Context<'_>) {
    use raw::site::mech_serialize as site;
    // SAFETY: `mech.serialize` holds live weapon (EBX) and buffer_writer (ESI).
    unsafe {
        let (Some(weapon), Some(writer)) = (site::weapon(ctx), site::writer(ctx)) else { return };
        let Some(snap) = snapshot(ctx.thread(), weapon.address()) else { return };
        write_bytes(writer, &snap.state.to_bytes());
    }
}

pub fn on_deserialize(ctx: &Context<'_>) {
    use raw::site::mech_deserialize as site;
    // SAFETY: `mech.deserialize` holds live weapon (EDI) and buffer_reader (EBX).
    unsafe {
        let (Some(weapon), Some(reader)) = (site::weapon(ctx), site::reader(ctx)) else { return };
        let Some(snap) = snapshot(ctx.thread(), weapon.address()) else { return };
        let Some(bytes) = read_bytes::<3>(reader) else { return };
        let restored = MechanismState::from_bytes(snap.spec.kind, bytes);
        MECHANISMS.with(ctx.thread(), |t| {
            if let Some(e) = t.find_mut(weapon.address()) {
                e.state = restored;
            }
        });
    }
}

pub fn on_tick(ctx: &Context<'_>) {
    use raw::site::mech_tick as site;
    // SAFETY: `mech.tick` holds live weapon (EBP) and now_ms (EBX) before last_tick is updated.
    unsafe {
        let Some(weapon) = site::weapon(ctx) else { return };
        let Some(snap) = snapshot(ctx.thread(), weapon.address()) else { return };
        let prev_ms = read(weapon.last_tick());
        let now_ms = site::now(ctx);
        let actions = weapon
            .user()
            .map_or(ActionMask::NONE, |u| ActionMask::from_bits(read(u.actions())));
        let next = step_mechanism(snap.spec, snap.state, prev_ms, now_ms, actions);
        MECHANISMS.with(ctx.thread(), |t| {
            if let Some(e) = t.find_mut(weapon.address()) {
                e.state = next;
            }
        });
    }
}

pub fn should_deny_aim(ctx: &Context<'_>) -> bool {
    // SAFETY: `mech.can_aim` ECX is the live weapon.
    let Some(weapon) = (unsafe { raw::site::mech_can_aim::weapon(ctx) }) else { return false };
    snapshot(ctx.thread(), weapon.address()).is_some_and(|s| s.spec.hip_only)
}

pub fn should_deny_sprint(ctx: &Context<'_>) -> bool {
    // SAFETY: `mech.can_sprint` ESI is the live weapon.
    let Some(weapon) = (unsafe { raw::site::mech_can_sprint::weapon(ctx) }) else { return false };
    let Some(snap) = snapshot(ctx.thread(), weapon.address()) else { return false };
    match snap.spec.kind {
        MechanismKind::Clockwork => snap.state.spin > 0,
        MechanismKind::Pneumatic if snap.spec.is_flamethrower => {
            // SAFETY: live weapon's user during can_sprint.
            let firing = unsafe {
                weapon
                    .user()
                    .is_some_and(|u| ActionMask::from_bits(read(u.actions())).intersection(ActionMask::FIRE) != ActionMask::NONE)
            };
            firing && snap.state.pressure >= 8
        }
        _ => false,
    }
}

pub fn should_reject_fire(ctx: &Context<'_>) -> bool {
    // SAFETY: `mech.want_fire` ESI is the live weapon.
    let Some(weapon) = (unsafe { raw::site::mech_want_fire::weapon(ctx) }) else { return false };
    let Some(snap) = snapshot(ctx.thread(), weapon.address()) else { return false };
    match snap.spec.kind {
        MechanismKind::Pneumatic => snap.spec.is_flamethrower && snap.state.pressure < 8,
        MechanismKind::Capacitor => snap.state.pressure < 24,
        MechanismKind::Clockwork => {
            if snap.state.pressure == 0
                || snap.state.spin < 115
                || clockwork_overheated(snap.state.heat, snap.state.spin)
            {
                return true;
            }
            // Dynamic cadence gate (150 -> 400 -> 600 RPM): enforce min interval since last shot.
            let (now_ms, last_shot) = unsafe {
                (read(weapon.last_tick()), read(weapon.recoil_calculator().last_shot()))
            };
            if last_shot != u32::MAX && now_ms != u32::MAX {
                let elapsed = now_ms.wrapping_sub(last_shot);
                if elapsed < clockwork_interval_ms(snap.state.spin, snap.state.pressure) {
                    return true;
                }
            }
            false
        }
    }
}

pub fn on_fire_loop_end(ctx: &mut Context<'_>) {
    // SAFETY: `mech.fire_loop_end` ECX is live weapon_fire_state.
    let Some(weapon) = (unsafe { raw::site::mech_fire_loop_end::state(ctx).and_then(|s| s.weapon()) }) else {
        return;
    };
    let Some(snap) = snapshot(ctx.thread(), weapon.address()) else { return };
    let stop = match snap.spec.kind {
        MechanismKind::Pneumatic => snap.spec.is_flamethrower && snap.state.pressure < 8,
        MechanismKind::Capacitor => snap.state.pressure < 24,
        MechanismKind::Clockwork => {
            snap.state.pressure == 0 || snap.state.heat >= 240 || snap.state.spin < 90
        }
    };
    if stop {
        ctx.set_reg8(Reg::Eax, 1);
    }
}

pub fn on_muzzle_speed(ctx: &mut Context<'_>) {
    // SAFETY: `mech.muzzle_speed` EBX is live weapon; XMM0 holds ammo muzzle_speed.
    let Some(weapon) = (unsafe { raw::site::mech_muzzle_speed::weapon(ctx) }) else { return };
    let Some(snap) = snapshot(ctx.thread(), weapon.address()) else { return };
    if snap.spec.is_flamethrower {
        return;
    }
    let scale = ballistic_scale(snap.spec.kind, snap.state.pressure);
    let scaled = ctx.xmm_f32(0) * scale;
    if scaled.is_finite() && scaled > 0.0 {
        ctx.set_xmm_f32(0, scaled);
    }
}

pub fn on_shot_cost(ctx: &Context<'_>) {
    // SAFETY: `mech.shot_cost` EBX is live weapon after shot emission.
    let Some(weapon) = (unsafe { raw::site::mech_shot_cost::weapon(ctx) }) else { return };
    MECHANISMS.with(ctx.thread(), |t| {
        if let Some(e) = t.find_mut(weapon.address()) {
            e.state.pressure = e.state.pressure.saturating_sub(e.spec.shot_cost);
            if e.spec.kind == MechanismKind::Clockwork {
                e.state.heat = e.state.heat.saturating_add(5);
            }
        }
    });
}

pub fn on_bullet_init(ctx: &Context<'_>) {
    // SAFETY: `mech.bullet_init` ESI is live bullet right after storing m_damage & m_pierce.
    unsafe {
        let Some(bullet) = raw::site::mech_bullet_init::bullet(ctx) else { return };
        let Some(item) = bullet.weapon_item() else { return };
        let weapon_addr = item.address().wrapping_sub(0x10);
        let Some(snap) = snapshot(ctx.thread(), weapon_addr) else { return };
        let scale = ballistic_scale(snap.spec.kind, snap.state.pressure);
        if (scale - 1.0).abs() < 1e-4 {
            return;
        }
        let dmg = read(bullet.damage()) * scale;
        let prc = read(bullet.pierce()) * scale;
        if dmg.is_finite() && dmg >= 0.0 {
            *bullet.damage() = dmg;
        }
        if prc.is_finite() && prc >= 0.0 {
            *bullet.pierce() = prc;
        }
    }
}

pub fn on_pierce_clamp(ctx: &mut Context<'_>) {
    let k = ctx.xmm_f32(0);
    if k.is_finite() && k > 1.0 {
        ctx.set_xmm_f32(0, 1.0);
    }
}

pub fn should_allow_reload(ctx: &Context<'_>) -> bool {
    // SAFETY: `mech.can_reload` ESI is live weapon.
    let Some(weapon) = (unsafe { raw::site::mech_can_reload::weapon(ctx) }) else { return false };
    unsafe { wants_pump(ctx.thread(), weapon) }
}

pub fn should_enter_reload_pred(ctx: &Context<'_>) -> bool {
    // SAFETY: `mech.reload_pred` ECX is live weapon.
    let Some(weapon) = (unsafe { raw::site::mech_reload_pred::weapon(ctx) }) else { return false };
    unsafe { wants_pump(ctx.thread(), weapon) }
}

pub fn apply_movement_speed(ctx: &mut Context<'_>) {
    // SAFETY: `medical.speed` EBX is the live player; XMM0 is desired speed ratio.
    let Some(player) = (unsafe { raw::site::medical_speed::player(ctx) }) else { return };
    let Some(weapon_addr) = (unsafe {
        player.held_item().and_then(|held| {
            let vt = read(held.vtable());
            (vt == raw::image::WEAPON_VTABLE || vt == raw::image::WEAPON_CORE_VTABLE)
                .then(|| held.weapon().address())
        })
    }) else {
        return;
    };
    let Some(snap) = snapshot(ctx.thread(), weapon_addr) else { return };
    if snap.spec.kind == MechanismKind::Clockwork && snap.state.spin > 0 {
        let factor = clockwork_speed_factor(snap.state.spin);
        ctx.set_xmm_f32(0, ctx.xmm_f32(0) * factor);
    }
}

/// Pure-math resolver distinguishing Tap R (< 280 ms -> magazine reload on release) from
/// Hold R >= 280 ms (continuous manual pump/crank without premature mag reload),
/// immediate 0 ms R-pump when the magazine is already full or reserve is empty,
/// plus immediate 0 ms dedicated `PUMP_WEAPON` keybind or Flamethrower RMB.
#[allow(clippy::too_many_arguments)]
pub fn resolve_pump_input(
    actions: ActionMask,
    key_pump: bool,
    is_flamethrower: bool,
    mag_full_or_no_reserve: bool,
    in_pump_mid: bool,
    hold_r_ms: &mut f32,
    was_r_held: &mut bool,
    dt_sec: f32,
) -> ActionMask {
    const HOLD_THRESHOLD_MS: f32 = 280.0;
    let reload_held = actions.intersection(ActionMask::RELOAD) != ActionMask::NONE;
    let chord_busy = actions.intersection(ActionMask::QUICK_USE) != ActionMask::NONE;
    let mut out = actions;
    let mut want_pump = false;
    if reload_held {
        if mag_full_or_no_reserve {
            // Cannot magazine-reload right now, so R pumps immediately on frame 1 (0 ms).
            out = out.without(ActionMask::RELOAD);
            want_pump = true;
            *hold_r_ms = HOLD_THRESHOLD_MS;
            *was_r_held = true;
        } else {
            // Suppress immediate RELOAD on frame 1 so holding R can reach the pump threshold
            // even when loaded < cap; quick taps emit RELOAD on release below.
            out = out.without(ActionMask::RELOAD);
            *hold_r_ms = (*hold_r_ms + dt_sec * 1000.0).min(1000.0);
            *was_r_held = true;
            if *hold_r_ms >= HOLD_THRESHOLD_MS {
                want_pump = true;
            }
        }
    } else {
        if *was_r_held && *hold_r_ms < HOLD_THRESHOLD_MS {
            out = out.union(ActionMask::RELOAD);
        }
        *hold_r_ms = 0.0;
        *was_r_held = false;
    }
    let flame_rmb_pump =
        is_flamethrower && actions.intersection(ActionMask::AIM) != ActionMask::NONE;
    if key_pump || flame_rmb_pump {
        want_pump = true;
    }
    // Clear `PUMP` mid-stroke (once State 314 has already entered and committed its bank) so
    // exiting State 314 back to `idle` while still holding R / RMB produces an immediate 0 -> 1
    // action-mask edge and chains the next pump stroke without stalling!
    if want_pump && !in_pump_mid && !chord_busy {
        out = out.union(ActionMask::PUMP);
    } else if !chord_busy {
        out = out.without(ActionMask::PUMP);
    }
    out
}

/// Synthesizes `ActionMask::PUMP` from `Action::PUMP_WEAPON`, `Hold R >= 280 ms` (or 0 ms when
/// magazine is full / no reserve), or Flamethrower RMB.
pub fn synthesize_pump_input(
    ctx: &mut Context<'_>,
    hold_r_ms: &mut f32,
    was_r_held: &mut bool,
    in_reload_ms: &mut f32,
    dt_sec: f32,
) {
    const STATE_RELOAD: u32 = 4;
    let Some(mut handler) = InputHandler::at_builder_end(ctx) else { return };
    let Some(held_id) = handler.live_held_weapon() else {
        *hold_r_ms = 0.0;
        *was_r_held = false;
        *in_reload_ms = 0.0;
        return;
    };
    let Some(snap) = snapshot(ctx.thread(), held_id.address()) else {
        *hold_r_ms = 0.0;
        *was_r_held = false;
        *in_reload_ms = 0.0;
        return;
    };
    // SAFETY: `live_held_weapon_raw` verified vtable is a live `weapon` / `weapon_core`.
    let (mag_full_or_no_reserve, in_reload) = handler
        .live_held_weapon_raw()
        .map_or((false, false), |weapon| unsafe {
            let loaded = read(weapon.loaded());
            let cap = read(weapon.capacity());
            let reserve = weapon.retained_ammo().map_or(0u16, |a| read(a.count()));
            let state_id = weapon.state().map_or(0, |s| read(s.id()));
            ((cap > 0 && loaded >= cap) || reserve == 0, state_id == STATE_RELOAD)
        });
    if in_reload {
        *in_reload_ms = (*in_reload_ms + dt_sec * 1000.0).min(5000.0);
    } else {
        *in_reload_ms = 0.0;
    }
    let in_pump_mid = in_reload && *in_reload_ms >= 200.0;
    let actions = handler.actions();
    let key_pump = handler.action_present(Action::PUMP_WEAPON);
    let next = resolve_pump_input(
        actions,
        key_pump,
        snap.spec.is_flamethrower,
        mag_full_or_no_reserve,
        in_pump_mid,
        hold_r_ms,
        was_r_held,
        dt_sec,
    );
    if next != actions {
        handler.set_actions(next);
    }
}

/// Applies local Z-axis rotation `angle` in-place on a row-major 4x4 bone matrix (preserves translation).
fn rotate_bone_local_z(mat: &mut [f32; 16], angle: f32) {
    let (s, c) = sin_cos(angle);
    let r0 = [mat[0], mat[1], mat[2]];
    let r1 = [mat[4], mat[5], mat[6]];
    for j in 0..3 {
        mat[j] = c * r0[j] + s * r1[j];
        mat[4 + j] = -s * r0[j] + c * r1[j];
    }
}

/// Applies local X-axis rotation `angle` in-place on a row-major 4x4 bone matrix (preserves translation).
fn rotate_bone_local_x(mat: &mut [f32; 16], angle: f32) {
    let (s, c) = sin_cos(angle);
    let r1 = [mat[4], mat[5], mat[6]];
    let r2 = [mat[8], mat[9], mat[10]];
    for j in 0..3 {
        mat[4 + j] = c * r1[j] + s * r2[j];
        mat[8 + j] = -s * r1[j] + c * r2[j];
    }
}

/// Applies local Z-axis translation `dz` along the bone's own Z axis (reciprocating twin bolts/barrels).
fn translate_bone_local_z(mat: &mut [f32; 16], dz: f32) {
    mat[12] += mat[8] * dz;
    mat[13] += mat[9] * dz;
    mat[14] += mat[10] * dz;
}

/// Procedural bone submission at `sights.pair_pose` (`0x244F3F`):
/// - Tikhar (`4510`): 6-chamber hexagonal rotary magazine (`rotor_drum`, bone 12) stepping 60 deg every 3 shots.
/// - Clockwork Gatling (`4514`): planetary gear train, torsion spring, reciprocating twin bolts, smooth tension needle.
/// - Workshop Flamethrower (`4513`): 4-digit mechanical fuel odometer reels (`count_01..04`).
pub fn submit_gatling_pose(ctx: &Context<'_>) -> bool {
    use raw::site::sights_pair_pose as site;
    // SAFETY: `sights.pair_pose` has live weapon (EBX), draw frame (EBP), and renderer (EDI).
    unsafe {
        let (Some(weapon), Some(frame), Some(renderer)) =
            (site::weapon(ctx), site::frame(ctx), site::renderer(ctx))
        else {
            return false;
        };
        let Some(snap) = snapshot(ctx.thread(), weapon.address()) else { return false };
        let is_tikhar = snap.spec.kind == MechanismKind::Pneumatic && !snap.spec.is_flamethrower;
        if snap.spec.kind != MechanismKind::Clockwork && !snap.spec.is_flamethrower && !is_tikhar {
            return false;
        }
        let Some(model) = weapon.model() else { return false };
        let count = read(frame.bone_count()) as usize;
        let src = frame.bones();
        if src.is_null() || count == 0 || count > MAX_BONES {
            return false;
        }

        let mut pose = [[0.0f32; 16]; MAX_BONES];
        let src_slice = core::slice::from_raw_parts(src.cast::<[f32; 16]>(), count);
        pose[..count].copy_from_slice(src_slice);

        if is_tikhar {
            // Tikhar 13-bone custom skeleton (`metro_tikhar.skeleton`) canonical BFS bone 12 = `rotor_drum`.
            // 6 chambers x 3 bearings/chamber: index the steel rotor cage + parented bearings by 60 deg
            // smoothly over ~0.15 s every 3rd shot so the bearings ride rigidly inside the drum channels.
            const BONE_ROTOR_DRUM: usize = 12;
            const CHAMBER_STEP: f32 = core::f32::consts::TAU / 6.0;
            if count <= BONE_ROTOR_DRUM {
                return false;
            }
            let now_ms = read(weapon.last_tick());
            let last_shot = read(weapon.recoil_calculator().last_shot());
            let loaded = read(weapon.loaded());
            let rotor_angle = GEAR_PHASES.with(ctx.thread(), |slots| {
                let entry = if let Some(e) = slots.iter_mut().find(|s| s.is_some_and(|p| p.weapon == weapon.address())) {
                    e
                } else if let Some(free) = slots.iter_mut().find(|s| s.is_none()) {
                    *free = Some(GearPhase {
                        weapon: weapon.address(),
                        phase: 0.0,
                        display_pressure: f32::from(snap.state.pressure),
                        rotor_angle: 0.0,
                        rotor_target: 0.0,
                        shots_mod3: 0,
                        prev_last_shot: last_shot,
                        prev_loaded: loaded,
                        last_ms: now_ms,
                    });
                    free
                } else {
                    return 0.0f32;
                };
                let Some(p) = entry.as_mut() else { return 0.0 };
                let dt = if p.last_ms != u32::MAX && now_ms != u32::MAX {
                    (now_ms.wrapping_sub(p.last_ms).min(100)) as f32 * 0.001
                } else {
                    0.0
                };
                p.last_ms = now_ms;
                if loaded > p.prev_loaded {
                    // Magazine reload: reset rotor alignment cleanly.
                    p.shots_mod3 = 0;
                    p.rotor_target = 0.0;
                    p.rotor_angle = 0.0;
                } else if last_shot != p.prev_last_shot && last_shot != u32::MAX {
                    p.shots_mod3 = p.shots_mod3.saturating_add(1);
                    if p.shots_mod3 >= 3 {
                        p.shots_mod3 = 0;
                        p.rotor_target += CHAMBER_STEP;
                    }
                }
                p.prev_last_shot = last_shot;
                p.prev_loaded = loaded;
                let diff = p.rotor_target - p.rotor_angle;
                if diff.abs() > 1e-4 && dt > 0.0 {
                    let step = (CHAMBER_STEP / 0.15) * dt;
                    if diff > 0.0 {
                        p.rotor_angle = (p.rotor_angle + step).min(p.rotor_target);
                    } else {
                        p.rotor_angle = (p.rotor_angle - step).max(p.rotor_target);
                    }
                }
                p.rotor_angle
            });
            rotate_bone_local_z(&mut pose[BONE_ROTOR_DRUM], rotor_angle);
            let Some(scene_renderer) = renderer.scene_renderer() else { return false };
            raw::engine_update_skeleton(
                Some(scene_renderer),
                Some(model.skinned()),
                pose.as_ptr().cast(),
                pose.as_ptr().cast(),
                count as u32,
            );
            return true;
        }

        if snap.spec.is_flamethrower {
            // Flamethrower 13-bone custom skeleton (`metro_flamethrower.skeleton`) canonical BFS indices:
            // `count_01 = 4`, `count_02 = 10`, `count_03 = 12`, `count_04 = 5` (axle along local -X).
            const STEP_RAD: f32 = core::f32::consts::TAU / 10.0;
            const ODOM_BONES: [usize; 4] = [4, 10, 12, 5];
            if count > 12 {
                let fuel = u32::from(read(weapon.loaded()));
                let digits = [
                    (fuel / 1000) % 10,
                    (fuel / 100) % 10,
                    (fuel / 10) % 10,
                    fuel % 10,
                ];
                for (&bidx, &d) in ODOM_BONES.iter().zip(digits.iter()) {
                    rotate_bone_local_x(&mut pose[bidx], (d as f32) * STEP_RAD);
                }
            }
            let Some(scene_renderer) = renderer.scene_renderer() else { return false };
            raw::engine_update_skeleton(
                Some(scene_renderer),
                Some(model.skinned()),
                pose.as_ptr().cast(),
                pose.as_ptr().cast(),
                count as u32,
            );
            return true;
        }

        let now_ms = read(weapon.last_tick());
        let target_p = f32::from(snap.state.pressure);
        let (phase, disp_p) = GEAR_PHASES.with(ctx.thread(), |slots| {
            let entry = if let Some(e) = slots.iter_mut().find(|s| s.is_some_and(|p| p.weapon == weapon.address())) {
                e
            } else if let Some(free) = slots.iter_mut().find(|s| s.is_none()) {
                *free = Some(GearPhase {
                    weapon: weapon.address(),
                    phase: 0.0,
                    display_pressure: target_p,
                    rotor_angle: 0.0,
                    rotor_target: 0.0,
                    shots_mod3: 0,
                    prev_last_shot: u32::MAX,
                    prev_loaded: 0,
                    last_ms: now_ms,
                });
                free
            } else {
                return (0.0f32, target_p);
            };
            let Some(p) = entry.as_mut() else { return (0.0, target_p) };
            let dt = if p.last_ms != u32::MAX && now_ms != u32::MAX {
                (now_ms.wrapping_sub(p.last_ms).min(100)) as f32 * 0.001
            } else {
                0.0
            };
            p.last_ms = now_ms;
            // Angular velocity proportional to spin (up to ~10 Hz = 62.8 rad/s at full 600 RPM).
            let omega = (f32::from(snap.state.spin) / 255.0) * 62.83185;
            p.phase += omega * dt;
            if p.phase >= core::f32::consts::TAU {
                p.phase -= core::f32::consts::TAU;
            }
            // Smooth damped tension indicator sweep (rises smoothly over crank stroke, drops crisply on fire).
            let diff = target_p - p.display_pressure;
            if diff.abs() < 0.05 || dt <= 0.0 {
                p.display_pressure = target_p;
            } else if diff > 0.0 {
                let step = (diff * (6.5 * dt).min(1.0)).min(140.0 * dt);
                p.display_pressure = (p.display_pressure + step).min(target_p);
            } else {
                let step = (-diff * (16.0 * dt).min(1.0)).min(420.0 * dt);
                p.display_pressure = (p.display_pressure - step).max(target_p);
            }
            (p.phase, p.display_pressure)
        });

        // Gatling custom 22-bone skeleton (`metro_gatling.skeleton`) canonical BFS CRC32 indices
        // (matching Vostok `skeleton_cook` runtime bone order; tension ring is rendered by
        // `metro_ammo` on its true tilted dial normal):
        const BONE_SPRING_DRIVE: usize = 3;
        const BONE_CENTER_SHAFT: usize = 4;
        const BONE_GEAR02: usize = 6;
        const BONE_GEAR03: usize = 8;
        const BONE_ECCENTRIC_GEAR: usize = 12;
        const BONE_BOLT_LEFT: usize = 13;
        const BONE_DISTRIBUTION: usize = 14;
        const BONE_BOLT_RIGHT: usize = 15;
        const BONE_GEAR01: usize = 16;
        const BONE_TORSION_SPRING: usize = 17;

        let (s0, _) = sin_cos(phase);
        if count > BONE_TORSION_SPRING {
            rotate_bone_local_z(&mut pose[BONE_CENTER_SHAFT], phase);
            rotate_bone_local_x(&mut pose[BONE_ECCENTRIC_GEAR], phase);
            rotate_bone_local_z(&mut pose[BONE_GEAR01], phase);
            rotate_bone_local_z(&mut pose[BONE_GEAR02], phase * 4.0);
            rotate_bone_local_z(&mut pose[BONE_GEAR03], -phase);
            rotate_bone_local_z(&mut pose[BONE_SPRING_DRIVE], phase);

            let spring_rad = (disp_p / 255.0) * (45.0 * core::f32::consts::PI / 180.0);
            rotate_bone_local_z(&mut pose[BONE_TORSION_SPRING], spring_rad);

            translate_bone_local_z(&mut pose[BONE_BOLT_LEFT], 0.03085 * (1.0 - s0));
            translate_bone_local_z(&mut pose[BONE_BOLT_RIGHT], 0.03070 * (1.0 + s0));
            translate_bone_local_z(&mut pose[BONE_DISTRIBUTION], 0.00920 * (1.0 - s0));
        }
        let Some(scene_renderer) = renderer.scene_renderer() else { return false };
        raw::engine_update_skeleton(
            Some(scene_renderer),
            Some(model.skinned()),
            pose.as_ptr().cast(),
            pose.as_ptr().cast(),
            count as u32,
        );
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ballistic_scales_match_green_and_red_zones() {
        assert!((ballistic_scale(MechanismKind::Pneumatic, 0) - 0.12).abs() < 1e-5);
        assert!((ballistic_scale(MechanismKind::Pneumatic, 102) - 0.384).abs() < 1e-3);
        assert!((ballistic_scale(MechanismKind::Pneumatic, 204) - 1.0).abs() < 1e-5);
        assert!((ballistic_scale(MechanismKind::Pneumatic, 255) - 1.2).abs() < 1e-5);
        assert!((ballistic_scale(MechanismKind::Capacitor, 0) - 0.15).abs() < 1e-5);
        assert!((ballistic_scale(MechanismKind::Capacitor, 204) - 1.0).abs() < 1e-5);
        assert!((ballistic_scale(MechanismKind::Capacitor, 255) - 1.25).abs() < 1e-5);
        assert_eq!(ballistic_scale(MechanismKind::Clockwork, 10), 1.0);
    }

    #[test]
    fn stateless_tick_is_rollback_additive_across_substeps() {
        let cap_spec = MechanismSpec {
            kind: MechanismKind::Capacitor,
            hip_only: false,
            is_flamethrower: false,
            shot_cost: 64,
            pump_gain: 64,
        };
        let start = MechanismState { pressure: 100, spin: 0, heat: 0 };
        let one_jump = step_mechanism(cap_spec, start, 1000, 1540, ActionMask::NONE);
        let mut stepped = start;
        for t in (1000..1540).step_by(54) {
            stepped = step_mechanism(cap_spec, stepped, t, t + 54, ActionMask::NONE);
        }
        assert_eq!(one_jump, stepped);
        assert_eq!(one_jump.pressure, 130);

        // Tap R (< 280 ms) emits RELOAD on release without premature frame-1 reload;
        // Hold R (>= 280 ms) emits PUMP without ever emitting RELOAD;
        // Mid-stroke (`in_pump_mid = true`) clears PUMP so exit back to idle chains cleanly!
        let (mut hold_ms, mut was_held) = (0.0f32, false);
        let f1 = resolve_pump_input(ActionMask::RELOAD, false, false, false, false, &mut hold_ms, &mut was_held, 0.05);
        assert_eq!(f1, ActionMask::NONE);
        let rel = resolve_pump_input(ActionMask::NONE, false, false, false, false, &mut hold_ms, &mut was_held, 0.05);
        assert_eq!(rel, ActionMask::RELOAD);
        for _ in 0..5 {
            let m = resolve_pump_input(ActionMask::RELOAD, false, false, false, false, &mut hold_ms, &mut was_held, 0.05);
            assert_eq!(m, ActionMask::NONE);
        }
        let pump = resolve_pump_input(ActionMask::RELOAD, false, false, false, false, &mut hold_ms, &mut was_held, 0.05);
        assert_eq!(pump, ActionMask::PUMP);
        let mid = resolve_pump_input(ActionMask::RELOAD, false, false, false, true, &mut hold_ms, &mut was_held, 0.05);
        assert_eq!(mid, ActionMask::NONE);
        let chain = resolve_pump_input(ActionMask::RELOAD, false, false, false, false, &mut hold_ms, &mut was_held, 0.05);
        assert_eq!(chain, ActionMask::PUMP);
        let done = resolve_pump_input(ActionMask::NONE, false, false, false, false, &mut hold_ms, &mut was_held, 0.05);
        assert_eq!(done, ActionMask::NONE);
        // Full mag -> 0 ms instant pump on frame 1.
        let instant = resolve_pump_input(ActionMask::RELOAD, false, false, true, false, &mut hold_ms, &mut was_held, 0.016);
        assert_eq!(instant, ActionMask::PUMP);
        let _ = resolve_pump_input(ActionMask::NONE, false, false, true, false, &mut hold_ms, &mut was_held, 0.016);
        // Flamethrower RMB pumps immediately on frame 1.
        let rmb = resolve_pump_input(ActionMask::AIM, false, true, false, false, &mut hold_ms, &mut was_held, 0.016);
        assert_eq!(rmb, ActionMask::AIM.union(ActionMask::PUMP));
        // Active artefact chord (`QUICK_USE != 0`) is never overwritten with PUMP.
        let chord = ActionMask::from_bits(1 << 14).union(ActionMask::RELOAD);
        let guarded = resolve_pump_input(chord, false, false, true, false, &mut hold_ms, &mut was_held, 0.016);
        assert_eq!(guarded.intersection(ActionMask::PUMP), ActionMask::NONE);

        // Overpressure pneumatic red-zone bleed stops cleanly at 204.
        let pneu_spec = MechanismSpec {
            kind: MechanismKind::Pneumatic,
            hip_only: false,
            is_flamethrower: false,
            shot_cost: 14,
            pump_gain: 44,
        };
        let high = MechanismState { pressure: 210, spin: 0, heat: 0 };
        let bled = step_mechanism(pneu_spec, high, 0, 4000, ActionMask::NONE);
        assert_eq!(bled.pressure, 204);
    }

    #[test]
    fn gatling_spin_cadence_and_overheat_behave_deterministically() {
        let spec = MechanismSpec {
            kind: MechanismKind::Clockwork,
            hip_only: true,
            is_flamethrower: false,
            shot_cost: 3,
            pump_gain: 55,
        };
        let mut st = MechanismState::initial(MechanismKind::Clockwork);
        for t in (0..600).step_by(50) {
            st = step_mechanism(spec, st, t, t + 50, ActionMask::AIM);
        }
        assert_eq!(st.spin, 255);
        assert!(st.pressure < 204, "dry pre-spin should consume spring tension");
        assert_eq!(clockwork_interval_ms(255, 200), 100);
        assert!(clockwork_interval_ms(115, 200) > 250);
        assert!((clockwork_speed_factor(255) - 0.65).abs() < 1e-5);
        assert!(clockwork_overheated(240, 255));
        assert!(clockwork_overheated(215, 0));
        assert!(!clockwork_overheated(200, 0));
    }
}
