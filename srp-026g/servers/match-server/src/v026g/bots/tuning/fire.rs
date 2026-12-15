use super::{Deserialize, Serialize};
use crate::v026g::bots::guns::{AutoClass, Gun, Handling, WeaponClass};
use crate::v026g::bots::reflex::{BurstPause, BurstRow, HumanBursts, WaitRow};
use crate::v026g::bots::rng::Rng;

/// How the bots fire each kind of weapon ([`super::guns::Handling`], read
/// from the weapon's config), from the best players of the 631 recorded
/// matches of 6+ players of 2026-10-16..22 (`player_bots_weapons.md` §3,
/// §4: the trigger runs that hurt one enemy, his distance from the
/// uploaded worlds).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct FireTuning {
    /// Submachine guns' bursts by distance: held long to 35 m (top
    /// players' holds 600-800 ms median, taps 9-21 %), more taps at 35-60
    /// m (36 %) and most beyond (65 %): the matches after weapon balance 1
    /// (revision 21, 2026-10-18), which cut the SR-2M's and the PP-2000's
    /// rate of fire; before it they held to 60 m.
    smg: Vec<BurstRow>,
    /// Rifles' and machine guns' bursts: held to 35 m (700 ms, taps 15-19
    /// %), then a third taps at 35-60 m and most beyond 60 m (36 %, 61 %;
    /// median 500 and 150 ms).
    pub(crate) rifle: Vec<BurstRow>,
    /// The pause after a burst is drawn from the best players' quartiles for the target's distance (inverse CDF through the floor,
    /// `q1`, the median, `q3` and the top) instead of `aim.pause_ms`'s flat draw, at the distances the rows cover.
    pub(crate) burst_pause: BurstPause,
    /// [range-fire] A burst's length drawn from the live humans' bursts by class, distance and skill ([`HumanBursts`]).
    pub(crate) burst_human: HumanBursts,
    /// A tap's hold, ms.
    tap_ms: (u32, u32),
    /// A one-round weapon without a bolt (marksman rifles, pistols,
    /// semi-automatic shotguns): pressed again this long after its cycle,
    /// by distance (top players: +30 ms within 20 m, +100 at 20-35, +200
    /// at 35-60, +500 beyond, medians).
    semi_wait: Vec<WaitRow>,
    /// A bolt action: after the shot and the bolt, the sights brought
    /// back on him before the next press, ms (top players: 0.6 / 1.1 /
    /// 1.9 s past the config's cycle; nobody presses within 0.4 s of it).
    pub(crate) bolt_reaim_ms: (u32, u32),
    /// A bolt action that side-steps between shots stands still this long
    /// before its next press, ms (a choice: the press is aimed).
    pub(crate) bolt_still_ms: u32,
    /// Two barrels: the second press this long after the cycle, ms (top
    /// players: 300-350 ms press to press against a 250 ms cycle).
    barrels_wait_ms: (u32, u32),
    /// A bolt action fires out to this, metres (top players hit at 52 /
    /// 80 / 96 m with the SV-98); any other weapon to `AimTuning::range_m`.
    pub(crate) bolt_range_m: f32,
    /// Crouched to fire at a target, drawn per target (share of the top
    /// players' fire ticks crouched): automatic weapons 16 %, machine guns
    /// (category 16) 36 %, marksman rifles (one round a press, category 8
    /// or 13) 32 %, pistols and shotguns 10-18 %.
    pub(crate) crouch_auto: f32,
    pub(crate) crouch_machine_gun: f32,
    pub(crate) crouch_marksman: f32,
    pub(crate) crouch_other: f32,
    /// Side-steps while it fires at a target, drawn per target, with a bolt
    /// action or a marksman rifle (top players: a side key on 51 % of their
    /// fire ticks with either; 75-84 % with automatic weapons, which always
    /// side-step).
    pub(crate) strafe_bolt: f32,
    pub(crate) strafe_marksman: f32,
}

impl Default for FireTuning {
    fn default() -> Self {
        let burst = |up_to_m, tap_chance, hold_ms| BurstRow {
            up_to_m,
            tap_chance,
            hold_ms,
        };
        let wait = |up_to_m, extra_ms| WaitRow { up_to_m, extra_ms };
        Self {
            smg: vec![
                burst(20.0, 0.11, (400, 1_150)),
                burst(35.0, 0.2, (450, 1_350)),
                burst(60.0, 0.36, (450, 1_500)),
                burst(f32::MAX, 0.65, (300, 900)),
            ],
            rifle: vec![
                burst(20.0, 0.16, (400, 1_200)),
                burst(35.0, 0.19, (400, 1_200)),
                burst(60.0, 0.36, (300, 1_100)),
                burst(f32::MAX, 0.61, (250, 650)),
            ],
            burst_pause: BurstPause::players(),
            burst_human: HumanBursts::humans(),
            tap_ms: (100, 200),
            semi_wait: vec![
                wait(20.0, (0, 150)),
                wait(35.0, (30, 210)),
                wait(60.0, (110, 500)),
                wait(f32::MAX, (280, 1_000)),
            ],
            bolt_reaim_ms: (600, 1_700),
            bolt_still_ms: 300,
            barrels_wait_ms: (50, 300),
            bolt_range_m: 120.0,
            crouch_auto: 0.16,
            crouch_machine_gun: 0.35,
            crouch_marksman: 0.3,
            crouch_other: 0.15,
            strafe_bolt: 0.5,
            strafe_marksman: 0.5,
        }
    }
}

