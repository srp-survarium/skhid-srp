//! Which poses a mission has a man hold with a thing in his hand, by a step of its story or at a pastime: the game shows
//! each as a motion of its own.

use std::collections::BTreeSet;

use crate::story::{Deed, Step};
use crate::{Mission, Name};

impl Mission {
    /// Each pose that a step or a pastime has a man hold with a thing in his hand, with that thing.
    pub fn poses_with_things(&self) -> BTreeSet<(Name, Name)> {
        let mut held = BTreeSet::new();
        // The walk of the steps is one that may change them, so it goes over a copy.
        self.clone().each_step(&mut |step| {
            if let Step::Deed(Deed::Pose { who: _, bearing }) = step {
                held.extend(bearing.holding.clone().map(|thing| (bearing.pose.clone(), thing)));
            }
        });
        let pastimes = self.shared.pastimes.values().filter_map(|pastime| pastime.each.as_ref());
        held.extend(pastimes.filter_map(|bearing| Some((bearing.pose.clone(), bearing.holding.clone()?))));
        held
    }
}
