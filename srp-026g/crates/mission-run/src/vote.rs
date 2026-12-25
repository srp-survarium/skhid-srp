//! A vote of the squad on what changes the mission: who is waited for, how long it runs, who decides a tie and what wins.
//! It knows no talk and no panel: whoever puts a question to the squad says who stands and who is near, and tells the
//! players what [`Stands`].

#![forbid(unsafe_code)]

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

/// The lobby seats a mission's room in the order of its members, and its owner is the first of them.
pub const ROOM_OWNER: usize = 0;
/// How long the question waits for who is not near before the vote may be started without him.
pub const WITHOUT_AFTER: Duration = Duration::from_secs(60);
/// An open vote lasts this long, and the time its question takes to read.
pub const OPEN_FOR: Duration = Duration::from_secs(15);

/// The players of the match at one moment, by their places.
#[derive(Clone, Debug, Default)]
pub struct Squad {
    /// Those who live and stand: they alone are waited for and vote.
    pub standing: BTreeSet<usize>,
    /// Those of them who are near enough to be asked.
    pub near: BTreeSet<usize>,
}

/// Who may start the vote without those who are not near.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum May {
    Nobody,
    Owner,
    /// The owner is the one away, so any of those near.
    AnyNear,
}

/// How a vote came out. Answers are numbered from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Won(usize),
    /// Nobody picked in time, or a tie without the pick of the one who decides it.
    NoResult,
}

/// Where a vote is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    /// No vote runs: the last one came to nothing, and the next pick asks anew.
    Idle,
    /// Not everybody who is waited for is near.
    Waiting { may: May },
    Open { until: Duration, lasts: Duration, decides: usize, voters: usize },
}

#[derive(Clone, Copy, Debug)]
enum State {
    Idle,
    Waiting { since: Duration },
    Open { until: Duration, without: Option<usize> },
}

#[derive(Debug)]
pub struct Ballot {
    /// How long it is open.
    lasts: Duration,
    state: State,
    /// Who picked which answer, in the order in which they first picked.
    picks: Vec<(usize, usize)>,
}

impl Ballot {
    /// The question is up from now. `reading`: the time it takes to read.
    pub fn new(at: Duration, reading: Duration) -> Ballot {
        Ballot {
            lasts: OPEN_FOR + reading,
            state: State::Waiting { since: at },
            picks: Vec::new(),
        }
    }

    /// Whether the vote runs: then every pick is a vote, and nothing is done at once.
    pub fn is_open(&self) -> bool {
        matches!(self.state, State::Open { .. })
    }

    /// Takes the vote on to this moment: it opens when all who stand are near, the picks of who died or left are gone,
    /// and it ends when nothing can change its winner or its time is up.
    pub fn look(&mut self, at: Duration, squad: &Squad) -> Option<Outcome> {
        self.picks.retain(|(place, _)| squad.standing.contains(place));
        if matches!(self.state, State::Waiting { .. }) && squad.standing.is_subset(&squad.near) {
            self.open(at, None);
        }
        let State::Open { until, .. } = self.state else {
            return None;
        };
        self.settled(squad).or_else(|| (at >= until).then(|| self.count(squad)))
    }

    /// The player at this place, who is near, picks an answer or changes his pick.
    pub fn cast(&mut self, at: Duration, place: usize, answer: usize, squad: &Squad) {
        if !squad.near.contains(&place) {
            return;
        }
        if matches!(self.state, State::Idle) {
            self.state = State::Waiting { since: at };
        }
        match self.picks.iter_mut().find(|(by, _)| *by == place) {
            Some((_, picked)) => *picked = answer,
            None => self.picks.push((place, answer)),
        }
    }

    pub fn may_start_without(&self, at: Duration, squad: &Squad) -> May {
        let State::Waiting { since } = self.state else {
            return May::Nobody;
        };
        if at.saturating_sub(since) < WITHOUT_AFTER || squad.standing.is_subset(&squad.near) {
            May::Nobody
        } else if squad.near.contains(&ROOM_OWNER) {
            May::Owner
        } else {
            May::AnyNear
        }
    }

