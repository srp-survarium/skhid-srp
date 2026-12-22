//! An account's skill builds (`docs/notes/skill-loadouts.md`): [`SKILL_BUILDS`] sets of skill
//! ranks, each spent from the account's level on its own, and the build each loadout (kit preset,
//! [`super::presets`]) carries. The active loadout's build is the skills in effect
//! ([`super::account::Account::skills`]); this type keeps the data, the account keeps the kits
//! held to it.

use survarium::v026g::skills::{BuildId, SKILL_BUILDS};

use super::presets::PRESETS;

/// `(skill id, points)`, only skills with points, sorted by id.
pub type Ranks = Vec<(u16, u8)>;

/// The builds and each loadout's pick: one owner for all five picks, the active loadout's too
/// (its kits are the preset, with no snapshot to carry one).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SkillBuilds {
    builds: [Ranks; SKILL_BUILDS],
    /// By build: the ranks it bought with armour sets' skill points (`set-skill-points.md`), in the
    /// trees of sets that give them; in effect in every kit of a loadout one of whose kits wears such a set whole
    /// (`Account::loadout_ranks`). Kept valid beside the build's own ranks by the account
    /// (`Account::change_build`, `survarium::v026g::set_skill_points`).
    set_ranks: [Ranks; SKILL_BUILDS],
    /// By loadout, loadout 1 first.
    picks: [BuildId; PRESETS],
    /// By build: the skill whose icon names it in the skills window (the player's pick, a skill
    /// of the tree when picked); none: its most-ranked skill's (the movie's).
    icons: [Option<u16>; SKILL_BUILDS],
}

/// Loadout `number` (1 to [`PRESETS`]) as a place; a number out of range is the first loadout's
/// (the account's active loadout is made whole at load, `presets::settle`).
fn loadout(number: u8) -> usize {
    usize::from(number)
        .checked_sub(1)
        .filter(|&index| index < PRESETS)
        .unwrap_or(0)
}

impl SkillBuilds {
    /// `ranks` as build 1, carried by every loadout: an account of before the builds, a new one.
    pub fn single(ranks: Ranks) -> SkillBuilds {
        let mut builds = SkillBuilds::default();
        builds.builds[BuildId::FIRST.index()] = ranks;
        builds
    }

    pub fn build(&self, build: BuildId) -> &[(u16, u8)] {
        &self.builds[build.index()]
    }

    /// The ranks of `build` to replace as they are: loading, and the account's own changes
    /// (`Account::change_build`, which holds the kits to them).
    pub(crate) fn build_mut(&mut self, build: BuildId) -> &mut Ranks {
        &mut self.builds[build.index()]
    }

    /// The ranks `build` bought with sets' skill points.
    pub fn set_ranks(&self, build: BuildId) -> &[(u16, u8)] {
        &self.set_ranks[build.index()]
    }

    /// The set ranks of `build` to replace as they are: loading, and the account's own changes
    /// (`Account::change_build`, which settles them on the build's own ranks).
    pub(crate) fn set_ranks_mut(&mut self, build: BuildId) -> &mut Ranks {
        &mut self.set_ranks[build.index()]
    }

    /// The build loadout `number` carries.
    pub fn pick(&self, number: u8) -> BuildId {
        self.picks[loadout(number)]
    }

    /// Loadout `number` carries `build` from now on; the account holds its kits to it
    /// (`Account::choose_build`).
    pub(crate) fn set_pick(&mut self, number: u8, build: BuildId) {
        self.picks[loadout(number)] = build;
    }

    /// The skill whose icon names `build`; none chosen.
    pub fn icon(&self, build: BuildId) -> Option<u16> {
        self.icons[build.index()]
    }

    /// `build` is named by `skill`'s icon from now on (none: its most-ranked skill's): a skill
    /// of the tree, checked by the caller (`presets::choose_skill_icon`) or loaded as kept.
    pub(crate) fn set_icon(&mut self, build: BuildId, skill: Option<u16>) {
        self.icons[build.index()] = skill;
    }

    /// Every build with its ranks, build 1 first.
    pub fn iter(&self) -> impl Iterator<Item = (BuildId, &[(u16, u8)])> {
        BuildId::ALL.into_iter().map(|build| (build, self.build(build)))
    }

    /// The points `build` spends.
    pub fn spent(&self, build: BuildId) -> u32 {
        self.build(build).iter().map(|&(_, points)| u32::from(points)).sum()
    }

    /// The most points any build spends: the level an account may not go under.
    pub fn most_spent(&self) -> u32 {
        BuildId::ALL.into_iter().map(|build| self.spent(build)).max().unwrap_or(0)
    }

    /// The loadouts (1 to [`PRESETS`]) that carry `build`.
    pub fn loadouts_of(&self, build: BuildId) -> impl Iterator<Item = u8> + '_ {
        (1..=PRESETS as u8).filter(move |&number| self.pick(number) == build)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_of_one_set_has_it_as_build_one_in_every_loadout() {
        let builds = SkillBuilds::single(vec![(101, 5), (102, 2)]);
        for number in 1..=PRESETS as u8 {
            assert_eq!(builds.pick(number), BuildId::FIRST);
        }
        assert_eq!(builds.build(BuildId::FIRST), [(101, 5), (102, 2)]);
        for build in &BuildId::ALL[1..] {
            assert!(builds.build(*build).is_empty());
        }
        assert_eq!(builds.loadouts_of(BuildId::FIRST).collect::<Vec<_>>(), [1, 2, 3, 4, 5]);
        assert_eq!(builds.most_spent(), 7);
    }

    #[test]
    fn each_loadout_picks_its_own_build() {
        let mut builds = SkillBuilds::single(vec![(101, 2)]);
        let second = BuildId::ALL[1];
        *builds.build_mut(second) = vec![(201, 5), (204, 4)];
        builds.set_pick(3, second);
        builds.set_pick(5, second);
        assert_eq!(builds.pick(3), second);
        assert_eq!(builds.pick(1), BuildId::FIRST);
        assert_eq!(builds.loadouts_of(second).collect::<Vec<_>>(), [3, 5]);
        assert_eq!(builds.spent(second), 9);
        assert_eq!(builds.most_spent(), 9);
        // A loadout number out of range is the first loadout's.
        assert_eq!(builds.pick(0), BuildId::FIRST);
        assert_eq!(builds.pick(9), BuildId::FIRST);
    }
}
