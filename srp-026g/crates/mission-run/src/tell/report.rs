//! What a player's results screen is told of his mission ([`MissionFacts`]).

use mission::Language;
use survarium::v026g::lobby::{Level, MissionFacts, Reason};

use super::super::run::{End, Loss};
use super::Moment;
use super::tasks::Listed;
use super::words::filled_in;

/// The results screen's facts, as the mission stands now.
pub(super) fn facts(language: Option<Language>, moment: Moment, tasks: &[Listed]) -> MissionFacts {
    let (mission, state) = (moment.run.mission(), moment.run.state());
    MissionFacts {
        title: filled_in(&mission.head.title, language, moment),
        map: mission.head.map.clone(),
        level: match mission.level().as_str() {
            "easy" => Level::Easy,
            "hard" => Level::Hard,
            _ => Level::Normal,
        },
        lost: match &state.end {
            Some(End::Lost(Loss::TimeLimit)) => Reason::TimeOut,
            Some(End::Lost(Loss::SquadDown)) => Reason::NobodyStanding,
            Some(End::Lost(Loss::Told(why))) => Reason::Told(filled_in(why, language, moment)),
            Some(End::Won) | None => Reason::Nothing,
        },
        seconds: u32::try_from(state.mission_time().as_secs()).unwrap_or(u32::MAX),
        tasks: tasks.iter().map(|task| task.facts.clone()).collect(),
        stashes: u8::try_from(mission.finds.values().filter(|find| find.is_stash()).count()).unwrap_or(u8::MAX),
    }
}
