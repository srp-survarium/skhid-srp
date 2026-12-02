//! Medical skill decisions. Two unused profile modifiers transport exact
//! integers: 43 the tree's original ranks, 45 the combo skills' (Numb Legs,
//! Take Cover, Unflinching, Concentration, Second Wind). Two more, 9 and 10, are summed
//! from the kit's items like any modifier: their regeneration (the
//! Regeneration booster). No new world state or snapshot side table.
#![forbid(unsafe_code)]

use crate::vostok::effect;
use crate::vostok::{Context, Flow, NoExit, medical};

/// What the kit's items add to passive regeneration (the Regeneration
/// booster's built-in modifications 1290, 1300; regeneration-booster.md),
/// parsed once from the two sums of the kit's modifier lists.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Regeneration {
    /// Milliseconds off the delay after a hit, on top of Metabolism's.
    sooner_ms: u32,
    /// Fraction of the maximum added to the limit regeneration stops at.
    raise: f32,
}

impl Regeneration {
    /// `delay_s`: seconds added to the delay (only sooner, at most 60 s);
    /// `limit`: fraction added to the limit (0 or more). None otherwise.
    pub fn parse(delay_s: f32, limit: f32) -> Option<Self> {
        ((-60.0..=0.0).contains(&delay_s) && limit.is_finite() && limit >= 0.0).then(|| Self {
            sooner_ms: (-delay_s * 1000.0 + 0.5) as u32,
            raise: limit,
        })
    }

    /// Whether a pool's tick at `rate` (a second) regenerates at all; one
    /// that does not keeps its delay and limit whatever the modifiers.
    pub fn regenerates(rate: f32) -> bool {
        rate > 0.0
    }

    /// The delay (ms) and limit one tick of a pool's regeneration uses. A
    /// pool that does not regenerate (rate 0) keeps its own: raising its
    /// limit would only make the native heal it by nothing.
    pub fn apply(self, rate: f32, delay_ms: u32, limit: f32) -> (u32, f32) {
        if Self::regenerates(rate) {
            (delay_ms.saturating_sub(self.sooner_ms), limit.max((limit + self.raise).min(1.0)))
        } else {
            (delay_ms, limit)
        }
    }
}

/// Whether one of the player's painkillers is active: native set_active's
/// flag (+2B0h), the whole time its pain protection is linked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Painkiller {
    Inactive,
    Active,
}

/// Whether one of the player's antitoxins is active (the same flag; an
/// antitoxin is a drug that heals the infection pool and nothing else).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Antitoxin {
    Inactive,
    Active,
}

/// The player's effective crouch (the controller's, which stays crouched
/// under a low ceiling), not the crouch key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Standing,
    Crouched,
}

/// A packed field: its first bit, its width and the most ranks it takes.
struct Field {
    shift: u32,
    bits: u32,
    most: u8,
}
impl Field {
    const fn new(shift: u32, bits: u32, most: u8) -> Self {
        Self { shift, bits, most }
    }
    /// Skill `id`'s field in `modifier`, as the skills table has it (crates/skills-table/skills.tsv).
    const fn of(id: u16, modifier: usize) -> Self {
        let skill = skills_table::skill(id);
        let (shift, bits) = skill.bits(modifier);
        Self { shift, bits, most: skill.ranks }
    }
    fn rank(&self, packed: u32) -> Option<u8> {
        let rank = ((packed >> self.shift) & ((1 << self.bits) - 1)) as u8;
        (rank <= self.most).then_some(rank)
    }
    fn unlock(&self, packed: u32) -> Option<bool> {
        self.rank(packed).map(|rank| rank != 0)
    }
}

/// Modifier 43 (`armored_trap`): the medical tree's ranks, and Medic (Cascade's).
const MEDICAL: usize = 43;
/// Modifier 45 (`can_defuse_traps`): the combo skills' ranks.
const COMBO: usize = 45;
const PAINKILLER: Field = Field::of(301, MEDICAL);
const BANDAGING: Field = Field::of(302, MEDICAL);
const METABOLISM: Field = Field::of(311, MEDICAL);
const TRAINING: Field = Field::of(312, MEDICAL);
const ADRENALIN: Field = Field::of(321, MEDICAL);
const MEDICINE: Field = Field::of(322, MEDICAL);
const SUPPLY: Field = Field::of(331, MEDICAL);
const BONES: Field = Field::of(332, MEDICAL);
/// Medic left the tree: Cascade (542) sets its bit.
const MEDIC: Field = Field::of(542, MEDICAL);
const BROTHERS: Field = Field::of(342, MEDICAL);
const NUMB_LEGS: Field = Field::of(303, COMBO);
/// Take Cover left the tree (2026-11-19, to be rethought), so the table has no row for it: its
/// field (bits 2..3, two ranks) stays decoded.
const TAKE_COVER: Field = Field::new(2, 2, 2);
const UNFLINCHING: Field = Field::of(323, COMBO);
const CONCENTRATION: Field = Field::of(333, COMBO);
const SECOND_WIND: Field = Field::of(324, COMBO);
const SHARP_EYE: Field = Field::of(314, COMBO);

