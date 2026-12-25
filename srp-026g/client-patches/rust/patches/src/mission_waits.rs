//! Patch 612: a friend of a mission who waits by a player's word has two bars over their name
//! (`docs/notes/mission_panel.md`). The hud movie reads the match server's lines, so it says over whom:
//! `ExternalInterface.call("srp_mission_waits", ...)`, with the friend's place in the match, or no value for
//! nobody. The player icons movie, which draws the names, is told a change (`root.mission_waits`). Presentation
//! only.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::this_match::{ThisMatch, Told};
use crate::vostok::types::Place;
use crate::vostok::{Context, Flow, GameCell, GameWorldUi, HudCall, MissionWaitsOnHudCallExit, NoExit};

/// The hud movie's call that says over whom the bars stand.
const SAY: &[u8] = b"srp_mission_waits";
/// The icons movie's function, with the same values.
const SHOW: &CStr = c"root.mission_waits";

/// Over whom the bars stand: a player's place in the match, or nobody.
type Over = Option<Place>;

/// From the hud movie's call: its value, when it has one.
fn over(value: Option<f64>) -> Option<Over> {
    match value {
        None => Some(None),
        Some(place) => Place::new(place as u32).map(Some),
    }
}

/// Kept for one match: the next one's movies say and are told anew.
#[derive(Clone, Copy)]
struct State {
    said: ThisMatch<Over>,
    /// What the icons movie was told last.
    told: Told<Over>,
}

static STATE: GameCell<State> = GameCell::new(State { said: ThisMatch::NONE, told: ThisMatch::NONE });

/// Every call of the hud movie: the bars'.
pub fn on_hud_call(ctx: &mut Context<'_>) -> Flow<MissionWaitsOnHudCallExit> {
    let Some(call) = HudCall::at(ctx) else { return Flow::Continue };
    if call.method().to_bytes() != SAY {
        return Flow::Continue;
    }
    if let Some(said) = over(call.number_argument(0)) {
        let said = ThisMatch::now(call.thread(), said);
        STATE.update(call.thread(), |state| State { said, ..state });
    }
    Flow::Exit(MissionWaitsOnHudCallExit::Done)
}

/// Every frame: the icons movie is told a change.
pub fn on_update_icons(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let state = STATE.get(thread);
    let said = state.said.of(thread).flatten();
    if said.is_none() && !matches!(state.told.of(thread), Some((_, Some(_)))) {
        return Flow::Continue;
    }
    let Some(ui) = GameWorldUi::at_update_icons(ctx) else { return Flow::Continue };
    let Some(movie) = ui.icons_movie() else { return Flow::Continue };
    if state.told.to(thread, movie.id()) == Some(said) {
        return Flow::Continue;
    }
    let taken = match said {
        Some(place) => movie.invoke_uints(SHOW, &[u32::from(place.get())]),
        None => movie.invoke_uints(SHOW, &[]),
    };
    if taken {
        STATE.set(thread, State { told: Told::now(thread, (movie.id(), said)), ..state });
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bars_are_over_a_place_of_the_match_or_nobody() {
        assert_eq!(over(None), Some(None));
        assert_eq!(over(Some(3.0)), Place::new(3).map(Some));
        assert_eq!(over(Some(20.0)), None, "no such place");
    }
}
