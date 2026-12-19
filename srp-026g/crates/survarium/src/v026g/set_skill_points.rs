//! The ranks an armour set's skill points buy (`docs/notes/set-skill-points.md`): a skill build's
//! **set ranks**, kept beside its own ranks, in the trees of sets that give points
//! ([`super::armour_sets::SkillPoints`]). A kit that wears such a set whole has them on top of the
//! build ([`merged`]); another kit of the same loadout does not.
//!
//! Set ranks are valid ([`validate`]) beside own ranks that are valid alone
//! ([`SkillsTree::validate`] against the level), when:
//! - each tree's set ranks spend at most the points its sets give;
//! - own and set ranks together keep the tree's rules (rows open by both, a skill's ranks at most
//!   its levels, exclusive pairs);
//! - no set rank changes a kit's layout ([`loadouts::same_layout`]): a piece taken off would drop
//!   what a pocket it opened holds, so a kit's layout stays its build's alone.
//!
//! Own ranks never hang on set points: a row opens for them by their own points.

use super::loadouts;
use super::skills::{SkillError, SkillsTree};

/// `(skill id, points)`, only skills with points, sorted by id.
pub type Ranks = Vec<(u16, u8)>;

/// In `48 00` a set rank of skill `s` is the id `REQUEST_ID_OFFSET + s` (the exe copies the
/// movie's ids as they are, `apply_skills` 0x2A5580): own and set ranks in one request.
pub const REQUEST_ID_OFFSET: u16 = 1000;

/// Why set ranks are refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetRankError {
    /// A set rank in a tree no set gives points in.
    NoSet { skill: u16 },
    /// A skill named twice.
    Repeated(u16),
    /// More set ranks in `tree` than its sets give.
    OverPoints { tree: u16, spent: u32, points: u8 },
    /// A rank that changes a kit's layout.
    Layout { skill: u16 },
    /// Own and set ranks together break the tree's rules.
    Tree(SkillError),
}

impl std::fmt::Display for SetRankError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Self::NoSet { skill } => write!(f, "no set gives points for skill {skill}"),
            Self::Repeated(skill) => write!(f, "skill {skill} is named twice"),
            Self::OverPoints { tree, spent, points } => {
                write!(f, "{spent} set points spent in tree {tree}, its sets give {points}")
            }
            Self::Layout { skill } => write!(f, "skill {skill} changes a kit's layout"),
            Self::Tree(error) => write!(f, "with the set ranks: {error}"),
        }
    }
}

impl std::error::Error for SetRankError {}

/// The tree of skill `id`: its branch.
fn tree_of(id: u16) -> u16 {
    id / 100
}

/// Whether sets' skill points may buy ranks of skill `id`: it is of `tree`, and none of its ranks
/// changes what a kit's layout reads of its block ([`loadouts::same_layout`]; its levels' values
/// add to the block, so whatever else a kit has: Tank Pocket, Tank Depth, Toxic Smoke, Bear Trap,
/// Additional Medicine and Artifact Container do).
pub fn buyable(tree: &SkillsTree, id: u16) -> bool {
    tree.skill(id).is_some_and(|skill| {
        let none = [0.0; super::skills::MODIFIERS];
        loadouts::same_layout(&none, &tree.modifiers(&[(id, skill.levels_amount)]))
    })
}

/// `own` and `set` merged rank by rank, sorted by id: the ranks in effect of a kit that wears the
/// sets of `set`'s trees whole.
pub fn merged(own: &[(u16, u8)], set: &[(u16, u8)]) -> Ranks {
    let mut ranks: Ranks = own.iter().copied().filter(|&(_, points)| points > 0).collect();
    for &(id, points) in set.iter().filter(|&&(_, points)| points > 0) {
        match ranks.iter_mut().find(|(other, _)| *other == id) {
            Some((_, held)) => *held = held.saturating_add(points),
            None => ranks.push((id, points)),
        }
    }
    ranks.sort_unstable();
    ranks
}

/// The ranks of `set` in `tree`.
pub fn in_tree(set: &[(u16, u8)], tree: u16) -> Ranks {
    set.iter().copied().filter(|&(id, _)| tree_of(id) == tree).collect()
}

