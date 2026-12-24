use survarium::v026g::maps::Sides;

use super::score::ScoreTuning;
use super::{BTreeMap, BotTier, Check, Deserialize, Serialize, check};
use crate::v026g::bots::guns::WeaponClass;
use crate::v026g::bots::objective::DialReads;
use crate::v026g::bots::signals::TacticsSkill;

/// The aim at skill 0 (weakest) and 1 (best); `skill` mixes them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct AimTuning {
    /// The aim's error when it settles, degrees: a floor drawn every tick.
    pub(crate) error_deg: (f32, f32),
    /// The aim's slow wander about a tracked target: its spread (standard
    /// deviation, yaw; the pitch's is half), degrees, and how fast it
    /// comes back, seconds (a mean-reverting walk).
    pub(crate) wander_deg: (f32, f32),
    pub(crate) wander_s: f32,
    /// With `combat.settle` on ([`super::super::aim_settle`]): the wander's spread after a long time on the target, degrees,
    /// and the time constant of its settling, seconds. GUESS: skill 1 settles to nothing in a second, skill 0 to half of its
    /// wander in 3 s.
    pub(crate) settled_wander_deg: (f32, f32),
    pub(crate) settle_tau_s: (f32, f32),
    /// The time to bring the view onto a target, seconds (the motor's
    /// turn time while aiming).
    pub(crate) settle_s: (f32, f32),
    /// The noticing delay times this.
    pub(crate) notice: (f32, f32),
    /// Fire only within this of the target's direction, degrees.
    pub(crate) fire_within_deg: f32,
    /// Bursts of an automatic weapon whose class has no rows in
    /// `combat.fire` (`FireTuning::smg`, `rifle`): held, ms; and the pause
    /// after any burst, ms (the best players, 6+ matches of 2026-10-16..22:
    /// 150 / 300-350 / 600-800 ms, `player_bots_weapons.md` §3).
    pub(crate) burst_ms: (u32, u32),
    pub(crate) pause_ms: (u32, u32),
    /// Farther than this a bot does not shoot, metres; with a bolt action
    /// `combat.fire.bolt_range_m`.
    pub(crate) range_m: f32,
    /// From noticing an enemy to the first shot, ms (drawn ±15 % per
    /// target).
    pub(crate) reaction_ms: (f32, f32),
    /// [A243] Each gun class's factors on the aim's angles at skill 0 and at
    /// skill 1: each class has its own bar (the owner, 2026-11-01).
    pub(crate) class_aim: ClassAim,
    /// The reflex's other numbers (plays 5, 7, 11, 19, 20, 21, reloads),
    /// the same at every skill.
    pub(crate) combat: super::CombatTuning,
    /// No shot through a teammate ([`super::super::friends`]).
    pub(crate) friends: super::FriendlyFireTuning,
}

impl Default for AimTuning {
    fn default() -> Self {
        Self {
            // Skill 1 is the best quarter of the top players of
            // `TOP-PLAYERS.md` (the owner, 2026-10-23; it was their
            // median): a tighter floor and wander, a quicker settle,
            // reaction and noticing. The chain from a sighting to the first
            // shot at skill 1 is then ~400-450 ms (their q1 400 ms).
            error_deg: (6.0, 0.9),
            // [skill wander] The wander's skill-1 end is 0.45 deg (was 0.8). The class factors (`ClassAim`: automatics 0.40 /
            // 0.77 / 1.32) rise with the skill almost as fast as a (3.0, 0.8) wander falls, so an iron-sight automatic's error at
            // the shot fell only 1.33 -> 1.14 deg rms from skill 0.3 to 0.9, and its hit share stayed flat: live 13.6 / 14.1 /
            // 14.3 % (the rev-75 PvB test of 2026-11-28, the game's statistics), the bench ladder 19.0 / 20.5 / 21.1 %. Fitted to
            // the live humans' hit share over every bullet of the class (`HumanBursts`' source sets: the median group 14.0-16.0
            // %, the top tenth 18.0-20.0 %+): on the bench ladder (skill pinned, 8 batteries maps, 2026-11-29) 0.45 gives 19.5 /
            // 23.4 / 28.2 % at 0.3 / 0.6 / 0.9, i.e. about 14.0 / 16.1 / 19.1 % live at the live/bench ratio measured at today's
            // defaults (0.72 / 0.69 / 0.68). Every class takes it.
            wander_deg: (3.0, 0.45),
            wander_s: 0.4,
            settled_wander_deg: (1.5, 0.0),
            settle_tau_s: (3.0, 1.0),
            settle_s: (0.35, 0.10),
            notice: (1.5, 0.6),
            fire_within_deg: 4.0,
            burst_ms: (500, 1_000),
            pause_ms: (150, 700),
            range_m: 80.0,
            reaction_ms: (450.0, 120.0),
            class_aim: ClassAim::default(),
            combat: super::CombatTuning::default(),
            friends: super::FriendlyFireTuning::default(),
        }
    }
}

impl AimTuning {
    /// An aim angle (`range`: at skill 0, at skill 1) at `skill` with a gun of
    /// `class`: the geometric mix times the class's factor.
    pub(crate) fn angle(&self, range: (f32, f32), skill: f32, class: WeaponClass) -> f32 {
        mix_geometric(range, skill) * self.class_factor(skill, class)
    }

    /// The class's factor at `skill` ([`ClassAim`], mixed geometrically on each half). It also scales a scoped gun's settle
    /// bound (`CombatTuning::settle_k`): the shot waits until the error it expects fits that bound, so a factor on the angles
    /// alone would only lengthen the wait; on both, it is the error at the shot that the factor scales, for every class.
    pub(crate) fn class_factor(&self, skill: f32, class: WeaponClass) -> f32 {
        mix_halves_geometric(self.class_aim.of(class), skill)
    }
}

/// [A243] Mixes an aim angle between skill 0 and skill 1 geometrically
/// (`a0 * (a1 / a0)^skill`), so the middle skills aim tighter than a straight
/// line and the hit rate runs nearer the owner's straight line of hit rates;
/// an end at 0 falls back to a straight line.
fn mix_geometric(range: (f32, f32), skill: f32) -> f32 {
    if range.0 > 0.0 && range.1 > 0.0 {
        range.0 * (range.1 / range.0).powf(skill.clamp(0.0, 1.0))
    } else {
        super::super::signals::mix(range, skill)
    }
}

/// A value given at skill 0, 0.5 and 1: the geometric mix on each half. A middle on the curve between the ends
/// (`sqrt(low * high)`) gives the same values as [`mix_geometric`] of the ends.
fn mix_halves_geometric((low, middle, high): (f32, f32, f32), skill: f32) -> f32 {
    let skill = skill.clamp(0.0, 1.0);
    if skill <= 0.5 {
        mix_geometric((low, middle), skill * 2.0)
    } else {
        mix_geometric((middle, high), skill * 2.0 - 1.0)
    }
}

