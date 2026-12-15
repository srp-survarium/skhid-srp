use super::{Deserialize, Serialize};

/// The numbers of the target's worth and of the finishing push (`CombatTuning::worth`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct WorthTuning {
    /// A bullet hit counts as the team's when one of its bots fired at the enemy this long before it, ms (the world
    /// that shows the hit reaches the bots up to 1.5 s late).
    pub(crate) credit_ms: u32,
    /// A teammate bot's hit is known to the others this long after it, ms (a callout; `avoid.told_ms` is 200-400).
    pub(crate) told_ms: u32,
    /// At most this many bots of a team push on one hurt enemy.
    pub(crate) push_bots: u8,
}

impl Default for WorthTuning {
    fn default() -> Self {
        Self {
            credit_ms: 2_000,
            told_ms: 400,
            push_bots: 2,
        }
    }
}

impl WorthTuning {
    /// Whether the numbers make sense: a positive credit window.
    pub(crate) fn valid(&self) -> bool {
        self.credit_ms > 0
    }
}
