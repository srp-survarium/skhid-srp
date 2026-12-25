//! Patch 612: a mission's named friends in the world (`docs/notes/mission_panel.md`). Their name tag is the
//! panel's, and two bars stand over the name of the one who waits by a player's word. The hud movie reads the
//! match server's lines, so it says who they are: `ExternalInterface.call("srp_mission_friends", ...)`, with a
//! bit for each named friend's place in the match, and after it the place of the one who waits, when one does.
//! The player icons movie, which draws the names, is told a change (`root.mission_friends`). Presentation only.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::this_match::{ThisMatch, Told};
use crate::vostok::types::Place;
use crate::vostok::{Context, Flow, GameCell, GameWorldUi, HudCall, MissionFriendsOnHudCallExit, NoExit};

/// The hud movie's call that says who the friends are.
const SAY: &[u8] = b"srp_mission_friends";
/// The icons movie's function, with the same values.
const SHOW: &CStr = c"root.mission_friends";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Friends {
    /// The named friends: a bit for each place in the match.
    named: u32,
    /// Over whom the bars stand.
    waits: Option<Place>,
}

impl Friends {
    const NOBODY: Friends = Friends { named: 0, waits: None };

    /// From the values of the hud movie's call.
    fn of(named: Option<f64>, waits: Option<f64>) -> Option<Friends> {
        let named = named.map(|named| named as u32).filter(|named| named >> Place::COUNT == 0)?;
        let waits = match waits {
            None => None,
            Some(place) => Some(Place::new(place as u32)?),
        };
        Some(Friends { named, waits })
    }
}

/// Kept for one match: the next one's movies say and are told anew.
#[derive(Clone, Copy)]
struct State {
    said: ThisMatch<Friends>,
    /// What the icons movie was told last.
    told: Told<Friends>,
}

static STATE: GameCell<State> = GameCell::new(State { said: ThisMatch::NONE, told: ThisMatch::NONE });

/// Every call of the hud movie: the friends'.
pub fn on_hud_call(ctx: &mut Context<'_>) -> Flow<MissionFriendsOnHudCallExit> {
    let Some(call) = HudCall::at(ctx) else { return Flow::Continue };
    if call.method().to_bytes() != SAY {
        return Flow::Continue;
    }
    if let Some(said) = Friends::of(call.number_argument(0), call.number_argument(1)) {
        let said = ThisMatch::now(call.thread(), said);
        STATE.update(call.thread(), |state| State { said, ..state });
    }
    Flow::Exit(MissionFriendsOnHudCallExit::Done)
}

/// Every frame: the icons movie is told a change.
pub fn on_update_icons(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let state = STATE.get(thread);
    let said = state.said.of(thread).unwrap_or(Friends::NOBODY);
    if said == Friends::NOBODY && state.told.of(thread).is_none_or(|(_, told)| told == Friends::NOBODY) {
        return Flow::Continue;
    }
    let Some(ui) = GameWorldUi::at_update_icons(ctx) else { return Flow::Continue };
    let Some(movie) = ui.icons_movie() else { return Flow::Continue };
    if state.told.to(thread, movie.id()) == Some(said) {
        return Flow::Continue;
    }
    let taken = match said.waits {
        Some(place) => movie.invoke_uints(SHOW, &[said.named, u32::from(place.get())]),
        None => movie.invoke_uints(SHOW, &[said.named]),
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
    fn the_friends_are_places_of_the_match() {
        assert_eq!(Friends::of(Some(0.0), None), Some(Friends::NOBODY));
        assert_eq!(Friends::of(Some(8.0), Some(3.0)), Some(Friends { named: 8, waits: Place::new(3) }));
        assert_eq!(Friends::of(Some(f64::from(1u32 << 20)), None), None, "no such place");
        assert_eq!(Friends::of(Some(8.0), Some(20.0)), None, "no such place");
        assert_eq!(Friends::of(None, None), None);
    }
}