/// [A243] Factors on the aim's angles by the gun's class, at skill 0, 0.5 and
/// 1 (1.0: the shared numbers, [`ClassAim::same`], `all_off/aim.json`'s), mixed by
/// the skill curve on each half ([`SkillCurve::mix_halves`]). The class is the
/// bots' own (`CombatTuning::class_of`).
///
/// The defaults put each class on the owner's line (2026-11-01): skill 0 the
/// class's live median, skill 1 its bar, a straight line of hit rates between,
/// per shot on the target's line at 0-65 m (bolts 0-105 m; a shotgun per
/// pellet), never over the bar. Fitted on the bench's skill ladder with the
/// geometric curve, `combat.zoom_error` all and `combat.settle_k_low` 2.0, its
/// rates weighed to the live humans' shots by distance and target speed
/// (`a243-read.py`; the live shares and the bench's rates in the A243 PR):
/// rifles, SMGs, MGs 10.2 -> 18-20 %; shotgun ~11 -> ~20 %; marksman 18.6 ->
/// 30-32 %; bolt 31.1 -> 38-40 %. The middle point is there because two ends
/// alone bend the line by up to 1.2 points, beyond the bench's run-to-run
/// spread (automatics over it at 0.6, marksman over at 0.2-0.6, shotgun under
/// at 0.4-0.6). Pistols have no bench kit and take the automatics' factors
/// (their bar, 10.7 -> up to 25 %, is not measured). The bolt's skill-1 factor
/// is over 1 because its scope zooms the error by 0.25 (`combat.zoom_error`): at
/// 1.0 its aim leaves within his chest's half-width on 95 % of its shots and it
/// hits ~43 %, over the bar; the bench's skill-1 sweep (factor 1.1 / 2.0 / 3.0 /
/// 4.5: 40.1 / 35.4 / 32.4 / 26.9 %) puts 1.4 in the bar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ClassAim {
    pistol: (f32, f32, f32),
    pub(super) smg: (f32, f32, f32),
    pub(super) rifle: (f32, f32, f32),
    pub(super) mg: (f32, f32, f32),
    shotgun: (f32, f32, f32),
    pub(super) marksman: (f32, f32, f32),
    pub(super) bolt: (f32, f32, f32),
}

impl Default for ClassAim {
    fn default() -> Self {
        // Keep the A267(a) skill-0 and skill-0.5 ladder factors so admin calibration lines stay valid,
        // while removing the skill-1.00 error inflation (1.32/1.40/1.30) that made skill-1.00 bots
        // shoot worse than skill-0.75 bots across all 8 live maps.
        let automatic = (0.40, 0.77, 0.75);
        Self {
            pistol: automatic,
            smg: automatic,
            rifle: automatic,
            mg: automatic,
            shotgun: (0.94, 1.04, 1.00),
            marksman: (1.18, 1.24, 0.72),
            bolt: (0.74, 0.97, 1.00),
        }
    }
}

impl ClassAim {
    /// Every class on the shared numbers (before A243).
    #[cfg(test)]
    pub(crate) fn same() -> Self {
        let same = (1.0, 1.0, 1.0);
        Self { pistol: same, smg: same, rifle: same, mg: same, shotgun: same, marksman: same, bolt: same }
    }

    /// The class's factors, to change.
    pub(super) fn of_mut(&mut self, class: WeaponClass) -> &mut (f32, f32, f32) {
        match class {
            WeaponClass::Pistol => &mut self.pistol,
            WeaponClass::Smg => &mut self.smg,
            WeaponClass::Rifle => &mut self.rifle,
            WeaponClass::MachineGun => &mut self.mg,
            WeaponClass::Shotgun => &mut self.shotgun,
            WeaponClass::Marksman => &mut self.marksman,
            WeaponClass::Bolt => &mut self.bolt,
        }
    }

    pub(super) fn of(&self, class: WeaponClass) -> (f32, f32, f32) {
        match class {
            WeaponClass::Pistol => self.pistol,
            WeaponClass::Smg => self.smg,
            WeaponClass::Rifle => self.rifle,
            WeaponClass::MachineGun => self.mg,
            WeaponClass::Shotgun => self.shotgun,
            WeaponClass::Marksman => self.marksman,
            WeaponClass::Bolt => self.bolt,
        }
    }
}

/// [A246, A266] The bench's calibration of each gun class's aim, from A243 (PR #1089, 2026-11-02; the geometric curve,
/// `combat.zoom_error` all, `combat.settle_k_low` 2.0; every rate a shot on the target's line, weighed to the live humans'
/// shots by distance band and target speed): per gun type ([`ClassCalibration`], as [`ClassAim`]'s) the owner's bar, the
/// skill-1 sweep (factor at skill 1 -> rate at skill 1) and the line the bench measured at the shipped factors (rate at
/// skill 0, 0.2, ..., 1). The admin page sets a type's skill-1 target through it and shows the expected rate at any skill
/// (`tuning/live.rs`); nothing the bots do reads it. Each type's are its own, a pool's until its own are measured (the
/// rifles, SMGs and machine guns: the automatics'), or none (the pistols, no bench kit): [`TypeCalibration`].
/// Bench-measured estimates, not live measurements; a rerun of A243's ladders replaces them, and a wider range is sweep
/// points beyond the ones here, not new code (A267: the page sets up to the points' reach, over the bar too).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct AimCalibration {
    /// Where the numbers come from, as the page shows it.
    pub(super) source: String,
    pistol: TypeCalibration,
    smg: TypeCalibration,
    rifle: TypeCalibration,
    mg: TypeCalibration,
    shotgun: TypeCalibration,
    marksman: TypeCalibration,
    bolt: TypeCalibration,
}

/// [A267] Whose numbers a gun type's calibration holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum TypeCalibration {
    /// None: the page shows the type's factors only.
    NotMeasured,
    /// A pool's (the automatics'), until the type's own are measured: the page uses them and says so.
    Pooled(ClassCalibration),
    /// The type's own.
    Own(ClassCalibration),
}

impl TypeCalibration {
    /// Its numbers, its own or the pool's.
    fn numbers(&self) -> Option<&ClassCalibration> {
        match self {
            TypeCalibration::NotMeasured => None,
            TypeCalibration::Pooled(numbers) | TypeCalibration::Own(numbers) => Some(numbers),
        }
    }
}

