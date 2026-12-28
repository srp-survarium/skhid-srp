//! When a small camp that has lost too many leaves for good, whether those whom it goes to are told over the radio, and
//! who else goes back with it.
//!
//! The camp goes by the deaths that it knows of, and by nothing else. If both radios work at that moment, one man reports:
//! it takes him a while, and whoever stops him leaves the others untold. A group that was not told goes only if it hears
//! the camp's men shout as they go.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use crate::Spot;

/// A man who has not spoken so long beyond the time of his report gives it up, in milliseconds.
const COMES_WITHIN_MS: u32 = 30_000;
/// So often one of them shouts as they go, in milliseconds.
const SHOUTS_EVERY_MS: u32 = 3_000;

/// A man of the camp who stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Man {
    pub id: usize,
    pub at: Spot,
    /// He can go to the radio: nothing holds him.
    pub is_free: bool,
    /// He is where the camp goes to.
    pub is_there: bool,
}

/// Whether an order that takes these groups back is news: it names none, or one of them has not been ordered back before.
pub fn is_news(already_back: impl IntoIterator<Item = bool>) -> bool {
    let mut already_back = already_back.into_iter().peekable();
    already_back.peek().is_none() || already_back.any(|is_back| !is_back)
}

/// What the camp knows at one time.
#[derive(Clone, Copy, Debug)]
pub struct Situation<'a> {
    pub now_ms: u32,
    /// Its men whom it knows to be dead.
    pub dead: &'a [usize],
    pub men: &'a [Man],
    /// Where its radio is, if it works and so does the one at the other end.
    pub radio: Option<Spot>,
    /// The man at the radio has said what he had to say.
    pub has_reported: bool,
    /// Whoever gives the order is there at the other end to hear him.
    pub answers: bool,
}

/// What is to happen now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The camp stays.
    Stays,
    /// This man goes to the radio and reports. The camp stays until that is settled.
    Reports(usize),
    /// The camp goes, for good. `shouts`: this man of it calls out as he goes.
    Leaves { shouts: Option<usize> },
}

#[derive(Clone, Debug, Default, PartialEq)]
enum Phase {
    #[default]
    Stays,
    Reports {
        man: usize,
        since_ms: u32,
    },
    Left {
        is_told: bool,
        /// The groups that have heard them shout.
        heard: BTreeSet<usize>,
        shouted_ms: Option<u32>,
    },
}

/// The order back of one camp.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OrderBack {
    deaths: u32,
    /// The dead who are counted: a place may be another man's later, and his death counts anew.
    counted: BTreeSet<usize>,
    phase: Phase,
}

impl OrderBack {
    /// What happens now to a camp that goes after so many deaths, whose report takes `report_ms`.
    pub fn step(&mut self, now: &Situation, after_dead: u32, report_ms: u32) -> Step {
        self.count(now.dead);
        match self.phase {
            Phase::Stays => {
                if self.deaths < after_dead || now.men.is_empty() {
                    return Step::Stays;
                }
                let reporter = now.radio.and_then(|radio| {
                    let free = now.men.iter().filter(|man| man.is_free);
                    free.min_by(|one, other| one.at.metres_to(radio).total_cmp(&other.at.metres_to(radio)).then(one.id.cmp(&other.id)))
                });
                match reporter {
                    Some(man) => {
                        self.phase = Phase::Reports { man: man.id, since_ms: now.now_ms };
                        Step::Reports(man.id)
                    }
                    None => self.leaves(now, false),
                }
            }
            Phase::Reports { man, since_ms } => {
                let is_lost = now.radio.is_none() || !now.men.iter().any(|one| one.id == man);
                if is_lost {
                    self.leaves(now, false)
                } else if now.has_reported {
                    // With nobody to answer him he has told nobody.
                    self.leaves(now, now.answers)
                } else if now.now_ms.saturating_sub(since_ms) > report_ms.saturating_add(COMES_WITHIN_MS) {
                    self.leaves(now, false)
                } else {
                    Step::Reports(man)
                }
            }
            Phase::Left { .. } => self.shouts(now),
        }
    }

    /// The group `group` has heard one of them shout. Before the camp goes a shout says nothing of going.
    pub fn is_heard_by(&mut self, group: usize) {
        if let Phase::Left { heard, .. } = &mut self.phase {
            heard.insert(group);
        }
    }

    /// Whether the group `group` goes back too: all do where the radio has told them, else those who have heard.
    pub fn calls_back(&self, group: usize) -> bool {
        match &self.phase {
            Phase::Left { is_told, heard, .. } => *is_told || heard.contains(&group),
            Phase::Stays | Phase::Reports { .. } => false,
        }
    }

    /// Whether the camp has gone, and whether the radio told of it.
    pub fn is_told(&self) -> Option<bool> {
        match self.phase {
            Phase::Left { is_told, .. } => Some(is_told),
            Phase::Stays | Phase::Reports { .. } => None,
        }
    }

    /// As a checkpoint keeps it: who was at the radio had not spoken, and is sent again. Every field is named: a new one
    /// has to be decided here.
    pub fn as_kept(&self) -> Self {
        let OrderBack { deaths, counted: _, phase } = self;
        let phase = match phase {
            Phase::Stays | Phase::Reports { .. } => Phase::Stays,
            Phase::Left { is_told, heard, shouted_ms: _ } => Phase::Left { is_told: *is_told, heard: heard.clone(), shouted_ms: None },
        };
        // The dead are not in the match after a restart, or are found anew as other men: they are not counted twice.
        Self { deaths: *deaths, counted: BTreeSet::new(), phase }
    }

    fn count(&mut self, dead: &[usize]) {
        self.counted.retain(|man| dead.contains(man));
        for &man in dead {
            if self.counted.insert(man) {
                self.deaths = self.deaths.saturating_add(1);
            }
        }
    }

    fn leaves(&mut self, now: &Situation, is_told: bool) -> Step {
        self.phase = Phase::Left { is_told, heard: BTreeSet::new(), shouted_ms: None };
        self.shouts(now)
    }

    /// As long as one of them is on the way, he shouts now and then.
    fn shouts(&mut self, now: &Situation) -> Step {
        let Phase::Left { shouted_ms, .. } = &mut self.phase else {
            return Step::Stays;
        };
        let is_due = shouted_ms.is_none_or(|at_ms| now.now_ms.saturating_sub(at_ms) >= SHOUTS_EVERY_MS);
        let shouts = now.men.iter().find(|man| !man.is_there && is_due).map(|man| man.id);
        if shouts.is_some() {
            *shouted_ms = Some(now.now_ms);
        }
        Step::Leaves { shouts }
    }
}
