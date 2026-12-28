//! What skills, worn items, artefacts and drugs change of a player: a kit's modifiers. Each source adds its own number of a
//! kind; what it comes to is a share of a base value, or, for the kinds that count things or are times, is added to it.

macro_rules! modifiers {
    ($($(#[$doc:meta])* $kind:ident $name:literal $(+$adds:tt)?,)*) => {
        /// A kind of modifier, in the game's order: its place among a kit's 68 numbers, which the wire has too.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u8)]
        pub enum Modifier { $($(#[$doc])* $kind,)* }

        impl Modifier {
            pub const ALL: [Modifier; [$($name),*].len()] = [$(Modifier::$kind),*];

            /// What a config calls each, less the `_modifier` at its end (the exe's table at 0x928448).
            pub const NAMES: [&str; Self::ALL.len()] = [$($name),*];

            /// The one of a place among the 68.
            pub fn at(place: u32) -> Option<Modifier> {
                Self::ALL.get(place as usize).copied()
            }

            /// Whether it is added to a base value, not a share of it (the table at 0x927E08).
            pub const fn adds(self) -> bool {
                match self { $(Modifier::$kind => modifiers!(@ $($adds)?),)* }
            }
        }
    };
    (@ added) => { true };
    (@) => { false };
}

modifiers! {
    Dispersion "dispersion",
    AimingSpeed "aiming_speed",
    HealthRegenerationSpeed "health_regeneration_speed",
    StaminaRegenerationSpeed "stamina_regeneration_speed",
    MovementSpeed "movement_speed",
    MaxCarriedWeight "max_carried_weight" +added,
    PainHealth "pain_health",
    ArtefactSearchTime "artefact_search_time",
    AnomalyDamage "anomaly_damage",
    EngineerUseTime "engineer_use_time",
    EngineerSuccessChance "engineer_success_chance" +added,
    DeviceDamage "device_damage",
    SplashRadius "splash_radius",
    ReloadSpeed "reload_speed",
    ArtefactSlots "artefact_slots" +added,
    PocketSlots "pocket_slots" +added,
    AmmoBags "ammo_bags" +added,
    PocketSlotSize "pocket_slot_size" +added,
    Recoil "recoil",
    StaminaSpendingSpeed "stamina_spending_speed",
    MovementSpeedWhenAiming "movement_speed_when_aiming",
    ChamberARound "chamber_a_round",
    ChangeWeaponSpeed "change_weapon_speed",
    BreathHoldingTime "breath_holding_time",
    DispersionMovementInfluence "dispersion_movement_influence",
    UseTwoDoubleHandedWeapons "use_two_double_handed_weapons" +added,
    OverweightPenalty "overweight_penalty",
    GrenadeThrowPower "grenade_throw_power",
    StaminaBoostTime "stamina_boost_time" +added,
    StaminaBoostInterval "stamina_boost_interval" +added,
    FallDamage "fall_damage",
    CanSprint "can_sprint" +added,
    MaxCarriedWeightUltimate "max_carried_weight_ultimate" +added,
    DrugUsingTime "drug_using_time",
    DrugActivityTime "drug_activity_time",
    CriticalRegenDuration "critical_regen_duration",
    PainRegenerationSpeed "pain_regeneration_speed",
    UseArtefact "use_artefact" +added,
    ArtefactCooldown "artefact_cooldown",
    ArtefactDuration "artefact_duration",
    ArtefactPower "artefact_power",
    IncomingWeaponDamageInAnomaly "incoming_weapon_damage_in_anomaly",
    ArtefactSynergy "artefact_synergy",
    ArmoredTrap "armored_trap" +added,
    FriendlyTrap "friendly_trap" +added,
    CanDefuseTraps "can_defuse_traps" +added,
    TrapsExplodeAfterDefuse "traps_explode_after_defuse" +added,
    SpotEnemyTraps "spot_enemy_traps" +added,
    SpotArtefacts "spot_artefacts" +added,
    AimTime "aim_time",
    FriendlyAnomaly "friendly_anomaly" +added,
    ToxicDamage "toxic_damage",
    PainDamageAfterHitValue "pain_damage_after_hit_value",
    PainDamageAfterHitTime "pain_damage_after_hit_time" +added,
    SecondChanceDamage "second_chance_damage",
    /// The game's own spelling.
    SecondChanceRemainingHealth "second_chance_ramaining_health",
    DispersionFromHip "dispersion_from_hip",
    DrugAmount "drug_amount",
    DrugHitCoeff "drug_hit_coeff",
    MeleeDamage "melee_damage",
    RespawnTime "respawn_time",
    BreathVibration "breath_vibration",
    MoveSpeedWeaponPenalty "move_speed_weapon_penalty" +added,
    StaminaBoostAmount "stamina_boost_amount",
    DisableSecondWeapon "disable_second_weapon" +added,
    InjuryPenalty "injury_penalty",
    StaminaLossOnHit "stamina_loss_on_hit",
    StaminaSpendingSpeedSkill "stamina_spending_speed_skill",
}

/// A player's modifiers, from wherever they are kept.
pub trait Modifiers {
    /// All there is of a kind: what the skills give and then the others' numbers, the least first ([`total`]).
    fn sum(&self, kind: Modifier) -> f32;

    /// A base value as its modifier changes it.
    fn applied(&self, kind: Modifier, base: f32) -> f32 {
        self.weighed(kind, base, 1.0)
    }

    /// The same with only a part of the change.
    fn weighed(&self, kind: Modifier, base: f32, weight: f32) -> f32 {
        changed(kind, base, self.sum(kind) * weight)
    }

    /// The same with several kinds at once, each with its part. The first says whether they are added.
    fn applied_together(&self, kinds: &[(Modifier, f32)], base: f32) -> f32 {
        let change = kinds.iter().fold(0.0, |change, &(kind, weight)| self.sum(kind) * weight + change);
        changed(kinds[0].0, base, change)
    }

    /// Whether a kind that only says yes or no says yes.
    fn has(&self, kind: Modifier) -> bool {
        self.applied(kind, 0.0) > 0.0
    }
}

fn changed(kind: Modifier, base: f32, change: f32) -> f32 {
    if kind.adds() {
        return change + base;
    }
    let share = change + 1.0;
    // a share is never below 0; the game compares this way round, so what is no number stays one
    (if 0.0 > share { 0.0 } else { share }) * base
}

/// What a kind comes to: `own`, and the sum of the others' numbers, which come in ascending order. The order is part of the
/// rule: the last bit of a sum of floats hangs on it, and two games may have linked the same items in another order.
pub fn total(own: f32, others: impl Iterator<Item = f32>) -> f32 {
    own + others.fold(0.0, |sum, value| value + sum)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_adds_what_counts_things() {
        let adding: Vec<usize> = Modifier::ALL.iter().filter(|kind| kind.adds()).map(|&kind| kind as usize).collect();
        assert_eq!(adding, [5, 10, 14, 15, 16, 17, 25, 28, 29, 31, 32, 37, 43, 44, 45, 46, 47, 48, 50, 53, 62, 64]);
        assert_eq!(Modifier::ALL.len(), 68);
    }

    /// One number of every kind.
    struct Same(f32);

    impl Modifiers for Same {
        fn sum(&self, _: Modifier) -> f32 {
            self.0
        }
    }

    #[test]
    fn a_share_is_never_below_nothing() {
        assert_eq!(Same(-1.5).applied(Modifier::Recoil, 8.0), 0.0);
        assert_eq!(Same(0.25).applied(Modifier::Recoil, 8.0), 10.0);
        assert_eq!(Same(-1.5).applied(Modifier::MaxCarriedWeight, 8.0), 6.5);
        assert_eq!(Same(0.25).applied_together(&[(Modifier::Recoil, 1.0), (Modifier::AimTime, 2.0)], 8.0), 14.0);
        assert!(!Same(0.0).has(Modifier::CanSprint));
    }
}
