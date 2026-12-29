//! Calls to the chat.
use super::super::wire::{Fields, flag, list, none, one, rows, some_text, text, uint};
use crate::Value;
use crate::game::TabId;
use ui_model::{Fault, Reply};

/// What a line was said on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Channel {
    General,
    System,
    Clan,
    Private,
    Match,
    TeamOne,
    TeamTwo,
    Squad,
    ClanTeam,
    Room,
    /// A line of the general channel or of a room that the server kept. Its
    /// text starts with its age in seconds.
    GeneralKept,
    RoomKept,
}

impl Channel {
    const ALL: [Self; 12] = [
        Self::General,
        Self::System,
        Self::Clan,
        Self::Private,
        Self::Match,
        Self::TeamOne,
        Self::TeamTwo,
        Self::Squad,
        Self::ClanTeam,
        Self::Room,
        Self::GeneralKept,
        Self::RoomKept,
    ];

    fn read(value: &Value) -> Reply<Self> {
        let code = uint(value)? as usize;
        code.checked_sub(1)
            .and_then(|at| Self::ALL.get(at))
            .copied()
            .ok_or(Fault::Argument)
    }
}

/// A style of the chat, which the game names by a colour.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Colour {
    White,
    Yellow,
    Green,
    Red,
    Blue,
}

