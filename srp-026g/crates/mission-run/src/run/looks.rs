//! What the story waits for a player to look at.

use std::collections::BTreeSet;
use std::time::Duration;

use mission::story::{Event, Happening};
use mission::{Metres, Seconds, Spot};

use super::{Run, World, live};

/// Whoever looks at this spot from within so far, for so long, fires a rule or draws a friend's remark.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LookedFor {
    pub at: Spot,
    pub within: Metres,
    pub hold: Seconds,
}

impl LookedFor {
    fn by(event: &Event) -> Option<LookedFor> {
        let Event::Happening(Happening::Look { at, within, hold }) = event else {
            return None;
        };
        Some(LookedFor { at: at.clone(), within: *within, hold: *hold })
    }
}

impl Run {
    /// Every look that would do something at this time, each once.
    pub fn looked_for(&self, at: Duration, world: &dyn World) -> BTreeSet<LookedFor> {
        if self.state.end.is_some() {
            return BTreeSet::new();
        }
        let asked = self.asked(world);
        let rules = live::rules(&self.mission, &self.state.stage, &self.state.tracks);
        let rules = rules.filter(|live| asked.may_fire(live, at)).map(|live| &live.rule.on);
        let remarks = self.mission.remarks.iter().filter(|(name, remark)| {
            let last = self.state.remarked.get(*name).map(|made| made.at);
            asked.is_due(last, remark.fires, remark.only_if.as_ref(), at)
        });
        rules.chain(remarks.map(|(_, remark)| &remark.on)).filter_map(LookedFor::by).collect()
    }
}
