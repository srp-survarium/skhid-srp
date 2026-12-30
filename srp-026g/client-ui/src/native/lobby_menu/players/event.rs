//! What happens to the Players window, and what it wants done then.
use super::super::player_menu::Who;
use super::action;
use super::message::{Message, Place};

/// A ranking.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Tab {
    #[default]
    Top,
    /// Those around the player.
    Mine,
}

impl Tab {
    pub const ALL: [Self; 2] = [Self::Top, Self::Mine];

    /// The key of its text.
    pub fn text(self) -> &'static str {
        match self {
            Self::Top => "top100",
            Self::Mine => "my_place",
        }
    }
}

/// What the player did. Any may come at any time: what cannot be done then
/// does nothing. A left press on a row does nothing at all.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Input {
    /// The window opened, by any way. `subsystem_activated` is the top bar's.
    Open,
    Close,
    Tab(Tab),
    /// This row of the list is now the first in sight.
    Scroll(u32),
    /// A right click on a row of the list.
    Menu(Place),
    /// And on the player's own place beside it.
    OwnMenu,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Event {
    Told(Message),
    /// The end of a sign-in, `kits::message::Mark::Reset`: nothing asked
    /// before it is answered any more.
    SignedIn,
    Input(Input),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    /// A call of the game.
    Call(action::Action),
    /// The list to this row, the first in sight.
    Scroll(u32),
    Menu(Who),
}
