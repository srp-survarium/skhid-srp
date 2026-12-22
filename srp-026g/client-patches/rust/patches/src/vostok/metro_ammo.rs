//! Render-only live ammo, animated mechanisms (Shambler drum, Revolver cylinder &
//! speedloader, Ashot chambers, Valve single-shot breech), and 3D tumbling shell
//! casing ejection for the nine Metro weapons (`4501..=4509`).
//!
//! All per-weapon state is heap-allocated via `engine_malloc` inside [`LiveAmmo`]
//! so `Option<LiveAmmo>` stays 4 bytes in `FITTED` with zero `.bss` growth.
//! Nothing here writes to simulation state or serialized fields.

use core::ffi::CStr;
use core::ptr::NonNull;

use weapon_modules::{Affine, DictId};

use super::carry_flower::Model;
use super::carry_runtime::Scene;
use super::clock::FrameClock;
use super::gun_cook::{allocator, free};
use super::hook::Thread;
use super::world::{read, write_floats};
use crate::raw;

const LABEL: &CStr = c"srp metro ammo";
const IDENTITY: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0,
    0.0, 1.0, 0.0, 0.0,
    0.0, 0.0, 1.0, 0.0,
    0.0, 0.0, 0.0, 1.0,
];

const PI: f32 = core::f32::consts::PI;
const TAU: f32 = core::f32::consts::TAU;
const FRAC_PI_3: f32 = core::f32::consts::FRAC_PI_3;
const CASING_TTL: f32 = 0.65;
const GRAVITY: f32 = -9.81;
const MAX_CASINGS: usize = 8;

/// Weapon state IDs (`survarium::weapon_state::id`, +0x124).
const STATE_RELOAD: u32 = 4;

// --- Per-weapon static model path tables ---

const KALASH_AMMO: &[&CStr] = &[
    c"weapons/attach/metro/ammo/kalash_01", c"weapons/attach/metro/ammo/kalash_02",
    c"weapons/attach/metro/ammo/kalash_03", c"weapons/attach/metro/ammo/kalash_04",
    c"weapons/attach/metro/ammo/kalash_05", c"weapons/attach/metro/ammo/kalash_06",
    c"weapons/attach/metro/ammo/kalash_07", c"weapons/attach/metro/ammo/kalash_08",
    c"weapons/attach/metro/ammo/kalash_09", c"weapons/attach/metro/ammo/kalash_10",
    c"weapons/attach/metro/ammo/kalash_11", c"weapons/attach/metro/ammo/kalash_12",
    c"weapons/attach/metro/ammo/kalash_13", c"weapons/attach/metro/ammo/kalash_14",
    c"weapons/attach/metro/ammo/kalash_15", c"weapons/attach/metro/ammo/kalash_16",
    c"weapons/attach/metro/ammo/kalash_17", c"weapons/attach/metro/ammo/kalash_18",
    c"weapons/attach/metro/ammo/kalash_19", c"weapons/attach/metro/ammo/kalash_20",
    c"weapons/attach/metro/ammo/kalash_21", c"weapons/attach/metro/ammo/kalash_22",
    c"weapons/attach/metro/ammo/kalash_23", c"weapons/attach/metro/ammo/kalash_24",
    c"weapons/attach/metro/ammo/kalash_25", c"weapons/attach/metro/ammo/kalash_26",
    c"weapons/attach/metro/ammo/kalash_27", c"weapons/attach/metro/ammo/kalash_28",
    c"weapons/attach/metro/ammo/kalash_29", c"weapons/attach/metro/ammo/kalash_30",
];

const BASTARD_AMMO: &[&CStr] = &[
    c"weapons/attach/metro/ammo/bastard_00", c"weapons/attach/metro/ammo/bastard_01",
    c"weapons/attach/metro/ammo/bastard_02", c"weapons/attach/metro/ammo/bastard_03",
    c"weapons/attach/metro/ammo/bastard_04", c"weapons/attach/metro/ammo/bastard_05",
    c"weapons/attach/metro/ammo/bastard_06", c"weapons/attach/metro/ammo/bastard_07",
    c"weapons/attach/metro/ammo/bastard_08", c"weapons/attach/metro/ammo/bastard_09",
    c"weapons/attach/metro/ammo/bastard_10", c"weapons/attach/metro/ammo/bastard_11",
    c"weapons/attach/metro/ammo/bastard_12", c"weapons/attach/metro/ammo/bastard_13",
    c"weapons/attach/metro/ammo/bastard_14", c"weapons/attach/metro/ammo/bastard_15",
    c"weapons/attach/metro/ammo/bastard_16", c"weapons/attach/metro/ammo/bastard_17",
    c"weapons/attach/metro/ammo/bastard_18", c"weapons/attach/metro/ammo/bastard_19",
    c"weapons/attach/metro/ammo/bastard_20", c"weapons/attach/metro/ammo/bastard_21",
    c"weapons/attach/metro/ammo/bastard_22", c"weapons/attach/metro/ammo/bastard_23",
    c"weapons/attach/metro/ammo/bastard_24", c"weapons/attach/metro/ammo/bastard_25",
    c"weapons/attach/metro/ammo/bastard_26", c"weapons/attach/metro/ammo/bastard_27",
    c"weapons/attach/metro/ammo/bastard_28", c"weapons/attach/metro/ammo/bastard_29",
    c"weapons/attach/metro/ammo/bastard_30",
];

const BULLDOG_AMMO: &[&CStr] = &[
    c"weapons/attach/metro/ammo/bulldog_01", c"weapons/attach/metro/ammo/bulldog_02",
    c"weapons/attach/metro/ammo/bulldog_03", c"weapons/attach/metro/ammo/bulldog_04",
    c"weapons/attach/metro/ammo/bulldog_05", c"weapons/attach/metro/ammo/bulldog_06",
    c"weapons/attach/metro/ammo/bulldog_07", c"weapons/attach/metro/ammo/bulldog_08",
    c"weapons/attach/metro/ammo/bulldog_09", c"weapons/attach/metro/ammo/bulldog_10",
    c"weapons/attach/metro/ammo/bulldog_11", c"weapons/attach/metro/ammo/bulldog_12",
    c"weapons/attach/metro/ammo/bulldog_13", c"weapons/attach/metro/ammo/bulldog_14",
    c"weapons/attach/metro/ammo/bulldog_15", c"weapons/attach/metro/ammo/bulldog_16",
    c"weapons/attach/metro/ammo/bulldog_17", c"weapons/attach/metro/ammo/bulldog_18",
    c"weapons/attach/metro/ammo/bulldog_19", c"weapons/attach/metro/ammo/bulldog_20",
    c"weapons/attach/metro/ammo/bulldog_21", c"weapons/attach/metro/ammo/bulldog_22",
    c"weapons/attach/metro/ammo/bulldog_23", c"weapons/attach/metro/ammo/bulldog_24",
    c"weapons/attach/metro/ammo/bulldog_25", c"weapons/attach/metro/ammo/bulldog_26",
    c"weapons/attach/metro/ammo/bulldog_27", c"weapons/attach/metro/ammo/bulldog_28",
    c"weapons/attach/metro/ammo/bulldog_29", c"weapons/attach/metro/ammo/bulldog_30",
];

const STALLION_AMMO: &[&CStr] = &[
    c"weapons/attach/metro/ammo/stallion_01", c"weapons/attach/metro/ammo/stallion_02",
    c"weapons/attach/metro/ammo/stallion_03", c"weapons/attach/metro/ammo/stallion_04",
    c"weapons/attach/metro/ammo/stallion_05", c"weapons/attach/metro/ammo/stallion_06",
    c"weapons/attach/metro/ammo/stallion_07", c"weapons/attach/metro/ammo/stallion_08",
];

const SAMMY_AMMO: &[&CStr] = &[
    c"weapons/attach/metro/ammo/sammy_01", c"weapons/attach/metro/ammo/sammy_02",
    c"weapons/attach/metro/ammo/sammy_03", c"weapons/attach/metro/ammo/sammy_04",
    c"weapons/attach/metro/ammo/sammy_05", c"weapons/attach/metro/ammo/sammy_06",
    c"weapons/attach/metro/ammo/sammy_07", c"weapons/attach/metro/ammo/sammy_08",
    c"weapons/attach/metro/ammo/sammy_09", c"weapons/attach/metro/ammo/sammy_10",
    c"weapons/attach/metro/ammo/sammy_11", c"weapons/attach/metro/ammo/sammy_12",
    c"weapons/attach/metro/ammo/sammy_13", c"weapons/attach/metro/ammo/sammy_14",
    c"weapons/attach/metro/ammo/sammy_15", c"weapons/attach/metro/ammo/sammy_16",
    c"weapons/attach/metro/ammo/sammy_17", c"weapons/attach/metro/ammo/sammy_18",
    c"weapons/attach/metro/ammo/sammy_19", c"weapons/attach/metro/ammo/sammy_20",
    c"weapons/attach/metro/ammo/sammy_21", c"weapons/attach/metro/ammo/sammy_22",
    c"weapons/attach/metro/ammo/sammy_23", c"weapons/attach/metro/ammo/sammy_24",
    c"weapons/attach/metro/ammo/sammy_25",
];

const SHELL_545_8: &[&CStr] = &[
    c"weapons/attach/metro/ammo/shell_545_0", c"weapons/attach/metro/ammo/shell_545_1",
    c"weapons/attach/metro/ammo/shell_545_2", c"weapons/attach/metro/ammo/shell_545_3",
    c"weapons/attach/metro/ammo/shell_545_4", c"weapons/attach/metro/ammo/shell_545_5",
    c"weapons/attach/metro/ammo/shell_545_6", c"weapons/attach/metro/ammo/shell_545_7",
];

const SHELL_HANDGUN_8: &[&CStr] = &[
    c"weapons/attach/metro/ammo/shell_handgun_0", c"weapons/attach/metro/ammo/shell_handgun_1",
    c"weapons/attach/metro/ammo/shell_handgun_2", c"weapons/attach/metro/ammo/shell_handgun_3",
    c"weapons/attach/metro/ammo/shell_handgun_4", c"weapons/attach/metro/ammo/shell_handgun_5",
    c"weapons/attach/metro/ammo/shell_handgun_6", c"weapons/attach/metro/ammo/shell_handgun_7",
];

const SHELL_HANDGUN_4: &[&CStr] = &[
    c"weapons/attach/metro/ammo/shell_handgun_0", c"weapons/attach/metro/ammo/shell_handgun_1",
    c"weapons/attach/metro/ammo/shell_handgun_2", c"weapons/attach/metro/ammo/shell_handgun_3",
];

const SHELL_762X54_2: &[&CStr] = &[
    c"weapons/attach/metro/ammo/shell_762x54_0",
    c"weapons/attach/metro/ammo/shell_762x54_1",
];

const SHELL_12GA_6: &[&CStr] = &[
    c"weapons/attach/metro/ammo/shell_12ga_0", c"weapons/attach/metro/ammo/shell_12ga_1",
    c"weapons/attach/metro/ammo/shell_12ga_2", c"weapons/attach/metro/ammo/shell_12ga_3",
    c"weapons/attach/metro/ammo/shell_12ga_4", c"weapons/attach/metro/ammo/shell_12ga_5",
];

const SHELL_12GA_2: &[&CStr] = &[
    c"weapons/attach/metro/ammo/shell_12ga_0",
    c"weapons/attach/metro/ammo/shell_12ga_1",
];

const VALVE_PARTS: &[&CStr] = &[
    c"weapons/attach/metro/ammo/valve_live_0",
    c"weapons/attach/metro/ammo/valve_spent_0",
];

const SHAMBLER_PARTS: &[&CStr] = &[
    c"weapons/attach/metro/ammo/shambler_drum_ring",
    c"weapons/attach/metro/ammo/shambler_shell_0",
    c"weapons/attach/metro/ammo/shambler_shell_1",
    c"weapons/attach/metro/ammo/shambler_shell_2",
    c"weapons/attach/metro/ammo/shambler_shell_3",
    c"weapons/attach/metro/ammo/shambler_shell_4",
    c"weapons/attach/metro/ammo/shambler_shell_5",
    c"weapons/attach/metro/ammo/shambler_hand_shell",
];

const REVOLVER_PARTS: &[&CStr] = &[
    c"weapons/attach/metro/ammo/rev_live_0",
    c"weapons/attach/metro/ammo/rev_live_1",
    c"weapons/attach/metro/ammo/rev_live_2",
    c"weapons/attach/metro/ammo/rev_live_3",
    c"weapons/attach/metro/ammo/rev_live_4",
    c"weapons/attach/metro/ammo/rev_live_5",
    c"weapons/attach/metro/ammo/rev_spent_0",
    c"weapons/attach/metro/ammo/rev_spent_1",
    c"weapons/attach/metro/ammo/rev_spent_2",
    c"weapons/attach/metro/ammo/rev_spent_3",
    c"weapons/attach/metro/ammo/rev_spent_4",
    c"weapons/attach/metro/ammo/rev_spent_5",
    c"weapons/attach/metro/ammo/rev_speedloader",
];

const ASHOT_PARTS: &[&CStr] = &[
    c"weapons/attach/metro/ammo/ashot_live_0",
    c"weapons/attach/metro/ammo/ashot_live_1",
    c"weapons/attach/metro/ammo/ashot_spent_0",
    c"weapons/attach/metro/ammo/ashot_spent_1",
];

