//! Patch 647: a friend in whom the player's eye is, is not drawn for that player (`keep_apart::eye`; docs/notes/
//! client_patch.md, "A friend the eye is in"). Two of one side pass through each other, and the camera then showed
//! the inside of the other. His body keeps its shadow, his gun is taken from the scene with it
//! ([`hides`], patch 85's hook), and so is the thing of patch 626 in his hand. The case in both his hands is left to
//! its shadow as his body is. Only in a mission, and not while a scene's camera draws. Presentation only.
#![forbid(unsafe_code)]

use crate::this_match::ThisMatch;
use crate::vostok::types::Place;
use crate::vostok::{Context, Flow, GameCell, GameWorldUi, NoExit, Thread};

/// The places whose men are hidden now, a bit each.
static HIDDEN: GameCell<ThisMatch<u32>> = GameCell::new(ThisMatch::NONE);

/// Whether a case was hidden in this match: whoever holds it after is told that it is drawn.
static CASE_HIDDEN: GameCell<ThisMatch<bool>> = GameCell::new(ThisMatch::NONE);

fn hidden(thread: &Thread) -> u32 {
    HIDDEN.get(thread).of(thread).unwrap_or(0)
}

/// Whether the man at `place` is not drawn: so is what he holds.
pub(crate) fn hides(thread: &Thread, place: u8) -> bool {
    usize::from(place) < Place::COUNT && hidden(thread) & (1 << place) != 0
}

/// Every frame: each friend is shown or hidden by where the eye is.
pub fn on_update_icons(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let before = hidden(thread);
    if !crate::mission_rule::running(thread) && before == 0 {
        return Flow::Continue;
    }
    let Some(ui) = GameWorldUi::at_update_icons(ctx) else { return Flow::Continue };
    let Some(world) = ui.game_world(thread) else { return Flow::Continue };
    let Some(client) = world.network_client() else { return Flow::Continue };
    let Some(viewed) = ui.viewed_place() else { return Flow::Continue };
    // A scene's camera shows its people however near they stand, and whoever plays among them.
    let eye = client
        .player(u32::from(viewed.get()))
        .filter(|_| !crate::mission_scene::takes_camera(thread))
        .and_then(|viewer| viewer.camera_eye());
    let mut now = 0;
    let mut case_was_hidden = CASE_HIDDEN.get(thread).of(thread).unwrap_or(false);
    for place in (0..client.places()).filter_map(Place::new) {
        let number = u32::from(place.get());
        let Some(player) = client.player(number).filter(|player| player.inserted()) else { continue };
        let was = before & (1 << place.get()) != 0;
        // A dead man is the ragdoll's, and the eye's own body is the game's.
        let is = place != viewed
            && client.are_mates(place, viewed)
            && player.alive()
            && eye.is_some_and(|eye| keep_apart::eye::hides(eye, player.feet(), was));
        if is {
            now |= 1 << place.get();
        }
        // While he is hidden he is told so every frame: the game may give him a new body.
        if is || was {
            player.draws_body(!is);
        }
        if is {
            case_was_hidden |= player.draws_case(false);
        } else if case_was_hidden {
            player.draws_case(true);
        }
    }
    CASE_HIDDEN.set(thread, ThisMatch::now(thread, case_was_hidden));
    HIDDEN.set(thread, ThisMatch::now(thread, now));
    Flow::Continue
}
