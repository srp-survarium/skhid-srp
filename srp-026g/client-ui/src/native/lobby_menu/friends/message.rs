//! Calls to the friends list, and the answer to a player search, which is
//! for whichever box asked last.
use super::super::ids::AccountId;
use super::super::wire::{Fields, one, rows, some_text, uint};
use crate::Value;
use ui_model::{Fault, Reply};

/// Where a friend's game is, in the order of the list. The room they are in
/// is no part of it: one in a match is in its room too. Our server tells
/// that to the menu that asks (`rooms::list::FriendRoom`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Presence {
    Lobby,
    /// Or at the shooting range.
    Match,
    Offline,
}

impl Presence {
    /// The key of its text.
    pub fn text(self) -> &'static str {
        match self {
            Self::Lobby => "friend_state_lobby",
            Self::Match => "friend_state_game",
            Self::Offline => "friend_state_offline",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Player {
    pub account: AccountId,
    pub name: String,
    /// The clan's tag.
    pub tag: Option<String>,
}

impl Player {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            account: AccountId(row.uint("id")?),
            name: row.text("name")?,
            tag: row.read("abbr", some_text)?,
        })
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Friend {
    pub player: Player,
    pub presence: Presence,
}

/// How the lines of an ignored player are shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Muted {
    Hidden,
    /// As "<muted>".
    Masked,
}

/// The server marks a masked player by the high bit of the id, and takes
/// the id with it back.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct IgnoredId(u32);

impl IgnoredId {
    const MASKED: u32 = 1 << 31;

    pub fn get(self) -> u32 {
        self.0
    }

    pub fn account(self) -> AccountId {
        AccountId(self.0 & !Self::MASKED)
    }

    pub fn muted(self) -> Muted {
        if self.0 & Self::MASKED == 0 {
            Muted::Hidden
        } else {
            Muted::Masked
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Ignored {
    pub id: IgnoredId,
    pub name: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Message {
    Friends(Vec<Friend>),
    Ignored(Vec<Ignored>),
    Found(Vec<Player>),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "set_friends_list" => rows(one(args)?, |row| {
                Ok(Friend {
                    player: Player::read(row)?,
                    presence: match row.uint("status")? {
                        0 => Presence::Lobby,
                        1 => Presence::Match,
                        2 => Presence::Offline,
                        _ => return Err(Fault::Argument),
                    },
                })
            })
            .map(Self::Friends),
            "set_ignored_list" => rows(one(args)?, |row| {
                Ok(Ignored {
                    id: IgnoredId(row.read("id", uint)?),
                    name: row.text("name")?,
                })
            })
            .map(Self::Ignored),
            "fill_players_search" => rows(one(args)?, Player::read).map(Self::Found),
            _ => Err(Fault::UnknownMethod),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::wire::tests::{needs_every_member, object, with};
    use super::*;

    #[test]
    fn a_friend_is_somewhere() {
        let friend = object([
            ("id", 77u32.into()),
            ("abbr", "VG".into()),
            ("name", "Stalker".into()),
            ("status", 1u32.into()),
        ]);
        let parse = |friend: &Value| {
            Message::parse("set_friends_list", &[Value::List(vec![friend.clone()])])
        };
        needs_every_member(&friend, parse);
        let Ok(Message::Friends(friends)) = parse(&friend) else {
            panic!()
        };
        assert_eq!(friends[0].presence, Presence::Match);
        assert_eq!(friends[0].player.tag.as_deref(), Some("VG"));
        // The icon it sends as well is always 3.
        assert!(parse(&with(&friend, "icon", Some(3u32.into()))).is_ok());
        assert!(parse(&with(&friend, "status", Some(3u32.into()))).is_err());
        let found = with(&with(&friend, "status", None), "abbr", Some("".into()));
        let Ok(Message::Found(found)) =
            Message::parse("fill_players_search", &[Value::List(vec![found])])
        else {
            panic!()
        };
        assert_eq!(found[0].tag, None);
    }

    /// `ChatMute.SHOWN_MUTED`.
    #[test]
    fn an_ignored_player_is_hidden_or_masked() {
        let ignored = |id: u32| {
            let row = object([("id", id.into()), ("name", "Bandit".into())]);
            match Message::parse("set_ignored_list", &[Value::List(vec![row])]) {
                Ok(Message::Ignored(mut ignored)) => ignored.remove(0).id,
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(ignored(9).muted(), Muted::Hidden);
        let masked = ignored(0x8000_0009);
        assert_eq!(masked.muted(), Muted::Masked);
        assert_eq!(
            (masked.account(), masked.get()),
            (AccountId(9), 0x8000_0009)
        );
    }
}
