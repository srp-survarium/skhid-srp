//! A mission's report to one player, lobby message `0xA8` (`MissionPage`,
//! `docs/notes/mission_report.md`). A game without patch 615 takes it for a premium offer, so it is
//! made only for a session whose game said that its mission panel is there.

use std::num::NonZeroU8;

use serde::{Deserialize, Serialize};
use srp_validate::panel::Said;

use super::{ItemDescr, ServerId, ServerMessage, item_bytes};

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

/// One story outcome as its player is shown it on the results screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutcomeFacts {
    pub good: bool,
    pub label: String,
    pub value: String,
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
    /// Checkpoints restarted and total allowed.
    #[serde(default)]
    pub restarts_used: u8,
    #[serde(default)]
    pub restarts_allowed: u8,
    /// The tasks that the players know of, in the mission's order.
    pub tasks: Vec<TaskFacts>,
    /// How many stashes the mission has; the results screen has a slot for each.
    #[serde(default)]
    pub stashes: u8,
    /// Replay-relevant story outcomes shown on the results screen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outcomes: Vec<OutcomeFacts>,
}

/// What one found stash gave a player.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StashItem {
    pub item: ItemDescr,
    /// The rarity it is shown with.
    pub rarity: u8,
}

impl MissionFacts {
    /// The body of `0xA8` for match `match_id`, with what the stashes gave its player. The screen counts as found the
    /// stashes that gave him an item: whoever got none, having left or lost, is told of none.
    fn body(&self, match_id: u32, items: &[StashItem]) -> Vec<u8> {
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
        let time = mission_report::Time {
            seconds: self.seconds,
            restarts_used: self.restarts_used,
            restarts_allowed: self.restarts_allowed,
        };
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
        let written: Vec<(u8, Vec<u8>)> = items
            .iter()
            .filter_map(|stash| match item_bytes(&stash.item) {
                Ok(bytes) => Some((stash.rarity, bytes)),
                Err(error) => {
                    log::error!("Match {match_id:#x}: a stash's item {} is not shown: {error}", stash.item.dict_id);
                    None
                }
            })
            .collect();
        let shown: Vec<_> = written.iter().map(|(rarity, item)| mission_report::StashItem { rarity: *rarity, item }).collect();
        let stashes = (self.stashes > 0).then(|| mission_report::Stashes {
            found: u8::try_from(shown.len()).unwrap_or(u8::MAX),
            total: self.stashes,
        });
        let mut body = Vec::new();
        let tasks: Vec<_> = tasks.collect();
        let outcomes: Vec<_> = self
            .outcomes
            .iter()
            .map(|outcome| mission_report::Outcome { good: outcome.good, label: &outcome.label, value: &outcome.value })
            .collect();
        mission_report::write(match_id, &head, &time, &tasks, stashes, &shown, &outcomes, &mut |bytes| {
            body.extend_from_slice(bytes);
        });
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
    /// What its player got from the stashes, set as the match is settled.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    stash_items: Vec<StashItem>,
}

impl MissionPage {
    pub fn new(spoke: PanelSpoke, facts: MissionFacts) -> Self {
        Self { spoke, facts, stash_items: Vec::new() }
    }

    /// The same page with what the stashes gave its player.
    pub fn with_stash_items(self, stash_items: Vec<StashItem>) -> Self {
        Self { stash_items, ..self }
    }

    pub fn stash_items(&self) -> &[StashItem] {
        &self.stash_items
    }

    /// The stashes' items as a kept report's, for what mends the items of one.
    pub fn stash_descriptions_mut(&mut self) -> impl Iterator<Item = &mut ItemDescr> {
        self.stash_items.iter_mut().map(|stash| &mut stash.item)
    }

    pub fn facts(&self) -> &MissionFacts {
        &self.facts
    }

    /// `0xA8` of match `match_id` for the session `asking`: none unless that is the session whose panel spoke.
    pub fn message(&self, match_id: u32, asking: u32) -> Option<ServerMessage> {
        ServerMessage::mission_report(self.spoke, asking, self.facts.body(match_id, &self.stash_items))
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
            restarts_used: 1,
            restarts_allowed: 2,
            tasks: vec![TaskFacts {
                state: TaskState::Failed,
                optional: false,
                lost_the_mission: true,
                counted: None,
                title: "Find the courier".into(),
                why: Reason::Nothing,
            }],
            stashes: 3,
            outcomes: vec![OutcomeFacts { good: true, label: "Camp".into(), value: "Quiet".into() }],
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

    type StashView = (Option<(u8, u8)>, Vec<(u8, Vec<u8>)>);

    /// What the screen is told of the stashes, and the items it is given to show.
    fn told_of_stashes(page: MissionPage) -> StashView {
        let message = page.message(5, 7).unwrap();
        let report = mission_report::Report::read(message.body()).unwrap();
        let counts = report.stashes.map(|stashes| (stashes.found, stashes.total));
        (counts, report.items.iter().map(|shown| (shown.rarity, shown.item.to_vec())).collect())
    }

    #[test]
    fn the_stashes_found_for_a_player_are_those_that_gave_him_an_item() {
        let spoke = PanelSpoke::by(7, &said("L uk")).unwrap();
        let page = MissionPage::new(spoke, facts());
        let gave = |item_id, dict_id, rarity| StashItem { item: ItemDescr::plain(item_id, dict_id, 100), rarity };
        let items = vec![gave(11, 201, 2), gave(12, 202, 4)];
        let bytes = |stash: &StashItem| (stash.rarity, item_bytes(&stash.item).unwrap());
        let shown: Vec<_> = items.iter().map(bytes).collect();
        assert_eq!(told_of_stashes(page.clone().with_stash_items(items)), (Some((2, 3)), shown));
        assert_eq!(told_of_stashes(page), (Some((0, 3)), Vec::new()), "who left or lost is told of none");
        let without = MissionFacts { stashes: 0, ..facts() };
        assert_eq!(told_of_stashes(MissionPage::new(spoke, without)), (None, Vec::new()));
    }

    #[test]
    fn only_the_panels_first_word_is_proof() {
        for line in ["hello", "L", "L ", "L english", "L EN", "L u1", " L uk", "P 1 2"] {
            assert_eq!(PanelSpoke::by(7, &said(line)), None, "{line:?}");
        }
    }
}
