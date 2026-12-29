use super::super::action::{Call, Few, rows};
use super::super::ids::{BranchId, SkillId};
use super::super::kits::loadouts::Build;
use super::super::ranking::LOADOUTS;

/// Ranks of one skill bought with one kind of points.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Ranks {
    pub skill: SkillId,
    pub ranks: u8,
    pub with: Points,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Points {
    Own,
    /// Of an armour set worn whole.
    Set,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    /// The build's whole set.
    Apply(Few<Ranks, 0, 255>),
    /// Takes a tree's points back, for nothing.
    Reset(BranchId),
    /// Both answered by the loadouts' list.
    Choose(Build),
    /// The icon that names a build, `None` for its highest skill's.
    Icon {
        build: Build,
        skill: Option<SkillId>,
    },
}

const ICONS: u32 = 2_090_100_000;

impl Action {
    pub fn call(&self) -> Call {
        match self {
            Self::Apply(ranks) => Call::new(
                "apply_skills",
                [rows(ranks.as_slice(), |entry| {
                    let id = match entry.with {
                        Points::Own => entry.skill.0,
                        Points::Set => 1000 + entry.skill.0,
                    };
                    [("id", id), ("value", entry.ranks.into())]
                })],
            ),
            // The second was the currency.
            Self::Reset(branch) => Call::new("reroll_ok_clicked", [branch.0.into(), 0u32.into()]),
            Self::Choose(build) => Call::ask(LOADOUTS + 50 + u32::from(build.number())),
            Self::Icon { build, skill } => Call::ask(
                ICONS + u32::from(build.number()) * 1000 + skill.map_or(0, |skill| skill.0),
            ),
        }
    }
}
