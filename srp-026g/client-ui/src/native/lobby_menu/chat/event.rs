//! What happens to the chat, and what it wants done then.
use super::super::player_menu::Who;
use super::action;
use super::line::Name;
use super::message::Message;
use super::tab::{Place, TalkId};
use ui_model::rooms::Key;

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Event {
    Game(Message),
    /// The rooms' `Action::ChatOpened`: the player is in this room now, or
    /// back in it from a match. Its last lines come after.
    RoomEntered(Key),
    /// The rooms' `Action::ChatClosed`.
    RoomLeft,
    /// What the game says to an `action::Action::Say`, before anything else
    /// happens to the chat.
    Answered(Answer),
    Input(Input),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Answer {
    Taken,
    /// The line had no letter, or came too soon after others: of that the
    /// game tells itself, on the system channel.
    Refused,
}

/// Where a tab's window was as the button went down on the tab. What is
/// drawn over a window is known to the picture alone, and by the click the
/// window can have moved.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Seen {
    Hidden,
    /// Another thing is over a part of it.
    Covered,
    OnTop,
}

/// What of a window has the focus.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Part {
    /// No text of it: its edge was pressed.
    Frame,
    /// Its lines, to copy of them.
    Lines,
    Input,
}

/// What the player did.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Input {
    /// A tab of the bottom bar clicked.
    Tab(Place, Seen),
    /// Hide, in its window.
    Hide(Place),
    /// The cross of a talk.
    Close(TalkId),
    /// The focus is in this window now.
    Focus(Place, Part),
    /// The focus went from the chat to another part of the lobby, or to
    /// nothing.
    Leave,
    /// Its input holds this now.
    Typed(Place, String),
    /// The arrow beside its input. Enter is the game's `Message::Send`.
    Send(Place),
    /// The left button on a name in its lines.
    Address(Place, Name),
    /// The right one.
    Menu(Place, Name),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    /// A call of the game. `Say` is answered: `Event::Answered`.
    Call(action::Action),
    /// `Sound::ChatLine`: a line of a talk that has not the focus.
    Alert,
    /// A tab more, its window hidden.
    Added(Place),
    Removed(Place),
    /// Its window is up, on top of the lobby and at its last line.
    Opened(Place),
    /// It was up, and is on top now.
    Raised(Place),
    Hidden(Place),
    /// Its last line is new. When there were `KEPT` before, the first is
    /// gone.
    Line(Place),
    /// Its input shows what it holds now, the caret at the end.
    Write(Place),
    /// The focus goes into its input.
    Type(Place),
    /// The focus is in no window of the chat's any more.
    Release,
    Menu(Who),
}
