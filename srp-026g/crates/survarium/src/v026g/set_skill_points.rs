//! The ranks an armour set's skill points buy (`docs/notes/set-skill-points.md`): a skill build's
//! **set ranks**, kept beside its own ranks, in the trees of sets that give points
//! ([`super::armour_sets::SkillPoints`]). A loadout one of whose kits wears such a set whole has
//! them on top of the build in all its kits ([`merged`]); a tree's points do not stack.
//!
//! They are points as the account's own are (the owner, 2026-12-19: "should act just like normal
//! points"): the own ranks and the set ranks in effect are one build of the tree, whoever paid for
//! a rank ([`validate`]); the own ranks cost at most the level, a tree's set ranks at most the points
//! its sets give. The skills window spends them last ("those green points should be spent last
//! always"): a skill's set ranks are the last of its ranks.
//!
//! The set ranks of a tree no kit of the loadout has a set of now are kept out of effect, and come
//! back with the set as far as they still fit ([`settle`]); own ranks in a row only they reached go
//! back as free points then, as in any build that no longer fits.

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
    /// The own and the set ranks in effect break the tree's rules, or the own spend more than the
    /// level.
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
            Self::Tree(error) => write!(f, "with the set ranks: {error}"),
        }
    }
}

impl std::error::Error for SetRankError {}

/// The tree of skill `id`: its branch.
fn tree_of(id: u16) -> u16 {
    id / 100
}

/// The points `ranks` spend.
fn spent(ranks: &[(u16, u8)]) -> u32 {
    ranks.iter().map(|&(_, points)| u32::from(points)).sum()
}

/// `own` and `set` merged rank by rank, sorted by id: the ranks in effect of a loadout one of whose
/// kits wears a set of each of `set`'s trees whole.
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

/// The ranks of `set` in the trees `trees`.
pub fn in_trees(set: &[(u16, u8)], trees: &[u16]) -> Ranks {
    set.iter().copied().filter(|&(id, _)| trees.contains(&tree_of(id))).collect()
}

/// The trees `set` has ranks in.
pub fn trees_of(set: &[(u16, u8)]) -> Vec<u16> {
    let mut trees: Vec<u16> = set.iter().map(|&(id, _)| tree_of(id)).collect();
    trees.sort_unstable();
    trees.dedup();
    trees
}

/// Whether own ranks `own` and set ranks `set` may be the build of an account of `level` whose
/// loadout has the set points of `trees`, the points a tree's sets give being `points_of(tree)`
/// (`ArmourSets::tree_points`): each tree's set ranks spend at most its points, the own at most the
/// level, and the own and the set ranks in effect are one build by the tree's rules (rows open by
/// both, a skill's ranks at most its levels, exclusive pairs). The set ranks out of effect are held
/// to their points only: they settle when they are in effect again ([`settle`]).
pub fn validate(
    tree: &SkillsTree,
    level: u8,
    own: &[(u16, u8)],
    set: &[(u16, u8)],
    trees: &[u16],
    points_of: impl Fn(u16) -> Option<u8>,
) -> Result<(), SetRankError> {
    let mut spent_in: Vec<(u16, u32)> = Vec::new();
    for (index, &(id, points)) in set.iter().enumerate() {
        if set[..index].iter().any(|&(other, _)| other == id) {
            return Err(SetRankError::Repeated(id));
        }
        let at = tree_of(id);
        if points_of(at).is_none() {
            return Err(SetRankError::NoSet { skill: id });
        }
        match spent_in.iter_mut().find(|(other, _)| *other == at) {
            Some((_, spent)) => *spent += u32::from(points),
            None => spent_in.push((at, u32::from(points))),
        }
    }
    for &(at, spent) in &spent_in {
        let points = points_of(at).unwrap_or(0);
        if spent > u32::from(points) {
            return Err(SetRankError::OverPoints { tree: at, spent, points });
        }
    }
    let own_spent = spent(own);
    if own_spent > u32::from(level) {
        return Err(SetRankError::Tree(SkillError::OverLevel { spent: own_spent, level }));
    }
    let all = merged(own, &in_trees(set, trees));
    tree.validate(u8::try_from(spent(&all)).unwrap_or(u8::MAX), &all)
        .map_err(SetRankError::Tree)
}

/// `own` and `set` (an account of `level`'s, its loadout having the set points of `trees`) made a
/// build again ([`validate`]) after either changed, the trees did (a set put on or taken off), or
/// the tree or the sets' table did, by taking ranks back and never adding any:
/// - a set rank of a tree no set gives points in goes, as one of a skill the tree lacks; a tree's
///   set ranks over its points come back from its deepest row first (then the higher id);
/// - the own ranks and the set ranks in effect are settled as one build is
///   ([`SkillsTree::settle`]), a skill's set ranks on top of its own: a skill over its levels loses
///   its set ranks first, a skill that goes loses both. An own rank taken back is a free point again.
///
/// The set ranks out of effect stay as they are: they settle with the set back.
pub fn settle(
    tree: &SkillsTree,
    level: u8,
    own: &[(u16, u8)],
    set: &[(u16, u8)],
    trees: &[u16],
    points_of: impl Fn(u16) -> Option<u8>,
) -> (Ranks, Ranks) {
    let mut kept: Ranks = Vec::new();
    for &(id, points) in set {
        let fits = points > 0
            && points_of(tree_of(id)).is_some()
            && !kept.iter().any(|&(other, _)| other == id)
            && tree.skill(id).is_some();
        if fits {
            kept.push((id, points));
        }
    }
    // Deepest row first, then the higher id.
    let depth = |id: u16| tree.skill(id).map_or(0, |skill| skill.branch_points);
    kept.sort_by_key(|&(id, _)| std::cmp::Reverse((depth(id), id)));
    for at in trees_of(&kept) {
        let points = u32::from(points_of(at).unwrap_or(0));
        let mut spent = spent(&in_trees(&kept, &[at]));
        for (_, held) in kept.iter_mut().filter(|(id, _)| tree_of(*id) == at) {
            let back = u32::from(*held).min(spent.saturating_sub(points));
            *held -= back as u8;
            spent -= back;
        }
    }
    kept.retain(|&(_, points)| points > 0);
    kept.sort_unstable();
    // The build may spend the level and the set's points: one spending more is left as it is.
    let effect = in_trees(&kept, trees);
    let may_spend = u8::try_from(u32::from(level) + spent(&effect)).unwrap_or(u8::MAX);
    let all = tree.settle(may_spend, &merged(own, &effect));
    let held = |ranks: &[(u16, u8)], id: u16| ranks.iter().find(|&&(other, _)| other == id).map_or(0, |&(_, points)| points);
    let own: Ranks = own
        .iter()
        .map(|&(id, points)| (id, points.min(held(&all, id))))
        .filter(|&(_, points)| points > 0)
        .collect();
    let set = kept
        .into_iter()
        .map(|(id, points)| match trees.contains(&tree_of(id)) {
            true => (id, points.min(held(&all, id).saturating_sub(held(&own, id)))),
            false => (id, points),
        })
        .filter(|&(_, points)| points > 0)
        .collect();
    (own, set)
}