/// A marksman rifle: one round a press, of the rifle or marksman class.
fn marksman(gun: &Gun) -> bool {
    gun.handling == Handling::Semi
        && matches!(gun.class, WeaponClass::Rifle | WeaponClass::Marksman)
}

impl FireTuning {
    /// The class of `gun` the bots go by (from the game data).
    pub(crate) fn class_of(&self, gun: &Gun) -> WeaponClass {
        gun.class_for(true)
    }

    /// The bursts' table `gun` takes: the data class'.
    pub(crate) fn auto_class(&self, gun: &Gun, _legacy: AutoClass) -> AutoClass {
        gun.class.auto_class()
    }

    /// An automatic weapon's next burst at `distance` metres, ms: a tap or
    /// a hold.
    pub(crate) fn burst_ms(
        &self,
        class: AutoClass,
        distance: f32,
        fallback: (u32, u32),
        rng: &mut Rng,
    ) -> u32 {
        let rows = match class {
            AutoClass::Smg => &self.smg,
            AutoClass::Rifle => &self.rifle,
        };
        let draw =
            |range: (u32, u32), rng: &mut Rng| rng.range(range.0 as f32, range.1 as f32) as u32;
        match rows
            .iter()
            .find(|row| distance <= row.up_to_m)
            .or(rows.last())
        {
            Some(row) if rng.unit() < row.tap_chance => draw(self.tap_ms, rng),
            Some(row) => draw(row.hold_ms, rng),
            None => draw(fallback, rng),
        }
    }

    /// The pause after an automatic weapon's burst at `distance` metres, ms, from the best players' quartiles (`burst_pause`), or none
    /// (off, or a distance no row covers: the flat `aim.pause_ms`). Inverse CDF, linear between the floor (0), `q1` (.25), the median
    /// (.5), `q3` (.75) and the top (1).
    pub(crate) fn pause_ms(&self, class: AutoClass, distance: f32, rng: &mut Rng) -> Option<u32> {
        let pause = &self.burst_pause;
        let rows = match class {
            AutoClass::Smg => &pause.smg,
            AutoClass::Rifle => &pause.rifle,
        };
        let row = rows.iter().rev().find(|row| distance >= row.from_m)?;
        let at = [
            (0.0, pause.floor_ms as f32),
            (0.25, row.q[0] as f32),
            (0.5, row.q[1] as f32),
            (0.75, row.q[2] as f32),
            (1.0, pause.top_ms as f32),
        ];
        let u = rng.unit();
        let hi = at.iter().position(|&(p, _)| u < p).unwrap_or(at.len() - 1).max(1);
        let ((p0, v0), (p1, v1)) = (at[hi - 1], at[hi]);
        Some((v0 + (v1 - v0) * (u - p0) / (p1 - p0)).max(pause.floor_ms as f32) as u32)
    }

    /// A one-round weapon's wait after its cycle before the next press at
    /// `distance` metres, ms.
    pub(crate) fn wait_ms(&self, gun: &Gun, distance: f32, rng: &mut Rng) -> u32 {
        let draw =
            |range: (u32, u32), rng: &mut Rng| rng.range(range.0 as f32, range.1 as f32) as u32;
        match gun.handling {
            Handling::Bolt => draw(self.bolt_reaim_ms, rng),
            Handling::Barrels => draw(self.barrels_wait_ms, rng),
            Handling::Semi => self
                .semi_wait
                .iter()
                .find(|row| distance <= row.up_to_m)
                .or(self.semi_wait.last())
                .map_or(0, |row| draw(row.extra_ms, rng)),
            Handling::Burst(_) => 0,
        }
    }

    /// The chance it crouches to fire at a target with `gun`
    /// (`sniper` for a bolt action).
    pub(crate) fn crouch_chance(&self, gun: &Gun, sniper: f32) -> f32 {
        match gun.handling {
            Handling::Bolt => sniper,
            Handling::Burst(_) if self.class_of(gun) == WeaponClass::MachineGun => {
                self.crouch_machine_gun
            }
            Handling::Burst(_) => self.crouch_auto,
            _ if marksman(gun) => self.crouch_marksman,
            _ => self.crouch_other,
        }
    }

    /// The chance it side-steps while it fires at a target with `gun`.
    pub(crate) fn strafe_chance(&self, gun: &Gun) -> f32 {
        match gun.handling {
            Handling::Bolt => self.strafe_bolt,
            _ if marksman(gun) => self.strafe_marksman,
            _ => 1.0,
        }
    }
}
