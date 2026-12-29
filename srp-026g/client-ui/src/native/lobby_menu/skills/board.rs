//! The trees with a build's ranks on them: what the window draws, and what
//! a click on a skill does.
use super::super::ids::{BranchId, Level, SkillId};
use super::super::kits::loadouts::SetPoints;
use super::action::Points;
use super::ranks::{Paid, Ranks};
use super::tree::Tree;
use std::borrow::Cow;

/// Points that are left to spend.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Free(u32);

impl Free {
    fn of(given: u32, spent: u32) -> Self {
        Self(given.saturating_sub(spent))
    }

    pub fn count(self) -> u32 {
        self.0
    }

    fn any(self) -> bool {
        self.0 > 0
    }
}

/// Why a skill cannot be had.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Lock {
    /// Its row is closed, until the rows above have these points.
    Row { needs: u32 },
    /// This one is taken, and the two exclude each other.
    Excluded { by: SkillId },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Standing {
    Locked(Lock),
    /// No rank yet. `next` is what a click pays with, `None` when there is
    /// nothing to pay with.
    Open {
        next: Option<Points>,
    },
    /// `next` is also `None` at its last rank.
    Taken {
        paid: Paid,
        next: Option<Points>,
    },
}

/// The points armour sets give to a tree.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct SetPurse<'a> {
    pub given: &'a SetPoints,
    pub free: Free,
}

/// The number over the trees.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Counter {
    Free(Free),
    /// By another player.
    Spent(u32),
}

#[derive(Clone, Copy, Debug)]
enum Purse<'a> {
    Own {
        level: Level,
        sets: &'a [SetPoints],
    },
    /// Another player's build is only looked at.
    Shut,
}

#[derive(Clone, Debug)]
pub(crate) struct Board<'a> {
    tree: &'a Tree,
    ranks: Cow<'a, Ranks>,
    purse: Purse<'a>,
}

impl<'a> Board<'a> {
    pub(super) fn own(
        tree: &'a Tree,
        ranks: Cow<'a, Ranks>,
        level: Level,
        sets: &'a [SetPoints],
    ) -> Self {
        Self {
            tree,
            ranks,
            purse: Purse::Own { level, sets },
        }
    }

    /// `None` for ranks that are not of this tree: no window is better than
    /// a wrong one.
    pub(super) fn of_another(tree: &'a Tree, skills: &[(SkillId, u8)]) -> Option<Self> {
        let known =
            |&(id, ranks): &(SkillId, u8)| tree.skill(id).is_some_and(|skill| ranks <= skill.ranks);
        skills.iter().all(known).then(|| Self {
            tree,
            ranks: Cow::Owned(Ranks::new(skills.iter().copied(), [])),
            purse: Purse::Shut,
        })
    }

    pub fn tree(&self) -> &'a Tree {
        self.tree
    }

    /// The points in a tree, whoever paid them.
    pub fn spent(&self, branch: BranchId) -> u32 {
        self.tree.spent(branch, &self.ranks)
    }

    pub fn counter(&self) -> Counter {
        let spent = self.ranks.own_spent();
        match self.purse {
            Purse::Own { level, .. } => Counter::Free(Free::of(level.0, spent)),
            Purse::Shut => Counter::Spent(spent),
        }
    }

    pub fn set_purse(&self, branch: BranchId) -> Option<SetPurse<'a>> {
        let Purse::Own { sets, .. } = self.purse else {
            return None;
        };
        let given = sets.iter().find(|set| set.branch == branch)?;
        let spent = self
            .tree
            .branch(branch)
            .map(|skill| u32::from(self.ranks.of(skill.id).set))
            .sum();
        Some(SetPurse {
            given,
            free: Free::of(given.points.into(), spent),
        })
    }

    /// The own points go first, a set's last.
    fn pays(&self, branch: BranchId) -> Option<Points> {
        match self.counter() {
            Counter::Free(free) if free.any() => Some(Points::Own),
            Counter::Free(_) => self
                .set_purse(branch)
                .filter(|purse| purse.free.any())
                .map(|_| Points::Set),
            Counter::Spent(_) => None,
        }
    }

    /// `None` for a skill the trees do not have.
    pub fn standing(&self, id: SkillId) -> Option<Standing> {
        let skill = self.tree.skill(id)?;
        let paid = self.ranks.of(id);
        let next = || {
            self.pays(skill.branch)
                .filter(|_| paid.total() < skill.ranks.into())
        };
        Some(if self.ranks.has(id) {
            Standing::Taken { paid, next: next() }
        } else if !self.tree.opens(skill, &self.ranks) {
            Standing::Locked(Lock::Row {
                needs: skill.branch_points,
            })
        } else if let Some(by) = self.tree.excluding(skill, &self.ranks) {
            Standing::Locked(Lock::Excluded { by })
        } else {
            Standing::Open { next: next() }
        })
    }

    /// The ranks with one more of a skill, when it can be had.
    pub(super) fn pick(&self, id: SkillId) -> Option<Ranks> {
        match self.standing(id)? {
            Standing::Open { next } | Standing::Taken { next, .. } => {
                next.map(|with| self.ranks.and(id, with))
            }
            Standing::Locked(_) => None,
        }
    }

    /// The ranks with one fewer, or the skills that hang on that one. `None`
    /// when there is none to take back.
    pub(super) fn take_back(&self, id: SkillId) -> Option<Result<Ranks, Vec<SkillId>>> {
        let branch = self.tree.skill(id)?.branch;
        let ranks = self.ranks.less(id)?;
        let stranded = self.tree.stranded(branch, &ranks);
        Some(if stranded.is_empty() {
            Ok(ranks)
        } else {
            Err(stranded)
        })
    }
}
