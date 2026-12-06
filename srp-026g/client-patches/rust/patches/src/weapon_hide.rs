//! Patch 309: a weapon hidden while aimed leaves nothing in the scene
//! (`docs/notes/weapon-show.md`, "A weapon hidden while aimed";
//! client_patch.md section 3.60).
//!
//! weapon::on_hide (0x243FA0) takes a weapon's models out of the scene by
//! the weapon's aimed byte (+181Dh), and gets two cases of it wrong:
//!
//! - a red dot (no `hide_weapon_on_aim`) in first person: the aimed sight
//!   goes, the gun's body stays (0x243FE7 skips it for any optic; 0.10b
//!   skipped it for `hide_weapon_on_aim` alone);
//! - any optic out of first person (a third-person view, or the local
//!   player's weapon once the network client let its player go): the idle
//!   model, which is not in, is asked out, and the aimed sight stays, with
//!   the body under a red dot (0x2440C9).
//!
//! The world's scene is made once a run (game_world::load 0x1F8D5E) and a
//! match's unload takes no model out of it, so a model left in stays drawn
//! in every later match, where it was, and in the first-person pass (its
//! foreground byte): over every wall. A match that ends, or whose
//! connection is lost, while the player aims through a red dot hides the
//! weapon so (played, 2026-12-06).
//!
//! Here, at on_hide's entry, a weapon in one of those cases is first put
//! back to idle by the game's own remove_aimed_rifle_scope_from_scene;
//! on_hide then hides an idle weapon, which it does right. Drawing only:
//! nothing a match computes.

#![forbid(unsafe_code)]

use crate::vostok::log::{Piece, line};
use crate::vostok::weapon_hide::{self, AimedHide, Model, Optic, View};
use crate::vostok::{Context, Flow, NoExit};

/// What on_hide alone leaves in the scene of a weapon hidden while aimed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    Body,
    AimedSight,
    AimedSightAndBody,
}

/// on_hide's aimed branches (0x243FE0..0x2440F2): None where it is right
/// (a `hide_weapon_on_aim` optic in first person).
pub fn stock_leaves(view: View, optic: Optic) -> Option<Left> {
    match (view, optic) {
        (View::First, Optic::OverTheGun) => Some(Left::Body),
        (View::First, Optic::InsteadOfTheGun) => None,
        (View::Other, Optic::OverTheGun) => Some(Left::AimedSightAndBody),
        (View::Other, Optic::InsteadOfTheGun) => Some(Left::AimedSight),
    }
}

/// weapon::on_hide's entry (0x243FA0), after patch 78 gave back the models
/// it held.
pub fn on_hide(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(aimed) = AimedHide::at(ctx) else { return Flow::Continue };
    let Some(left) = stock_leaves(aimed.view, aimed.optic) else { return Flow::Continue };
    let left = match left {
        Left::Body => "its body",
        Left::AimedSight => "its aimed sight",
        Left::AimedSightAndBody => "its aimed sight and its body",
    };
    line(&[
        Piece::Text("weapon_hide: a weapon hidden while aimed: put back to idle first (the game's hide would leave "),
        Piece::Text(left),
        Piece::Text(" in the scene)"),
    ]);
    aimed.release();
    Flow::Continue
}

/// weapon_cook::delete_resource's entry (0x24B190): a weapon freed with a
/// model of its own in the scene is said (none should be: a line here is a
/// way into the scene's leftovers this patch does not know).
pub fn on_release(ctx: &mut Context<'_>) -> Flow<NoExit> {
    for model in weapon_hide::left_in_scene(ctx).into_iter().flatten() {
        let model = match model {
            Model::Body => "its body",
            Model::IdleSight => "its sight",
            Model::AimedSight => "its aimed sight",
        };
        line(&[Piece::Text("weapon_hide: a weapon freed with "), Piece::Text(model), Piece::Text(" still in the scene")]);
    }
    Flow::Continue
}