/// Whether `set` may be the set ranks beside `own` (valid alone) in `tree`, the points the sets
/// of a tree give being `points_of(tree)` (`ArmourSets::tree_points`).
pub fn validate(
    tree: &SkillsTree,
    own: &[(u16, u8)],
    set: &[(u16, u8)],
    points_of: impl Fn(u16) -> Option<u8>,
) -> Result<(), SetRankError> {
    let mut trees: Vec<(u16, u32)> = Vec::new();
    for (index, &(id, points)) in set.iter().enumerate() {
        if set[..index].iter().any(|&(other, _)| other == id) {
            return Err(SetRankError::Repeated(id));
        }
        let at = tree_of(id);
        if points_of(at).is_none() {
            return Err(SetRankError::NoSet { skill: id });
        }
        match trees.iter_mut().find(|(other, _)| *other == at) {
            Some((_, spent)) => *spent += u32::from(points),
            None => trees.push((at, u32::from(points))),
        }
    }
    for &(at, spent) in &trees {
        let points = points_of(at).unwrap_or(0);
        if spent > u32::from(points) {
            return Err(SetRankError::OverPoints { tree: at, spent, points });
        }
    }
    let all = merged(own, set);
    let spent: u32 = all.iter().map(|&(_, points)| u32::from(points)).sum();
    tree.validate(u8::try_from(spent).unwrap_or(u8::MAX), &all)
        .map_err(SetRankError::Tree)?;
    match set.iter().find(|&&(id, _)| !buyable(tree, id)) {
        Some(&(skill, _)) => Err(SetRankError::Layout { skill }),
        None => Ok(()),
    }
}

/// `set` made valid again beside `own` (valid alone) after either changed, or the tree or the sets'
/// table did ([`validate`]), by taking set ranks back and never adding any: a rank of a tree no set
/// gives points in goes, as one that changes a layout; a tree's ranks over its points come back
/// from its deepest row first (then the higher id); then a skill whose row is no longer reached,
/// over its levels or beside its exclusive skill loses its set ranks, until all is valid.
pub fn settle(
    tree: &SkillsTree,
    own: &[(u16, u8)],
    set: &[(u16, u8)],
    points_of: impl Fn(u16) -> Option<u8>,
) -> Ranks {
    let mut kept: Ranks = Vec::new();
    for &(id, points) in set {
        let fits = points > 0
            && points_of(tree_of(id)).is_some()
            && !kept.iter().any(|&(other, _)| other == id)
            && buyable(tree, id);
        if fits {
            kept.push((id, points));
        }
    }
    // Deepest row first, then the higher id.
    let depth = |id: u16| tree.skill(id).map_or(0, |skill| skill.branch_points);
    kept.sort_by_key(|&(id, _)| std::cmp::Reverse((depth(id), id)));
    let mut trees: Vec<u16> = kept.iter().map(|&(id, _)| tree_of(id)).collect();
    trees.dedup();
    for at in trees {
        let points = u32::from(points_of(at).unwrap_or(0));
        let mut spent: u32 = in_tree(&kept, at).iter().map(|&(_, p)| u32::from(p)).sum();
        for (_, held) in kept.iter_mut().filter(|(id, _)| tree_of(*id) == at) {
            let back = u32::from(*held).min(spent.saturating_sub(points));
            *held -= back as u8;
            spent -= back;
        }
    }
    kept.retain(|&(_, points)| points > 0);
    loop {
        let all = merged(own, &kept);
        let spent: u32 = all.iter().map(|&(_, points)| u32::from(points)).sum();
        let failing = match tree.validate(u8::try_from(spent).unwrap_or(u8::MAX), &all) {
            Ok(()) => break,
            Err(SkillError::Locked { skill, .. } | SkillError::TooManyPoints { skill, .. }) => [skill, skill],
            Err(SkillError::Exclusive(a, b)) => [a, b],
            Err(SkillError::Unknown(skill) | SkillError::Repeated(skill)) => [skill, skill],
            Err(SkillError::OverLevel { .. }) => break,
        };
        match failing.iter().find_map(|id| kept.iter().position(|(other, _)| other == id)) {
            Some(at) => {
                kept.remove(at);
            }
            // The own ranks break the tree alone: nothing of the set stays on them.
            None => {
                kept.clear();
                break;
            }
        }
    }
    kept.sort_unstable();
    kept
}

