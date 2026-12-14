use super::{BTreeMap, Check, Consideration, Deserialize, PlayKind, Rank, Serialize, check, plays};

/// One play's tuning: its rank band, its considerations, and its numbers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlayTuning {
    pub(crate) rank: Rank,
    pub(crate) considerations: Vec<Consideration>,
    /// The play's own numbers by name ([`plays::Num::name`]; `plays::<play>::NUMBERS`
    /// lists them with their defaults, another name is refused).
    #[serde(default)]
    pub(crate) numbers: BTreeMap<String, f32>,
}

/// By play; a play missing here runs on its defaults (`plays::default_tuning`). In a file, an object of plays.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct PlaysTuning(pub(super) BTreeMap<PlayKind, PlayTuning>);

impl Default for PlaysTuning {
    fn default() -> Self {
        Self(PlayKind::ALL.iter().map(|&kind| (kind, plays::default_tuning(kind))).collect())
    }
}

impl PlaysTuning {
    /// A play's number: the one given here, else the play's default.
    pub(super) fn number(&self, number: plays::Num) -> f32 {
        self.0
            .get(&number.kind())
            .and_then(|play| play.numbers.get(number.name()).copied())
            .unwrap_or(number.default_value())
    }
}

impl std::ops::Deref for PlaysTuning {
    type Target = BTreeMap<PlayKind, PlayTuning>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for PlaysTuning {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl Check for PlaysTuning {
    /// Each play's numbers known to it; Retreat's `safe_at` over its `below`.
    fn check(&self) -> Result<(), String> {
        for (kind, play) in &self.0 {
            for name in play.numbers.keys() {
                check(
                    plays::num::named(*kind, name).is_some(),
                    &format!("plays.{kind:?}.numbers.{name}: unknown"),
                )?;
            }
        }
        // [Safe again] A Retreat ended at `safe_at` must be no new entry (under `below`; the urgent entry is lower still),
        // or a bot would end it and take it again every think.
        let (safe_at, below) = (self.number(plays::retreat::n::SAFE_AT), self.number(plays::retreat::n::BELOW));
        check(safe_at > below, &format!("plays.Retreat.numbers.safe_at: {safe_at} not over below {below}"))
    }
}
