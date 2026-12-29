//! The clan's ranks, and what one of them may do to another.
use super::action::Right;
use super::event::{Deed, Refusal};
use super::message::{Rank, RankId, RankName, Rights};

impl RankId {
    /// Ranks are numbered from the highest down.
    pub const LEADER: Self = Self(0);
}

impl Rights {
    pub fn has(self, right: Right) -> bool {
        match right {
            Right::Invite => self.invite,
            Right::Kick => self.kick,
            Right::ChangeRanks => self.change_ranks,
            Right::DailyMessage => self.daily_message,
            Right::LeadTeam => self.lead_team,
        }
    }

    pub(super) fn need(self, right: Right) -> Result<(), Refusal> {
        self.has(right).then_some(()).ok_or(Refusal::NoRight(right))
    }
}

/// The highest first. New members get the last.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Ranks {
    pub list: Vec<Rank>,
    /// One more may be made.
    pub room: bool,
}

impl Ranks {
    pub fn get(&self, id: RankId) -> Option<&Rank> {
        self.list.iter().find(|rank| rank.id == id)
    }

    /// Names tell ranks apart in a clan. Their numbers change when one is
    /// added or taken out.
    pub fn named(&self, name: &RankName) -> Option<&Rank> {
        self.list.iter().find(|rank| rank.name == *name)
    }

    pub fn lowest(&self) -> Option<RankId> {
        self.list.last().map(|rank| rank.id)
    }
}

/// The player's place among the ranks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Office {
    pub rank: RankId,
    pub rights: Rights,
    /// The clan's lowest rank.
    pub lowest: RankId,
}

impl Office {
    /// What may be done to a member of rank `theirs`: `acts_on`,
    /// `ask_rank_up` and `change_rank` of the server.
    pub fn may(self, deed: Deed, theirs: RankId) -> Result<(), Refusal> {
        self.rights.need(match deed {
            Deed::Promote | Deed::Demote => Right::ChangeRanks,
            Deed::Kick => Right::Kick,
        })?;
        if theirs <= self.rank {
            return Err(Refusal::NotBelow);
        }
        let next = theirs.0 == self.rank.0 + 1;
        match deed {
            // The leader's next one gets the clan with the rank.
            Deed::Promote if next && self.rank != RankId::LEADER => Err(Refusal::Equal),
            Deed::Demote if theirs >= self.lowest => Err(Refusal::Lowest),
            _ => Ok(()),
        }
    }
}