impl Default for AimCalibration {
    fn default() -> Self {
        let points = |points: &[(f32, f32)]| Calibration(points.to_vec());
        // A243's steps of the skill, and each class's rates at them ("after", weighed; two tiers' rows: their mean).
        let ladder = |rates: [f32; 6]| [0.0, 0.2, 0.4, 0.6, 0.8, 1.0].into_iter().zip(rates).collect();
        // The automatics' line (rifles and SMGs pooled); 13-15: 10.0 11.9 14.1 15.7 17.7 18.4; 9-10: 10.1 12.0 13.9 15.8
        // 18.4 18.8.
        let automatics = ClassCalibration {
            bar: (18.0, 20.0),
            points: points(&[(1.0, 21.5), (1.1, 21.4), (1.25, 18.9), (1.32, 18.53), (1.6, 16.5), (2.0, 13.6)]),
            ladder: ladder([10.05, 11.95, 14.0, 15.75, 18.05, 18.6]),
            ladder_factors: (0.40, 0.77, 1.32),
        };
        // [A267] A type's skill-1 sweep down to factor 0.40 (fx-fights, A267(a) part 1, 2026-11-02, A243's settings, seeds
        // 1-4, weighed, the cap's reading; tiers' mean where both ran), #1089's points kept above its last factor, made
        // non-increasing; and its line at skill 0, 0.5 and 1 at the shipped factors (part 2: skill 0 and 0.5 from the
        // control rushers' `lines` ladder, skill 1 part 1's; the MGs and pistols from the `forced0` / `forced1` ladders, the
        // rushers on MGs at 9-10 and pistols at 13-15; the same estimator).
        let line = |r0: f32, r05: f32, r1: f32| vec![(0.0, r0), (0.5, r05), (1.0, r1)];
        Self {
            source: "PR #1089 (A243's skill-1 sweep and per-class ladders, weighed to the live shots, 2026-11-02; \
                     tiers pooled, the sweep made non-increasing) and A267(a) (fx-fights, 2026-11-02: per-type skill-1 \
                     points down to factor 0.40 and lines at skill 0 / 0.5 / 1, the same settings and estimator; MGs and \
                     pistols on forced kits)"
                .to_owned(),
            // 13-15 on the forced kit (the rushers' pistols): 0.85 27.4, 0.70 29.0, 0.55 31.2, 0.40 33.8; line 18.4 21.1 22.5.
            // No point over 1.32 yet: the automatics' 1.6 and 2.0 moved by the pistols' 3.97 over them at 1.32. The owner's
            // bar: up to 25 %.
            pistol: TypeCalibration::Own(ClassCalibration {
                bar: (0.0, 25.0),
                points: points(&[(0.4, 33.8), (0.55, 31.2), (0.7, 29.0), (0.85, 27.4), (1.32, 22.5), (1.6, 20.47), (2.0, 17.57)]),
                ladder: line(18.4, 21.1, 22.5),
                ..automatics.clone()
            }),
            // 9-10 only (13-15's flanker carries a rifle): 1.32 18.5, 0.85 24.1, 0.70 24.9, 0.55 28.5, 0.40 30.3. Line 12.3
            // 15.8 18.5.
            smg: TypeCalibration::Own(ClassCalibration {
                points: points(&[(0.4, 30.3), (0.55, 28.5), (0.7, 24.9), (0.85, 24.1), (1.32, 18.5), (1.6, 16.5), (2.0, 13.6)]),
                ladder: line(12.3, 15.8, 18.5),
                ..automatics.clone()
            }),
            // 9-10: 1.32 19.1, 0.85 24.6, 0.70 27.1, 0.55 29.4, 0.40 31.9; 13-15: 18.5, 23.5, 25.5, 27.8, 29.7. Line 9-10 7.9
            // 14.0 19.1, 13-15 10.1 15.0 18.5.
            rifle: TypeCalibration::Own(ClassCalibration {
                points: points(&[(0.4, 30.8), (0.55, 28.6), (0.7, 26.3), (0.85, 24.05), (1.32, 18.8), (1.6, 16.5), (2.0, 13.6)]),
                ladder: line(9.0, 14.5, 18.8),
                ..automatics.clone()
            }),
            // 9-10 on the forced kit (the rushers' MGs): 0.85 27.0, 0.70 29.9, 0.55 32.6, 0.40 35.0; line 8.7 15.0 21.6, over
            // its bar at the shipped factors (the page says so). No point over 1.32 yet: the automatics' 1.6 and 2.0 moved by
            // the MGs' 3.07 over them at 1.32.
            mg: TypeCalibration::Own(ClassCalibration {
                points: points(&[(0.4, 35.0), (0.55, 32.6), (0.7, 29.9), (0.85, 27.0), (1.32, 21.6), (1.6, 19.57), (2.0, 16.67)]),
                ladder: line(8.7, 15.0, 21.6),
                ..automatics
            }),
            // Per pellet. 13-15: 11.1 12.9 14.1 16.6 18.3 19.2; 9-10: 11.1 13.0 15.1 17.1 18.4 18.4.
            // The owner's bar: ~20 %.
            // Part 1: 9-10 1.30 19.3, 0.65 23.1, 0.50 23.3, 0.35 24.7, 0.25 24.9; 13-15 18.3, 21.3, 23.3, 23.1, 24.7: the pellet
            // cone's ceiling, ~25 %.
            shotgun: TypeCalibration::Own(ClassCalibration {
                bar: (20.0, 20.0),
                points: points(&[
                    (0.25, 24.8),
                    (0.35, 23.9),
                    (0.5, 23.3),
                    (0.65, 22.2),
                    (0.8, 21.4),
                    (1.0, 20.4),
                    (1.1, 20.4),
                    (1.25, 19.45),
                    (1.3, 18.8),
                    (1.35, 18.8),
                    (1.6, 17.77),
                    (2.0, 15.4),
                ]),
                // Line 9-10 11.0 16.2 19.3, 13-15 10.7 15.5 18.3.
                ladder: line(10.85, 15.85, 18.8),
                ladder_factors: (0.94, 1.04, 1.30),
            }),
            // 13-15 only. Part 1: 0.72 29.9, 0.55 28.2, 0.40 31.3, 0.30 29.4, 0.20 29.5: flat ~29-31 %, the VSK-94's subsonic
            // SP-5 not led for its flight (a walking target moves more than his chest's half-width in its 0.18 s to 50 m).
            marksman: TypeCalibration::Own(ClassCalibration {
                bar: (30.0, 32.0),
                points: points(&[
                    (0.2, 30.07),
                    (0.3, 30.07),
                    (0.4, 30.07),
                    (0.55, 29.25),
                    (0.72, 29.25),
                    (0.75, 29.25),
                    (0.8, 29.25),
                    (0.85, 29.25),
                    (1.0, 28.75),
                ]),
                // Line 19.5 23.8 29.9.
                ladder: line(19.5, 23.8, 29.9),
                ladder_factors: (1.18, 1.24, 0.72),
            }),
            // 9-10 only; its spreads are 1.4-5.3 points (1.5-2 k shots a step), hence the dip at 0.2. Part 1: 1.40 38.9, 0.85
            // 43.3, 0.70 44.6, 0.55 41.5, 0.40 47.1 (tops out ~45-47 %, within its spread).
            bolt: TypeCalibration::Own(ClassCalibration {
                bar: (38.0, 40.0),
                points: points(&[
                    (0.4, 47.1),
                    (0.55, 43.13),
                    (0.7, 43.13),
                    (0.85, 43.13),
                    (1.0, 42.4),
                    (1.1, 40.1),
                    (1.4, 39.0),
                    (2.0, 35.4),
                    (3.0, 32.4),
                    (4.5, 26.9),
                ]),
                // Line 31.9 33.2 38.9.
                ladder: line(31.9, 33.2, 38.9),
                ladder_factors: (0.74, 0.97, 1.4),
            }),
        }
    }
}

impl Check for AimCalibration {
    /// Every type's numbers in order ([`ClassCalibration::is_ordered`]).
    fn check(&self) -> Result<(), String> {
        let types = [&self.pistol, &self.smg, &self.rifle, &self.mg, &self.shotgun, &self.marksman, &self.bolt];
        check(types.iter().all(|of| of.numbers().is_none_or(ClassCalibration::is_ordered)), "calibration")
    }
}

impl AimCalibration {
    /// The numbers of `class`'s guns, their own or the pool's; `None`: not measured.
    pub(super) fn of(&self, class: WeaponClass) -> Option<&ClassCalibration> {
        self.type_of(class).numbers()
    }

    /// Whose numbers `class`'s guns have.
    pub(super) fn type_of(&self, class: WeaponClass) -> &TypeCalibration {
        match class {
            WeaponClass::Pistol => &self.pistol,
            WeaponClass::Smg => &self.smg,
            WeaponClass::Rifle => &self.rifle,
            WeaponClass::MachineGun => &self.mg,
            WeaponClass::Shotgun => &self.shotgun,
            WeaponClass::Marksman => &self.marksman,
            WeaponClass::Bolt => &self.bolt,
        }
    }
}

