//! Which of its shared motions a mission asks for by name, and which poses a mission has a man hold with a thing in his hand,
//! by a step of its story or at a pastime: the game shows each of those as a motion of its own.

use std::collections::BTreeSet;

use crate::story::{Deed, Step};
use crate::names::Asks;
use crate::{Mission, Motions, Name, NameKind};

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

    /// Every name by which a part of the mission asks for a pose, gesture, small act, work or pair. What the table of the motions
    /// says of its own (the ways into a pose) is left out.
    pub fn motions_asked(&self) -> BTreeSet<(NameKind, Name)> {
        // The walk of the names is one that may change them, so it goes over a copy.
        let mut copy = self.clone();
        let (poses, gestures, acts) = Default::default();
        copy.shared.motions = Motions { poses, gestures, acts, works: Default::default(), pairs: Default::default(), openings: Default::default() };
        let mut asked = BTreeSet::new();
        copy.asks(&mut |kind, name| {
            if matches!(kind, NameKind::Pose | NameKind::Gesture | NameKind::Act | NameKind::Work | NameKind::Pair) {
                asked.insert((kind, name.clone()));
            }
        });
        asked
    }
}
