//! A tab of the chat with its window: what it is of, its lines, and what is
//! typed in it.
use super::super::friends::message::{Friend, Presence};
use super::line::Line;
use crate::game::{self, TabId};
use crate::native::chat::Channel;
use std::collections::VecDeque;
use ui_model::rooms::Key;

/// The lines a window keeps.
pub(crate) const KEPT: usize = 180;
/// The most an input takes.
pub(crate) const LETTERS: usize = 120;

/// The game counts its talks from six, and takes no number again.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct TalkId(u32);

impl TalkId {
    const FIRST: u32 = 6;

    pub fn of(tab: TabId) -> Option<Self> {
        (Self::FIRST..Place::ROOM)
            .contains(&tab.0)
            .then_some(Self(tab.0))
    }

    pub fn tab(self) -> TabId {
        TabId(self.0)
    }
}

/// Which tab, in the order of the bottom bar: by the game's numbers, and the
/// room's right after the general one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Place {
    Squad,
    General,
    Room,
    Clan,
    ClanTeam,
    Talk(TalkId),
}

impl Place {
    /// Ours, far above the game's.
    const ROOM: u32 = 1_000_000;

    /// The tab the game means. It has none for the room's, and never names
    /// the match's two (3 and 4) to the lobby.
    pub fn of(tab: TabId) -> Option<Self> {
        match tab.0 {
            0 => Some(Self::Squad),
            1 => Some(Self::General),
            2 => Some(Self::Clan),
            5 => Some(Self::ClanTeam),
            _ => TalkId::of(tab).map(Self::Talk),
        }
    }

    pub fn tab(self) -> TabId {
        match self {
            Self::Squad => TabId(0),
            Self::General => TabId(1),
            Self::Room => TabId(Self::ROOM),
            Self::Clan => TabId(2),
            Self::ClanTeam => TabId(5),
            Self::Talk(talk) => talk.tab(),
        }
    }

    /// Where a line is shown. `None` for a match's, which can come late.
    pub fn showing(channel: Channel<TalkId>) -> Option<Self> {
        match channel {
            Channel::General | Channel::System => Some(Self::General),
            Channel::Clan => Some(Self::Clan),
            Channel::Private(talk) => Some(Self::Talk(talk)),
            Channel::Squad => Some(Self::Squad),
            Channel::ClanTeam => Some(Self::ClanTeam),
            Channel::Room => Some(Self::Room),
            Channel::Match | Channel::TeamOne | Channel::TeamTwo => None,
        }
    }

    /// What is typed in it is said on this.
    pub fn says(self) -> game::Channel {
        match self {
            Self::Squad => game::Channel::Squad,
            Self::General => game::Channel::General,
            Self::Room => game::Channel::Room,
            Self::Clan => game::Channel::Clan,
            Self::ClanTeam => game::Channel::ClanTeam,
            Self::Talk(talk) => game::Channel::Private(talk.tab()),
        }
    }
}

/// What a tab is of. The texts are the game's own words for it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Squad(String),
    General(String),
    /// The room the player is in.
    Room(Key),
    Clan(String),
    ClanTeam(String),
    Talk {
        id: TalkId,
        with: String,
    },
}

/// What a tab and its window are called.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Title<'a> {
    Given(&'a str),
    /// The key of a text.
    Key(&'static str),
}

impl Kind {
    pub fn place(&self) -> Place {
        match *self {
            Self::Squad(_) => Place::Squad,
            Self::General(_) => Place::General,
            Self::Room(_) => Place::Room,
            Self::Clan(_) => Place::Clan,
            Self::ClanTeam(_) => Place::ClanTeam,
            Self::Talk { id, .. } => Place::Talk(id),
        }
    }

    pub fn title(&self) -> Title<'_> {
        match self {
            Self::Room(_) => Title::Key("st_srp_rooms_room_chat"),
            Self::Squad(name)
            | Self::General(name)
            | Self::Clan(name)
            | Self::ClanTeam(name)
            | Self::Talk { with: name, .. } => Title::Given(name),
        }
    }

    /// The cross in a window is a talk's: only that can be closed.
    pub fn talk(&self) -> Option<TalkId> {
        match *self {
            Self::Talk { id, .. } => Some(id),
            _ => None,
        }
    }

    /// The dot in a talk's window, if it is with a friend. Nothing can be
    /// typed to one who is offline.
    pub fn presence(&self, friends: &[Friend]) -> Option<Presence> {
        let Self::Talk { with, .. } = self else {
            return None;
        };
        let friend = friends.iter().find(|friend| friend.player.name == *with)?;
        Some(friend.presence)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Window {
    Hidden,
    /// Lines have come since it was hidden: its tab blinks.
    Unread,
    Up,
}

/// What an input holds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Draft {
    Typed(String),
    /// On its way: the game has not answered yet whether it takes it.
    Sent(String),
}

impl Default for Draft {
    fn default() -> Self {
        Self::Typed(String::new())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Tab {
    pub(super) kind: Kind,
    pub(super) window: Window,
    pub(super) lines: VecDeque<Line>,
    pub(super) draft: Draft,
}

impl Tab {
    pub(super) fn new(kind: Kind) -> Self {
        Self {
            kind,
            window: Window::Hidden,
            lines: VecDeque::new(),
            draft: Draft::default(),
        }
    }

    /// Below the others. The first goes when there are too many.
    pub(super) fn add(&mut self, line: Line) {
        if self.lines.len() == KEPT {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
        if self.window == Window::Hidden {
            self.window = Window::Unread;
        }
    }

    pub fn kind(&self) -> &Kind {
        &self.kind
    }

    pub fn place(&self) -> Place {
        self.kind.place()
    }

    pub fn is_up(&self) -> bool {
        self.window == Window::Up
    }

    /// The first said first.
    pub fn lines(&self) -> &VecDeque<Line> {
        &self.lines
    }

    /// What its input shows.
    pub fn typed(&self) -> &str {
        match &self.draft {
            Draft::Typed(text) | Draft::Sent(text) => text,
        }
    }
}
