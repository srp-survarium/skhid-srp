//! A mission's report to one player, lobby message `0xA8` (`MissionPage`,
//! `docs/notes/mission_report.md`). A game without patch 615 takes it for a premium offer, so it is
//! made only for a session whose game said that its mission panel is there.

use std::num::NonZeroU8;

use serde::{Deserialize, Serialize};
use srp_validate::panel::Said;

use super::{ServerId, ServerMessage};

/// The two letters of the language a mission panel reads, from its first word, `L uk`.
pub fn panel_language(line: &str) -> Option<&str> {
    let code = line.strip_prefix("L ")?;
    (code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_lowercase())).then_some(code)
}

// the patch takes the id the server sends
const _: () = assert!(mission_report::MESSAGE == ServerId::MissionReport as u8);

/// Proof that the mission panel of a session's game spoke.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanelSpoke {
    session_id: u32,
}

impl PanelSpoke {
    /// From the panel's first word, what it said as the match server read it; None for any other line.
    pub fn by(session_id: u32, said: &Said) -> Option<Self> {
        panel_language(said.line()).map(|_| Self { session_id })
    }
}

/// The level a mission is played at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Level {
    Easy,
    Normal,
    Hard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskState {
    Open,
    Done,
    Failed,
}

/// Why a mission was lost or a task failed. The reader words all but `Died`'s name and `Told`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reason {
    Nothing,
    TimeOut,
    NobodyStanding,
    /// The mission's own words.
    Told(String),
}

/// One task as its player knows it; its texts are in his language.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskFacts {
    pub state: TaskState,
    pub optional: bool,
    /// The task of the goal that stood when the mission was lost: the reason stands under it.
    pub lost_the_mission: bool,
    /// So many of so many; none for a task that counts nothing.
    pub counted: Option<(u8, NonZeroU8)>,
    pub title: String,
    pub why: Reason,
}

/// What a player is told of his mission on the results screen, as it stood when his part in it ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionFacts {
    pub title: String,
    /// The map, by its folder's name (`level_01`).
    pub map: String,
    pub level: Level,
    /// Why the mission was lost; `Nothing` while it was not.
    pub lost: Reason,
    /// Seconds played.
    pub seconds: u32,
    /// The tasks that the players know of, in the mission's order.
    pub tasks: Vec<TaskFacts>,
}

impl MissionFacts {
    /// The body of `0xA8` for match `match_id`.
    fn body(&self, match_id: u32) -> Vec<u8> {
        let head = mission_report::Head {
            title: &self.title,
            map: &self.map,
            difficulty: match self.level {
                Level::Easy => mission_report::Difficulty::Easy,
                Level::Normal => mission_report::Difficulty::Normal,
                Level::Hard => mission_report::Difficulty::Hard,
            },
            lost: why(&self.lost),
        };
        // No mission keeps a checkpoint yet, so none is restarted.
        let time = mission_report::Time { seconds: self.seconds, restarts_used: 0, restarts_allowed: 0 };
        let tasks = self.tasks.iter().map(|task| mission_report::Task {
            state: match task.state {
                TaskState::Open => mission_report::State::Open,
                TaskState::Done => mission_report::State::Done,
                TaskState::Failed => mission_report::State::Failed,
            },
            optional: task.optional,
            lost_the_mission: task.lost_the_mission,
            counted: task.counted.map(|(done, of)| mission_report::Counted { done, of }),
            title: &task.title,
            why: why(&task.why),
        });
        let mut body = Vec::new();
        let tasks: Vec<_> = tasks.collect();
        mission_report::write(match_id, &head, &time, &tasks, None, &[], &mut |bytes| body.extend_from_slice(bytes));
        body
    }
}

fn why(reason: &Reason) -> mission_report::Why<'_> {
    match reason {
        Reason::Nothing => mission_report::Why::Nothing,
        Reason::TimeOut => mission_report::Why::TimeOut,
        Reason::NobodyStanding => mission_report::Why::NobodyStanding,
        Reason::Told(words) => mission_report::Why::Told(words),
    }
}

/// A player's mission report, for the session whose mission panel spoke.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionPage {
    spoke: PanelSpoke,
    facts: MissionFacts,
}

impl MissionPage {
    pub fn new(spoke: PanelSpoke, facts: MissionFacts) -> Self {
        Self { spoke, facts }
    }

    pub fn facts(&self) -> &MissionFacts {
        &self.facts
    }

    /// `0xA8` of match `match_id` for the session `asking`: none unless that is the session whose panel spoke.
    pub fn message(&self, match_id: u32, asking: u32) -> Option<ServerMessage> {
        ServerMessage::mission_report(self.spoke, asking, self.facts.body(match_id))
    }
}

impl ServerMessage {
    /// A mission's report, `body` as `mission_report::write` makes it, for the session `asking`:
    /// none unless that is the session whose panel spoke. The one maker of the message.
    fn mission_report(spoke: PanelSpoke, asking: u32, body: Vec<u8>) -> Option<Self> {
        (spoke.session_id == asking).then_some(Self { id: ServerId::MissionReport, body })
    }
}

#[cfg(test)]
mod tests {
    use srp_validate::panel::Line;

    use super::*;

    fn said(line: &str) -> Said {
        Said::new(1, Line::new(line).unwrap()).unwrap()
    }

    fn facts() -> MissionFacts {
        MissionFacts {
            title: "The Courier".into(),
            map: "level_01".into(),
            level: Level::Hard,
            lost: Reason::TimeOut,
            seconds: 90,
            tasks: vec![TaskFacts {
                state: TaskState::Failed,
                optional: false,
                lost_the_mission: true,
                counted: None,
                title: "Find the courier".into(),
                why: Reason::Nothing,
            }],
        }
    }

    #[test]
    fn a_report_is_made_for_the_session_whose_panel_spoke_alone() {
        let spoke = PanelSpoke::by(7, &said("L uk")).unwrap();
        let page = MissionPage::new(spoke, facts());
        let message = page.message(5, 7).unwrap();
        assert_eq!(message.id(), ServerId::MissionReport);
        let report = mission_report::Report::read(message.body()).unwrap();
        assert_eq!(report.match_id, 5);
        assert_eq!(page.message(5, 8), None);
    }

    #[test]
    fn only_the_panels_first_word_is_proof() {
        for line in ["hello", "L", "L ", "L english", "L EN", "L u1", " L uk", "P 1 2"] {
            assert_eq!(PanelSpoke::by(7, &said(line)), None, "{line:?}");
        }
    }
}
