//! weapon_core::selected_animations (0x2E10B0) at `weapon_animations.recoil_test`:
//! the stand state's movement, which decides whether the recoil expression
//! (0x2E1210) joins the player's animations.

use super::context::Context;
use crate::raw;

/// The stand state's movements (player_logic_state's movement id, its
/// constructors 0x2FABB0..0x2FADCC): the site is reached for the stand state
/// alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandMove {
    OnSite,
    Run,
    Sprint,
    Jump,
}

impl StandMove {
    fn parse(id: u32) -> Option<StandMove> {
        match id {
            0 => Some(StandMove::OnSite),
            2 => Some(StandMove::Run),
            3 => Some(StandMove::Sprint),
            4 => Some(StandMove::Jump),
            _ => None,
        }
    }

    /// The movement the game tests at the site; None for an id no stand
    /// state has.
    pub fn at_recoil_test(ctx: &Context<'_>) -> Option<StandMove> {
        // SAFETY: the context is this site's: ESP selected_animations' own
        // frame, whose +10h holds the movement id it copied at 0x2E10DD and
        // reads at the site.
        let id = unsafe { *raw::site::weapon_animations_recoil_test::frame(ctx)?.stand_move() };
        StandMove::parse(id)
    }
}