/// One class's calibration (see [`AimCalibration`]).
///
/// The rate at skill 1 for a skill-1 factor is the sweep's, put on the ladder ([`ClassCalibration::at_skill_1`]: the
/// two measure the same point, and the ladder's end is the line's). The expected rate at a lower skill follows the
/// class's line ([`Line::at`]): the measured ladder, straight between its steps, with the skill-1 rate's change from the
/// ladder's end added on the upper half by the dial's own weight of its skill-1 point there, `2 * skill - 1` (it mixes
/// each half's two points by it): none of it under 0.5, all of it at 1. It holds for the factors and the curve the
/// ladder was measured with ([`ClassCalibration::line`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ClassCalibration {
    /// The owner's bar at skill 1, % (from, to; from 0: "up to"): where the owner wants the class, shown beside the
    /// page's limits; a target may go over it, and a default line may sit off it (A267: the page says so).
    bar: (f32, f32),
    /// The skill-1 sweep: the factor at skill 1 -> the rate at skill 1.
    pub(super) points: Calibration,
    /// The line measured at `ladder_factors` with the geometric curve: (skill, rate %), the skill rising from 0 to 1.
    pub(super) ladder: Vec<(f32, f32)>,
    /// The class factors (skill 0, 0.5, 1) the ladder was measured with.
    ladder_factors: (f32, f32, f32),
}

impl ClassCalibration {
    /// The ladder's rate at `skill` (0 to 1), on the straight lines between its steps.
    fn on_ladder(&self, skill: f32) -> f32 {
        let skill = skill.clamp(0.0, 1.0);
        self.ladder
            .windows(2)
            .find_map(|pair| {
                let ((s0, r0), (s1, r1)) = (pair[0], pair[1]);
                (s0..=s1).contains(&skill).then(|| r0 + (r1 - r0) * (skill - s0) / (s1 - s0))
            })
            .unwrap_or(f32::NAN)
    }

    /// The ladder's end less the sweep's rate at the ladder's skill-1 factor: what puts a sweep's rate on the line.
    fn offset(&self) -> f32 {
        self.on_ladder(1.0) - self.points.rate_at(self.ladder_factors.2).unwrap_or(f32::NAN)
    }

    /// The rate at skill 1 with the skill-1 factor `high`; `None` outside the sweep.
    pub(super) fn at_skill_1(&self, high: f32) -> Option<f32> {
        Some(self.points.rate_at(high)? + self.offset())
    }

    /// The skill-1 factor whose rate at skill 1 is `rate` (the inverse of [`ClassCalibration::at_skill_1`]; on a flat
    /// stretch of the sweep, its first factor); `None` outside the sweep.
    pub(super) fn factor_for(&self, rate: f32) -> Option<f32> {
        self.points.factor_for(rate - self.offset())
    }

    /// The owner's bar as the page says it: `18–20`, `20`, `up to 25` (%).
    pub(super) fn bar_text(&self) -> String {
        match self.bar {
            (0.0, to) => format!("up to {to}"),
            (from, to) if from == to => format!("{to}"),
            (from, to) => format!("{from}–{to}"),
        }
    }

    /// Where `rate` at skill 1 (as the page shows it, to a tenth) sits against the bar: `Some("above")`, `Some("under")`,
    /// or `None` (on it).
    pub(super) fn against_bar(&self, rate: f32) -> Option<&'static str> {
        let shown = (rate * 10.0).round() / 10.0;
        let (from, to) = self.bar;
        if shown > to {
            Some("above")
        } else if shown < from {
            Some("under")
        } else {
            None
        }
    }

    /// The rates at skill 1 the sweep reaches: (lowest, highest).
    pub(super) fn rates(&self) -> Option<(f32, f32)> {
        let (low, high) = self.points.rates()?;
        Some((low + self.offset(), high + self.offset()))
    }

    /// The class's line with `factors` (skill 0, 0.5, 1): `None` unless the ladder was measured with those
    /// skill-0 and 0.5 factors and the skill-1 factor is within the sweep.
    pub(super) fn line(&self, (low, middle, high): (f32, f32, f32)) -> Option<Line<'_>> {
        let same = |a: f32, b: f32| (a - b).abs() <= 1e-5;
        let (ladder_low, ladder_middle, _) = self.ladder_factors;
        if !same(low, ladder_low) || !same(middle, ladder_middle) {
            return None;
        }
        let shift = self.at_skill_1(high)? - self.on_ladder(1.0);
        Some(Line { calibration: self, shift })
    }

    /// A bar within 0-100 % in order (its top over 0), the sweep in order ([`Calibration::is_ordered`]) and reaching the ladder's skill-1 factor,
    /// the ladder's skills rising from 0 to 1 with rates within 0-100 %, its factors finite and over 0.
    fn is_ordered(&self) -> bool {
        let ladder = &self.ladder;
        let (low, middle, high) = self.ladder_factors;
        self.bar.0 >= 0.0
            && self.bar.0 <= self.bar.1
            && self.bar.1 > 0.0
            && self.bar.1 <= 100.0
            && self.points.is_ordered()
            && self.points.rate_at(high).is_some()
            && ladder.len() >= 2
            && ladder.first().is_some_and(|&(skill, _)| skill == 0.0)
            && ladder.last().is_some_and(|&(skill, _)| skill == 1.0)
            && ladder.windows(2).all(|pair| pair[0].0 < pair[1].0)
            && ladder.iter().all(|&(_, rate)| (0.0..=100.0).contains(&rate))
            && [low, middle, high].iter().all(|f| f.is_finite() && *f > 0.0)
    }
}

/// A class's expected line at its factors ([`ClassCalibration::line`]).
#[derive(Clone, Copy, Debug)]
pub(super) struct Line<'a> {
    calibration: &'a ClassCalibration,
    /// The skill-1 rate less the ladder's end.
    shift: f32,
}

impl Line<'_> {
    /// The expected rate at `skill` (0 to 1), %.
    pub(super) fn at(&self, skill: f32) -> f32 {
        let weight = (2.0 * skill - 1.0).clamp(0.0, 1.0);
        self.calibration.on_ladder(skill) + weight * self.shift
    }
}

/// One class's points: (the factor at skill 1, the hit rate at skill 1 %), the factor rising, the rate never rising and
/// falling from the first point to the last ([`Calibration::is_ordered`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub(super) struct Calibration(pub(super) Vec<(f32, f32)>);

impl Calibration {
    /// The rate at `factor`, on the straight lines between the points; `None` outside them.
    fn rate_at(&self, factor: f32) -> Option<f32> {
        self.0.windows(2).find_map(|pair| {
            let ((f0, r0), (f1, r1)) = (pair[0], pair[1]);
            (f0..=f1).contains(&factor).then(|| r0 + (r1 - r0) * (factor - f0) / (f1 - f0))
        })
    }

    /// The smallest factor whose rate is `rate`: the inverse of [`Calibration::rate_at`] (on a flat stretch, its first
    /// point); `None` outside the points' rates.
    fn factor_for(&self, rate: f32) -> Option<f32> {
        self.0.windows(2).find_map(|pair| {
            let ((f0, r0), (f1, r1)) = (pair[0], pair[1]);
            if !(r1..=r0).contains(&rate) {
                None
            } else if r0 == r1 {
                Some(f0)
            } else {
                Some(f0 + (f1 - f0) * (r0 - rate) / (r0 - r1))
            }
        })
    }

    /// The rates the points span: the last point's and the first's.
    fn rates(&self) -> Option<(f32, f32)> {
        Some((self.0.last()?.1, self.0.first()?.1))
    }

    /// Two points or more, each finite with a factor over 0 and a rate within 0-100 %; the factors rising, the rates
    /// never rising, and the last under the first.
    fn is_ordered(&self) -> bool {
        let points = &self.0;
        points.len() >= 2
            && points.iter().all(|&(f, r)| f.is_finite() && f > 0.0 && (0.0..=100.0).contains(&r))
            && points.windows(2).all(|pair| pair[0].0 < pair[1].0 && pair[0].1 >= pair[1].1)
            && points[points.len() - 1].1 < points[0].1
    }
}