impl Colour {
    fn read(value: &Value) -> Reply<Self> {
        Ok(match text(value)?.as_str() {
            "White" => Self::White,
            "Yellow" => Self::Yellow,
            "Green" => Self::Green,
            "Red" => Self::Red,
            "Blue" => Self::Blue,
            _ => return Err(Fault::Argument),
        })
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Line {
    pub channel: Channel,
    /// The conversation it belongs to. Without one, every tab that shows
    /// the channel has it.
    pub tab: Option<TabId>,
    /// `None` for a line of the game's own.
    pub sender: Option<String>,
    /// The clan's.
    pub tag: Option<String>,
    pub text: String,
    /// The name's. The channel's own when there is none.
    pub colour: Option<Colour>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Tab {
    pub id: TabId,
    pub name: String,
    /// Shown in it. A conversation has none: its lines name the tab.
    pub channels: Vec<Channel>,
    /// What is typed in it is said on this.
    pub says: Channel,
    pub closable: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    /// Each channel's style.
    Channels(Vec<(Channel, Colour)>),
    /// Whose lines are the player's own.
    Player(String),
    Open(Tab),
    Close(TabId),
    Line(Line),
    Show(TabId),
    /// Gives or takes the keys.
    Typing(bool),
    Next,
    Previous,
    /// Enter: the line typed is sent.
    Send,
}

fn tab(value: &Value) -> Reply<TabId> {
    uint(value).map(TabId)
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "set_channels" => {
                let styles = rows(one(args)?, |row| {
                    let colour = row.read("color", Colour::read)?;
                    // The game's table starts with 0, which is no channel.
                    match row.uint("id")? {
                        0 => Ok(None),
                        _ => Ok(Some((row.read("id", Channel::read)?, colour))),
                    }
                })?;
                Ok(Self::Channels(styles.into_iter().flatten().collect()))
            }
            "set_local_player" => Ok(Self::Player(text(one(args)?)?)),
            "add_tab" => {
                let row = Fields::of(one(args)?)?;
                Ok(Self::Open(Tab {
                    id: row.read("id", tab)?,
                    name: row.text("name")?,
                    channels: row.read("channels", |value| list(value, Channel::read))?,
                    says: row.read("channel_to_send", Channel::read)?,
                    closable: row.flag("closable")?,
                }))
            }
            "remove_tab" => tab(one(args)?).map(Self::Close),
            "add_chat_message" => {
                let row = Fields::of(one(args)?)?;
                Ok(Self::Line(Line {
                    channel: row.read("type", Channel::read)?,
                    tab: row.optional("tab_id", tab)?,
                    sender: row.optional("name", text)?,
                    tag: row.optional("abbr", some_text)?.flatten(),
                    text: row.text("text")?,
                    colour: row.optional("color", Colour::read)?,
                }))
            }
            "focus_tab" => tab(one(args)?).map(Self::Show),
            "focus_chat" => Ok(Self::Typing(flag(one(args)?)?)),
            "next_tab" => none(args, Self::Next),
            "previous_tab" => none(args, Self::Previous),
            "finish_typing_message" => none(args, Self::Send),
            _ => Err(Fault::UnknownMethod),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::wire::tests::{needs_every_member, object, with};
    use super::*;

    /// `add_new_tab`, 0x209710; the same members as `chat_tabs` of the
    /// movie's tests writes.
    fn general() -> Value {
        object([
            ("id", 1u32.into()),
            ("name", "General".into()),
            (
                "channels",
                Value::List(vec![1u32.into(), 4u32.into(), 2u32.into()]),
            ),
            ("channel_to_send", 1u32.into()),
            ("closable", false.into()),
        ])
    }

    #[test]
    fn a_tab_shows_some_channels_and_says_on_one() {
        let parse = |row: &Value| Message::parse("add_tab", std::slice::from_ref(row));
        needs_every_member(&general(), parse);
        assert_eq!(
            parse(&general()),
            Ok(Message::Open(Tab {
                id: TabId(1),
                name: "General".into(),
                channels: vec![Channel::General, Channel::Private, Channel::System],
                says: Channel::General,
                closable: false,
            }))
        );
        for channel in [0u32, 13] {
            let bad = with(&general(), "channel_to_send", Some(channel.into()));
            assert_eq!(parse(&bad), Err(Fault::Argument), "{channel}");
        }
    }

    /// The lines of `scrolling_chat`, and the game's private one.
    #[test]
    fn a_line_goes_to_its_tab_or_to_its_channel() {
        let line = |row: &Value| match Message::parse("add_chat_message", std::slice::from_ref(row))
        {
            Ok(Message::Line(line)) => Ok(line),
            Ok(other) => panic!("{other:?}"),
            Err(fault) => Err(fault),
        };
        let kept = object([
            ("type", 11u32.into()),
            ("name", "Example".into()),
            ("color", "White".into()),
            ("text", "90 Повідомлення 1.".into()),
        ]);
        let read = line(&kept).unwrap();
        assert_eq!(read.channel, Channel::GeneralKept);
        assert_eq!((read.tab, read.tag), (None, None));
        let private = object([
            ("type", 4u32.into()),
            ("tab_id", 37u32.into()),
            ("name", "Example".into()),
            ("abbr", "VG".into()),
            ("text", "Кіт".into()),
        ]);
        let read = line(&private).unwrap();
        assert_eq!(read.tab, Some(TabId(37)));
        assert_eq!((read.tag.as_deref(), read.colour), (Some("VG"), None));
        for (name, value) in [
            ("type", 0u32.into()),
            ("color", "Pink".into()),
            ("text", 1u32.into()),
        ] {
            assert!(line(&with(&kept, name, Some(value))).is_err(), "{name}");
        }
    }

    #[test]
    fn channels_have_styles_and_the_keys_a_flag() {
        // The table at 0xA74A28.
        let table = [
            "White", "White", "Red", "White", "White", "White", "White", "White", "Green", "White",
        ];
        let rows = (0u32..)
            .zip(table)
            .map(|(id, colour)| object([("id", id.into()), ("color", colour.into())]))
            .collect();
        let Ok(Message::Channels(styles)) = Message::parse("set_channels", &[Value::List(rows)])
        else {
            panic!()
        };
        assert_eq!(styles.len(), 9);
        assert_eq!(styles[0], (Channel::General, Colour::White));
        assert_eq!(styles[7], (Channel::Squad, Colour::Green));
        assert_eq!(
            Message::parse("focus_chat", &[false.into()]),
            Ok(Message::Typing(false))
        );
        assert_eq!(
            Message::parse("focus_tab", &[(-1).into()]),
            Err(Fault::Argument)
        );
        assert_eq!(
            Message::parse("finish_typing_message", &[]),
            Ok(Message::Send)
        );
    }
}
