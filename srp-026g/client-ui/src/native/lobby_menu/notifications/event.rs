//! What happens to the notifications, and what they want done then.
use super::super::action::Sound;
use super::super::ids::MatchId;
use super::action;
use super::message::Message;
use super::notice::{LineId, NewLevel, NewRank, PastMatch};

/// What the player did. Any may come at any time: what cannot be done then
/// does nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Input {
    /// A popup or a line of History, but not a button on it.
    Press(LineId),
    /// A popup's cross.
    Dismiss(LineId),
    /// A press anywhere but on a popup. It is also of what it is on.
    PressElsewhere,
    /// The bottom bar's button.
    History,
    /// Esc, a press outside History, another window or size
    /// (`docs/notes/transient-windows.md`).
    LeaveHistory,
    /// The button on a match's line in History.
    Watch(MatchId),
    /// The prompt's Download, or Enter in it.
    Accept,
    /// Its Close and Esc, and what closes every dialog.
    ClosePrompt,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Event {
    Told(Message),
    /// An item bought from its card came into the inventory, by its name.
    Bought(String),
    /// A match's report came.
    Match(PastMatch),
    /// The results are up: a match's, or a report of History.
    ResultsOpened,
    ResultsClosed,
    /// The popups that stay stand higher together than `popups::ROOM`. Only
    /// the picture knows how high a text is.
    Crowded,
    Input(Input),
    /// The movie's clock moved.
    Clock,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    /// A call of the game.
    Call(action::Action),
    Sound(Sound),
    /// The results with this match's report, which they keep.
    Report(MatchId),
    /// The dialog of a rank, once the shop knows what it unlocks.
    Rank(NewRank),
    /// The dialog of a level.
    Level(NewLevel),
    /// Over every window. The other transient windows close.
    HistoryOpened,
    HistoryClosed,
}
