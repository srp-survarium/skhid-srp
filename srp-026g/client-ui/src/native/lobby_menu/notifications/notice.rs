//! What a line says, by its kind: what its row shows, and what a press on
//! it opens.
use super::super::ids::{Faction, Level, MatchId, Silver};
use super::super::missions::message::Reward;
use super::super::results::message::Report;
use super::super::results::totals::Totals;
use chrono::NaiveTime;
use std::time::Duration;

/// How long a popup stays.
const SHORT: Duration = Duration::from_secs(5);
const LONG: Duration = Duration::from_secs(15);

/// A line's place among all there were. None is ever taken away.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct LineId(pub(super) usize);

/// How a mission ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Ended {
    Completed,
    Failed,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct PastMission {
    pub title: String,
    pub ended: Ended,
    pub icon: u32,
    /// Whose the reputation among the rewards is.
    pub faction: Faction,
    /// Shown of a failed one too, times the missions' multipliers.
    pub rewards: Vec<Reward>,
}

/// A player the account invited reached a level.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Referral {
    pub nickname: String,
    pub level: Level,
    pub reward: Silver,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct PastMatch {
    pub id: MatchId,
    pub map: String,
    pub won: bool,
    /// The player's own side first.
    pub score: [u32; 2],
    /// The time of day its report came.
    pub at: NaiveTime,
    pub gave: Totals,
    /// Whose the reputation is.
    pub faction: Option<Faction>,
}

impl PastMatch {
    pub fn new(report: &Report, gave: Totals, at: NaiveTime) -> Self {
        Self {
            id: report.id,
            map: report.map.clone(),
            won: report.won,
            score: report.sides.map(|side| side.score),
            at,
            gave,
            faction: report.faction,
        }
    }
}

/// A rank with a faction was reached.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct NewRank {
    pub faction: Faction,
    pub rank: u32,
    pub text: String,
}

/// The account reached a level. A skill point always comes with it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct NewLevel {
    pub level: Level,
    pub silver: Option<Silver>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Notice {
    /// A text styled by the game, `<white>...</white>`.
    Plain(String),
    /// The lobby's own: this item was bought.
    Bought(String),
    Mission(PastMission),
    Referral(Referral),
    Match(PastMatch),
    Rank(NewRank),
    Level(NewLevel),
}

impl Notice {
    pub(super) fn stays(&self) -> Duration {
        match self {
            Self::Plain(_) | Self::Bought(_) | Self::Match(_) => SHORT,
            Self::Mission(_) | Self::Referral(_) | Self::Rank(_) | Self::Level(_) => LONG,
        }
    }
}
