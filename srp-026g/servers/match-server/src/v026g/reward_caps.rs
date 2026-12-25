//! Own the payment-only copy and the order of the anti-farming rules.

use session::v026g::match_kind::MatchKind;
use survarium::v026g::{maps::MapMode, maps::RuleMode, maps::Sides, match_msgs::snapshot::Statistics};

use super::{artefact_hunt_cap, catch_battery_cap, kill_cap, registry, research_cap};

/// The objective rule a match's pay is held to, by its mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Objectives {
    /// No objective allowance: the batteries have their own cap
    /// (`battery_cap`), Team Deathmatch and a free-for-all none.
    None,
    /// Captures and neutralisations (`research_cap`).
    Research,
    /// Puts and brings, within `goal` deliveries a team (`artefact_hunt_cap`).
    ArtefactHunt { goal: u8 },
    /// Catch the Battery's held-time marks, within a whole win's `marks` a place
    /// (`catch_battery_cap`).
    CatchBattery { marks: u32 },
}

impl Objectives {
    pub fn of(map: &MapMode) -> Self {
        match (map.mode.rules(), map.artefact_hunt, map.catch_battery) {
            (RuleMode::Research, _, _) => Self::Research,
            (RuleMode::ArtefactHunt, Some(params), _) => Self::ArtefactHunt { goal: params.goal() },
            (RuleMode::CatchTheBattery, _, Some(params)) => Self::CatchBattery { marks: survarium::v026g::catch_battery::marks(params.limits()) },
            _ => Self::None,
        }
    }
}

/// Whether a match's pay is held to the farm caps (repeated kills, objectives).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Farming {
    Capped,
    /// A match against the server's bots, or a mission, with one human in it:
    /// nobody to feed.
    Alone,
}

impl Farming {
    /// By the match's kind and the humans who were in it, for however long
    /// (neither the server's bots nor test bots).
    pub fn of(kind: MatchKind, humans: usize) -> Self {
        match kind {
            MatchKind::WithBots(_) | MatchKind::Mission { .. } if humans <= 1 => Self::Alone,
            // The shooting range's results are never settled (`MatchKind::paid_as`): capped like any other.
            MatchKind::Normal
            | MatchKind::PrivateRoom
            | MatchKind::WithBots(_)
            | MatchKind::ShootingRange
            | MatchKind::Mission { .. } => Self::Capped,
        }
    }
}

pub(super) struct Payment {
    pub statistics: Statistics,
    pub kills: Vec<kill_cap::Cut>,
    pub objectives: Vec<research_cap::Cut>,
}

impl Payment {
    /// The original statistics remain available for score and quests. Unpaid
    /// feeding kills cannot buy extra objective allowance: both steps live
    /// here, in a fixed order. The match is of `sides`, its roster `places`.
    pub fn of(
        played: &Statistics,
        sides: Sides,
        places: &[registry::Place],
        objectives: Objectives,
        farming: Farming,
    ) -> Self {
        let mut payment = Self {
            statistics: played.clone(),
            kills: Vec::new(),
            objectives: Vec::new(),
        };
        if farming == Farming::Capped {
            payment.kills = kill_cap::cap(&mut payment.statistics, sides, places);
            payment.objectives = match objectives {
                Objectives::None => Vec::new(),
                Objectives::Research => research_cap::cap(&mut payment.statistics),
                Objectives::ArtefactHunt { goal } => {
                    artefact_hunt_cap::cap(&mut payment.statistics, goal)
                }
                Objectives::CatchBattery { marks } => catch_battery_cap::cap(&mut payment.statistics, marks),
            };
        }
        payment
    }
}

#[cfg(test)]
mod tests;