/// Self-balancing (play 23): the bots' K/D against humans keeps them fun.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct SkillTuning {
    /// The start and the floor of a tier with no row in `tiers`.
    pub(crate) start: f32,
    pub(crate) min: f32,
    /// The top of the scale: no tier's ceiling is over it, and a tier with
    /// no row in `tiers` has it as its ceiling.
    pub(crate) max: f32,
    /// [A244] By the bots' tier ([`BotTier`]), its bracket: where a team's
    /// skill starts, and the floor and the ceiling the self-balancing keeps
    /// it between (players of level 0-6 skill 0.2-0.9
    /// from 0.5; 7-10 0.2-1.0 from 0.6; 11-15 0.3-1.0 from 0.75: the live
    /// server's since 2026-12-03, offline plays by them too). On A243's
    /// line a skill is a hit rate (automatics 10.2 % at 0 to 18-20 % at 1),
    /// so a ceiling caps how well a tier's bots shoot. Before that 0.0-0.6
    /// from 0.3, 0.2-0.8 from 0.5 and 0.3-0.9 from 0.6. Before A244 (and
    /// `all_off/skill.json`): 4-5 from 0.6, floor 0.3; 9-10 from 0.75, floor 0.5;
    /// 13-15 from 0.85, floor 0.65; one ceiling, `max`, for every tier.
    pub(crate) tiers: BTreeMap<SkillBracket, TierSkill>,
    /// One step's size before damping (`step / min(steps, 10)`).
    pub(crate) step: f32,
    /// The dead band of a team's K/D against humans.
    pub(crate) kd_low: f32,
    pub(crate) kd_high: f32,
    /// The same where every player is alone: the bots' K/D against humans in the whole room ([`Self::dial_band`]).
    pub(crate) lone_kd_low: f32,
    pub(crate) lone_kd_high: f32,
    /// The same where the match is won by the time a thing is held (Catch the Artifact): the best bot's held time over the best
    /// human's. The high one is 1 or more, so the bots never get worse while a human leads.
    pub(crate) lone_held_low: f32,
    pub(crate) lone_held_high: f32,
    /// How often it is looked at, and over how long, seconds.
    pub(crate) every_s: u32,
    pub(crate) window_s: u32,
    /// Fewer kills and deaths than this in the window say nothing.
    pub(crate) min_events: u32,
    /// [fix-team 5] The skill scales how often a bot uses the advanced tactics (`LOSING-TEAM-ROOT-CAUSE.md` §6, the design
    /// chosen 2026-11-18): the team play (job roles, the hold of a started play, the support, the comeback) is the same at
    /// every skill; the advanced tactics are used as today at `today` (0.6), less below it down to each
    /// row's floor at skill 0, a little more above it up to its top at `top_at`. `None`: every tactic as today at every skill.
    pub(crate) tactics: Option<SkillTactics>,
    /// What the score adds to a team's skill, or takes from it (`score_skill.rs`): a team behind plays better, one clearly ahead aims
    /// and reacts worse. A bench run has both parts at 0 (`Tuning::bench`) but for the patch that is its subject.
    pub(crate) score: ScoreTuning,
}

/// [fix-team 5] One advanced tactic's share by skill ([`crate::v026g::bots::signals::tactic_share`]): `floor` at skill 0,
/// 1 at [`SkillTactics::today`], `top` at [`SkillTactics::top_at`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TacticRow {
    pub(crate) floor: f32,
    pub(crate) top: f32,
}

/// [fix-team 5] The advanced tactics a bot's skill scales (§6.4 T1-T8). The rows are the design's starting values: no source
/// gives them, the bench sets them (a `top` over 1 stays only where the tactic's own outcome improves at 0.6-0.9).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct SkillTactics {
    /// The skill where every share is 1: 0.6, the start of the levels 11-15 when the shares were set. The live server has its tiers
    /// higher and plays with this one.
    today: f32,
    /// The skill where every share reaches its `top`, and stays there up to 1.
    top_at: f32,
    /// T1, a flank of its own (play 8 on an enemy, not a job role).
    flank: TacticRow,
    /// T2, a crossfire of its own (play 9, not a job's pin).
    crossfire: TacticRow,
    /// T3, a cut and an ambush (plays 26 and 1): an angle held on the enemy's way.
    cut: TacticRow,
    /// T4, a sneak (play 4).
    sneak: TacticRow,
    /// T6, a smoke for itself (across a lane, against a sniper, a Breach thrower's): the share of lives that throw one.
    pub(crate) smoke: TacticRow,
    /// T7, a frag at a held spot (A170): the throw's chance times the share.
    frags: TacticRow,
    /// T8, traps on the enemy's lanes (the trap habit): the share of lives that plan them.
    traps: TacticRow,
}

impl Default for SkillTactics {
    fn default() -> Self {
        let row = |floor, top| TacticRow { floor, top };
        Self {
            today: 0.6,
            top_at: 0.9,
            flank: row(0.3, 1.3),
            crossfire: row(0.3, 1.3),
            cut: row(0.4, 1.15),
            sneak: row(0.4, 1.15),
            smoke: row(0.3, 1.0),
            frags: row(0.3, 1.0),
            traps: row(0.3, 1.0),
        }
    }
}

/// [fix-team 5] An advanced tactic ([`SkillTactics`]'s rows; discriminants kept stable for `signals::life_uses` hashes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tactic {
    Flank = 0,
    Crossfire = 1,
    Cut = 2,
    Sneak = 3,
    Smoke = 5,
    Frags = 6,
    Traps = 7,
}

impl SkillTactics {
    /// The row of `tactic`.
    fn row(&self, tactic: Tactic) -> TacticRow {
        match tactic {
            Tactic::Flank => self.flank,
            Tactic::Crossfire => self.crossfire,
            Tactic::Cut => self.cut,
            Tactic::Sneak => self.sneak,
            Tactic::Smoke => self.smoke,
            Tactic::Frags => self.frags,
            Tactic::Traps => self.traps,
        }
    }

    /// The share of `tactic` at `skill`.
    pub(crate) fn share(&self, tactic: Tactic, skill: TacticsSkill) -> f32 {
        crate::v026g::bots::signals::tactic_share(skill.get(), self.today, self.top_at, self.row(tactic))
    }

    fn rows(&self) -> [TacticRow; 7] {
        [self.flank, self.crossfire, self.cut, self.sneak, self.smoke, self.frags, self.traps]
    }
}

impl Default for SkillTuning {
    fn default() -> Self {
        Self {
            start: 0.7,
            min: 0.0,
            max: 1.0,
            tiers: [
                (SkillBracket::Low, TierSkill { start: 0.5, min: 0.2, max: 0.9 }),
                (SkillBracket::Mid, TierSkill { start: 0.6, min: 0.2, max: 1.0 }),
                (SkillBracket::High, TierSkill { start: 0.75, min: 0.3, max: 1.0 }),
            ]
            .into_iter()
            .collect(),
            step: 0.15,
            kd_low: 0.67,
            kd_high: 1.5,
            // The humans' kills to deaths between 1.3 and 2.0, meant to let a human win about one room in three: a start value, the
            // first live week sets it.
            lone_kd_low: 0.5,
            lone_kd_high: 0.77,
            // The human level with the best bot or a little behind it: a start value too.
            lone_held_low: 0.9,
            lone_held_high: 1.6,
            every_s: 30,
            window_s: 300,
            min_events: 4,
            tactics: Some(SkillTactics::default()),
            score: ScoreTuning::default(),
        }
    }
}