/// Concentration: reload speed added while an antitoxin is active, by rank.
const RELOAD_BONUS: [f32; 6] = skills_table::skill(333).values();
/// Second Wind: energy given as an antitoxin's active time begins, by rank.
const ENERGY: [f32; 6] = skills_table::skill(324).values();
/// Sharp Eye: aim time taken off while an antitoxin is active, by rank.
const AIM_BONUS: [f32; 6] = skills_table::skill(314).values();

/// A packed modifier: an exact integer of `bits` bits, nothing else.
fn packed(value: f32, bits: u32) -> Option<u32> {
    let most = ((1u32 << bits) - 1) as f32;
    ((0.0..=most).contains(&value) && value == (value as u32) as f32).then_some(value as u32)
}

/// The ranks, parsed once from the profile, never an arbitrary float inside
/// the gameplay calculation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Skills {
    painkiller: u8,
    bandaging: u8,
    metabolism: u8,
    training: u8,
    adrenalin: u8,
    medicine: bool,
    supply: bool,
    bones: u8,
    medic: bool,
    brothers: bool,
    numb_legs: u8,
    take_cover: u8,
    unflinching: u8,
    concentration: u8,
    second_wind: u8,
    sharp_eye: u8,
}

impl Skills {
    /// Modifiers 43 and 45 of the kit; None when either is not a valid set.
    pub fn parse(medical: f32, combo: f32) -> Option<Self> {
        let medical = packed(medical, 24)?;
        let combo = packed(combo, 14)?;
        Some(Self {
            painkiller: PAINKILLER.rank(medical)?,
            bandaging: BANDAGING.rank(medical)?,
            metabolism: METABOLISM.rank(medical)?,
            training: TRAINING.rank(medical)?,
            adrenalin: ADRENALIN.rank(medical)?,
            medicine: MEDICINE.unlock(medical)?,
            supply: SUPPLY.unlock(medical)?,
            bones: BONES.rank(medical)?,
            medic: MEDIC.unlock(medical)?,
            brothers: BROTHERS.unlock(medical)?,
            numb_legs: NUMB_LEGS.rank(combo)?,
            take_cover: TAKE_COVER.rank(combo)?,
            unflinching: UNFLINCHING.rank(combo)?,
            concentration: CONCENTRATION.rank(combo)?,
            second_wind: SECOND_WIND.rank(combo)?,
            sharp_eye: SHARP_EYE.rank(combo)?,
        })
    }

    pub fn is_medic(self) -> bool {
        self.medic
    }
    pub fn has_adrenalin(self) -> bool {
        self.adrenalin != 0
    }
    pub fn use_time(self, native: f32) -> f32 {
        native * (1.0 - f32::from(self.bandaging) * 0.05)
    }

    /// Potent Painkiller: one percentage point of pain protection a rank,
    /// added (the hit's coefficient 0.9, 10%, becomes 0.87 at rank 3).
    pub fn pain_coefficient(self, native: f32) -> f32 {
        (native - f32::from(self.painkiller) * 0.01).max(0.0)
    }

    pub fn pain_duration_ms(self, native: f32) -> f32 {
        native + f32::from(self.painkiller) * 1500.0
    }

    pub fn regeneration_delay_ms(self, native: u32) -> u32 {
        native.saturating_sub(u32::from(self.metabolism) * 1000)
    }

    pub fn movement_speed(self, native: f32, health: f32) -> f32 {
        if health > 0.0 && health < 0.3 {
            native * (1.0 + f32::from(self.adrenalin) * 0.05)
        } else {
            native
        }
    }

    pub fn limb_health(self, native: f32) -> f32 {
        native * (1.0 + f32::from(self.bones) * 0.1)
    }

