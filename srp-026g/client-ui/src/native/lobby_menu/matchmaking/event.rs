//! What happens to the search and to the settings under Play, and what they
//! want done then.
use super::super::action::Action as LobbyAction;
use super::super::rooms;
use super::message::Message;

/// A line of the settings, from the top.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Row {
    Players,
    /// Our own, for a new room with bots.
    Bots,
    /// Never was, as `Training`: grey for good. So are the two boxes under
    /// the chosen one of `Players` and `ClanMatch`.
    Pve,
    ClanMatch,
    Training,
}

impl Row {
    pub const ALL: [Self; 5] = [
        Self::Players,
        Self::Bots,
        Self::Pve,
        Self::ClanMatch,
        Self::Training,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Players => "match_settings_checkbox_PVP",
            Self::Bots => "st_srp_pvb_title",
            Self::Pve => "match_settings_checkbox_PVE",
            Self::ClanMatch => "match_settings_clan_match",
            Self::Training => "match_settings_checkbox_training_match",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Players => "match_settings_checkbox_PVP_hint",
            Self::Bots => "st_srp_pvb_hint",
            Self::Pve => "match_settings_checkbox_PVE_hint",
            Self::ClanMatch => "match_settings_checkbox_clan_match_hint",
            Self::Training => "match_settings_checkbox_training_match_hint",
        }
    }
}

/// What the player did. Any may come at any time: what cannot be done then
/// does nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Input {
    /// The arrow beside Play opens the settings, and closes them.
    Arrow,
    /// A press outside the open settings, Esc, another window.
    Dismiss,
    Row(Row),
    /// Yes to `Action::AskToLeaveTeam`.
    LeaveTeam,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Event {
    Told(Message),
    /// The game told the squad or the player's clan.
    Company,
    /// `clan::message::Message::TeamJoined`.
    TeamJoined,
    /// The player left by the team's own window.
    TeamLeft,
    Input(Input),
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Action {
    /// Asked of the game.
    Call(LobbyAction),
    /// The match is found: the message that is up closes without an answer, a
    /// drag ends, and a hidden interface shows. The bar has an event for it.
    Found,
    Rooms(rooms::event::Input),
    /// The window of the clan's team.
    OpenTeam,
    CloseTeam,
    /// A question: `clan_window_close_message`, to the team's commander with
    /// `_commander` at the end, and `ok` and `cancel`.
    AskToLeaveTeam,
}