/// Difficulty has three independently tunable brackets. Keep the existing
/// configuration keys when the two lower equipment tiers play together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) enum SkillBracket {
    #[serde(rename = "4-5")]
    Low,
    #[serde(rename = "9-10")]
    Mid,
    #[serde(rename = "13-15")]
    High,
}

impl SkillBracket {
    pub(super) const ALL: [Self; 3] = [Self::Low, Self::Mid, Self::High];
}

impl SkillTuning {
    /// From and to: what the dial that goes by `reads` leaves the skill at where it is.
    pub(crate) fn dial_band(&self, reads: DialReads) -> (f32, f32) {
        match reads {
            DialReads::Duels(Sides::Teams) => (self.kd_low, self.kd_high),
            DialReads::Duels(Sides::Own) => (self.lone_kd_low, self.lone_kd_high),
            DialReads::HeldTime => (self.lone_held_low, self.lone_held_high),
        }
    }

    /// A team of bots of `tier`'s bracket: the tier's row, else `start`,
    /// `min` and `max`; the ceiling at most `max`, the floor at most the
    /// ceiling, the start between them.
    pub(crate) fn of_tier(&self, tier: BotTier) -> TierSkill {
        self.bracket(match tier {
            BotTier::Low | BotTier::Six => SkillBracket::Low,
            BotTier::Mid => SkillBracket::Mid,
            BotTier::High => SkillBracket::High,
        })
    }

    pub(in crate::v026g::bots) fn bracket(&self, bracket: SkillBracket) -> TierSkill {
        let row = self.tiers.get(&bracket).copied().unwrap_or(TierSkill {
            start: self.start,
            min: self.min,
            max: self.max,
        });
        let max = row.max.min(self.max);
        let min = row.min.min(max);
        TierSkill {
            start: row.start.clamp(min, max),
            min,
            max,
        }
    }
}

/// A tier's bracket of the skill: where it starts, its floor and its
/// ceiling (A244).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TierSkill {
    pub(crate) start: f32,
    pub(crate) min: f32,
    pub(crate) max: f32,
}

impl Check for SkillTuning {
    /// The skill's ranges in order.
    fn check(&self) -> Result<(), String> {
        check(
            self.min <= self.start && self.start <= self.max,
            "skill.start",
        )?;
        for (tier, row) in &self.tiers {
            check(
                (0.0..=row.start).contains(&row.min) && row.start <= row.max && row.max <= self.max,
                &format!("skill.tiers.{tier:?}"),
            )?;
        }
        check(self.kd_low < self.kd_high, "skill.kd_*")?;
        check(self.lone_kd_low < self.lone_kd_high, "skill.lone_kd_*")?;
        check(self.lone_held_low < self.lone_held_high && self.lone_held_high >= 1.0, "skill.lone_held_*")?;
        if let Some(t) = &self.tactics {
            check(0.0 < t.today && t.today < t.top_at && t.top_at <= 1.0, "skill.tactics.today")?;
            check(
                t.rows().iter().all(|r| (0.0..=1.0).contains(&r.floor) && (1.0..=1.5).contains(&r.top)),
                "skill.tactics rows (floor 0-1, top 1-1.5)",
            )?;
        }
        self.score.check()
    }
}