// Hard weapons (4510..=4514) live ammo, gauge needles, coils, drum, thermal glow
const TIKHAR_PARTS: &[&CStr] = &[
    c"weapons/attach/metro/ammo/tikhar_needle",
    c"weapons/attach/metro/ammo/tikhar_ball_00",
    c"weapons/attach/metro/ammo/tikhar_ball_01",
    c"weapons/attach/metro/ammo/tikhar_ball_02",
    c"weapons/attach/metro/ammo/tikhar_ball_03",
    c"weapons/attach/metro/ammo/tikhar_ball_04",
    c"weapons/attach/metro/ammo/tikhar_ball_05",
    c"weapons/attach/metro/ammo/tikhar_ball_06",
    c"weapons/attach/metro/ammo/tikhar_ball_07",
];

const RAILGUN_PARTS: &[&CStr] = &[
    c"weapons/attach/metro/ammo/railgun_needle",
    c"weapons/attach/metro/ammo/railgun_coil_0",
    c"weapons/attach/metro/ammo/railgun_coil_1",
    c"weapons/attach/metro/ammo/railgun_coil_2",
    c"weapons/attach/metro/ammo/railgun_coil_3",
];

const HELSING_PARTS: &[&CStr] = &[
    c"weapons/attach/metro/ammo/helsing_drum_ring",
    c"weapons/attach/metro/ammo/helsing_bolt_0",
    c"weapons/attach/metro/ammo/helsing_bolt_1",
    c"weapons/attach/metro/ammo/helsing_bolt_2",
    c"weapons/attach/metro/ammo/helsing_bolt_3",
    c"weapons/attach/metro/ammo/helsing_bolt_4",
    c"weapons/attach/metro/ammo/helsing_bolt_5",
    c"weapons/attach/metro/ammo/helsing_bolt_6",
    c"weapons/attach/metro/ammo/helsing_bolt_7",
    c"weapons/attach/metro/ammo/helsing_rail_bolt",
];

const FLAMETHROWER_PARTS: &[&CStr] = &[
    c"weapons/attach/metro/ammo/flame_pressure_needle",
    c"weapons/attach/metro/ammo/flame_fuel_needle",
];

const GATLING_PARTS: &[&CStr] = &[
    c"weapons/attach/metro/ammo/gatling_tension_needle",
    c"weapons/attach/metro/ammo/gatling_glow_0",
    c"weapons/attach/metro/ammo/gatling_glow_1",
    c"weapons/attach/metro/ammo/gatling_glow_2",
];

#[derive(Clone, Copy)]
enum GunKind {
    MagSteps {
        mag_bone: u16,
        empty_model: bool,
        eject_offset: [f32; 3],
        eject_vel: [f32; 3],
    },
    Valve,
    Shambler,
    Revolver,
    Ashot,
    Tikhar,
    Railgun,
    Helsing,
    Flamethrower,
    Gatling,
}

#[derive(Clone, Copy)]
struct GunAmmoSpec {
    kind: GunKind,
    primary: &'static [&'static CStr],
    casings: &'static [&'static CStr],
}

fn gun_spec(gun: DictId) -> Option<GunAmmoSpec> {
    match gun.get() {
        4501 => Some(GunAmmoSpec {
            kind: GunKind::MagSteps {
                mag_bone: 3,
                empty_model: false,
                eject_offset: [0.020, 0.0445, -0.1275],
                eject_vel: [2.15, 1.25, 0.35],
            },
            primary: KALASH_AMMO,
            casings: SHELL_545_8,
        }),
        4502 => Some(GunAmmoSpec {
            kind: GunKind::MagSteps {
                mag_bone: 4,
                empty_model: true,
                eject_offset: [0.022, 0.0280, -0.0850],
                eject_vel: [2.25, 1.15, 0.30],
            },
            primary: BASTARD_AMMO,
            casings: SHELL_HANDGUN_8,
        }),
        4503 => Some(GunAmmoSpec {
            kind: GunKind::Valve,
            primary: VALVE_PARTS,
            casings: SHELL_762X54_2,
        }),
        4504 => Some(GunAmmoSpec {
            kind: GunKind::MagSteps {
                mag_bone: 4,
                empty_model: false,
                // Bullpup ejection port is behind the grip; eject forward-right so brass clears cleanly into view.
                eject_offset: [0.022, 0.0250, 0.1348],
                eject_vel: [2.20, 1.05, -0.35],
            },
            primary: BULLDOG_AMMO,
            casings: SHELL_545_8,
        }),
        4505 => Some(GunAmmoSpec {
            kind: GunKind::Shambler,
            primary: SHAMBLER_PARTS,
            casings: SHELL_12GA_6,
        }),
        4506 => Some(GunAmmoSpec {
            kind: GunKind::MagSteps {
                mag_bone: 3,
                empty_model: false,
                eject_offset: [0.015, 0.0265, -0.0437],
                eject_vel: [1.95, 1.35, 0.45],
            },
            primary: STALLION_AMMO,
            casings: SHELL_HANDGUN_4,
        }),
        4507 => Some(GunAmmoSpec {
            kind: GunKind::MagSteps {
                mag_bone: 5,
                empty_model: false,
                eject_offset: [0.020, 0.0553, -0.1400],
                eject_vel: [2.15, 1.25, 0.30],
            },
            primary: SAMMY_AMMO,
            casings: SHELL_545_8,
        }),
        4508 => Some(GunAmmoSpec {
            kind: GunKind::Revolver,
            primary: REVOLVER_PARTS,
            // Revolver reuses its 6 `rev_spent_0..5` models directly as its 3D dump casings.
            casings: &[],
        }),
        4509 => Some(GunAmmoSpec {
            kind: GunKind::Ashot,
            primary: ASHOT_PARTS,
            casings: SHELL_12GA_2,
        }),
        4510 => Some(GunAmmoSpec {
            kind: GunKind::Tikhar,
            primary: TIKHAR_PARTS,
            casings: &[],
        }),
        4511 => Some(GunAmmoSpec {
            kind: GunKind::Railgun,
            primary: RAILGUN_PARTS,
            casings: &[],
        }),
        4512 => Some(GunAmmoSpec {
            kind: GunKind::Helsing,
            primary: HELSING_PARTS,
            casings: &[],
        }),
        4513 => Some(GunAmmoSpec {
            kind: GunKind::Flamethrower,
            primary: FLAMETHROWER_PARTS,
            casings: &[],
        }),
        4514 => Some(GunAmmoSpec {
            kind: GunKind::Gatling,
            primary: GATLING_PARTS,
            casings: SHELL_545_8,
        }),
        _ => None,
    }
}

/// Total number of extra `STATIC_MODEL` requests needed for `gun` (0 for non-Metro weapons).
pub(super) fn request_count(gun: DictId) -> usize {
    gun_spec(gun).map_or(0, |s| s.primary.len() + s.casings.len())
}

/// Iterator over every `STATIC_MODEL` path needed for `gun`, in request order.
pub(super) fn request_paths(gun: DictId) -> impl Iterator<Item = &'static CStr> + Clone {
    let (a, b): (&[&CStr], &[&CStr]) = match gun_spec(gun) {
        Some(s) => (s.primary, s.casings),
        None => (&[], &[]),
    };
    a.iter().copied().chain(b.iter().copied())
}

// --- Pure-f32 math helpers (no libm, no u64 division) ---

/// Fast `sin_cos` good to `< 1e-6` across any angle in `no_std`.
fn sin_cos_approx(angle: f32) -> (f32, f32) {
    ragdoll::math::sin_cos(angle)
}

/// Row-major 180-degree Y-axis rotation matrix (flips `+X`/`+Z` in `engine_weapon_locator`'s `extra`).
const ROT_Y_PI: [f32; 16] = [
    -1.0, 0.0, 0.0, 0.0,
    0.0, 1.0, 0.0, 0.0,
    0.0, 0.0, -1.0, 0.0,
    0.0, 0.0, 0.0, 1.0,
];

/// Squared world-space distance between the translation columns of two row-major 4x4 matrices.
fn dist_sq_mat(a: &[f32; 16], b: &[f32; 16]) -> f32 {
    let dx = a[12] - b[12];
    let dy = a[13] - b[13];
    let dz = a[14] - b[14];
    dx * dx + dy * dy + dz * dz
}

/// Bone-driven Revolver reload phase (matches `magnum/reload.b-spline` at any reload-speed multiplier).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum RevolverPhase {
    /// Crane opens and `patron1..6` (`bones 9..14`) tumble out of the cylinder (`f0..f60`).
    Dumping,
    /// `patrons` rides the speedloader (`cartridge`, `bone 8`) up into the open cylinder (`f61..f104`).
    Inserting,
    /// Fresh rounds are seated in the open cylinder while the empty speedloader pulls away (`f105..f179`).
    Seated,
}

fn revolver_next_phase(phase: RevolverPhase, dist_pc_sq: f32, dist_pd_sq: f32) -> RevolverPhase {
    match phase {
        RevolverPhase::Dumping if dist_pc_sq < 0.08 * 0.08 => RevolverPhase::Inserting,
        RevolverPhase::Inserting if dist_pd_sq < 0.042 * 0.042 => RevolverPhase::Seated,
        other => other,
    }
}

/// Row-major Z-axis rotation matrix (for `engine_weapon_locator`'s `extra` argument).
/// Smooth damped needle/indicator value in `[0.0, 255.0]` so pumping/cranking/recharging sweeps
/// smoothly across the dial (~0.32 s) instead of teleporting in a single frame, while firing drops crisply.
fn smooth_pressure(cur: &mut Option<f32>, target_u8: u8, dt: f32) -> f32 {
    let target = f32::from(target_u8);
    let val = match *cur {
        None => target,
        Some(prev) => {
            let diff = target - prev;
            if diff.abs() < 0.05 || dt <= 0.0 {
                target
            } else if diff > 0.0 {
                let step = (diff * (6.5 * dt).min(1.0)).min(140.0 * dt);
                (prev + step).min(target)
            } else {
                let step = (-diff * (16.0 * dt).min(1.0)).min(420.0 * dt);
                (prev - step).max(target)
            }
        }
    };
    *cur = Some(val);
    val
}

/// Normalizes Helsing's `bowstring_mid` axial distance from `offset` (`0.2487 m` uncocked ->
/// `0.0668 m` cocked) into `[0.0, 1.0]` draw progress so the revolving drum rotates in exact
/// 1:1 mechanical lockstep with the live bowstring draw stroke.
fn helsing_bowstring_draw_u(dz_abs: f32) -> f32 {
    const UNCOCKED_Z: f32 = 0.245;
    const COCKED_Z: f32 = 0.070;
    ((UNCOCKED_Z - dz_abs) / (UNCOCKED_Z - COCKED_Z)).clamp(0.0, 1.0)
}

/// Smooth Helsing 8-chamber drum rotation driven directly by live bowstring draw progress `u`
/// in `[0.0, 1.0]`: rotates `-45 deg` CW (`10:30 -> 12:00`) with a `+5.0 deg` ratchet overshoot
/// peaking at `u = 0.78` before settling cleanly as the bowstring latches.
fn helsing_drum_angle_from_draw(from: f32, to: f32, draw_u: f32) -> f32 {
    const OVERSHOOT_FRAC: f32 = 5.0 / 45.0;
    let u = draw_u.clamp(0.0, 1.0);
    if u <= 0.0 {
        return from;
    }
    if u >= 1.0 {
        return to;
    }
    let delta = to - from;
    if u < 0.78 {
        let s = u / 0.78;
        let ease = s * s * (3.0 - 2.0 * s);
        from + delta * (1.0 + OVERSHOOT_FRAC) * ease
    } else {
        let s = (u - 0.78) / 0.22;
        let settle = s * s * (3.0 - 2.0 * s);
        from + delta * (1.0 + OVERSHOOT_FRAC * (1.0 - settle))
    }
}

/// Synchronizes Helsing's 8 drum chambers + top rail bolt to `count` total rounds at `drum_step`.
/// Chamber `(drum_step % 8)` is at 12:00 (fed onto top rail), while chambers `+1, +2, ...` sit CCW behind it
/// (10:30, 9:00, ...) ready to rotate CW into 12:00 on successive shots.
fn helsing_sync_chambers(count: usize, drum_step: i32) -> ([bool; 8], bool) {
    let mut chambers = [false; 8];
    if count == 0 {
        return (chambers, false);
    }
    let top = drum_step.rem_euclid(8) as usize;
    let in_drum = count.saturating_sub(1).min(7);
    for d in 1..=in_drum {
        chambers[(top + d) % 8] = true;
    }
    (chambers, true)
}

fn rot_z_matrix(angle: f32) -> [f32; 16] {
    let (s, c) = sin_cos_approx(angle);
    [
        c, s, 0.0, 0.0,
        -s, c, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ]
}

/// Builds a row-major 4x4 rotation matrix around an arbitrary unit axis `u` by `angle` radians
/// (row-vector convention: `p' = p * R`, matching `rot_z_matrix` when `u = [0, 0, 1]`).
fn rot_axis_matrix(u: [f32; 3], angle: f32) -> [f32; 16] {
    let (s, c) = sin_cos_approx(angle);
    let t = 1.0 - c;
    let [ux, uy, uz] = u;
    [
        c + ux * ux * t,          ux * uy * t + uz * s,     ux * uz * t - uy * s, 0.0,
        uy * ux * t - uz * s,     c + uy * uy * t,          uy * uz * t + ux * s, 0.0,
        uz * ux * t + uy * s,     uz * uy * t - ux * s,     c + uz * uz * t,      0.0,
        0.0,                      0.0,                      0.0,                  1.0,
    ]
}

