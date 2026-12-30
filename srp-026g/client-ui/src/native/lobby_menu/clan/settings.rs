//! What a clan's leader changes: the ranks and their rights.
use super::action::{Action as Call, Right};
use super::edit::Edit;
use super::event::{Input, Page, Refusal};
use super::message::{Rank, RankId, RankName};
use super::ranks::Ranks;

/// A right given or taken. The rank is known by its name: its number is
/// another's once a rank above it is gone.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Grant {
    rank: RankName,
    right: Right,
    on: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Settings {
    page: Page,
    chosen: RankId,
    grants: Edit<Vec<Grant>>,
    /// The new rank's name.
    adding: Edit<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            page: Page::default(),
            chosen: RankId::LEADER,
            grants: Edit::Saved,
            adding: Edit::Saved,
        }
    }
}

impl Settings {
    pub fn page(&self) -> Page {
        self.page
    }

    /// The new rank, a last row under the clan's own, and the one lit.
    pub fn adding(&self) -> Option<&str> {
        self.adding.shown().map(String::as_str)
    }

    /// The lit rank of the clan's, whose rights the check boxes are. None
    /// while a new one is named.
    pub fn chosen<'a>(&self, ranks: &'a Ranks) -> Option<&'a Rank> {
        match self.adding {
            Edit::Saved => ranks.get(self.chosen),
            Edit::Open(_) | Edit::Sent(_) => None,
        }
    }

    /// Whether the right's check box of that rank is ticked.
    pub fn allows(&self, rank: &Rank, right: Right) -> bool {
        let of_it = |grant: &&Grant| grant.rank == rank.name && grant.right == right;
        let changed = self.grants.shown().into_iter().flatten().find(of_it);
        changed.map_or(rank.rights.has(right), |grant| grant.on)
    }

    pub(super) fn is_open(&self) -> bool {
        self.grants.open().is_some() || self.adding.open().is_some()
    }

    pub(super) fn calls(&self, input: &Input, ranks: &Ranks) -> Result<Vec<Call>, Refusal> {
        let chosen = || self.chosen(ranks).ok_or(Refusal::Nothing);
        match input {
            // The members are asked for as they are shown again.
            Input::Page(Page::Members) if self.page == Page::Settings => {
                Ok(vec![Call::MembersOpened])
            }
            Input::Page(_) => Ok(vec![]),
            Input::Rank(id) => ranks.get(*id).map(|_| vec![]).ok_or(Refusal::Nothing),
            Input::Toggle(_) => match chosen()?.id {
                RankId::LEADER => Err(Refusal::Fixed),
                _ => Ok(vec![]),
            },
            Input::NewRank => ranks.room.then(Vec::new).ok_or(Refusal::Full),
            Input::RankName(_) => {
                let named = self.adding.open().is_some();
                named.then(Vec::new).ok_or(Refusal::Nothing)
            }
            Input::RemoveRank => match chosen()? {
                Rank {
                    name: RankName::Default(_),
                    ..
                } => Err(Refusal::Fixed),
                rank => Ok(vec![Call::RemoveRank(rank.id.0)]),
            },
            _ => Err(Refusal::OutOfPlace),
        }
    }

    /// What Confirm sends of them: the rights in the order they were
    /// changed, then the new rank. The game sends none without a name
    /// (0x2A294B).
    pub(super) fn confirmed(&self, ranks: &Ranks) -> Vec<Call> {
        let grants = self.grants.open().into_iter().flatten();
        let grants = grants.filter_map(|grant| {
            Some(Call::Grant {
                rank: ranks.named(&grant.rank)?.id,
                right: grant.right,
                on: grant.on,
            })
        });
        let added = self.named().map(|name| Call::AddRank(name.clone()));
        grants.chain(added).collect()
    }

    fn named(&self) -> Option<&String> {
        self.adding.open().filter(|name| !name.trim().is_empty())
    }

    /// What `calls` took.
    pub(super) fn used(&mut self, input: Input, ranks: &Ranks) {
        match input {
            Input::Page(page) => {
                self.page = page;
                self.cancel();
            }
            Input::Rank(id) => {
                self.adding.cancel();
                self.chosen = id;
            }
            Input::Toggle(right) => {
                if let Some(rank) = self.chosen(ranks) {
                    self.toggle(rank, right);
                }
            }
            Input::NewRank => self.adding = Edit::Open(String::new()),
            Input::RankName(name) => self.adding = Edit::Open(name),
            _ => {}
        }
    }

    fn toggle(&mut self, rank: &Rank, right: Right) {
        let on = !self.allows(rank, right);
        // The clan has soon what is under way, so the way back is sent too.
        let sent = matches!(self.grants, Edit::Sent(_));
        let mut grants = match std::mem::take(&mut self.grants) {
            Edit::Saved => Vec::new(),
            Edit::Open(grants) | Edit::Sent(grants) => grants,
        };
        grants.retain(|grant| grant.rank != rank.name || grant.right != right);
        if sent || on != rank.rights.has(right) {
            grants.push(Grant {
                rank: rank.name.clone(),
                right,
                on,
            });
        }
        if !grants.is_empty() {
            self.grants = Edit::Open(grants);
        }
    }

    pub(super) fn send(&mut self) {
        self.grants.send();
        match self.named() {
            Some(_) => self.adding.send(),
            None => self.adding.cancel(),
        }
    }

    pub(super) fn cancel(&mut self) {
        self.grants.cancel();
        self.adding.cancel();
    }

    pub(super) fn refused(&mut self) {
        self.grants.answered();
        self.adding.answered();
    }

    /// The clan has other ranks, or its ranks other rights. Each right
    /// confirmed is answered alone.
    pub(super) fn follow(&mut self, old: &Ranks, new: &Ranks) {
        let is_new = |rank: &&Rank| old.named(&rank.name).is_none();
        match new.list.iter().find(is_new) {
            // Only its leader makes ranks, so it is the one that was sent.
            Some(rank) if matches!(self.adding, Edit::Sent(_)) => {
                self.adding.answered();
                self.chosen = rank.id;
            }
            _ => {
                let chosen = old.get(self.chosen);
                let same = chosen.and_then(|rank| new.named(&rank.name));
                let near = new.lowest().map(|lowest| lowest.min(self.chosen));
                let next = same.map(|rank| rank.id).or(near);
                self.chosen = next.unwrap_or(RankId::LEADER);
            }
        }
        self.grants.retain(|grants| {
            grants.retain(|grant| {
                let rank = new.named(&grant.rank);
                rank.is_some_and(|rank| rank.rights.has(grant.right) != grant.on)
            });
            !grants.is_empty()
        });
    }
}
