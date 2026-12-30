//! What the lobby's chat and the match's have in common. The game drives
//! both by the same code (`chat_handler`), with the same channels and
//! colours, and both movies have the same sheet of styles.

/// What a line is said on, by the game's number for it. A line of a talk
/// has the talk with it (`Talk`). Ten is ours: a room's own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Channel<Talk = ()> {
    General,
    /// The game's own, and nobody types on it.
    System,
    Clan,
    /// Between two players.
    Private(Talk),
    Match,
    TeamOne,
    TeamTwo,
    Squad,
    ClanTeam,
    Room,
}

impl Channel {
    pub fn of(code: u32) -> Option<Self> {
        Some(match code {
            1 => Self::General,
            2 => Self::System,
            3 => Self::Clan,
            4 => Self::Private(()),
            5 => Self::Match,
            6 => Self::TeamOne,
            7 => Self::TeamTwo,
            8 => Self::Squad,
            9 => Self::ClanTeam,
            10 => Self::Room,
            _ => return None,
        })
    }
}

impl<Talk> Channel<Talk> {
    /// The same channel, with another word for the talk.
    pub fn try_map<T, E>(self, talk: impl FnOnce(Talk) -> Result<T, E>) -> Result<Channel<T>, E> {
        Ok(match self {
            Self::General => Channel::General,
            Self::System => Channel::System,
            Self::Clan => Channel::Clan,
            Self::Private(of) => Channel::Private(talk(of)?),
            Self::Match => Channel::Match,
            Self::TeamOne => Channel::TeamOne,
            Self::TeamTwo => Channel::TeamTwo,
            Self::Squad => Channel::Squad,
            Self::ClanTeam => Channel::ClanTeam,
            Self::Room => Channel::Room,
        })
    }

    pub fn kind(self) -> Channel {
        let Ok(kind) = self.try_map(|_| Ok::<_, std::convert::Infallible>(()));
        kind
    }
}

/// A colour the game names, of a channel or of one line's name.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Colour {
    #[default]
    White,
    Yellow,
    Green,
    Red,
    Blue,
}

/// How letters are drawn, over what their field is drawn with.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct Look {
    /// `None` for the field's own.
    pub rgb: Option<u32>,
    pub bold: bool,
    pub italic: bool,
}

impl Look {
    pub fn plain(rgb: u32) -> Self {
        Self {
            rgb: Some(rgb),
            bold: false,
            italic: false,
        }
    }

    pub fn bold(rgb: u32) -> Self {
        Self {
            bold: true,
            ..Self::plain(rgb)
        }
    }
}

impl Colour {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "White" => Self::White,
            "Yellow" => Self::Yellow,
            "Green" => Self::Green,
            "Red" => Self::Red,
            "Blue" => Self::Blue,
            _ => return None,
        })
    }

    pub fn look(self) -> Look {
        match self {
            Self::White => Look::plain(0xD3_D3_D3),
            Self::Yellow => Look::bold(0xF5_F3_3E),
            Self::Green => Look::plain(0x66_FF_66),
            Self::Red => Look {
                italic: true,
                ..Look::plain(0xEC_56_62)
            },
            Self::Blue => Look::plain(0x07_9D_D5),
        }
    }
}
