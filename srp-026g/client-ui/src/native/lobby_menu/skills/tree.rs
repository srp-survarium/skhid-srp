//! The trees as the game gives them.
use super::super::ids::{BranchId, SkillId};
use super::message::Skill;
use super::ranks::Ranks;

/// The skills of every tree in the game's order, which is not that of their
/// ids.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub(crate) struct Tree(Vec<Skill>);

impl Tree {
    pub fn new(skills: Vec<Skill>) -> Self {
        Self(skills)
    }

    pub fn skills(&self) -> &[Skill] {
        &self.0
    }

    pub fn branch(&self, branch: BranchId) -> impl Iterator<Item = &Skill> {
        self.0.iter().filter(move |skill| skill.branch == branch)
    }

    pub fn skill(&self, id: SkillId) -> Option<&Skill> {
        self.0.iter().find(|skill| skill.id == id)
    }

    pub fn spent(&self, branch: BranchId, ranks: &Ranks) -> u32 {
        self.branch(branch)
            .map(|skill| ranks.of(skill.id).total())
            .sum()
    }

    /// Whether a skill's row is open. A row asks for points in the rows
    /// above it, whoever paid them, and the first closed one closes all
    /// below: `SkillsTree::unlocked_branch_points` of the server.
    pub fn opens(&self, skill: &Skill, ranks: &Ranks) -> bool {
        let mut branch: Vec<_> = self.branch(skill.branch).collect();
        branch.sort_by_key(|skill| (skill.row, skill.id));
        let (mut spent, mut open) = (0, 0);
        for skill in branch {
            if skill.branch_points > spent {
                break;
            }
            open = skill.branch_points;
            spent += ranks.of(skill.id).total();
        }
        skill.branch_points <= open
    }

    /// The skill with ranks that cannot be had together with this one.
    /// Either may be the one that says so.
    pub fn excluding(&self, skill: &Skill, ranks: &Ranks) -> Option<SkillId> {
        self.0
            .iter()
            .filter(|other| ranks.has(other.id))
            .find(|other| other.excludes.contains(&skill.id) || skill.excludes.contains(&other.id))
            .map(|other| other.id)
    }

    /// The skills whose ranks are in a row these ranks do not open.
    pub fn stranded(&self, branch: BranchId, ranks: &Ranks) -> Vec<SkillId> {
        self.branch(branch)
            .filter(|skill| ranks.has(skill.id) && !self.opens(skill, ranks))
            .map(|skill| skill.id)
            .collect()
    }
}
