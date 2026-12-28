//! For tests: what a trial asks of the story, noted at each look at the match. After the verdict there are no more looks,
//! so what stands here is as the story ended.

use std::collections::BTreeSet;
use std::time::Duration;

use ::mission::Name;
use ::mission::condition::Condition;
use mission_run::in_play::{InPlay, Scene};

#[derive(Default)]
pub(crate) struct Watched {
    /// The conditions of which the trial asks.
    asks: Vec<Condition>,
    /// Whether each of them held at the last look.
    pub(crate) holds: Vec<bool>,
    /// Every stage that the story was in at a look.
    pub(crate) stages: BTreeSet<Name>,
    pub(crate) restarts_used: u32,
    /// The longest that it went with no other stage and no task ticked.
    pub(crate) standstill: Duration,
}

impl Watched {
    pub(super) fn asking(asks: Vec<Condition>) -> Self {
        Self { asks, ..Self::default() }
    }

    pub(super) fn looks(&mut self, play: &InPlay, scene: &Scene) {
        self.holds = self.asks.iter().map(|condition| play.holds(condition, scene)).collect();
        self.stages.insert(play.stage().clone());
        let state = play.state();
        self.restarts_used = state.restarts_used;
        self.standstill = self.standstill.max(state.standstill());
    }
}
