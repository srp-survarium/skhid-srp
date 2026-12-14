use serde::{Deserialize, Serialize};

use super::{check, Check};

/// The consumable habit (`plays/heal.rs`, play 22): one rule for the medkit,
/// the bandages and the antitoxin, from the best players' numbers
/// (`fighting-record.md` §8.8): they press 2-3 s after the first loss, at
/// any depth, 79 % of their hurt presses with the body under 0.8, moving and
/// firing, with an enemy within 30 m in 57 % of them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct HealTuning {
    /// The pain pool's weight in a need, in place of `weights.pain`: 0.4 makes a pain
    /// pool under about 0.62 a need of `start_need` (0.15). The owner's "pain under 0.6" is the line; the
    /// weight is a GUESS that reaches it.
    bandage_pain_weight: f32,
    /// A need under this scores nothing: a body at 0.85 is not hurt enough
    /// for a unit of the kit (the humans' 79 % under 0.8 is need 0.2).
    pub(crate) start_need: f32,
    /// A need from this takes the alarm band.
    pub(crate) urgent_need: f32,
    /// How much of a pool's missing share counts in a need: what kills
    /// counts fully, what slows less (a broken leg 0.38; an infection at 0.8
    /// reaches `start_need`).
    pub(crate) weights: NeedWeights,
    /// The cover walk during the item's delay goes this far a second, m
    /// (the walk pace, 3.5 m/s in `kin.rs`, PROVEN from the client's speeds):
    /// a medkit's 2 s delay (PROVEN, `fact-health-recovery.md`) is a 7 m
    /// walk, a bandage's 1 s 3.5 m. The reflex's own cover search
    /// (`break_sight`, 48 samples, from 2 m) finds the spot within it.
    pub(crate) walk_mps: f32,
    /// No cover walk with an enemy it knows of within this, m: GUESS (the humans press within 10 m
    /// in 10 % of their presses; whether they walk off is not in the data).
    pub(crate) enemy_m: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct NeedWeights {
    pub(crate) body: f32,
    pub(crate) head: f32,
    pub(crate) legs: f32,
    pub(crate) hands: f32,
    pub(crate) pain: f32,
    pub(crate) infection: f32,
}

impl Default for NeedWeights {
    fn default() -> Self {
        Self {
            body: 1.0,
            head: 1.0,
            legs: 0.38,
            hands: 0.3,
            pain: 0.1,
            infection: 0.75,
        }
    }
}

impl HealTuning {
    /// The weights a need is reckoned with: the tuning's, with `bandage_pain_weight` for the pain pool.
    pub(crate) fn weights_in_use(&self) -> NeedWeights {
        NeedWeights {
            pain: self.bandage_pain_weight,
            ..self.weights
        }
    }
}

impl Default for HealTuning {
    fn default() -> Self {
        Self {
            bandage_pain_weight: 0.4,
            start_need: 0.15,
            urgent_need: 0.2,
            weights: NeedWeights::default(),
            walk_mps: 3.5,
            enemy_m: 10.0,
        }
    }
}

impl Check for HealTuning {
    fn check(&self) -> Result<(), String> {
        let w = &self.weights;
        check(
            (0.0..1.0).contains(&self.start_need) && self.start_need <= self.urgent_need,
            "heal.start_need",
        )?;
        check(self.urgent_need <= 1.0, "heal.urgent_need")?;
        check(
            [w.body, w.head, w.legs, w.hands, w.pain, w.infection]
                .iter()
                .all(|w| (0.0..=1.0).contains(w)),
            "heal.weights",
        )?;
        check(self.enemy_m >= 0.0, "heal.enemy_m")?;
        check((0.0..=1.0).contains(&self.bandage_pain_weight), "heal.bandage_pain_weight")?;
        check((0.0..=10.0).contains(&self.walk_mps), "heal.walk_mps")
    }
}

#[cfg(test)]
mod tests {
    use super::super::Tuning;

    #[test]
    fn a_heal_file_changes_only_what_it_names() {
        let defaults = Tuning::default();
        let dir = std::env::temp_dir().join(format!("srp-heal-tuning-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bots.json");
        std::fs::write(&path, r#"{"heal":{"weights":{"legs":0.2}}}"#).unwrap();
        let tuning = Tuning::load(&path).unwrap();
        assert_eq!(tuning.heal.weights.legs, 0.2);
        assert_eq!(tuning.heal.weights.body, defaults.heal.weights.body);
        assert_eq!(tuning.heal.start_need, defaults.heal.start_need);
        std::fs::write(&path, r#"{"heal":{"start_need":0.5,"urgent_need":0.3}}"#).unwrap();
        assert!(Tuning::load(&path).is_err());
        std::fs::write(&path, r#"{"heal":{"medkits":3}}"#).unwrap();
        assert!(Tuning::load(&path).is_err(), "unknown fields are refused");
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }
}
