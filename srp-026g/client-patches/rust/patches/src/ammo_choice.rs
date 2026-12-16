//! Patch 397. Equip defaults use this kit's level. Leave the ammo dialog,
//! stock ownership, clip count and the two weapons' bag split to the game.
#![forbid(unsafe_code)]

use crate::vostok::{Context, Flow, NoExit, Reg};
use crate::vostok::ammo_choice::{self, Candidate, Place};

/// Lower ranks win. Levels in the data are 0..15. Every fitting level
/// ranks before every higher one. If none fit, use the lowest available
/// as before. Ties keep the game's first stack. Its initial rank is 100.
fn rank(candidate: Candidate) -> u32 {
    match candidate {
        Candidate::Short => 100,
        Candidate::Available { kit, ammo } => u32::from(kit.checked_sub(ammo).unwrap_or(ammo)),
    }
}

fn choose(ctx: &mut Context<'_>, place: Place) -> Flow<NoExit> {
    let Some(candidate) = ammo_choice::candidate(ctx, place) else { return Flow::Continue };
    ctx.set_reg(Reg::Edi, rank(candidate));
    Flow::Skip
}

pub fn on_primary(ctx: &mut Context<'_>) -> Flow<NoExit> {
    choose(ctx, Place::Primary)
}

pub fn on_secondary(ctx: &mut Context<'_>) -> Flow<NoExit> {
    choose(ctx, Place::Secondary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highest_fitting_level_in_either_order() {
        for levels in [[2, 1, 3], [3, 2, 1]] {
            let choose = |kit| levels.into_iter().min_by_key(|&ammo| rank(Candidate::Available { kit, ammo }));
            assert_eq!(choose(3), Some(3));
            assert_eq!(choose(2), Some(2));
            assert_eq!(choose(4), Some(3));
            assert_eq!(choose(0), Some(1));
        }
        assert_eq!(rank(Candidate::Short), 100);
    }
}