    /// Brothers in Arms: a teammate's hit does half its damage.
    pub fn allied_damage(self, native: f32) -> f32 {
        if self.brothers { native * 0.5 } else { native }
    }

    /// Numb Legs: the sprint's stamina a second.
    pub fn sprint_cost(self, native: f32, painkiller: Painkiller) -> f32 {
        match painkiller {
            Painkiller::Active => native * (1.0 - f32::from(self.numb_legs) * 0.2),
            Painkiller::Inactive => native,
        }
    }

    /// Take Cover: what a first-aid kit or bandage heals at this tick.
    pub fn medicine_heal(self, native: f32, stance: Stance) -> f32 {
        match stance {
            Stance::Crouched => native * (1.0 + f32::from(self.take_cover) * 0.1),
            Stance::Standing => native,
        }
    }

    /// Unflinching: the recent hits' stopping power (the slow).
    pub fn stopping_power(self, native: f32, painkiller: Painkiller) -> f32 {
        match painkiller {
            Painkiller::Active => native * (1.0 - f32::from(self.unflinching) * 0.1),
            Painkiller::Inactive => native,
        }
    }

    /// Concentration: a reload's clip speed (a reload state's speed through
    /// modifier 13 reload_speed). The game gave `modified` = B x `factor`,
    /// `factor` = max(0, 1 + S), S the kit's reload bonuses; Concentration adds
    /// its bonus to S: B x (factor + bonus). A factor or a speed not above 0 stays.
    pub fn reload_speed(self, modified: f32, factor: f32, antitoxin: Antitoxin) -> f32 {
        let bonus = RELOAD_BONUS[usize::from(self.concentration)];
        match antitoxin {
            Antitoxin::Active if bonus > 0.0 && modified > 0.0 && factor > 0.0 => {
                modified / factor * (factor + bonus)
            }
            _ => modified,
        }
    }

    /// Sharp Eye: a sight's aim time, raising or lowering it (weapon_core's
    /// instant_aim_start / _end through modifier 49 aim_time). The game gave
    /// `modified` = B x `factor`, `factor` = max(0, 1 + S); Sharp Eye takes its
    /// bonus off S: B x max(0, factor - bonus). A factor or a time not above 0 stays.
    pub fn aim_time(self, modified: f32, factor: f32, antitoxin: Antitoxin) -> f32 {
        let bonus = AIM_BONUS[usize::from(self.sharp_eye)];
        match antitoxin {
            Antitoxin::Active if bonus > 0.0 && modified > 0.0 && factor > 0.0 => {
                modified / factor * (factor - bonus).max(0.0)
            }
            _ => modified,
        }
    }

    /// Second Wind: the stamina once an antitoxin's active time begins,
    /// `current` raised by the rank's energy, never past `maximum` (nor lowered).
    pub fn second_wind(self, current: f32, maximum: f32) -> f32 {
        current.max((current + ENERGY[usize::from(self.second_wind)]).min(maximum))
    }
}

pub fn on_duration_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::duration_start(ctx);
    Flow::Continue
}
pub fn on_duration_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::duration_tick(ctx);
    Flow::Continue
}
pub fn on_duration_restore(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::duration_restore(ctx);
    Flow::Continue
}
pub fn on_use_time(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::use_time(ctx);
    Flow::Continue
}
pub fn on_initialize(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::initialize(ctx);
    Flow::Continue
}
/// One pool's regeneration, past its own regeneration modifiers: the kit's
/// Regeneration (on top of Metabolism's delay, set at initialization).
pub fn on_regenerate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::regenerate(ctx);
    Flow::Continue
}
pub fn on_wound(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::wound(ctx);
    Flow::Continue
}
pub fn on_movement(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::movement(ctx);
    Flow::Continue
}
pub fn on_hit(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::hit(ctx);
    Flow::Continue
}
pub fn on_heal(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::heal(ctx);
    Flow::Continue
}
pub fn on_artefact(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::share_active(ctx);
    Flow::Continue
}
pub fn on_protection(ctx: &mut Context<'_>) -> Flow<crate::vostok::MedicalSkillsOnProtectionExit> {
    medical::protect(ctx);
    Flow::Exit(crate::vostok::MedicalSkillsOnProtectionExit::Returned)
}

/// The native profile getter has already added base, skills and equipment.
/// Cap both the number of pockets (15) and their capacity (17) at return.
pub fn on_pocket_count(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let maximum = match ctx.reg(crate::vostok::Reg::Esi) {
        15 => 6.0,
        17 => 5.0,
        _ => return Flow::Continue,
    };
    ctx.set_xmm_f32(0, ctx.xmm_f32(0).clamp(0.0, maximum));
    Flow::Continue
}

