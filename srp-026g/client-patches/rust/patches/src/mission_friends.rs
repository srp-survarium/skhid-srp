//! Patch 612: a mission's named people in the world (`docs/notes/mission_panel.md`). Their name tag is the
//! panel's, in light blue for one who is neither enemy nor mate, and two bars stand over the name of a friend who
//! waits by a player's word. The hud movie reads the match server's lines, so it says who they are:
//! `ExternalInterface.call("srp_mission_friends", ...)`, with a bit for each named friend's place in the match, a
//! bit for each named neutral's, one for each friend left behind and for each near (whose names may stand), and then
//! the place of the friend who waits, when one does. The player icons movie,
//! which draws the names, is told a change (`root.mission_friends`). The game marks no man of another team who is
//! not spotted, so a neutral's marker is let through as a mate's is. Presentation only.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::this_match::{ThisMatch, Told};
use crate::vostok::types::Place;
use crate::vostok::world::GameWorld;
use crate::vostok::{
    Context, Flow, GameCell, GameWorldUi, HudCall, MissionFriendsOnHudCallExit, MissionFriendsOnNameMarkerExit,
    NoExit,
};

/// The hud movie's call that says who the friends are.
const SAY: &[u8] = b"srp_mission_friends";
/// The icons movie's function, with the same values.
const SHOW: &CStr = c"root.mission_friends";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Friends {
    /// The named friends: a bit for each place in the match.
    named: u32,
    /// The named people who are neither enemy nor mate, the same way.
    neutral: u32,
    /// Of the friends, those left behind, and those near.
    behind: u32,
    near: u32,
    /// Over whom the bars stand.
    waits: Option<Place>,
}

impl Friends {
    const NOBODY: Friends = Friends { named: 0, neutral: 0, behind: 0, near: 0, waits: None };

    /// From the values of the hud movie's call.
    fn of(mut value: impl FnMut(u32) -> Option<f64>) -> Option<Friends> {
        let mut places = |index| value(index).map(|bits| bits as u32).filter(|bits| bits >> Place::COUNT == 0);
        let [named, neutral, behind, near] = [places(0)?, places(1)?, places(2)?, places(3)?];
        let waits = match value(4) {
            None => None,
            Some(place) => Some(Place::new(place as u32)?),
        };
        Some(Friends { named, neutral, behind, near, waits })
    }
}

/// Whether the game puts on the marker of the player at this place though he is of another team and not spotted.
fn marked_as_a_mate(said: Friends, place: Place) -> bool {
    said.neutral & (1 << place.index()) != 0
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
    if let Some(said) = Friends::of(|index| call.number_argument(index)) {
        let said = ThisMatch::now(call.thread(), said);
        STATE.update(call.thread(), |state| State { said, ..state });
    }
    Flow::Exit(MissionFriendsOnHudCallExit::Done)
}

/// render_name at its test of a man of another team: a named neutral's marker goes on.
pub fn on_name_marker(ctx: &mut Context<'_>) -> Flow<MissionFriendsOnNameMarkerExit> {
    let said = STATE.get(ctx.thread()).said.of(ctx.thread()).unwrap_or(Friends::NOBODY);
    if said.neutral != 0 && GameWorld::place_at_name_enemy(ctx).is_some_and(|place| marked_as_a_mate(said, place)) {
        return Flow::Exit(MissionFriendsOnNameMarkerExit::Shown);
    }
    Flow::Continue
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
    let [named, neutral, behind, near] = [said.named, said.neutral, said.behind, said.near];
    let taken = match said.waits {
        Some(place) => movie.invoke_uints(SHOW, &[named, neutral, behind, near, u32::from(place.get())]),
        None => movie.invoke_uints(SHOW, &[named, neutral, behind, near]),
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
        let of = |values: &[f64]| Friends::of(|index| values.get(index as usize).copied());
        let told = Friends { named: 8, neutral: 32, behind: 8, near: 0, waits: Place::new(3) };
        let no_such = f64::from(1u32 << 20);
        assert_eq!(of(&[0.0; 4]), Some(Friends::NOBODY));
        assert_eq!(of(&[8.0, 32.0, 8.0, 0.0, 3.0]), Some(told));
        for index in 0..4 {
            let mut values = [0.0; 4];
            values[index] = no_such;
            assert_eq!(of(&values), None, "no such place");
        }
        assert_eq!(of(&[8.0, 0.0, 0.0, 0.0, 20.0]), None, "no such place");
        assert_eq!(of(&[]), None);
        assert_eq!(of(&[8.0, 0.0, 0.0]), None);
    }

    #[test]
    fn only_a_neutral_is_marked_though_not_spotted() {
        let said = Friends { named: 1 << 3, neutral: 1 << 5, ..Friends::NOBODY };
        let marked = |place| marked_as_a_mate(said, Place::new(place).expect("a place of the match"));
        assert!(marked(5));
        assert!(!marked(3), "a friend is a mate already");
        assert!(!marked(4));
    }
}