/// Row-major 4x4 matrix multiplication `a * b`.
fn mul4(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    let mut out = [0.0f32; 16];
    for r in 0..4 {
        for c in 0..4 {
            out[r * 4 + c] = a[r * 4] * b[c]
                + a[r * 4 + 1] * b[4 + c]
                + a[r * 4 + 2] * b[8 + c]
                + a[r * 4 + 3] * b[12 + c];
        }
    }
    out
}

/// Builds a row-major XYZ Euler rotation matrix around origin.
fn euler_matrix(rx: f32, ry: f32, rz: f32) -> [f32; 16] {
    let (sx, cx) = sin_cos_approx(rx);
    let (sy, cy) = sin_cos_approx(ry);
    let (sz, cz) = sin_cos_approx(rz);
    [
        cy * cz, cy * sz, -sy, 0.0,
        sx * sy * cz - cx * sz, sx * sy * sz + cx * cz, sx * cy, 0.0,
        cx * sy * cz + sx * sz, cx * sy * sz - sx * cz, cx * cy, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ]
}

/// Writes a placement into a zeroed `WeaponLocatorStorage`.
unsafe fn init_locator(bone: u16, offset: Affine) -> raw::WeaponLocatorStorage {
    let mut rec = raw::WeaponLocatorStorage::zeroed();
    unsafe {
        write_floats(rec.handle().offset(), offset.matrix());
        rec.handle().bone().write(bone);
    }
    rec
}

/// Smooth Shambler drum angle interpolation (`+60 deg` with `+8 deg` damped overshoot over `0.18 s`).
fn shambler_drum_angle(from: f32, to: f32, elapsed: f32) -> f32 {
    const DUR: f32 = 0.18;
    const OVERSHOOT: f32 = 8.0 * PI / 180.0;
    if elapsed <= 0.0 {
        return from;
    }
    if elapsed >= DUR {
        return to;
    }
    let u = elapsed / DUR;
    let inv = 1.0 - u;
    let ease = 1.0 - inv * inv * inv;
    let dir = if to >= from { 1.0 } else { -1.0 };
    let (s, _) = sin_cos_approx(PI * u);
    from + (to - from) * ease + dir * OVERSHOOT * s * inv
}

/// Computes `min(cap, loaded + reserve)` for Revolver/Ashot speedloader/chamber insertion.
fn available_to_load(loaded: usize, reserve: usize, cap: usize) -> usize {
    loaded.saturating_add(reserve).min(cap)
}

// --- 3D Tumbling Casing Pool (per-weapon, heap-owned inside LiveAmmoInner) ---

#[derive(Clone, Copy)]
struct FlyingCasing {
    active: bool,
    model_idx: usize,
    age: f32,
    pos: [f32; 3],
    vel: [f32; 3],
    base_rot: [f32; 16],
    ang_vel: [f32; 3],
}

impl FlyingCasing {
    const EMPTY: Self = Self {
        active: false,
        model_idx: 0,
        age: 0.0,
        pos: [0.0; 3],
        vel: [0.0; 3],
        base_rot: IDENTITY,
        ang_vel: [0.0; 3],
    };
}

struct CasingPool {
    pool_start: usize,
    pool_len: usize,
    cursor: usize,
    rng: u16,
    slots: [FlyingCasing; MAX_CASINGS],
}

impl CasingPool {
    fn new(pool_start: usize, pool_len: usize, seed: u32) -> Self {
        let low = ((seed ^ (seed >> 16)) as u16) | 1;
        Self {
            pool_start,
            pool_len: pool_len.min(MAX_CASINGS),
            cursor: 0,
            rng: low,
            slots: [FlyingCasing::EMPTY; MAX_CASINGS],
        }
    }

    fn next_unit(&mut self) -> f32 {
        // 16-bit full-period xorshift in [0, 1) — zero division, zero syscalls.
        let mut x = self.rng;
        x ^= x << 7;
        x ^= x >> 9;
        x ^= x << 8;
        self.rng = x;
        f32::from(x) * (1.0 / 65536.0)
    }

    /// Spawns a casing from a weapon-locator world matrix `origin` using the next pool model.
    fn spawn_from_pool(&mut self, origin: &[f32; 16], gun_vel: [f32; 3], local_vel: [f32; 3]) {
        if self.pool_len == 0 {
            return;
        }
        let slot_i = self.cursor % self.pool_len;
        self.cursor = self.cursor.wrapping_add(1);
        let model_idx = self.pool_start + slot_i;
        self.spawn_into_slot(slot_i, model_idx, origin, gun_vel, local_vel);
    }

    fn spawn_into_slot(
        &mut self,
        slot_i: usize,
        model_idx: usize,
        origin: &[f32; 16],
        gun_vel: [f32; 3],
        local_vel: [f32; 3],
    ) {
        let [v_right, v_up, v_back] = local_vel;
        let j1 = 0.88 + 0.24 * self.next_unit();
        let j2 = 0.88 + 0.24 * self.next_unit();
        let j3 = 0.80 + 0.40 * self.next_unit();
        // Vostok weapon-local (-Z muzzle) basis: +X = shooter's right, +Y = up, +Z = back.
        let right = [origin[0], origin[1], origin[2]];
        let up = [origin[4], origin[5], origin[6]];
        let back = [origin[8], origin[9], origin[10]];
        let vr = v_right * j1;
        let vu = v_up * j2;
        let vb = v_back * j3;
        let vel = [
            gun_vel[0] + right[0] * vr + up[0] * vu + back[0] * vb,
            gun_vel[1] + right[1] * vr + up[1] * vu + back[1] * vb,
            gun_vel[2] + right[2] * vr + up[2] * vu + back[2] * vb,
        ];
        let mut base_rot = *origin;
        base_rot[12] = 0.0;
        base_rot[13] = 0.0;
        base_rot[14] = 0.0;
        base_rot[15] = 1.0;
        let wx = 12.0 + 14.0 * self.next_unit();
        let wy = -10.0 + 20.0 * self.next_unit();
        let wz = 10.0 + 14.0 * self.next_unit();
        self.slots[slot_i] = FlyingCasing {
            active: true,
            model_idx,
            age: 0.0,
            pos: [origin[12], origin[13], origin[14]],
            vel,
            base_rot,
            ang_vel: [wx, wy, wz],
        };
    }

    /// Steps every active casing and presents (or removes on TTL expiry) its model.
    unsafe fn tick(&mut self, dt: f32, models: &[Model], scene: &Scene, drawn: Option<(u8, u8)>) {
        for slot in &mut self.slots {
            if !slot.active {
                continue;
            }
            slot.age += dt;
            let Some(model) = models.get(slot.model_idx) else {
                slot.active = false;
                continue;
            };
            let m = model.get();
            if slot.age >= CASING_TTL || drawn.is_none() {
                unsafe { scene.remove(m) };
                slot.active = false;
                continue;
            }
            let (foreground, movable) = drawn.unwrap();
            let t = slot.age;
            let mut mat = mul4(
                &euler_matrix(slot.ang_vel[0] * t, slot.ang_vel[1] * t, slot.ang_vel[2] * t),
                &slot.base_rot,
            );
            mat[12] = slot.pos[0] + slot.vel[0] * t;
            mat[13] = slot.pos[1] + slot.vel[1] * t + 0.5 * GRAVITY * t * t;
            mat[14] = slot.pos[2] + slot.vel[2] * t;
            mat[15] = 1.0;
            unsafe {
                if let Some(instance) = m.render_instance().instance() {
                    instance.foreground().write(foreground);
                    instance.movable().write(movable);
                }
                scene.present(m, &mat);
            }
        }
    }

    fn clear_flags(&mut self) {
        for slot in &mut self.slots {
            slot.active = false;
        }
    }
}

// --- Per-weapon mode state ---

#[derive(Clone, Copy, PartialEq, Eq)]
enum Chamber {
    Empty,
    Live,
    Spent,
}

enum AmmoMode {
    MagSteps {
        at: raw::WeaponLocatorStorage,
        eject_at: raw::WeaponLocatorStorage,
        eject_vel: [f32; 3],
        lying: Option<Affine>,
        empty_model: bool,
        step_count: usize,
        shown: Option<usize>,
    },
    Shambler {
        drum_at: raw::WeaponLocatorStorage,
        hand_at: raw::WeaponLocatorStorage,
        eject_at: raw::WeaponLocatorStorage,
        lying: Option<Affine>,
        occupied: [bool; 6],
        drum_step: i32,
        angle_from: f32,
        angle_to: f32,
        anim_age: f32,
        prev_hand_z: f32,
        hand_inserted_cycle: bool,
        in_reload: bool,
    },
    Revolver {
        drum_at: raw::WeaponLocatorStorage,
        cartridge_at: raw::WeaponLocatorStorage,
        patrons_at: raw::WeaponLocatorStorage,
        lying: Option<Affine>,
        chambers: [Chamber; 6],
        drum_step: usize,
        in_reload: bool,
        phase: RevolverPhase,
        insert_count: usize,
        committed_loaded: Option<usize>,
    },
    Ashot {
        top_at: raw::WeaponLocatorStorage,
        bot_at: raw::WeaponLocatorStorage,
        lying_top: Option<Affine>,
        lying_bot: Option<Affine>,
        chambers: [Chamber; 2],
        in_reload: bool,
        reload_age: f32,
        two_barrel: bool,
        ejected: bool,
        insert_count: usize,
    },
    Valve {
        patron_at: raw::WeaponLocatorStorage,
        eject_at: raw::WeaponLocatorStorage,
        in_reload: bool,
        reload_age: f32,
        ejected: bool,
    },
    Tikhar {
        needle_at: raw::WeaponLocatorStorage,
        rotor_at: raw::WeaponLocatorStorage,
        lying_needle: Option<Affine>,
        lying_rotor: Option<Affine>,
        display_pressure: Option<f32>,
        in_reload: bool,
        is_mag_reload: bool,
        reload_age: f32,
        reload_balls: usize,
    },
    Railgun {
        needle_at: raw::WeaponLocatorStorage,
        coil_at: raw::WeaponLocatorStorage,
        display_pressure: Option<f32>,
    },
    Helsing {
        drum_at: raw::WeaponLocatorStorage,
        rail_at: raw::WeaponLocatorStorage,
        offset_at: raw::WeaponLocatorStorage,
        bowstring_at: raw::WeaponLocatorStorage,
        lying_drum: Option<Affine>,
        lying_rail: Option<Affine>,
        chambers: [bool; 8],
        rail_loaded: bool,
        chambers_init: bool,
        drum_step: i32,
        angle_from: f32,
        angle_to: f32,
        pending_feed_slot: Option<usize>,
        cock_saw_uncocked: bool,
        cock_max_draw: f32,
        in_reload: bool,
        reload_age: f32,
        reload_bolts: usize,
        reload_swapped: bool,
        reload_tactical: bool,
    },
    Flamethrower {
        pressure_at: raw::WeaponLocatorStorage,
        fuel_at: raw::WeaponLocatorStorage,
        lying_p: Option<Affine>,
        lying_f: Option<Affine>,
        display_pressure: Option<f32>,
    },
    Gatling {
        needle_at: raw::WeaponLocatorStorage,
        glow_at: raw::WeaponLocatorStorage,
        eject_at: raw::WeaponLocatorStorage,
        eject_alt: bool,
        display_pressure: Option<f32>,
    },
}

struct LiveAmmoInner {
    first: NonNull<Model>,
    count: usize,
    room: usize,
    clock: FrameClock,
    initialized: bool,
    prev_loaded: u8,
    prev_last_shot: u32,
    prev_gun_pos: Option<[f32; 3]>,
    mode: AmmoMode,
    casings: CasingPool,
}

impl Drop for LiveAmmoInner {
    fn drop(&mut self) {
        unsafe {
            let slice = core::slice::from_raw_parts_mut(self.first.as_ptr(), self.count);
            core::ptr::drop_in_place(slice);
            free(self.first.as_ptr() as usize as u32);
        }
    }
}

/// Heap-boxed live ammo + 3D casing pool so `Option<LiveAmmo>` stays 4 bytes in `FITTED`.
pub(super) struct LiveAmmo(NonNull<LiveAmmoInner>);

impl Drop for LiveAmmo {
    fn drop(&mut self) {
        unsafe {
            core::ptr::drop_in_place(self.0.as_ptr());
            free(self.0.as_ptr() as usize as u32);
        }
    }
}

