//! Whether a mission can begin.

use std::fmt;

use mission::{Mission, Name};

/// Why a mission does not begin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unplayable {
    /// The mission is not offered at this difficulty.
    NotOffered(Name),
    NoStage,
}

/// The stage that the mission begins in at this difficulty.
pub(super) fn first_stage(mission: &Mission, difficulty: &Name) -> Result<Name, Unplayable> {
    if !mission.head.difficulties.contains(difficulty) {
        return Err(Unplayable::NotOffered(difficulty.clone()));
    }
    let first = mission.head.stages.first();
    first.cloned().ok_or(Unplayable::NoStage)
}

impl fmt::Display for Unplayable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unplayable::NotOffered(level) => write!(f, "the mission is not offered at '{level}'"),
            Unplayable::NoStage => f.write_str("the mission has no stage"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::meadow::{Bell, name};
    use super::*;

    fn mission() -> Mission {
        let ring = "
    on enter=bank {
        goto rest
    }";
        let rest = "
    on enter=orchard {
        win
    }";
        let bell = Bell {
            stages: &[("ring", ring), ("rest", rest)],
            ..Bell::default()
        };
        bell.compiled()
    }

    #[test]
    fn a_mission_begins_in_its_first_stage() {
        assert_eq!(first_stage(&mission(), &name("normal")), Ok(name("ring")));
    }

    #[test]
    fn a_mission_that_cannot_begin_so_is_refused() {
        let why = first_stage(&mission(), &name("hard")).unwrap_err();
        assert_eq!(why.to_string(), "the mission is not offered at 'hard'");
        let mut nowhere = mission();
        nowhere.head.stages.clear();
        let why = first_stage(&nowhere, &name("normal")).unwrap_err();
        assert_eq!(why, Unplayable::NoStage);
    }
}