    /// The player at this place starts the vote without those who are not near, if he may.
    pub fn start_without(&mut self, at: Duration, place: usize, squad: &Squad) {
        let may = match self.may_start_without(at, squad) {
            May::Nobody => false,
            May::Owner => place == ROOM_OWNER,
            May::AnyNear => squad.near.contains(&place),
        };
        if may {
            self.picks.retain(|(by, _)| squad.near.contains(by));
            self.open(at, Some(place));
        }
    }

    /// The vote came to nothing and the question stays: the picks are gone, and the next one asks anew.
    pub fn lapse(&mut self) {
        self.state = State::Idle;
        self.picks.clear();
    }

    pub fn stands(&self, at: Duration, squad: &Squad) -> Stands {
        match self.state {
            State::Idle => Stands::Idle,
            State::Waiting { .. } => Stands::Waiting {
                may: self.may_start_without(at, squad),
            },
            State::Open { until, .. } => Stands::Open {
                until,
                lasts: self.lasts,
                decides: self.decider(squad),
                voters: self.voters(squad).len(),
            },
        }
    }

    /// Who picked this answer, in the order of picking.
    pub fn picked(&self, answer: usize) -> impl Iterator<Item = usize> {
        let of_it = self.picks.iter().filter(move |(_, picked)| *picked == answer);
        of_it.map(|(place, _)| *place)
    }

    fn open(&mut self, at: Duration, without: Option<usize>) {
        self.state = State::Open {
            until: at + self.lasts,
            without,
        };
    }

    /// Those who vote in an open vote: who stands and is near, or has picked.
    fn voters(&self, squad: &Squad) -> BTreeSet<usize> {
        let picked = |place: &usize| self.picks.iter().any(|(by, _)| by == place);
        let standing = squad.standing.iter().copied();
        standing.filter(|place| squad.near.contains(place) || picked(place)).collect()
    }

    /// Whose pick decides a tie: the owner's; if he does not vote, the one who started the vote without him; and else
    /// that of who would own the room after him, the lowest place among the voters.
    fn decider(&self, squad: &Squad) -> usize {
        let voters = self.voters(squad);
        let starter = match self.state {
            State::Open { without, .. } => without,
            State::Idle | State::Waiting { .. } => None,
        };
        let votes = |place: &usize| voters.contains(place);
        let owner = Some(ROOM_OWNER).filter(votes);
        let chosen = owner.or_else(|| starter.filter(votes));
        chosen.or_else(|| voters.first().copied()).unwrap_or(ROOM_OWNER)
    }

    fn pick_of(&self, place: usize) -> Option<usize> {
        let pick = self.picks.iter().find(|(by, _)| *by == place);
        pick.map(|(_, answer)| *answer)
    }

    fn tally(&self) -> BTreeMap<usize, usize> {
        let mut tally = BTreeMap::new();
        for (_, answer) in &self.picks {
            *tally.entry(*answer).or_insert(0) += 1;
        }
        tally
    }

    /// The outcome, once it can no longer change: all have picked, or those who have not cannot turn it.
    fn settled(&self, squad: &Squad) -> Option<Outcome> {
        let voters = self.voters(squad);
        if voters.is_empty() {
            return None;
        }
        let left = voters.len().saturating_sub(self.picks.len());
        if left == 0 {
            return Some(self.count(squad));
        }
        let decides = self.pick_of(self.decider(squad));
        let tally = self.tally();
        let sure = tally.iter().find(|&(answer, &votes)| {
            let others = tally.iter().filter(|(other, _)| *other != answer);
            let rival = others.map(|(_, &count)| count).max().unwrap_or(0) + left;
            votes > rival || votes == rival && decides == Some(*answer)
        });
        sure.map(|(&answer, _)| Outcome::Won(answer))
    }

    /// The outcome of the picks as they stand.
    fn count(&self, squad: &Squad) -> Outcome {
        let tally = self.tally();
        let most = tally.values().copied().max();
        let leaders: Vec<usize> = tally.iter().filter(|(_, count)| Some(**count) == most).map(|(&answer, _)| answer).collect();
        match leaders[..] {
            [only] => Outcome::Won(only),
            _ => {
                let decided = self.pick_of(self.decider(squad)).filter(|answer| leaders.contains(answer));
                decided.map_or(Outcome::NoResult, Outcome::Won)
            }
        }
    }
}
