//! What happens to the bar, and what it wants done then.
use super::super::action::Action as LobbyAction;
use super::super::ids::Silver;
use super::super::rooms;
use super::super::shell::message::Subsystem;
use super::message::Message;
use std::num::NonZeroU32;

/// A window a tab opens, one at a time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Window {
    Character,
    Inventory,
    Shop,
    Clan,
    Players,
    Missions,
}

impl Window {
    /// By which the game locks it, and is told that it opened.
    pub fn subsystem(self) -> Subsystem {
        match self {
            Self::Character => Subsystem::Skills,
            Self::Inventory => Subsystem::Inventory,
            Self::Shop => Subsystem::Shop,
            Self::Clan => Subsystem::Clan,
            Self::Players => Subsystem::Players,
            Self::Missions => Subsystem::Missions,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tab {
    Window(Window),
    /// The rooms keep their window themselves.
    Rooms,
}

impl Tab {
    /// From the left.
    pub const ALL: [Self; 7] = [
        Self::Window(Window::Character),
        Self::Window(Window::Inventory),
        Self::Window(Window::Shop),
        Self::Window(Window::Clan),
        Self::Rooms,
        Self::Window(Window::Players),
        Self::Window(Window::Missions),
    ];
}

/// What is done only after a yes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Question {
    Exit,
    KnowledgeBase,
    ReplayLink,
}

impl Question {
    pub fn text(self) -> &'static str {
        match self {
            Self::Exit => "game_exit_message",
            Self::KnowledgeBase => "go_to_knowledge_base_message",
            Self::ReplayLink => "go_to_video_tutorial_message",
        }
    }

    pub fn yes(self) -> &'static str {
        match self {
            Self::Exit => "yes",
            Self::KnowledgeBase | Self::ReplayLink => "btn_go_to_online_store",
        }
    }

    pub fn no(self) -> &'static str {
        match self {
            Self::Exit => "no",
            Self::KnowledgeBase | Self::ReplayLink => "cancel",
        }
    }
}

/// What the player did. Any may come at any time: what cannot be done then
/// does nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Input {
    Play,
    /// Enter, with nothing over the lobby that takes it: no message, menu,
    /// results or text box, and none of the windows the bar does not know.
    PlayKey,
    /// A tab, the window's key, or the faction's emblem for the missions. It
    /// opens the window, and closes it when it is the open one.
    Tab(Tab),
    /// The open window's cross, or Esc. The rooms' is `rooms::Input::Hide`.
    CloseWindow,
    /// The name.
    ChangeName,
    Settings,
    /// The button of what is asked first.
    Ask(Question),
    /// Yes to `Action::Ask`.
    Confirmed(Question),
    /// The cross of the replay's link.
    HideReplayLink,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Event {
    Told(Message),
    /// `shell::message::Message::Allow`.
    Allow {
        subsystem: Subsystem,
        allowed: bool,
    },
    /// `shell::message::Message::Close`.
    Close(Subsystem),
    /// `dialogs::message::Message::NameCost`.
    NameCost(Silver),
    /// Whether something done to the gear waits for the server's answer.
    Unanswered(bool),
    /// Goods a faction's new rank unlocked and the player has not seen in
    /// the shop, which counts them.
    NewGoods(Option<NonZeroU32>),
    /// `rooms::event::Action::Opened`: it takes the place of any window.
    RoomsOpened,
    /// `matchmaking::event::Action::Found`.
    MatchFound,
    /// Another part leads to this window: the shop from the missions, the
    /// character from a new level.
    Lead(Window),
    Input(Input),
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Action {
    /// Asked of the game.
    Call(LobbyAction),
    Rooms(rooms::event::Input),
    /// On top of the lobby. What the player opens or closes ends the results
    /// too.
    Open(Window),
    Close(Window),
    /// The dialog that changes the name, for this price.
    ChangeName(Silver),
    Ask(Question),
}
