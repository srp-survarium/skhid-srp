//! The ranks of a build.
use super::super::ids::SkillId;
use super::action::Points;
use std::collections::BTreeMap;

/// How a skill's ranks were bought.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) struct Paid {
    pub own: u8,
    /// The last of them, with an armour set's points.
    pub set: u8,
}

impl Paid {
    pub fn total(self) -> u32 {
        u32::from(self.own) + u32::from(self.set)
    }
}

/// By skill. One without a rank is not in it.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub(crate) struct Ranks(BTreeMap<SkillId, Paid>);

impl Ranks {
    pub fn new(
        own: impl IntoIterator<Item = (SkillId, u8)>,
        set: impl IntoIterator<Item = (SkillId, u8)>,
    ) -> Self {
        let mut ranks: BTreeMap<_, Paid> = BTreeMap::new();
        for (skill, count) in own {
            ranks.entry(skill).or_default().own = count;
        }
        for (skill, count) in set {
            ranks.entry(skill).or_default().set = count;
        }
        // The game names every skill of the trees.
        ranks.retain(|_, paid| paid.total() > 0);
        Self(ranks)
    }

    pub fn of(&self, skill: SkillId) -> Paid {
        self.0.get(&skill).copied().unwrap_or_default()
    }

    pub fn has(&self, skill: SkillId) -> bool {
        self.0.contains_key(&skill)
    }

    pub fn own_spent(&self) -> u32 {
        self.0.values().map(|paid| u32::from(paid.own)).sum()
    }

    pub fn skills(&self) -> impl Iterator<Item = (SkillId, Paid)> {
        self.0.iter().map(|(&skill, &paid)| (skill, paid))
    }

    /// With one more of a skill.
    pub fn and(&self, skill: SkillId, with: Points) -> Self {
        let mut ranks = self.clone();
        let paid = ranks.0.entry(skill).or_default();
        match with {
            Points::Own => paid.own += 1,
            Points::Set => paid.set += 1,
        }
        ranks
    }

    /// With one fewer, a set's first. `None` when the skill has none.
    pub fn less(&self, skill: SkillId) -> Option<Self> {
        let mut ranks = self.clone();
        let paid = ranks.0.get_mut(&skill)?;
        match paid {
            Paid { set: 1.., .. } => paid.set -= 1,
            Paid { set: 0, .. } => paid.own -= 1,
        }
        if paid.total() == 0 {
            ranks.0.remove(&skill);
        }
        Some(ranks)
    }
}
