//! What the story waits for a player to look at.

use std::collections::BTreeSet;
use std::time::Duration;

use mission::story::{Event, Happening, Regard};
use mission::Spot;

use super::{Run, World, live};

/// Whoever looks at this spot, aims at it or has a line to it as this says, fires a rule or draws a friend's remark.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LookedFor {
    pub at: Spot,
    pub how: Regard,
}

impl LookedFor {
    fn by(event: &Event) -> Option<LookedFor> {
        match event {
            // Harm is told by what the players' fire does, not by what a player looks at.
            Event::Happening(Happening::Look { at, how }) if *how != Regard::Harm => {
                Some(LookedFor { at: at.clone(), how: how.clone() })
            }
            _ => None,
        }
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