impl Check for AimTuning {
    /// The aim's ranges in order (bursts, pauses, the combat strafe and recoil).
    fn check(&self) -> Result<(), String> {
        check(self.burst_ms.0 <= self.burst_ms.1, "aim.burst_ms")?;
        check(self.pause_ms.0 <= self.pause_ms.1, "aim.pause_ms")?;
        check(self.wander_s > 0.0, "aim.wander_s")?;
        check(
            self.settle_tau_s.0 > 0.0
                && self.settle_tau_s.1 > 0.0
                && self.settled_wander_deg.0 >= 0.0
                && self.settled_wander_deg.1 >= 0.0
                && self.combat.settle_k > 0.0
                && self.combat.settle_k_low > 0.0,
            "aim.settle_*",
        )?;
        let c = &self.class_aim;
        check(
            [c.pistol, c.smg, c.rifle, c.mg, c.shotgun, c.marksman, c.bolt]
                .iter()
                .all(|&(low, middle, high)| [low, middle, high].iter().all(|f| f.is_finite() && *f > 0.0)),
            "aim.class_aim",
        )?;
        // Every class's error floor and wander shrink at every step of the skill, so its hit rate can only rise with it (the
        // owner's rule). The settled wander is left out: its skill-1 end is 0, so the curve mixes it in a straight line and a
        // rising factor lifts it by a hair at the lowest skills (automatics 0.60 -> 0.62 deg from 0 to 0.2), under the floor's
        // fall there (2.40 -> 2.13 deg).
        let classes = [
            WeaponClass::Pistol,
            WeaponClass::Smg,
            WeaponClass::Rifle,
            WeaponClass::MachineGun,
            WeaponClass::Shotgun,
            WeaponClass::Marksman,
            WeaponClass::Bolt,
        ];
        check(
            classes.iter().all(|&class| {
                [self.error_deg, self.wander_deg].iter().all(|&range| {
                    let steps: Vec<f32> = (0..=10).map(|i| self.angle(range, i as f32 / 10.0, class)).collect();
                    steps.windows(2).all(|w| w[1] <= w[0])
                })
            }),
            "aim.class_aim (an error floor or wander grows with the skill)",
        )?;
        let c = &self.combat;
        check(
            c.strafe_run_ms.0 > 0 && c.strafe_run_ms.0 <= c.strafe_run_ms.1,
            "aim.combat.strafe_run_ms",
        )?;
        check(
            c.strafe_still_ms.0 <= c.strafe_still_ms.1,
            "aim.combat.strafe_still_ms",
        )?;
        check(
            (0.0..=1.0).contains(&c.recoil_pull)
                && (0.0..=c.recoil_pull).contains(&c.recoil_pull_low),
            "aim.combat.recoil_pull",
        )?;
        check(c.worth.valid(), "aim.combat.worth")?;
        check(c.fire.burst_human.valid(), "aim.combat.fire.burst_human")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [skill wander] An iron-sight automatic's error to expect at the shot (`aim_settle::error_rms_deg`, the start error
    /// faded: the wander and the floor) falls sharply over the live tiers' range: 1.16 / 0.85 / 0.47 deg at 0.3 / 0.6 / 0.9
    /// (with the wander's old skill-1 end, 0.8 deg: 1.33 at 0.3, 0.73 at 0.9).
    #[test]
    fn an_automatics_error_at_the_shot_falls_with_the_skill() {
        let aim = AimTuning::default();
        let rms = |skill: f32| {
            let wander = aim.angle(aim.wander_deg, skill, WeaponClass::Smg);
            crate::v026g::bots::aim_settle::error_rms_deg(aim.angle(aim.error_deg, skill, WeaponClass::Smg), 0.0, wander, 1.0)
        };
        let got = [rms(0.3), rms(0.6), rms(0.9)];
        for (got, want) in got.iter().zip([1.162, 0.850, 0.473]) {
            assert!((got - want).abs() < 0.002, "{got} against {want}: {got:?}");
        }
        assert!(got[1] / got[0] < 0.85 && got[2] / got[1] < 0.85, "{got:?}");
        let old = AimTuning { wander_deg: (3.0, 0.8), ..AimTuning::default() };
        let old_rms = |skill: f32| {
            let wander = old.angle(old.wander_deg, skill, WeaponClass::Rifle);
            crate::v026g::bots::aim_settle::error_rms_deg(old.angle(old.error_deg, skill, WeaponClass::Rifle), 0.0, wander, 1.0)
        };
        assert!((old_rms(0.3) - 1.329).abs() < 0.002 && (old_rms(0.9) - 0.728).abs() < 0.002, "{} {}", old_rms(0.3), old_rms(0.9));
    }

    /// [skill wander] Every class's wander angle falls at every step of the skill (the shipped tuning passes its own check).
    #[test]
    fn every_classs_wander_falls_at_every_skill_step() {
        let aim = AimTuning::default();
        assert_eq!(aim.check(), Ok(()));
        for class in [
            WeaponClass::Pistol,
            WeaponClass::Smg,
            WeaponClass::Rifle,
            WeaponClass::MachineGun,
            WeaponClass::Shotgun,
            WeaponClass::Marksman,
            WeaponClass::Bolt,
        ] {
            let steps: Vec<f32> = (0..=20).map(|k| aim.angle(aim.wander_deg, k as f32 / 20.0, class)).collect();
            assert!(steps.windows(2).all(|w| w[1] < w[0]), "{class:?}: {steps:?}");
        }
    }

    /// [A246] The calibration maps a rate to a factor and back on its straight lines: the factor rises as the rate falls, a
    /// flat stretch gives its first factor, and a rate or factor outside the points has none. A table out of order is
    /// refused.
    #[test]
    fn the_calibration_maps_a_rate_to_its_factor_and_back() {
        let near = |got: Option<f32>, want: f32| got.is_some_and(|got| (got - want).abs() < 1e-4);
        let calibration = AimCalibration::default();
        assert_eq!(calibration.check(), Ok(()), "the shipped calibration is in order");
        let automatics = calibration.of(WeaponClass::Rifle).unwrap();
        assert_ne!(calibration.of(WeaponClass::Smg), Some(automatics));
        assert_ne!(calibration.of(WeaponClass::MachineGun), Some(automatics));
        // Every type its own (A267(a)).
        let kinds: Vec<_> = [WeaponClass::Pistol, WeaponClass::Smg, WeaponClass::Rifle, WeaponClass::MachineGun, WeaponClass::Shotgun, WeaponClass::Marksman, WeaponClass::Bolt]
            .map(|class| match calibration.type_of(class) {
                TypeCalibration::NotMeasured => "none",
                TypeCalibration::Pooled(_) => "pooled",
                TypeCalibration::Own(_) => "own",
            })
            .to_vec();
        assert_eq!(kinds, ["own"; 7]);
        // The sweep (the rifles': A267(a)'s down to 0.40, #1089's above 1.32): at a point and between two.
        let points = &automatics.points;
        assert!(near(points.factor_for(24.05), 0.85));
        assert!(near(points.rate_at(0.85), 24.05));
        let twenty = points.factor_for(20.0).unwrap();
        assert!((0.85..1.32).contains(&twenty), "{twenty}");
        assert!(near(points.rate_at(twenty), 20.0));
        // Monotone: a higher rate never takes a wider factor.
        let rates: Vec<f32> = (136..=308).map(|tenth| tenth as f32 / 10.0).collect();
        let factors: Vec<f32> = rates.iter().map(|&rate| points.factor_for(rate).unwrap()).collect();
        assert!(factors.windows(2).all(|pair| pair[1] <= pair[0]), "{factors:?}");
        // Outside the points.
        assert_eq!(points.factor_for(30.9), None);
        assert_eq!(points.factor_for(13.5), None);
        assert_eq!(points.rate_at(0.3), None);
        assert_eq!(points.rate_at(2.1), None);
        // A flat stretch (the marksman's scope): its first factor.
        let (marksman, shotgun) = (calibration.of(WeaponClass::Marksman).unwrap(), calibration.of(WeaponClass::Shotgun).unwrap());
        assert_eq!(marksman.points.factor_for(30.07), Some(0.2));
        assert!(near(marksman.points.factor_for(29.25), 0.55));
        assert!(near(shotgun.points.factor_for(20.4), 1.0));
        // On the line: the shipped skill-1 factor gives the line's end, and a rate maps to its factor and back.
        let end = automatics.ladder.last().unwrap().1;
        assert!(near(automatics.at_skill_1(1.32), end));
        assert!(near(automatics.factor_for(end), 1.32));
        let nineteen = automatics.factor_for(19.0).unwrap();
        assert!(near(automatics.at_skill_1(nineteen), 19.0));
        // The sweep's reach, put on the line: its top is the first point's rate, moved by the line's end less the sweep's
        // rate at the shipped factor.
        let moved = marksman.ladder.last().unwrap().1 - marksman.points.rate_at(0.72).unwrap();
        assert!(near(marksman.rates().map(|(_, top)| top), 30.07 + moved));
        // The owner's bar in words, and a rate against it (as the page shows it, to a tenth).
        assert_eq!((automatics.bar_text(), shotgun.bar_text()), ("18–20".to_owned(), "20".to_owned()));
        let pistol_bar = ClassCalibration { bar: (0.0, 25.0), ..automatics.clone() };
        assert_eq!(pistol_bar.bar_text(), "up to 25");
        let sides: Vec<_> = [21.6, 20.04, 18.0, 17.9].map(|rate| automatics.against_bar(rate)).to_vec();
        assert_eq!(sides, [Some("above"), None, None, Some("under")]);
        // Every class ships on its ladder's skill-0 and 0.5 factors, with its skill-1 factor inside the calibrated sweep.
        let shipped = ClassAim::default();
        for class in [WeaponClass::Pistol, WeaponClass::Smg, WeaponClass::Rifle, WeaponClass::MachineGun, WeaponClass::Shotgun, WeaponClass::Marksman, WeaponClass::Bolt] {
            let cal = calibration.of(class).unwrap();
            let factors = shipped.of(class);
            assert_eq!((cal.ladder_factors.0, cal.ladder_factors.1), (factors.0, factors.1), "{class:?}");
            assert!(cal.line(factors).is_some(), "{class:?}: {factors:?}");
        }
        // Out of order: refused.
        for bad in [
            vec![(1.0, 20.0)],
            vec![(1.0, 20.0), (1.2, 21.0)],
            vec![(1.2, 20.0), (1.0, 18.0)],
            vec![(1.0, 20.0), (1.2, 20.0)],
            vec![(0.0, 20.0), (1.2, 18.0)],
            vec![(1.0, 120.0), (1.2, 18.0)],
            vec![(1.5, 40.0), (2.0, 35.0)],
        ] {
            let mut calibration = AimCalibration::default();
            numbers(&mut calibration.bolt).points = Calibration(bad.clone());
            assert_eq!(calibration.check(), Err("calibration".to_owned()), "{bad:?}");
        }
        // A ladder not from 0 to 1, a skill twice, a bar over 100 or out of order: refused. A type not measured is in order.
        fn numbers(of: &mut TypeCalibration) -> &mut ClassCalibration {
            match of {
                TypeCalibration::Pooled(numbers) | TypeCalibration::Own(numbers) => numbers,
                TypeCalibration::NotMeasured => panic!("not measured"),
            }
        }
        let changed = |change: fn(&mut AimCalibration)| {
            let mut calibration = AimCalibration::default();
            change(&mut calibration);
            calibration
        };
        for bad in [
            changed(|c| {
                numbers(&mut c.bolt).ladder.pop();
            }),
            changed(|c| numbers(&mut c.shotgun).ladder[2].0 = 0.2),
            changed(|c| numbers(&mut c.mg).bar = (18.0, 120.0)),
            changed(|c| numbers(&mut c.marksman).bar = (32.0, 30.0)),
        ] {
            assert_eq!(bad.check(), Err("calibration".to_owned()), "{bad:?}");
        }
        assert_eq!(changed(|c| c.rifle = TypeCalibration::NotMeasured).check(), Ok(()));
        // As JSON: a type's kind is its key.
        let json = serde_json::to_value(&calibration).unwrap();
        assert!(json["pistol"]["own"]["points"].is_array() && json["bolt"]["own"]["ladder"].is_array(), "{json}");
        let pooled: AimCalibration = serde_json::from_str(r#"{"rifle": "not_measured", "mg": {"pooled": {"bar": [18.0, 20.0], "points": [[1.0, 21.5], [2.0, 13.6]], "ladder": [[0.0, 10.0], [1.0, 18.0]], "ladder_factors": [0.4, 0.77, 1.5]}}}"#).unwrap();
        assert!(matches!((&pooled.rifle, &pooled.mg), (TypeCalibration::NotMeasured, TypeCalibration::Pooled(_))));
        assert_eq!(pooled.check(), Ok(()));
        assert_eq!(serde_json::from_value::<AimCalibration>(json).unwrap(), calibration);
    }

    /// [A266] The expected line is the bench's ladder at the factors it was measured with; a skill-1 rate set otherwise
    /// moves its upper half by the dial's weight there, and nothing at 0.5 and under.
    #[test]
    fn the_line_is_the_ladder_at_its_factors_and_moves_its_upper_half_with_skill_1() {
        let calibration = AimCalibration::default();
        let automatics = calibration.of(WeaponClass::Rifle).unwrap();
        let line = |high: f32| automatics.line((0.40, 0.77, high)).unwrap();
        let shipped = line(1.32);
        for &(skill, rate) in &automatics.ladder {
            assert!((shipped.at(skill) - rate).abs() < 1e-4, "{skill}: {}", shipped.at(skill));
        }
        let ((s0, r0), (s1, r1)) = (automatics.ladder[0], automatics.ladder[1]);
        assert!((shipped.at((s0 + s1) / 2.0) - (r0 + r1) / 2.0).abs() < 1e-4, "straight between its steps");
        // 19 % at skill 1: all of the change there, 0.6 of it at 0.8 (the dial's weight), none at 0.5 and under.
        let nineteen = line(automatics.factor_for(19.0).unwrap());
        let change = 19.0 - shipped.at(1.0);
        assert!((nineteen.at(1.0) - 19.0).abs() < 1e-3);
        assert!((nineteen.at(0.8) - shipped.at(0.8) - 0.6 * change).abs() < 1e-3);
        for skill in [0.0, 0.2, 0.4, 0.5] {
            assert_eq!(nineteen.at(skill), shipped.at(skill), "{skill}");
        }
        // Other factors at skill 0 or 0.5 (`all_off/aim.json`'s), a skill-1 factor outside the sweep: none.
        assert!(automatics.line((1.0, 1.0, 1.0)).is_none());
        assert!(automatics.line((0.40, 0.8, 1.32)).is_none());
        assert!(automatics.line((0.40, 0.77, 2.5)).is_none());
    }

    #[test]
    fn the_geometric_curve_keeps_the_ends_and_tightens_the_middle() {
        let error = (6.0, 0.9);
        assert!((mix_geometric(error, 0.0) - 6.0).abs() < 1e-5);
        assert!((mix_geometric(error, 1.0) - 0.9).abs() < 1e-5);
        // Halfway: the same factor twice 2.32 (6 x sqrt(0.15)).
        assert!((mix_geometric(error, 0.5) - 6.0 * 0.15f32.sqrt()).abs() < 1e-4);
        // An end at 0 (the settled wander at skill 1): the straight line.
        assert!((mix_geometric((1.5, 0.0), 0.5) - 0.75).abs() < 1e-6);
    }

    #[test]
    fn a_class_factor_scales_only_its_own_class() {
        let aim = AimTuning { class_aim: ClassAim { bolt: (2.0, 1.0, 0.5), ..ClassAim::same() }, ..AimTuning::default() };
        assert!((aim.angle(aim.error_deg, 1.0, WeaponClass::Rifle) - 0.9).abs() < 1e-5);
        assert!((aim.angle(aim.error_deg, 1.0, WeaponClass::Bolt) - 0.45).abs() < 1e-5);
        assert!((aim.angle(aim.error_deg, 0.0, WeaponClass::Bolt) - 12.0).abs() < 1e-5);
        assert!(aim.check().is_ok());
        let bad = AimTuning { class_aim: ClassAim { pistol: (0.0, 1.0, 1.0), ..ClassAim::same() }, ..AimTuning::default() };
        assert!(bad.check().is_err());
        // A factor that grows faster than the aim tightens makes the angle grow with the skill: refused.
        let growing = AimTuning { class_aim: ClassAim { rifle: (0.5, 1.0, 4.0), ..ClassAim::same() }, ..AimTuning::default() };
        assert!(growing.check().is_err());
    }

    #[test]
    fn the_middle_factor_bends_each_half_and_on_the_curve_changes_nothing() {
        // A middle on the geometric curve between the ends: the same as the two ends alone at every skill.
        let (low, high) = (0.4f32, 1.32f32);
        for i in 0..=10 {
            let s = i as f32 / 10.0;
            assert!((mix_halves_geometric((low, (low * high).sqrt(), high), s) - mix_geometric((low, high), s)).abs() < 1e-5, "{s}");
        }
        // Off the curve: the ends and the middle are kept, each half its own geometric mix.
        assert!((mix_halves_geometric((0.4, 0.8, 1.6), 0.0) - 0.4).abs() < 1e-6);
        assert!((mix_halves_geometric((0.4, 0.8, 1.6), 0.5) - 0.8).abs() < 1e-6);
        assert!((mix_halves_geometric((0.4, 0.8, 1.6), 0.25) - 0.4 * 2f32.sqrt()).abs() < 1e-5);
        assert!((mix_halves_geometric((0.4, 0.8, 1.6), 0.75) - 0.8 * 2f32.sqrt()).abs() < 1e-5);
        assert!((mix_halves_geometric((0.4, 0.8, 1.6), 1.0) - 1.6).abs() < 1e-6);
    }

    #[test]
    fn the_default_class_factors_are_valid_and_keep_every_class_rising_with_skill() {
        let aim = AimTuning::default();
        assert!(aim.check().is_ok());
        let classes = [
            WeaponClass::Pistol,
            WeaponClass::Smg,
            WeaponClass::Rifle,
            WeaponClass::MachineGun,
            WeaponClass::Shotgun,
            WeaponClass::Marksman,
            WeaponClass::Bolt,
        ];
        // Each class's error angle falls at every step, and drops meaningfully from skill 0.75 to 1.00
        // (preventing high-skill bots from losing accuracy as reaction/engagement speed rises).
        for class in classes {
            let steps: Vec<f32> = (0..=10).map(|i| aim.angle(aim.error_deg, i as f32 / 10.0, class)).collect();
            assert!(steps.windows(2).all(|w| w[1] < w[0]), "{class:?}: {steps:?}");
            let at_75 = aim.angle(aim.error_deg, 0.75, class);
            let at_100 = aim.angle(aim.error_deg, 1.0, class);
            assert!(at_100 / at_75 <= 0.70, "{class:?}: {at_75} -> {at_100}");
        }
    }
}