/// The shared activation glows (Cascade's, every kind): one activation reaches at most the 20
/// places of the roster, the source among them, each with an effect of its own.
pub fn on_effect_capacity(ctx: &mut Context<'_>) -> Flow<NoExit> {
    for name in [c"artefact_spring", c"artefact_lifebone", c"artefact_onyx"] {
        effect::effect_capacity(ctx, name, 20);
    }
    Flow::Continue
}

/// Medic's shared actives end at their activation's length.
pub fn on_effect_clock(ctx: &mut Context<'_>) -> Flow<crate::vostok::MedicalSkillsOnEffectClockExit> {
    if effect::timed_clock(ctx) {
        Flow::Exit(crate::vostok::MedicalSkillsOnEffectClockExit::Returned)
    } else {
        Flow::Continue
    }
}

pub fn on_sprint(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::sprint(ctx);
    Flow::Continue
}
pub fn on_medicine_heal(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::medicine_heal(ctx);
    Flow::Continue
}
/// Patch 54's stagger calls this entry after Spring's factor: the one site.
pub fn on_stopping(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::stopping(ctx);
    Flow::Continue
}
/// Concentration at each reload state's clip speed, after its reload modifier.
pub fn on_reload(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::reload(ctx);
    Flow::Continue
}
pub fn on_reload_double(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::reload_double(ctx);
    Flow::Continue
}
pub fn on_reload_pistol(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::reload_pistol(ctx);
    Flow::Continue
}
pub fn on_reload_shotgun(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::reload_shotgun(ctx);
    Flow::Continue
}
/// Sharp Eye as the sight comes up and goes down, after the aim-time modifier.
pub fn on_aim_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::aim_start(ctx);
    Flow::Continue
}
pub fn on_aim_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::aim_end(ctx);
    Flow::Continue
}
/// Second Wind as a drug's active time begins (its affects just removed).
pub fn on_drug_begin(ctx: &mut Context<'_>) -> Flow<NoExit> {
    medical::drug_begin(ctx);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    fn medical(ranks: &[(u32, u32)]) -> f32 {
        ranks.iter().map(|&(rank, shift)| rank << shift).sum::<u32>() as f32
    }
    #[test]
    fn ranks_are_exact_and_invalid_profiles_are_refused() {
        // (shift, most) of modifier 43's ranked fields, then modifier 45's.
        for (shift, most) in [(0, 3), (3, 2), (6, 4), (9, 3), (12, 3), (17, 5), (21, 1)] {
            for rank in 0..=most {
                assert!(Skills::parse(medical(&[(rank, shift)]), 0.0).is_some());
            }
            for rank in most + 1..=7 {
                assert!(Skills::parse(medical(&[(rank, shift)]), 0.0).is_none(), "{shift} {rank}");
            }
        }
        // (shift, most, width) of modifier 45's fields; past the most is no
        // set, Unflinching's 5..7 and Concentration's 4..7 (its old fourth rank) too.
        for (shift, most, width) in [(0, 2, 2), (2, 2, 2), (4, 4, 3), (7, 3, 3), (10, 3, 2), (12, 3, 2)] {
            for rank in 0..=most {
                assert!(Skills::parse(0.0, (rank << shift) as f32).is_some());
            }
            for rank in most + 1..1 << width {
                assert!(Skills::parse(0.0, (rank << shift) as f32).is_none(), "{shift} {rank}");
            }
        }
        for invalid in [-1.0, 0.5, f32::NAN, f32::INFINITY, 16_777_216.0] {
            assert!(Skills::parse(invalid, 0.0).is_none());
        }
        for invalid in [-1.0, 0.5, f32::NAN, f32::INFINITY, 16384.0] {
            assert!(Skills::parse(0.0, invalid).is_none());
        }
        let ranks = medical(&[(3, 0), (2, 3), (4, 6), (3, 9), (3, 12), (1, 15), (1, 16), (5, 17), (1, 21)]);
        // The tree's full set: Numb Legs 2, Unflinching 4, Concentration 3,
        // Second Wind 3 and Sharp Eye 3, 2 + 4 x 16 + 3 x 128 + 3 x 1024 + 3 x 4096.
        let full = Skills::parse(ranks, 15810.0).unwrap();
        assert_eq!(
            (full.numb_legs, full.take_cover, full.unflinching, full.concentration, full.second_wind, full.sharp_eye),
            (2, 0, 4, 3, 3, 3)
        );
        assert!(!full.is_medic());
    }
    #[test]
    fn top_rank_effects_and_thresholds() {
        let s = Skills {
            painkiller: 3,
            bandaging: 2,
            metabolism: 4,
            adrenalin: 3,
            bones: 5,
            brothers: true,
            ..Skills::default()
        };
        assert!((s.pain_coefficient(0.9) - 0.87).abs() < 0.000001);
        for (rank, want) in [(0, 0.9), (1, 0.89), (2, 0.88), (3, 0.87)] {
            let s = Skills { painkiller: rank, ..Skills::default() };
            assert!((s.pain_coefficient(0.9) - want).abs() < 1e-6, "{rank}");
        }
        // Never below no pain at all.
        assert_eq!(s.pain_coefficient(0.02), 0.0);
        assert_eq!(Skills::default().pain_coefficient(0.9), 0.9);
        assert_eq!(s.pain_duration_ms(10_000.0), 14_500.0);
        assert!((s.use_time(1000.0) - 900.0).abs() < 0.001);
        assert_eq!(s.regeneration_delay_ms(8_000), 4_000);
        assert_eq!(s.regeneration_delay_ms(3_000), 0);
        assert_eq!(s.movement_speed(4.0, 0.3), 4.0);
        assert!((s.movement_speed(4.0, 0.299) - 4.6).abs() < 0.00001);
        assert!((s.movement_speed(4.0, 0.199) - 4.6).abs() < 0.00001);
        assert_eq!(s.movement_speed(4.0, 0.0), 4.0);
        assert_eq!(s.limb_health(0.5), 0.75);
        // Brothers in Arms' one rank: the half its two ranks of 25% gave.
        assert_eq!(s.allied_damage(0.6), 0.3);
        assert_eq!(Skills::default().allied_damage(0.6), 0.6);
    }
    #[test]
    fn regeneration_starts_sooner_and_goes_to_full_health() {
        // The booster: -2 s, +100 % of the limit; a Metabolism is
        // already in the pool's delay (8 s - 2.5 s).
        let booster = Regeneration::parse(-2.0, 1.0).unwrap();
        assert_eq!(booster.apply(0.03, 8_000, 0.5), (6_000, 1.0));
        assert_eq!(booster.apply(0.03, 5_500, 0.2), (3_500, 1.0));
        assert_eq!(booster.apply(0.1, 8_000, 1.0), (6_000, 1.0));
        assert_eq!(booster.apply(0.03, 1_000, 0.5), (0, 1.0));
        // A pool without regeneration keeps its own.
        assert_eq!(booster.apply(0.0, 0, 0.0), (0, 0.0));
        // No items: the native's.
        assert_eq!(Regeneration::parse(0.0, 0.0).unwrap().apply(0.03, 8_000, 0.2), (8_000, 0.2));
        assert_eq!(Regeneration::default().apply(0.03, 8_000, 0.5), (8_000, 0.5));
        // Two of them never pass full health; part of the way stays part.
        assert_eq!(Regeneration::parse(-4.0, 2.0).unwrap().apply(0.03, 8_000, 0.5), (4_000, 1.0));
        assert_eq!(Regeneration::parse(0.0, 0.25).unwrap().apply(0.03, 8_000, 0.5), (8_000, 0.75));
        for (delay, limit) in [(0.5, 0.0), (-61.0, 0.0), (f32::NAN, 0.0), (0.0, -0.1), (0.0, f32::INFINITY)] {
            assert!(Regeneration::parse(delay, limit).is_none(), "{delay} {limit}");
        }
    }
    #[test]
    fn combo_skills_need_their_condition() {
        for rank in 0..=2u8 {
            let s = Skills { numb_legs: rank, take_cover: rank, ..Skills::default() };
            let r = f32::from(rank);
            assert_eq!(s.sprint_cost(10.0, Painkiller::Inactive), 10.0);
            assert!((s.sprint_cost(10.0, Painkiller::Active) - 10.0 * (1.0 - 0.2 * r)).abs() < 1e-5);
            assert_eq!(s.medicine_heal(0.5, Stance::Standing), 0.5);
            assert!((s.medicine_heal(0.5, Stance::Crouched) - 0.5 * (1.0 + 0.1 * r)).abs() < 1e-6);
        }
        for rank in 0..=4u8 {
            let s = Skills { unflinching: rank, ..Skills::default() };
            let r = f32::from(rank);
            assert_eq!(s.stopping_power(0.4, Painkiller::Inactive), 0.4);
            assert!((s.stopping_power(0.4, Painkiller::Active) - 0.4 * (1.0 - 0.1 * r)).abs() < 1e-6);
        }
        // Four ranks of 10%: the same -40% the two ranks of 20% gave.
        let top = Skills { unflinching: 4, ..Skills::default() };
        assert!((top.stopping_power(1.0, Painkiller::Active) - 0.6).abs() < 1e-6);
    }
    #[test]
    fn concentration_adds_to_the_reload_bonuses_while_an_antitoxin_is_active() {
        // Clip speed B 0.8; S 0 (no gear) and S +0.12 (Quick Hands 3): the
        // game's B x (1 + S), then +0.10/+0.15/+0.20 added to S.
        for s in [0.0, 0.12] {
            let factor = 1.0 + s;
            for (rank, bonus) in [(0, 0.0), (1, 0.10), (2, 0.15), (3, 0.20)] {
                let skills = Skills { concentration: rank, ..Skills::default() };
                let want = 0.8 * (factor + bonus);
                assert!((skills.reload_speed(0.8 * factor, factor, Antitoxin::Active) - want).abs() < 1e-6, "{s} {rank}");
                assert_eq!(skills.reload_speed(0.8 * factor, factor, Antitoxin::Inactive), 0.8 * factor);
            }
        }
        let top = Skills { concentration: 3, ..Skills::default() };
        // A reload the kit stopped (factor 0) or a clip of no speed stays.
        assert_eq!(top.reload_speed(0.0, 0.0, Antitoxin::Active), 0.0);
        assert_eq!(top.reload_speed(0.0, 1.0, Antitoxin::Active), 0.0);
        assert!(top.reload_speed(f32::NAN, 1.0, Antitoxin::Active).is_nan());
        // Unflinching is no Concentration.
        let unflinching = Skills { unflinching: 4, ..Skills::default() };
        assert_eq!(unflinching.reload_speed(0.8, 1.0, Antitoxin::Active), 0.8);
    }
    #[test]
    fn sharp_eye_takes_off_the_aim_time_while_an_antitoxin_is_active() {
        // Aim time B 0.4 s; S 0 and S -0.12 (Accuracy 3): the game's
        // B x (1 + S), then -0.05/-0.10/-0.15 added to S.
        for s in [0.0, -0.12] {
            let factor = 1.0 + s;
            for (rank, bonus) in [(0, 0.0), (1, 0.05), (2, 0.10), (3, 0.15)] {
                let skills = Skills { sharp_eye: rank, ..Skills::default() };
                let want = 0.4 * (factor - bonus);
                assert!((skills.aim_time(0.4 * factor, factor, Antitoxin::Active) - want).abs() < 1e-6, "{s} {rank}");
                assert_eq!(skills.aim_time(0.4 * factor, factor, Antitoxin::Inactive), 0.4 * factor);
            }
        }
        let top = Skills { sharp_eye: 3, ..Skills::default() };
        // Never below an instant aim; none or a stopped one stays.
        assert_eq!(top.aim_time(0.04, 0.1, Antitoxin::Active), 0.0);
        assert_eq!(top.aim_time(0.0, 1.0, Antitoxin::Active), 0.0);
        assert_eq!(top.aim_time(0.0, 0.0, Antitoxin::Active), 0.0);
        // Concentration is no Sharp Eye.
        let concentration = Skills { concentration: 3, ..Skills::default() };
        assert_eq!(concentration.aim_time(0.4, 1.0, Antitoxin::Active), 0.4);
    }
    #[test]
    fn second_wind_gives_its_energy_up_to_the_maximum() {
        for (rank, energy) in [(0, 0.0), (1, 20.0), (2, 30.0), (3, 40.0)] {
            let s = Skills { second_wind: rank, ..Skills::default() };
            assert_eq!(s.second_wind(10.0, 100.0), 10.0 + energy, "{rank}");
        }
        let top = Skills { second_wind: 3, ..Skills::default() };
        assert_eq!(top.second_wind(80.0, 100.0), 100.0);
        assert_eq!(top.second_wind(100.0, 100.0), 100.0);
        // Above a lowered maximum it is not taken away.
        assert_eq!(top.second_wind(90.0, 70.0), 90.0);
    }
}
