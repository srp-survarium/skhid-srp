//! Patch 397. The lobby's automatic fill has already checked compatibility.
//! Keep its two independent minima and its original tie break within a level.
#![forbid(unsafe_code)]

use crate::vostok::kit_ammo::{self, Slot};
use crate::vostok::{Context, Flow, KitAmmoOnPrimaryExit, KitAmmoOnSecondaryExit};

/// Public bands from equipment_level::EquipmentLevel in the server.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    One,
    Two,
    Three,
}

impl Level {
    pub(crate) fn from_grade(grade: u8) -> Self {
        match grade {
            0..=6 => Self::One,
            7..=10 => Self::Two,
            _ => Self::Three,
        }
    }

    /// Highest available level within the kit. When every choice raises
    /// the kit, take the smallest increase.
    fn preference(self, ammo: Self) -> u8 {
        use Level::*;
        match (self, ammo) {
            (One, One) | (Two, Two) | (Three, Three) => 0,
            (One, Two) | (Two, One) | (Three, Two) => 1,
            (One, Three) | (Two, Three) | (Three, One) => 2,
        }
    }
}

pub(crate) enum Candidate {
    Short,
    Owned { kit: Level, ammo: Level, grade: u8 },
}

fn select<E>(ctx: &mut Context<'_>, slot: Slot, ranked: E, skip: E) -> Flow<E> {
    match kit_ammo::candidate(ctx, slot) {
        None => Flow::Continue,
        Some(Candidate::Short) => Flow::Exit(skip),
        Some(Candidate::Owned { kit, ammo, grade }) => {
            // Native minima start at 100. Three bands of 32 preserve
            // the old item grade ordering and leave exact ties alone.
            kit_ammo::rank(ctx, kit.preference(ammo) * 32 + grade);
            Flow::Exit(ranked)
        }
    }
}

pub fn on_primary(ctx: &mut Context<'_>) -> Flow<KitAmmoOnPrimaryExit> {
    use KitAmmoOnPrimaryExit::*;
    select(ctx, Slot::Primary, Ranked, Skip)
}

pub fn on_secondary(ctx: &mut Context<'_>) -> Flow<KitAmmoOnSecondaryExit> {
    use KitAmmoOnSecondaryExit::*;
    select(ctx, Slot::Secondary, Ranked, Skip)
}

#[cfg(test)]
mod tests {
    use super::Level::{self, *};

    #[test]
    fn prefer_the_kit_then_lower_levels_before_raising_it() {
        for (grade, order) in [
            (0, [One, Two, Three]), (6, [One, Two, Three]),
            (7, [Two, One, Three]), (10, [Two, One, Three]),
            (11, [Three, Two, One]), (15, [Three, Two, One]),
        ] {
            let kit = Level::from_grade(grade);
            assert_eq!(order.map(|ammo| kit.preference(ammo)), [0, 1, 2]);
        }
    }
}