impl LiveAmmo {
    /// Allocates heap-boxed state for `gun`, returning `None` for non-Metro weapons or OOM.
    pub(super) fn new(gun: DictId, seed: u32) -> Option<Self> {
        let spec = gun_spec(gun)?;
        let room = spec.primary.len() + spec.casings.len();
        let alloc = allocator()?;
        let bytes = u32::try_from(room.max(1).checked_mul(core::mem::size_of::<Model>())?).ok()?;
        let memory = unsafe { raw::engine_malloc(alloc, bytes, LABEL.as_ptr().cast()) };
        let first = NonNull::new(memory.cast::<Model>())?;

        let mode = unsafe {
            match spec.kind {
                GunKind::MagSteps { mag_bone, empty_model, eject_offset, eject_vel } => AmmoMode::MagSteps {
                    at: init_locator(mag_bone, Affine::IDENTITY),
                    eject_at: init_locator(1, Affine::translation(eject_offset[0], eject_offset[1], eject_offset[2])),
                    eject_vel,
                    lying: None,
                    empty_model,
                    step_count: spec.primary.len(),
                    shown: None,
                },
                GunKind::Shambler => AmmoMode::Shambler {
                    // Exact `loc_magazine` of `ubo_body` in `offset` (-Z muzzle) space.
                    drum_at: init_locator(1, Affine::translation(0.0, 0.01212, -0.05585)),
                    hand_at: init_locator(7, Affine::IDENTITY),
                    // Spawn above-right of the 12 o'clock breech (clearing the 2 o'clock drum clip).
                    eject_at: init_locator(1, Affine::translation(0.028, 0.056, -0.045)),
                    lying: None,
                    occupied: [true; 6],
                    drum_step: 0,
                    angle_from: 0.0,
                    angle_to: 0.0,
                    anim_age: 1.0,
                    prev_hand_z: 0.0,
                    hand_inserted_cycle: false,
                    in_reload: false,
                },
                GunKind::Revolver => AmmoMode::Revolver {
                    drum_at: init_locator(15, Affine::IDENTITY),
                    // Shift speedloader -45 mm forward in `cartridge` (-Z muzzle) bone space so its
                    // front cup holds the brass rims of `patron1..6` and aligns with `metro_revolver`'s cylinder.
                    cartridge_at: init_locator(8, Affine::translation(0.0, 0.0, -0.045)),
                    patrons_at: init_locator(2, Affine::IDENTITY),
                    lying: None,
                    chambers: [Chamber::Live; 6],
                    drum_step: 0,
                    in_reload: false,
                    phase: RevolverPhase::Dumping,
                    insert_count: 6,
                    committed_loaded: None,
                },
                GunKind::Ashot => AmmoMode::Ashot {
                    // Seated on `patron_1` (bone 9) and `patron_2` (bone 8) with exact delta from
                    // `toz34` bores to Ashot's upper/lower bores (`+0.04447` / `+0.02323` Y, `+0.00157` Z),
                    // so shells follow the left hand cleanly out of & into both barrels during reload!
                    top_at: init_locator(9, Affine::translation(0.0, 0.04447, 0.00157)),
                    bot_at: init_locator(8, Affine::translation(0.0, 0.02323, 0.00157)),
                    lying_top: None,
                    lying_bot: None,
                    chambers: [Chamber::Live; 2],
                    in_reload: false,
                    reload_age: 0.0,
                    two_barrel: true,
                    ejected: false,
                    insert_count: 2,
                },
                GunKind::Valve => AmmoMode::Valve {
                    // `patron` (bone 7) is authored directly from Metro's `ammo_sniper_api` in Valve's
                    // `offset` space (`loc_ammo_ventil_5`), tracking spent extraction, right-hand pouch
                    // carry, open-breech seating, and bolt chambering 1:1!
                    patron_at: init_locator(7, Affine::IDENTITY),
                    eject_at: init_locator(1, Affine::translation(0.018, 0.0448, -0.0675)),
                    in_reload: false,
                    reload_age: 0.0,
                    ejected: false,
                },
                GunKind::Tikhar => AmmoMode::Tikhar {
                    // Exact `jn_tihar_pneumo_arrow` dial center in `metro_tikhar` offset space (`shift = [0, 0.108, -0.163]`)
                    needle_at: init_locator(1, Affine::translation(-0.0246, 0.1294, 0.0737)),
                    // Parent 8 steel balls directly to canonical BFS bone `3` (`magazin`, `loc_mag_makeshift_small`)
                    // so the linear makeshift strip bearings ride rigidly with the magazine on reload!
                    rotor_at: init_locator(3, Affine::IDENTITY),
                    lying_needle: None,
                    lying_rotor: None,
                    display_pressure: None,
                    in_reload: false,
                    is_mag_reload: false,
                    reload_age: 0.0,
                    reload_balls: 8,
                },
                GunKind::Railgun => AmmoMode::Railgun {
                    // Exact `jn_tihar_electrics_arrow` dial center (`shift = [0, 0.108, -0.163]`); coils baked in offset space
                    needle_at: init_locator(1, Affine::translation(-0.0246, 0.1166, 0.0762)),
                    coil_at: init_locator(1, Affine::IDENTITY),
                    display_pressure: None,
                },
                GunKind::Helsing => AmmoMode::Helsing {
                    // Parent revolving 8-bolt drum to canonical BFS bone `9` (`magazin` in 22-bone
                    // `metro_helsing.skeleton`) so it sits horizontally in the receiver cradle AND
                    // follows the left hand during drum-swap reloads!
                    drum_at: init_locator(9, Affine::IDENTITY),
                    // Exact `loc_arrow` position on Helsing's top bolt rail in Vostok `offset` space
                    // (`[0.0, 0.0717, -0.2466]`): places bolt tip dead-on `loc_fire_point` (`-0.4155`)
                    // and rear nock at `bowstring_mid` (`Y = +0.0718`).
                    rail_at: init_locator(1, Affine::translation(0.0, 0.0717, -0.2466)),
                    offset_at: init_locator(1, Affine::IDENTITY),
                    bowstring_at: init_locator(14, Affine::IDENTITY),
                    lying_drum: None,
                    lying_rail: None,
                    chambers: [false, true, true, true, true, true, true, true],
                    rail_loaded: true,
                    chambers_init: false,
                    drum_step: 0,
                    angle_from: 0.0,
                    angle_to: 0.0,
                    pending_feed_slot: None,
                    cock_saw_uncocked: false,
                    cock_max_draw: 1.0,
                    in_reload: false,
                    reload_age: 0.0,
                    reload_bolts: 8,
                    reload_swapped: false,
                    reload_tactical: false,
                },
                GunKind::Flamethrower => AmmoMode::Flamethrower {
                    // Exact `jn_flame_pressure_arrow_root` & `jn_flame_fuel_arrow_root` at
                    // `scale = 0.94, shift_vostok = [0.000, 0.055, -0.180]` in `offset`-local space
                    pressure_at: init_locator(1, Affine::translation(-0.0143, 0.1585, -0.1116)),
                    fuel_at: init_locator(1, Affine::translation(0.0014, 0.1374, -0.0040)),
                    lying_p: None,
                    lying_f: None,
                    display_pressure: None,
                },
                GunKind::Gatling => AmmoMode::Gatling {
                    // Exact `jn_gatling_indicator_root` & `loc_shell_point` in `offset`-local space
                    needle_at: init_locator(1, Affine::translation(-0.0566, 0.1344, -0.1029)),
                    glow_at: init_locator(1, Affine::IDENTITY),
                    eject_at: init_locator(1, Affine::translation(0.0000, 0.0393, -0.3305)),
                    eject_alt: false,
                    display_pressure: None,
                },
            }
        };

        let inner = LiveAmmoInner {
            first,
            count: 0,
            room,
            clock: FrameClock::UNSTARTED,
            initialized: false,
            prev_loaded: 0,
            prev_last_shot: u32::MAX,
            prev_gun_pos: None,
            mode,
            casings: CasingPool::new(spec.primary.len(), spec.casings.len(), seed),
        };
        let box_bytes = u32::try_from(core::mem::size_of::<LiveAmmoInner>()).ok()?;
        let boxed = unsafe { raw::engine_malloc(alloc, box_bytes, LABEL.as_ptr().cast()) };
        let Some(ptr) = NonNull::new(boxed.cast::<LiveAmmoInner>()) else {
            free(first.as_ptr() as usize as u32);
            return None;
        };
        unsafe { ptr.write(inner) };
        Some(Self(ptr))
    }

    pub(super) fn push(&mut self, model: Model) -> bool {
        let this = unsafe { self.0.as_mut() };
        if this.count >= this.room {
            return false;
        }
        unsafe { this.first.add(this.count).write(model) };
        this.count += 1;
        true
    }

    /// Removes every owned ammo/mechanism/casing model from `scene` safely.
    pub(super) unsafe fn remove_all(&mut self, scene: &Scene) {
        let this = unsafe { self.0.as_mut() };
        let models = unsafe { core::slice::from_raw_parts(this.first.as_ptr(), this.count) };
        for m in models {
            unsafe { scene.remove(m.get()) };
        }
        this.casings.clear_flags();
        this.prev_gun_pos = None;
        if let AmmoMode::MagSteps { shown, .. } = &mut this.mode {
            *shown = None;
        }
    }

    /// Per-frame render update from `attachments::draw`.
    pub(super) unsafe fn draw(
        &mut self,
        thread: &Thread,
        weapon: raw::Weapon,
        frame: raw::WeaponDrawFrame,
        scene: &Scene,
        drawn: Option<(u8, u8)>,
    ) {
        let this = unsafe { self.0.as_mut() };
        let dt = this.clock.tick(thread).clamp(0.0, 0.05);
        let models = unsafe { core::slice::from_raw_parts(this.first.as_ptr(), this.count) };

        let cap = unsafe { read(weapon.capacity()) };
        let loaded = unsafe { read(weapon.loaded()) };
        let has_chamber = unsafe { read(weapon.has_chamber()) != 0 };
        let chambered = has_chamber && unsafe { read(weapon.chamber()) != 0 };
        let effective_loaded = loaded.saturating_add(u8::from(chambered));
        let last_shot = unsafe { read(weapon.recoil_calculator().last_shot()) };
        let state_id = unsafe { weapon.state().map_or(0, |s| read(s.id())) };
        let reserve = unsafe {
            weapon
                .retained_ammo()
                .map_or(0usize, |item| usize::from(read(item.count())))
        };

        // Detect shot edge (ignore initial frame and lobby where cap == 0)
        let mut shots_fired: usize = 0;
        let mut rounds_added: usize = 0;
        if cap > 0 {
            if !this.initialized {
                this.initialized = true;
                this.prev_loaded = effective_loaded;
                this.prev_last_shot = last_shot;
                // Sync initial chamber states to actual loaded count
                match &mut this.mode {
                    AmmoMode::Shambler { occupied, .. } => {
                        for (i, occ) in occupied.iter_mut().enumerate() {
                            *occ = i < usize::from(loaded);
                        }
                    }
                    AmmoMode::Revolver { chambers, .. } => {
                        for (i, ch) in chambers.iter_mut().enumerate() {
                            *ch = if i < usize::from(loaded) { Chamber::Live } else { Chamber::Empty };
                        }
                    }
                    AmmoMode::Ashot { chambers, .. } => {
                        chambers[0] = if loaded >= 1 { Chamber::Live } else { Chamber::Empty };
                        chambers[1] = if loaded >= 2 { Chamber::Live } else { Chamber::Empty };
                    }
                    _ => {}
                }
            } else {
                let shot_edge = last_shot != this.prev_last_shot && last_shot != u32::MAX;
                if effective_loaded < this.prev_loaded && (shot_edge || state_id != STATE_RELOAD) {
                    shots_fired = usize::from(this.prev_loaded - effective_loaded);
                } else if shot_edge && !has_chamber {
                    shots_fired = 1;
                }
                if effective_loaded > this.prev_loaded {
                    rounds_added = usize::from(effective_loaded - this.prev_loaded);
                }
                this.prev_loaded = effective_loaded;
                this.prev_last_shot = last_shot;
            }
        }

        // Helper closure to present a model at a matrix with weapon's (foreground, movable)
        let present_model = |idx: usize, mat: &[f32; 16]| {
            if let Some(model) = models.get(idx) {
                let m = model.get();
                unsafe {
                    if let Some((fg, mov)) = drawn {
                        if let Some(inst) = m.render_instance().instance() {
                            inst.foreground().write(fg);
                            inst.movable().write(mov);
                        }
                        scene.present(m, mat);
                    } else {
                        scene.remove(m);
                    }
                }
            }
        };
        let hide_model = |idx: usize| {
            if let Some(model) = models.get(idx) {
                unsafe { scene.remove(model.get()) };
            }
        };

        let world = unsafe { frame.world() };
        let bones = unsafe { frame.bones() };
        let gun_vel = if !world.is_null() {
            let gun_pos = unsafe {
                let w = core::slice::from_raw_parts(world.cast::<f32>(), 16);
                [w[12], w[13], w[14]]
            };
            let vel = if let Some(prev) = this.prev_gun_pos
                && dt > 1e-4
            {
                let inv = 1.0 / dt;
                let dv = [
                    (gun_pos[0] - prev[0]) * inv,
                    (gun_pos[1] - prev[1]) * inv,
                    (gun_pos[2] - prev[2]) * inv,
                ];
                let v2 = dv[0] * dv[0] + dv[1] * dv[1] + dv[2] * dv[2];
                if v2 <= 144.0 { dv } else { [0.0; 3] }
            } else {
                [0.0; 3]
            };
            this.prev_gun_pos = Some(gun_pos);
            vel
        } else {
            [0.0; 3]
        };

        match &mut this.mode {
            AmmoMode::MagSteps { at, eject_at, eject_vel, empty_model, step_count, shown, .. } => {
                let max_rounds = if *empty_model {
                    step_count.saturating_sub(1)
                } else {
                    *step_count
                };
                let rounds = if cap > 0 { usize::from(loaded) } else { max_rounds };
                let want = if *step_count == 0 {
                    None
                } else if *empty_model {
                    Some(rounds.min(*step_count - 1))
                } else {
                    rounds.checked_sub(1).map(|i| i.min(*step_count - 1))
                };
                if *shown != want {
                    if let Some(old_idx) = *shown {
                        hide_model(old_idx);
                    }
                    *shown = want;
                }
                if let Some(idx) = want {
                    let mut m = [0.0f32; 16];
                    unsafe {
                        raw::engine_weapon_locator(m.as_mut_ptr(), Some(at.handle()), world, bones, IDENTITY.as_ptr());
                    }
                    present_model(idx, &m);
                }
                if shots_fired > 0 && drawn.is_some() {
                    let mut em = [0.0f32; 16];
                    unsafe {
                        raw::engine_weapon_locator(em.as_mut_ptr(), Some(eject_at.handle()), world, bones, IDENTITY.as_ptr());
                    }
                    for _ in 0..shots_fired.min(3) {
                        this.casings.spawn_from_pool(&em, gun_vel, *eject_vel);
                    }
                }
            }

            AmmoMode::Shambler {
                drum_at,
                hand_at,
                eject_at,
                occupied,
                drum_step,
                angle_from,
                angle_to,
                anim_age,
                prev_hand_z,
                hand_inserted_cycle,
                in_reload,
                ..
            } => {
                *anim_age = (*anim_age + dt).min(1.0);
                if cap == 0 {
                    // Lobby preview: 6/6 live shells statically seated in the drum (`ammo_00` at 12 o'clock).
                    let mut dm = [0.0f32; 16];
                    unsafe {
                        raw::engine_weapon_locator(dm.as_mut_ptr(), Some(drum_at.handle()), world, bones, IDENTITY.as_ptr());
                    }
                    present_model(0, &dm);
                    for k in 0..6 {
                        present_model(1 + k, &dm);
                    }
                    hide_model(7);
                } else {
                    // Fire: empty the 12 o'clock barrel chamber (`drum_step % 6`), eject 12ga hull,
                    // and advance `drum_step` forward (+60 deg per step) onto the next live chamber!
                    if shots_fired > 0 {
                        for _ in 0..shots_fired.min(6) {
                            let top = ((*drum_step).rem_euclid(6)) as usize;
                            occupied[top] = false;
                            let cur = shambler_drum_angle(*angle_from, *angle_to, *anim_age);
                            let mut step_delta = 1i32;
                            if occupied.iter().any(|&o| o) {
                                for d in 1..=6 {
                                    if occupied[((*drum_step + d).rem_euclid(6)) as usize] {
                                        step_delta = d;
                                        break;
                                    }
                                }
                            }
                            *drum_step += step_delta;
                            *angle_from = cur;
                            // `shambler_shell_k` sits at `-k*60 deg` in converted_model space, so
                            // `rot_z_matrix(-drum_step * 60 deg)` rotates chamber `drum_step % 6`
                            // dead-center to 12 o'clock under Shambler's firing barrel!
                            *angle_to = -(*drum_step as f32) * FRAC_PI_3;
                            *anim_age = 0.0;
                            if drawn.is_some() {
                                let mut em = [0.0f32; 16];
                                unsafe {
                                    // `shell_12ga` brass rim sits at +Z_static (opposite drum shells),
                                    // so rotate 180 deg around Y (`ROT_Y_PI`) and negate X/Z velocity.
                                    raw::engine_weapon_locator(em.as_mut_ptr(), Some(eject_at.handle()), world, bones, ROT_Y_PI.as_ptr());
                                }
                                this.casings.spawn_from_pool(&em, gun_vel, [-1.85, 1.55, -0.40]);
                            }
                        }
                    }
                    // Reload shell insertion: wind clockwork drum -60 deg (`drum_step -= 1`) and fill
                    // the newly-indexed chamber so live shells ALWAYS stay contiguous starting at 12 o'clock!
                    if rounds_added > 0 {
                        for _ in 0..rounds_added.min(6) {
                            let cur = shambler_drum_angle(*angle_from, *angle_to, *anim_age);
                            *drum_step -= 1;
                            let slot = ((*drum_step).rem_euclid(6)) as usize;
                            if !occupied[slot] {
                                occupied[slot] = true;
                            } else if let Some(empty_i) = (1..6)
                                .map(|o| ((*drum_step + o).rem_euclid(6)) as usize)
                                .find(|&i| !occupied[i])
                            {
                                occupied[empty_i] = true;
                            }
                            *angle_from = cur;
                            *angle_to = -(*drum_step as f32) * FRAC_PI_3;
                            *anim_age = 0.0;
                        }
                        *hand_inserted_cycle = true;
                    }
                    // Keep exact occupied count in sync with `loaded` AND guarantee 12 o'clock barrel
                    // chamber (`drum_step % 6`) is ALWAYS live whenever `loaded > 0`!
                    let target = usize::from(loaded).min(6);
                    let cur_cnt = occupied.iter().filter(|&&o| o).count();
                    let top = ((*drum_step).rem_euclid(6)) as usize;
                    if cur_cnt != target || (target > 0 && !occupied[top]) {
                        *occupied = [false; 6];
                        for o in 0..target {
                            occupied[(top + o) % 6] = true;
                        }
                    }

                    let ang = shambler_drum_angle(*angle_from, *angle_to, *anim_age);
                    let extra = rot_z_matrix(ang);
                    let mut dm = [0.0f32; 16];
                    unsafe {
                        raw::engine_weapon_locator(dm.as_mut_ptr(), Some(drum_at.handle()), world, bones, extra.as_ptr());
                    }
                    present_model(0, &dm);
                    for (k, &occ) in occupied.iter().enumerate() {
                        if occ {
                            present_model(1 + k, &dm);
                        } else {
                            hide_model(1 + k);
                        }
                    }

                    // Visible 12ga live shell in hand on `patron` (bone 7) during reload in-stroke:
                    // In `metro_shambler`'s Metro reload clip (`ubo_reload_drum_ammo_2_from_1`),
                    // `patron` rests at the drum center (`dist < 2 cm`) while empty (`reload_start`,
                    // empty drop to pouch, `reload_end`), then jumps to the hand at the pouch
                    // (`dist ~ 0.65 m`) and travels straight into the drum (`dist -> 0`).
                    if state_id == STATE_RELOAD {
                        let mut hm = [0.0f32; 16];
                        unsafe {
                            raw::engine_weapon_locator(hm.as_mut_ptr(), Some(hand_at.handle()), world, bones, IDENTITY.as_ptr());
                        }
                        let dx = hm[12] - dm[12];
                        let dy = hm[13] - dm[13];
                        let dz = hm[14] - dm[14];
                        let dist_sq = dx * dx + dy * dy + dz * dz;
                        if !*in_reload {
                            *in_reload = true;
                            *prev_hand_z = dist_sq;
                            *hand_inserted_cycle = false;
                        }
                        // Reset cycle flag whenever `patron` starts a fresh shell pickup at the pouch
                        if dist_sq > 0.12 * 0.12 {
                            *hand_inserted_cycle = false;
                        }
                        let carrying_shell = dist_sq > 0.025 * 0.025 && !*hand_inserted_cycle;
                        *prev_hand_z = dist_sq;
                        if carrying_shell && loaded < cap {
                            present_model(7, &hm);
                        } else {
                            hide_model(7);
                        }
                    } else {
                        *in_reload = false;
                        hide_model(7);
                    }
                }
            }

            AmmoMode::Revolver {
                drum_at,
                cartridge_at,
                patrons_at,
                chambers,
                drum_step,
                in_reload,
                phase,
                insert_count,
                committed_loaded,
                ..
            } => {
                // Chamber circle in drum-local (-Z muzzle) space: r = 17.1 mm * 0.82 = 0.01402 m.
                const REV_R: f32 = 0.01402;
                // Forward shift along each `patron1..6` muzzle axis to center rounds in `metro_revolver`'s
                // cylinder (`Z_model = +0.0920` vs `patron1..6` origin `+0.0557`).
                const PATRON_FWD: f32 = 0.0363;

                // Evaluates chamber `k` (`0..6`) on `magnum`'s authored `patron1..patron6` (`bones 9..14`).
                // In `magnum` bind_pose, `patron1..2` (`bones 9..10`) point muzzle along `+Z_bone` (need
                // `ROT_Y_PI`), while `patron3..6` (`bones 11..14`) point muzzle along `-Z_bone` (`IDENTITY`).
                let patron_matrix = |k: usize| -> [f32; 16] {
                    let (z_off, extra) = if k < 2 {
                        (PATRON_FWD, &ROT_Y_PI)
                    } else {
                        (-PATRON_FWD, &IDENTITY)
                    };
                    let mut loc = unsafe { init_locator(9 + k as u16, Affine::translation(0.0, 0.0, z_off)) };
                    let mut m = [0.0f32; 16];
                    unsafe {
                        raw::engine_weapon_locator(m.as_mut_ptr(), Some(loc.handle()), world, bones, extra.as_ptr());
                    }
                    m
                };

                if cap == 0 {
                    // Lobby preview: 6/6 live .357 rounds seated in cylinder
                    for k in 0..6 {
                        let ang = (k as f32) * FRAC_PI_3;
                        let (s, c) = sin_cos_approx(ang);
                        let mut loc = unsafe { init_locator(15, Affine::translation(REV_R * s, REV_R * c, 0.0)) };
                        let mut m = [0.0f32; 16];
                        unsafe {
                            raw::engine_weapon_locator(m.as_mut_ptr(), Some(loc.handle()), world, bones, IDENTITY.as_ptr());
                        }
                        present_model(k, &m);
                        hide_model(6 + k);
                    }
                    hide_model(12);
                } else {
                    // Handle firing outside reload: mark fired chamber Live -> Spent and step cylinder
                    if state_id != STATE_RELOAD && shots_fired > 0 {
                        for _ in 0..shots_fired.min(6) {
                            let idx = *drum_step % 6;
                            chambers[idx] = Chamber::Spent;
                            *drum_step = (*drum_step + 1) % 6;
                        }
                    }

                    if state_id == STATE_RELOAD {
                        if !*in_reload {
                            *in_reload = true;
                            *phase = RevolverPhase::Dumping;
                            *insert_count = available_to_load(usize::from(loaded), reserve, 6);
                            *committed_loaded = None;
                        }
                        if rounds_added > 0 {
                            *committed_loaded = Some(usize::from(loaded).min(6));
                        }

                        // Measure bone-driven reload phase directly from `patrons` (2), `cartridge` (8), `drum` (15)
                        let mut pm = [0.0f32; 16];
                        let mut cm_raw = [0.0f32; 16];
                        let mut dm = [0.0f32; 16];
                        let mut cart_raw = unsafe { init_locator(8, Affine::IDENTITY) };
                        unsafe {
                            raw::engine_weapon_locator(pm.as_mut_ptr(), Some(patrons_at.handle()), world, bones, IDENTITY.as_ptr());
                            raw::engine_weapon_locator(cm_raw.as_mut_ptr(), Some(cart_raw.handle()), world, bones, IDENTITY.as_ptr());
                            raw::engine_weapon_locator(dm.as_mut_ptr(), Some(drum_at.handle()), world, bones, IDENTITY.as_ptr());
                        }
                        let dist_pc_sq = dist_sq_mat(&pm, &cm_raw);
                        let dist_pd_sq = dist_sq_mat(&pm, &dm);
                        let next_phase = revolver_next_phase(*phase, dist_pc_sq, dist_pd_sq);
                        if *phase != RevolverPhase::Seated && next_phase == RevolverPhase::Seated {
                            let n = committed_loaded.unwrap_or(*insert_count).min(6);
                            *drum_step = 0;
                            for (k, ch) in chambers.iter_mut().enumerate() {
                                *ch = if k < n { Chamber::Live } else { Chamber::Empty };
                            }
                        }
                        *phase = next_phase;

                        match *phase {
                            RevolverPhase::Dumping => {
                                // Phase A (f0..f60): crane swings out and `patron1..6` perform Colt Python's
                                // staggered tumbling fall-out right in front of the camera (preserving Live vs Spent).
                                hide_model(12);
                                for (k, &ch) in chambers.iter().enumerate() {
                                    let m = patron_matrix(k);
                                    match ch {
                                        Chamber::Live => {
                                            present_model(k, &m);
                                            hide_model(6 + k);
                                        }
                                        Chamber::Spent => {
                                            hide_model(k);
                                            present_model(6 + k, &m);
                                        }
                                        Chamber::Empty => {
                                            hide_model(k);
                                            hide_model(6 + k);
                                        }
                                    }
                                }
                            }
                            RevolverPhase::Inserting => {
                                // Phase B (f61..f104): speedloader on `cartridge` carries `insert_count` fresh live
                                // `.357` rounds on `patron1..6` cleanly into the open cylinder chambers.
                                let mut sm = [0.0f32; 16];
                                unsafe {
                                    raw::engine_weapon_locator(sm.as_mut_ptr(), Some(cartridge_at.handle()), world, bones, IDENTITY.as_ptr());
                                }
                                present_model(12, &sm);
                                for k in 0..6 {
                                    hide_model(6 + k);
                                    if k < *insert_count {
                                        let m = patron_matrix(k);
                                        present_model(k, &m);
                                    } else {
                                        hide_model(k);
                                    }
                                }
                            }
                            RevolverPhase::Seated => {
                                // Phase C (f105..f179): fresh live rounds stay seated on `patron1..6` while
                                // the empty speedloader pulls cleanly away on `cartridge` (`bone 8`).
                                if dist_sq_mat(&cm_raw, &dm) < 0.35 * 0.35 {
                                    let mut sm = [0.0f32; 16];
                                    unsafe {
                                        raw::engine_weapon_locator(sm.as_mut_ptr(), Some(cartridge_at.handle()), world, bones, IDENTITY.as_ptr());
                                    }
                                    present_model(12, &sm);
                                } else {
                                    hide_model(12);
                                }
                                for (k, &ch) in chambers.iter().enumerate() {
                                    hide_model(6 + k);
                                    if ch == Chamber::Live {
                                        let m = patron_matrix(k);
                                        present_model(k, &m);
                                    } else {
                                        hide_model(k);
                                    }
                                }
                            }
                        }
                    } else {
                        // Idle / Fire / Show: draw exact Live + Spent chambers on `drum`, hide speedloader
                        if *in_reload {
                            *in_reload = false;
                            // If reload was cancelled mid-way, re-sync to true `loaded`
                            let cur_live = chambers.iter().filter(|&&c| c == Chamber::Live).count();
                            if cur_live != usize::from(loaded) {
                                *drum_step = 0;
                                for (k, ch) in chambers.iter_mut().enumerate() {
                                    *ch = if k < usize::from(loaded) { Chamber::Live } else { Chamber::Empty };
                                }
                            }
                        }
                        hide_model(12);
                        let drum_extra = rot_z_matrix((*drum_step as f32) * FRAC_PI_3);
                        let _ = drum_at;
                        for (k, &ch) in chambers.iter().enumerate() {
                            let ang = (k as f32) * FRAC_PI_3;
                            let (s, c) = sin_cos_approx(ang);
                            let mut loc = unsafe { init_locator(15, Affine::translation(REV_R * s, REV_R * c, 0.0)) };
                            let mut cm = [0.0f32; 16];
                            unsafe {
                                raw::engine_weapon_locator(cm.as_mut_ptr(), Some(loc.handle()), world, bones, drum_extra.as_ptr());
                            }
                            match ch {
                                Chamber::Live => {
                                    present_model(k, &cm);
                                    hide_model(6 + k);
                                }
                                Chamber::Spent => {
                                    hide_model(k);
                                    present_model(6 + k, &cm);
                                }
                                Chamber::Empty => {
                                    hide_model(k);
                                    hide_model(6 + k);
                                }
                            }
                        }
                    }
                }
            }

            AmmoMode::Ashot {
                top_at,
                bot_at,
                chambers,
                in_reload,
                reload_age,
                two_barrel,
                ejected,
                insert_count,
                ..
            } => {
                // Exact bore-alignment deltas on `patron_1` (bone 9) and `patron_2` (bone 8):
                // 0.0 while carried in the left hand's fingers, smoothly blending to 1.0 as each
                // shell aligns with and slides into Ashot's upper/lower bores!
                const TOP_BORE: [f32; 3] = [0.0, 0.04447, 0.00157];
                const BOT_BORE: [f32; 3] = [0.0, 0.02323, 0.00157];

                if cap == 0 {
                    let mut m_top = [0.0f32; 16];
                    let mut m_bot = [0.0f32; 16];
                    unsafe {
                        raw::engine_weapon_locator(m_top.as_mut_ptr(), Some(top_at.handle()), world, bones, IDENTITY.as_ptr());
                        raw::engine_weapon_locator(m_bot.as_mut_ptr(), Some(bot_at.handle()), world, bones, IDENTITY.as_ptr());
                    }
                    present_model(0, &m_top);
                    present_model(1, &m_bot);
                    hide_model(2);
                    hide_model(3);
                } else {
                    if state_id != STATE_RELOAD && shots_fired > 0 {
                        for _ in 0..shots_fired.min(2) {
                            if chambers[0] == Chamber::Live {
                                chambers[0] = Chamber::Spent;
                            } else if chambers[1] == Chamber::Live {
                                chambers[1] = Chamber::Spent;
                            }
                        }
                    }

                    let mut bore_blend = [1.0f32; 2];
                    let mut visible = [true; 2];
                    if state_id == STATE_RELOAD {
                        if !*in_reload {
                            *in_reload = true;
                            *reload_age = 0.0;
                            *two_barrel = loaded == 0;
                            *ejected = false;
                            *insert_count = available_to_load(usize::from(loaded), reserve, 2);
                        } else {
                            *reload_age += dt;
                        }
                        // Native `toz34` `reload_two_barrels` (110f) vs `reload_first_barrel` (80f) over `reload_time = 2.45 s`:
                        //   f0..36:  barrels tilt open; left hand grips spent shell(s) on `patron_1/2` and pulls straight back +95 mm
                        //   f36:     left hand releases spent shell(s) smoothly into 3D tumbling `CasingPool`
                        //   f45..60: left hand carries bright red shell #1 (`patron_1`, bone 9) up from pouch & pushes into upper bore
                        //   f75..90: left hand carries bright red shell #2 (`patron_2`, bone 8) up from pouch & pushes into lower bore
                        let sec_per_f = if *two_barrel { 2.45 / 110.0 } else { 2.45 / 80.0 };
                        let f = *reload_age / sec_per_f;

                        if !*ejected && f >= 36.0 {
                            *ejected = true;
                            for (i, loc) in [top_at, bot_at].into_iter().enumerate() {
                                if chambers[i] == Chamber::Spent {
                                    if drawn.is_some() {
                                        let mut sm = [0.0f32; 16];
                                        unsafe {
                                            raw::engine_weapon_locator(sm.as_mut_ptr(), Some(loc.handle()), world, bones, IDENTITY.as_ptr());
                                        }
                                        let side = if i == 0 { -0.45 } else { -0.60 };
                                        this.casings
                                            .spawn_from_pool(&sm, gun_vel, [side, -0.15, 0.55]);
                                    }
                                    chambers[i] = Chamber::Empty;
                                }
                            }
                        }

                        if *ejected {
                            // Upper shell (`patron_1`, bone 9): hidden while hand reaches down (`f36..44`),
                            // carried right in fingers (`f44..52`, blend 0), blending smoothly into upper bore (`f52..60`).
                            if *insert_count >= 1 {
                                if chambers[0] == Chamber::Empty && f >= 44.0 {
                                    chambers[0] = Chamber::Live;
                                }
                                if f < 44.0 && chambers[0] == Chamber::Empty {
                                    visible[0] = false;
                                } else if chambers[0] == Chamber::Live && f < 60.0 {
                                    bore_blend[0] = ((f - 52.0) / 8.0).clamp(0.0, 1.0);
                                }
                            }
                            // Lower shell (`patron_2`, bone 8): on 2-barrel reload hidden `f36..74`,
                            // carried in fingers `f74..82` (blend 0), blending smoothly into lower bore `f82..90`.
                            // On 1-barrel reload `patron_2` stays seated in the lower barrel the entire clip!
                            if *two_barrel && *insert_count >= 2 {
                                if chambers[1] == Chamber::Empty && f >= 74.0 {
                                    chambers[1] = Chamber::Live;
                                }
                                if f < 74.0 && chambers[1] == Chamber::Empty {
                                    visible[1] = false;
                                } else if chambers[1] == Chamber::Live && f < 90.0 {
                                    bore_blend[1] = ((f - 82.0) / 8.0).clamp(0.0, 1.0);
                                }
                            }
                        }
                    } else if *in_reload {
                        *in_reload = false;
                        chambers[0] = if loaded >= 1 { Chamber::Live } else { Chamber::Empty };
                        chambers[1] = if loaded >= 2 { Chamber::Live } else { Chamber::Empty };
                    }

                    let bones_ids = [9u16, 8u16];
                    let bore_offs = [TOP_BORE, BOT_BORE];
                    for i in 0..2 {
                        let ch = chambers[i];
                        if !visible[i] || ch == Chamber::Empty {
                            hide_model(i);
                            hide_model(2 + i);
                            continue;
                        }
                        let w = bore_blend[i];
                        let mut loc = unsafe {
                            init_locator(
                                bones_ids[i],
                                Affine::translation(
                                    bore_offs[i][0] * w,
                                    bore_offs[i][1] * w,
                                    bore_offs[i][2] * w,
                                ),
                            )
                        };
                        let mut mat = [0.0f32; 16];
                        unsafe {
                            raw::engine_weapon_locator(mat.as_mut_ptr(), Some(loc.handle()), world, bones, IDENTITY.as_ptr());
                        }
                        match ch {
                            Chamber::Live => {
                                present_model(i, &mat);
                                hide_model(2 + i);
                            }
                            Chamber::Spent => {
                                hide_model(i);
                                present_model(2 + i, &mat);
                            }
                            Chamber::Empty => {}
                        }
                    }
                }
            }

            AmmoMode::Valve { patron_at, eject_at, in_reload, reload_age, ejected } => {
                if cap > 0 && state_id == STATE_RELOAD {
                    if !*in_reload {
                        *in_reload = true;
                        *reload_age = 0.0;
                        *ejected = false;
                    } else {
                        *reload_age += dt;
                    }
                    // Retargeted 120f Metro Exodus `ventil_reload_one_{out,in,bolt}` clip (`reload_time = 2.0 s`):
                    //   f0..32   (0.00..0.53 s): bolt lifts +43.5 deg & slides back, pulling `valve_spent_0`
                    //                            on `patron` (bone 7) out of barrel into open breech
                    //   f32      (0.53 s):       fling spent 7.62x54R cleanly out the right (+X) ejection port
                    //   f47..94  (0.78..1.57 s): `valve_live_0` on `patron` (bone 7) rises right in the right hand
                    //                            from the ammo pouch, seats in Valve's open breech (f65.7), and
                    //                            slides forward into the barrel as the bolt closes & locks!
                    const SEC_PER_F: f32 = 2.0 / 120.0;
                    let f = *reload_age / SEC_PER_F;
                    let mut pm = [0.0f32; 16];
                    unsafe {
                        raw::engine_weapon_locator(pm.as_mut_ptr(), Some(patron_at.handle()), world, bones, IDENTITY.as_ptr());
                    }
                    if f < 32.0 {
                        hide_model(0);
                        present_model(1, &pm);
                    } else {
                        hide_model(1);
                        if !*ejected {
                            *ejected = true;
                            if drawn.is_some() {
                                let mut em = [0.0f32; 16];
                                unsafe {
                                    raw::engine_weapon_locator(em.as_mut_ptr(), Some(eject_at.handle()), world, bones, IDENTITY.as_ptr());
                                }
                                this.casings.spawn_from_pool(&em, gun_vel, [1.85, 1.25, 0.35]);
                            }
                        }
                        if (47.0..94.0).contains(&f) {
                            present_model(0, &pm);
                        } else {
                            hide_model(0);
                        }
                    }
                } else {
                    *in_reload = false;
                    hide_model(0);
                    hide_model(1);
                }
            }

            AmmoMode::Tikhar {
                needle_at,
                rotor_at,
                display_pressure,
                in_reload,
                is_mag_reload,
                reload_age,
                reload_balls,
                ..
            } => {
                let p = super::mechanism::snapshot(thread, weapon.address())
                    .map_or(200u8, |s| s.state.pressure);
                let disp_p = smooth_pressure(display_pressure, p, dt);
                // Piecewise dial calibration matching `tihar_panel_std.dds` (`0..12` across `270.6 deg`):
                // green-to-red boundary at `8.5 / 12` (`191.675 deg`) aligns 1:1 with `p = 204`,
                // so fresh spawn (`200`) sits cleanly inside green (`8.33`) and `204..255` sweeps
                // the exact `8.5..12.0` red overpressure arc.
                let dial_deg = if disp_p <= 204.0 {
                    (disp_p / 204.0) * 191.675
                } else {
                    191.675 + ((disp_p - 204.0) / 51.0) * (270.6 - 191.675)
                };
                let needle_rad = dial_deg * (PI / 180.0);
                let needle_rot = rot_z_matrix(-needle_rad);
                let mut nm = [0.0f32; 16];
                unsafe {
                    raw::engine_weapon_locator(nm.as_mut_ptr(), Some(needle_at.handle()), world, bones, needle_rot.as_ptr());
                }
                present_model(0, &nm);
                if cap > 0 && state_id == STATE_RELOAD {
                    if !*in_reload {
                        *in_reload = true;
                        *reload_age = 0.0;
                        *is_mag_reload = !unsafe { super::mechanism::wants_pump(thread, weapon) };
                        *reload_balls = available_to_load(usize::from(loaded), reserve, usize::from(cap)).min(8);
                    } else {
                        *reload_age += dt;
                    }
                } else {
                    *in_reload = false;
                    *is_mag_reload = false;
                    *reload_age = 0.0;
                }
                // `rotor_at` is parented to bone 3 (`magazin`, `loc_mag_makeshift_small`), carrying
                // the 8 linear steel bearings cleanly inside the open strip magazine and on reload.
                let mut rm = [0.0f32; 16];
                unsafe {
                    raw::engine_weapon_locator(rm.as_mut_ptr(), Some(rotor_at.handle()), world, bones, IDENTITY.as_ptr());
                }
                let count = if cap == 0 {
                    8
                } else if *is_mag_reload && *reload_age >= 1.05 {
                    (*reload_balls).max(usize::from(loaded)).min(8)
                } else {
                    usize::from(loaded).min(8)
                };
                for k in 0..8 {
                    if k < count {
                        present_model(1 + k, &rm);
                    } else {
                        hide_model(1 + k);
                    }
                }
            }

            AmmoMode::Railgun { needle_at, coil_at, display_pressure } => {
                let p = super::mechanism::snapshot(thread, weapon.address())
                    .map_or(204u8, |s| s.state.pressure);
                let disp_p = smooth_pressure(display_pressure, p, dt);
                // 78.9 deg capacitor charge dial sweep
                let needle_rad = (disp_p / 255.0) * (78.9 * PI / 180.0);
                let needle_rot = rot_z_matrix(-needle_rad);
                let mut nm = [0.0f32; 16];
                unsafe {
                    raw::engine_weapon_locator(nm.as_mut_ptr(), Some(needle_at.handle()), world, bones, needle_rot.as_ptr());
                }
                present_model(0, &nm);
                // 4-step emissive coils driven by charge level (0..=3)
                let step = usize::from(p / 64).min(3);
                let mut cm = [0.0f32; 16];
                unsafe {
                    raw::engine_weapon_locator(cm.as_mut_ptr(), Some(coil_at.handle()), world, bones, IDENTITY.as_ptr());
                }
                for k in 0..4 {
                    if k == step {
                        present_model(1 + k, &cm);
                    } else {
                        hide_model(1 + k);
                    }
                }
            }

            AmmoMode::Helsing {
                drum_at,
                rail_at,
                offset_at,
                bowstring_at,
                chambers,
                rail_loaded,
                chambers_init,
                drum_step,
                angle_from,
                angle_to,
                pending_feed_slot,
                cock_saw_uncocked,
                cock_max_draw,
                in_reload,
                reload_age,
                reload_bolts,
                reload_swapped,
                reload_tactical,
                ..
            } => {
                let cur_count = if cap == 0 { 8 } else { usize::from(effective_loaded).min(8) };
                if !*chambers_init {
                    let (ch, rl) = helsing_sync_chambers(cur_count, *drum_step);
                    *chambers = ch;
                    *rail_loaded = rl;
                    *chambers_init = true;
                }
                // Measure live bowstring draw progress directly from animated `bowstring_mid` (bone 11)
                // relative to `offset` (bone 1) so the drum ALWAYS spins in 1:1 lockstep with the draw.
                let draw_u = {
                    let mut om = [0.0f32; 16];
                    let mut bm = [0.0f32; 16];
                    unsafe {
                        raw::engine_weapon_locator(om.as_mut_ptr(), Some(offset_at.handle()), world, bones, IDENTITY.as_ptr());
                        raw::engine_weapon_locator(bm.as_mut_ptr(), Some(bowstring_at.handle()), world, bones, IDENTITY.as_ptr());
                    }
                    let dz = (bm[12] - om[12]) * om[8] + (bm[13] - om[13]) * om[9] + (bm[14] - om[14]) * om[10];
                    helsing_bowstring_draw_u(dz.abs())
                };
                if shots_fired > 0 {
                    // Launch the top-rail bolt immediately without popping any drum chamber.
                    *rail_loaded = false;
                    if let Some(prev_slot) = pending_feed_slot.take() {
                        chambers[prev_slot] = false;
                    }
                    if cur_count > 0 {
                        // Queue a `-45 deg` CW drum step that will track the live bowstring draw stroke
                        // once `shoot_bow` releases the string forward (`draw_u < 0.25`).
                        let cur_ang = helsing_drum_angle_from_draw(*angle_from, *angle_to, *cock_max_draw);
                        *angle_from = cur_ang;
                        *drum_step = drum_step.wrapping_add(shots_fired as i32);
                        *angle_to = -(*drum_step as f32) * (TAU / 8.0);
                        *cock_saw_uncocked = draw_u < 0.25;
                        *cock_max_draw = 0.0;
                        let next_slot = drum_step.rem_euclid(8) as usize;
                        *pending_feed_slot = Some(next_slot);
                    }
                }
                if cap > 0 && state_id != STATE_RELOAD
                    && let Some(slot) = *pending_feed_slot
                {
                    if !*cock_saw_uncocked {
                        if draw_u < 0.25 {
                            *cock_saw_uncocked = true;
                        }
                    } else {
                        *cock_max_draw = cock_max_draw.max(draw_u);
                    }
                    if (*cock_saw_uncocked && *cock_max_draw >= 0.88) || chambered {
                        chambers[slot] = false;
                        *rail_loaded = true;
                        *angle_from = *angle_to;
                        *cock_max_draw = 1.0;
                        *pending_feed_slot = None;
                    }
                }
                // During drum-swap reload, keep outgoing drum chambers intact until pouch nadir,
                // then reset `drum_step = 0` and present fresh incoming drum bolts!
                if cap > 0 && state_id == STATE_RELOAD {
                    if !*in_reload {
                        *in_reload = true;
                        *reload_age = 0.0;
                        *reload_swapped = false;
                        *reload_tactical = effective_loaded > 0;
                        *reload_bolts = available_to_load(usize::from(effective_loaded), reserve, usize::from(cap)).min(8);
                        if let Some(prev_slot) = pending_feed_slot.take() {
                            chambers[prev_slot] = false;
                        }
                        *angle_from = *angle_to;
                        *cock_max_draw = 1.0;
                    } else {
                        *reload_age += dt;
                    }
                    let swap_t = if *reload_tactical { 1.55 } else { 1.30 };
                    if !*reload_swapped && *reload_age >= swap_t {
                        *reload_swapped = true;
                        *drum_step = 0;
                        *angle_from = 0.0;
                        *angle_to = 0.0;
                        *cock_saw_uncocked = false;
                        *cock_max_draw = 1.0;
                        *pending_feed_slot = None;
                        *chambers = [false; 8];
                        if *reload_tactical {
                            *rail_loaded = true;
                            let in_drum = reload_bolts.saturating_sub(1).min(7);
                            for slot in chambers.iter_mut().skip(1).take(in_drum) {
                                *slot = true;
                            }
                        } else {
                            *rail_loaded = false;
                            let total = (*reload_bolts).min(8);
                            for slot in chambers.iter_mut().take(total) {
                                *slot = true;
                            }
                        }
                    }
                    // On empty reload, chamber 0 feeds onto the rail right as the live bowstring draws back!
                    if *reload_swapped && !*reload_tactical && !*rail_loaded && (draw_u >= 0.82 || *reload_age >= 3.20) && chambers[0] {
                        chambers[0] = false;
                        *rail_loaded = true;
                    }
                } else {
                    if *in_reload {
                        *in_reload = false;
                        *reload_age = 0.0;
                        *reload_swapped = false;
                        let (ch, rl) = helsing_sync_chambers(cur_count, *drum_step);
                        *chambers = ch;
                        *rail_loaded = rl;
                    } else if pending_feed_slot.is_none() {
                        // Resync cleanly on spawn, ammo-box refill, or rollback.
                        let live_total = chambers.iter().filter(|&&b| b).count() + usize::from(*rail_loaded);
                        if live_total != cur_count {
                            let (ch, rl) = helsing_sync_chambers(cur_count, *drum_step);
                            *chambers = ch;
                            *rail_loaded = rl;
                        }
                    }
                }
                let ang = if pending_feed_slot.is_some() {
                    helsing_drum_angle_from_draw(*angle_from, *angle_to, *cock_max_draw)
                } else {
                    *angle_to
                };
                let extra = rot_z_matrix(ang);
                let mut dm = [0.0f32; 16];
                unsafe {
                    raw::engine_weapon_locator(dm.as_mut_ptr(), Some(drum_at.handle()), world, bones, extra.as_ptr());
                }
                present_model(0, &dm);
                for (k, &occupied) in chambers.iter().enumerate() {
                    if occupied {
                        present_model(1 + k, &dm);
                    } else {
                        hide_model(1 + k);
                    }
                }
                if *rail_loaded {
                    let mut rm = [0.0f32; 16];
                    unsafe {
                        raw::engine_weapon_locator(rm.as_mut_ptr(), Some(rail_at.handle()), world, bones, IDENTITY.as_ptr());
                    }
                    present_model(9, &rm);
                } else {
                    hide_model(9);
                }
            }

            AmmoMode::Flamethrower { pressure_at, fuel_at, display_pressure, .. } => {
                // Exact post-HALF_TURN tilted dial normals of `jn_flame_pressure_arrow_root` and
                // `jn_flame_fuel_arrow_root` verified against compiled VBO geometry so both needles
                // stay 100% flush on their angled dial faces across their full sweep.
                const FLAME_PRESSURE_AXIS: [f32; 3] = [0.34214, -0.21670, 0.91432];
                const FLAME_FUEL_AXIS: [f32; 3] = [0.00026, -0.70562, 0.70859];
                let p = super::mechanism::snapshot(thread, weapon.address())
                    .map_or(200u8, |s| s.state.pressure);
                let disp_p = smooth_pressure(display_pressure, p, dt);
                let p_rad = (disp_p / 255.0) * (270.0 * PI / 180.0);
                let fuel_frac = if cap > 0 {
                    (f32::from(loaded) / f32::from(cap)).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let f_rad = fuel_frac * (56.1 * PI / 180.0);
                let mut pm = [0.0f32; 16];
                let mut fm = [0.0f32; 16];
                let p_rot = rot_axis_matrix(FLAME_PRESSURE_AXIS, p_rad);
                let f_rot = rot_axis_matrix(FLAME_FUEL_AXIS, -f_rad);
                unsafe {
                    raw::engine_weapon_locator(pm.as_mut_ptr(), Some(pressure_at.handle()), world, bones, p_rot.as_ptr());
                    raw::engine_weapon_locator(fm.as_mut_ptr(), Some(fuel_at.handle()), world, bones, f_rot.as_ptr());
                }
                present_model(0, &pm);
                present_model(1, &fm);
            }

            AmmoMode::Gatling { needle_at, glow_at, eject_at, eject_alt, display_pressure } => {
                // Exact post-HALF_TURN tilted dial normal of `jn_gatling_indicator_root` (21.74 deg
                // pitch tilt) verified against compiled `gatling_tension_needle.model` VBO geometry.
                const GATLING_DIAL_AXIS: [f32; 3] = [0.00586, -0.37029, 0.92890];
                let (p, heat) = super::mechanism::snapshot(thread, weapon.address())
                    .map_or((204u8, 0u8), |s| (s.state.pressure, s.state.heat));
                let disp_p = smooth_pressure(display_pressure, p, dt);
                // 149.2 deg tension indicator offset sweep (full tension = 0 deg, empty = +149.2 deg)
                let n_rad = ((1.0 - disp_p / 255.0) * 149.2) * (PI / 180.0);
                let n_rot = rot_axis_matrix(GATLING_DIAL_AXIS, n_rad);
                let mut nm = [0.0f32; 16];
                unsafe {
                    raw::engine_weapon_locator(nm.as_mut_ptr(), Some(needle_at.handle()), world, bones, n_rot.as_ptr());
                }
                present_model(0, &nm);
                // 3-step barrel thermal glow overlay
                let glow_idx = if heat >= 220 {
                    Some(2usize)
                } else if heat >= 150 {
                    Some(1)
                } else if heat >= 80 {
                    Some(0)
                } else {
                    None
                };
                if let Some(gi) = glow_idx {
                    let mut gm = [0.0f32; 16];
                    unsafe {
                        raw::engine_weapon_locator(gm.as_mut_ptr(), Some(glow_at.handle()), world, bones, IDENTITY.as_ptr());
                    }
                    for k in 0..3 {
                        if k == gi {
                            present_model(1 + k, &gm);
                        } else {
                            hide_model(1 + k);
                        }
                    }
                } else {
                    for k in 0..3 {
                        hide_model(1 + k);
                    }
                }
                // Alternating twin-barrel 5.45 brass ejection
                if shots_fired > 0 && drawn.is_some() {
                    let mut em = [0.0f32; 16];
                    unsafe {
                        raw::engine_weapon_locator(em.as_mut_ptr(), Some(eject_at.handle()), world, bones, IDENTITY.as_ptr());
                    }
                    for _ in 0..shots_fired.min(3) {
                        *eject_alt = !*eject_alt;
                        let side = if *eject_alt { 2.35 } else { 1.95 };
                        this.casings.spawn_from_pool(&em, gun_vel, [side, 1.15, 0.25]);
                    }
                }
            }
        }

        // Tick & present all active 3D tumbling casings
        unsafe { this.casings.tick(dt, models, scene, drawn) };
    }

    /// Places static rest-pose ammo on a dropped or corpse-carried gun (`attachments::lie`).
    pub(super) unsafe fn lie(
        &mut self,
        weapon: raw::Weapon,
        scene: &Scene,
        body: &Affine,
        bones: Option<&[[f32; 16]]>,
    ) {
        let this = unsafe { self.0.as_mut() };
        let models = unsafe { core::slice::from_raw_parts(this.first.as_ptr(), this.count) };
        // Ensure no flying casings linger on a dropped weapon
        for slot in &mut this.casings.slots {
            if slot.active {
                if let Some(m) = models.get(slot.model_idx) {
                    unsafe { scene.remove(m.get()) };
                }
                slot.active = false;
            }
        }
        let cap = unsafe { read(weapon.capacity()) };
        let loaded = unsafe { read(weapon.loaded()) };

        let eval_bind = |loc: &mut raw::WeaponLocatorStorage, slot: &mut Option<Affine>| {
            if let Some(bones) = bones
                && usize::from(unsafe { read(loc.handle().bone()) }) < bones.len()
                && slot.is_none()
            {
                let mut at = [0.0f32; 16];
                unsafe {
                    raw::engine_weapon_locator(
                        at.as_mut_ptr(),
                        Some(loc.handle()),
                        IDENTITY.as_ptr(),
                        bones.as_ptr().cast(),
                        IDENTITY.as_ptr(),
                    );
                }
                *slot = at.iter().all(|v| v.is_finite()).then(|| Affine::from_matrix(&at));
            }
        };

        match &mut this.mode {
            AmmoMode::MagSteps { at, lying, empty_model, step_count, shown, .. } => {
                eval_bind(at, lying);
                let max_rounds = if *empty_model {
                    step_count.saturating_sub(1)
                } else {
                    *step_count
                };
                let rounds = if cap > 0 { usize::from(loaded) } else { max_rounds };
                let want = if *step_count == 0 {
                    None
                } else if *empty_model {
                    Some(rounds.min(*step_count - 1))
                } else {
                    rounds.checked_sub(1).map(|i| i.min(*step_count - 1))
                };
                if *shown != want {
                    if let Some(old_idx) = *shown
                        && let Some(old) = models.get(old_idx)
                    {
                        unsafe { scene.remove(old.get()) };
                    }
                    *shown = want;
                }
                if let Some(lying) = *lying
                    && let Some(idx) = want
                    && let Some(m) = models.get(idx)
                {
                    unsafe {
                        Scene::as_world(m.get());
                        scene.present(m.get(), &lying.then(body).matrix());
                    }
                }
            }
            AmmoMode::Shambler { drum_at, lying, .. } => {
                eval_bind(drum_at, lying);
                if let Some(lying) = *lying {
                    let mat = lying.then(body).matrix();
                    let n = if cap > 0 { usize::from(loaded).min(6) } else { 6 };
                    if let Some(ring) = models.first() {
                        unsafe {
                            Scene::as_world(ring.get());
                            scene.present(ring.get(), &mat);
                        }
                    }
                    for k in 0..6 {
                        if let Some(m) = models.get(1 + k) {
                            unsafe {
                                if k < n {
                                    Scene::as_world(m.get());
                                    scene.present(m.get(), &mat);
                                } else {
                                    scene.remove(m.get());
                                }
                            }
                        }
                    }
                }
                if let Some(h) = models.get(7) {
                    unsafe { scene.remove(h.get()) };
                }
            }
            AmmoMode::Revolver { drum_at, lying, .. } => {
                eval_bind(drum_at, lying);
                if let Some(lying) = *lying {
                    const REV_R: f32 = 0.01402;
                    let n = if cap > 0 { usize::from(loaded).min(6) } else { 6 };
                    for k in 0..6 {
                        let ang = (k as f32) * FRAC_PI_3;
                        let (s, c) = sin_cos_approx(ang);
                        let ch_aff = Affine::translation(REV_R * s, REV_R * c, 0.0).then(&lying).then(body);
                        let mat = ch_aff.matrix();
                        if let Some(m) = models.get(k) {
                            unsafe {
                                if k < n {
                                    Scene::as_world(m.get());
                                    scene.present(m.get(), &mat);
                                } else {
                                    scene.remove(m.get());
                                }
                            }
                        }
                        if let Some(sp) = models.get(6 + k) {
                            unsafe { scene.remove(sp.get()) };
                        }
                    }
                }
                if let Some(sl) = models.get(12) {
                    unsafe { scene.remove(sl.get()) };
                }
            }
            AmmoMode::Ashot { top_at, bot_at, lying_top, lying_bot, .. } => {
                eval_bind(top_at, lying_top);
                eval_bind(bot_at, lying_bot);
                let n = if cap > 0 { usize::from(loaded).min(2) } else { 2 };
                for (i, slot) in [lying_top, lying_bot].into_iter().enumerate() {
                    if let Some(lying) = *slot
                        && let Some(m) = models.get(i)
                    {
                        unsafe {
                            if i < n {
                                Scene::as_world(m.get());
                                scene.present(m.get(), &lying.then(body).matrix());
                            } else {
                                scene.remove(m.get());
                            }
                        }
                    }
                    if let Some(sp) = models.get(2 + i) {
                        unsafe { scene.remove(sp.get()) };
                    }
                }
            }
            AmmoMode::Helsing { drum_at, rail_at, lying_drum, lying_rail, .. } => {
                eval_bind(drum_at, lying_drum);
                eval_bind(rail_at, lying_rail);
                let has_chamber = unsafe { read(weapon.has_chamber()) != 0 };
                let chambered = has_chamber && unsafe { read(weapon.chamber()) != 0 };
                let count = if cap > 0 { usize::from(loaded.saturating_add(u8::from(chambered))).min(8) } else { 8 };
                if let Some(ld) = *lying_drum {
                    let mat = ld.then(body).matrix();
                    if let Some(ring) = models.first() {
                        unsafe {
                            Scene::as_world(ring.get());
                            scene.present(ring.get(), &mat);
                        }
                    }
                    let drum_bolts = count.saturating_sub(1);
                    for k in 0..8 {
                        if let Some(m) = models.get(1 + k) {
                            unsafe {
                                if k >= 1 && k <= drum_bolts {
                                    Scene::as_world(m.get());
                                    scene.present(m.get(), &mat);
                                } else {
                                    scene.remove(m.get());
                                }
                            }
                        }
                    }
                }
                if let Some(lr) = *lying_rail
                    && let Some(m) = models.get(9)
                {
                    unsafe {
                        if count > 0 {
                            Scene::as_world(m.get());
                            scene.present(m.get(), &lr.then(body).matrix());
                        } else {
                            scene.remove(m.get());
                        }
                    }
                }
            }
            AmmoMode::Flamethrower { pressure_at, fuel_at, lying_p, lying_f, .. } => {
                eval_bind(pressure_at, lying_p);
                eval_bind(fuel_at, lying_f);
                for (i, slot) in [lying_p, lying_f].into_iter().enumerate() {
                    if let Some(l) = *slot
                        && let Some(m) = models.get(i)
                    {
                        unsafe {
                            Scene::as_world(m.get());
                            scene.present(m.get(), &l.then(body).matrix());
                        }
                    }
                }
            }
            AmmoMode::Tikhar { needle_at, rotor_at, lying_needle, lying_rotor, .. } => {
                eval_bind(needle_at, lying_needle);
                eval_bind(rotor_at, lying_rotor);
                if let Some(ln) = *lying_needle
                    && let Some(m) = models.first()
                {
                    unsafe {
                        Scene::as_world(m.get());
                        scene.present(m.get(), &ln.then(body).matrix());
                    }
                }
                if let Some(lr) = *lying_rotor {
                    let mat = lr.then(body).matrix();
                    let count = if cap > 0 { usize::from(loaded).min(8) } else { 8 };
                    for k in 0..8 {
                        if let Some(m) = models.get(1 + k) {
                            unsafe {
                                if k < count {
                                    Scene::as_world(m.get());
                                    scene.present(m.get(), &mat);
                                } else {
                                    scene.remove(m.get());
                                }
                            }
                        }
                    }
                }
            }
            AmmoMode::Valve { .. }
            | AmmoMode::Railgun { .. }
            | AmmoMode::Gatling { .. } => {
                for m in models {
                    unsafe { scene.remove(m.get()) };
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sin_cos_matches_std_across_full_turns() {
        for deg in (-720..=720).step_by(15) {
            let rad = (deg as f32).to_radians();
            let (s, c) = sin_cos_approx(rad);
            assert!((s - rad.sin()).abs() < 2e-4, "sin({deg} deg): got {s}, want {}", rad.sin());
            assert!((c - rad.cos()).abs() < 2e-4, "cos({deg} deg): got {c}, want {}", rad.cos());
        }
    }

    #[test]
    fn shambler_drum_overshoots_and_settles() {
        let a0 = shambler_drum_angle(0.0, FRAC_PI_3, 0.0);
        let a_mid = shambler_drum_angle(0.0, FRAC_PI_3, 0.13);
        let a_end = shambler_drum_angle(0.0, FRAC_PI_3, 0.18);
        assert!((a0 - 0.0).abs() < 1e-6);
        assert!(a_mid > FRAC_PI_3, "expected mechanical overshoot past 60 deg, got {}", a_mid.to_degrees());
        assert!((a_end - FRAC_PI_3).abs() < 1e-5);
    }

    #[test]
    fn helsing_drum_rotates_cw_from_bowstring_draw_and_smooth_needle_slews() {
        let step = -(TAU / 8.0); // -45 deg CW in engine_weapon_locator (10:30 -> 12:00)
        assert!((helsing_bowstring_draw_u(0.2487) - 0.0).abs() < 1e-6);
        assert!((helsing_bowstring_draw_u(0.0668) - 1.0).abs() < 1e-6);
        assert!((helsing_drum_angle_from_draw(0.0, step, 0.0) - 0.0).abs() < 1e-6);
        let peak = helsing_drum_angle_from_draw(0.0, step, 0.78);
        assert!((peak.to_degrees() - (-50.0)).abs() < 0.2, "got {} deg", peak.to_degrees());
        assert!((helsing_drum_angle_from_draw(0.0, step, 1.0) - step).abs() < 1e-6);

        let mut disp = None;
        assert_eq!(smooth_pressure(&mut disp, 100, 0.016), 100.0);
        // Pump jump +44 slews smoothly rather than teleporting on frame 1.
        let p1 = smooth_pressure(&mut disp, 144, 0.016);
        assert!(p1 > 100.5 && p1 < 110.0, "expected smooth slew, got {p1}");
        for _ in 0..40 {
            smooth_pressure(&mut disp, 144, 0.016);
        }
        assert!((disp.unwrap() - 144.0).abs() < 1.0);
    }

    #[test]
    fn shambler_rot_z_aligns_every_chamber_to_12_oclock() {
        let r = 0.03742f32;
        for k in 0..6 {
            // Actual converted_model chamber centers sit at `-k * 60 deg` (`x = -r sin(k*60), y = +r cos(k*60)`).
            let theta = (k as f32) * FRAC_PI_3;
            let (sk, ck) = sin_cos_approx(theta);
            let x = -r * sk;
            let y = r * ck;
            let m = rot_z_matrix(-(k as f32) * FRAC_PI_3);
            // Row-vector multiply `v * M`:
            let x_rot = x * m[0] + y * m[4];
            let y_rot = x * m[1] + y * m[5];
            assert!(x_rot.abs() < 1e-4, "chamber {k} not centered at 12 o'clock: x={x_rot}");
            assert!((y_rot - r).abs() < 1e-4, "chamber {k} not at +r: y={y_rot}");
        }
    }

    #[test]
    fn available_rounds_clamps_for_partial_revolver_and_ashot() {
        assert_eq!(available_to_load(0, 3, 6), 3);
        assert_eq!(available_to_load(2, 2, 6), 4);
        assert_eq!(available_to_load(4, 10, 6), 6);
        assert_eq!(available_to_load(0, 1, 2), 1);
        assert_eq!(available_to_load(1, 5, 2), 2);
    }

    #[test]
    fn revolver_phase_transitions_follow_magnum_bones() {
        // f0..f60: patrons far from cartridge (~0.48..0.74 m) -> stays Dumping
        assert_eq!(
            revolver_next_phase(RevolverPhase::Dumping, 0.48 * 0.48, 0.033 * 0.033),
            RevolverPhase::Dumping,
        );
        // f61..f100: patrons snaps onto cartridge (~0.032 m) -> Inserting (stays Inserting while far from drum)
        assert_eq!(
            revolver_next_phase(RevolverPhase::Dumping, 0.032 * 0.032, 0.43 * 0.43),
            RevolverPhase::Inserting,
        );
        assert_eq!(
            revolver_next_phase(RevolverPhase::Inserting, 0.032 * 0.032, 0.055 * 0.055),
            RevolverPhase::Inserting,
        );
        // f105: patrons seats into open cylinder (0.0332 m from drum) -> Seated
        assert_eq!(
            revolver_next_phase(RevolverPhase::Inserting, 0.043 * 0.043, 0.0332 * 0.0332),
            RevolverPhase::Seated,
        );
        // f115..f179: cartridge pulls away -> stays Seated
        assert_eq!(
            revolver_next_phase(RevolverPhase::Seated, 0.73 * 0.73, 0.0332 * 0.0332),
            RevolverPhase::Seated,
        );
    }

    #[test]
    fn all_fourteen_metro_weapons_have_nonzero_request_counts_and_unique_paths() {
        for id in 4501u16..=4514 {
            let gun = DictId::new(id).unwrap();
            let count = request_count(gun);
            let paths: std::vec::Vec<_> = request_paths(gun).collect();
            assert_eq!(paths.len(), count);
            assert!(count > 0, "gun {id} should have ammo/casing models");
            for i in 0..paths.len() {
                for j in (i + 1)..paths.len() {
                    assert_ne!(
                        paths[i], paths[j],
                        "gun {id} has duplicate static model path {:?}",
                        paths[i]
                    );
                }
            }
        }
        // Non-Metro guns stay untouched
        assert_eq!(request_count(DictId::new(16).unwrap()), 0);
    }
}
