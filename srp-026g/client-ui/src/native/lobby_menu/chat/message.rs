//! Calls to the chat.
use super::super::wire::{Fields, digits, flag, none, one, rows, some_text, text, uint};
use super::line::{Age, Name, Sender, Tag};
use super::tab::{Kind, Place, TalkId};
use crate::Value;
use crate::game::TabId;
use crate::native::chat::{Channel, Colour};
use ui_model::{Fault, Reply};

fn channel(value: &Value) -> Reply<Channel> {
    Channel::of(uint(value)?).ok_or(Fault::Argument)
}

fn colour(value: &Value) -> Reply<Colour> {
    Colour::named(&text(value)?).ok_or(Fault::Argument)
}

fn talk(value: &Value) -> Reply<TalkId> {
    TalkId::of(TabId(uint(value)?)).ok_or(Fault::Argument)
}

fn place(value: &Value) -> Reply<Place> {
    Place::of(TabId(uint(value)?)).ok_or(Fault::Argument)
}

/// When a line was said, as it comes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Said {
    Now,
    /// The server kept it, and gives it when the game signs in or the
    /// room's tab comes up.
    Before(Age),
}

/// A line as it comes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Incoming {
    pub channel: Channel<TalkId>,
    pub said: Said,
    /// `None` for a line in nobody's name.
    pub sender: Option<Sender>,
    pub text: String,
    /// The channel's own when there is none.
    pub colour: Option<Colour>,
}

impl Incoming {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        let written = row.text("text")?;
        // Eleven and twelve are ours: what was said before on the general
        // channel and in the room, its age in seconds before the text.
        let (channel, said, text) = match row.uint("type")? {
            11 => Self::kept(Channel::General, &written)?,
            12 => Self::kept(Channel::Room, &written)?,
            _ => (row.read("type", channel)?, Said::Now, written),
        };
        let name = row.optional("name", some_text)?.flatten();
        let tag = row.optional("abbr", some_text)?.flatten();
        Ok(Self {
            channel: channel.try_map(|()| row.read("tab_id", talk))?,
            said,
            sender: name.map(|name| Sender {
                name: Name::new(name),
                tag: tag.map(Tag::new),
            }),
            text,
            colour: row.optional("color", colour)?,
        })
    }

    fn kept(channel: Channel, written: &str) -> Reply<(Channel, Said, String)> {
        let (age, text) = written.split_once(' ').ok_or(Fault::Argument)?;
        let age = Age::seconds(digits(age)?);
        Ok((channel, Said::Before(age), text.to_owned()))
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    /// Each channel's colour.
    Colours(Vec<(Channel, Colour)>),
    /// The player's own name.
    Player(String),
    /// Often one that is there: the game gives the squad's and the clan's
    /// tab each time it is told of them, and the lobby's after a match.
    Open(Kind),
    /// Often one that is not there.
    Close(Place),
    Line(Incoming),
    /// The player asked for a talk: with a friend, or from a menu.
    Show(Place),
    /// The keys are the game's again. Also its answer to `Action::Leave`.
    KeysTaken,
    Next,
    Previous,
    /// Enter: the line typed is sent.
    Send,
}

/// What a tab shows is known by which it is, so its list of channels is not
/// read: the game's lists are constants (0xA74A1C, 0xA74A98 to 0xA74AB8).
fn tab(row: &Fields<'_>) -> Reply<Kind> {
    let name = row.text("name")?;
    let id = row.uint("id")?;
    Ok(match (id, row.read("channel_to_send", channel)?) {
        (0, Channel::Squad) => Kind::Squad(name),
        (1, Channel::General) => Kind::General(name),
        (2, Channel::Clan) => Kind::Clan(name),
        (5, Channel::ClanTeam) => Kind::ClanTeam(name),
        (_, Channel::Private(())) => Kind::Talk {
            id: row.read("id", talk)?,
            with: name,
        },
        _ => return Err(Fault::Argument),
    })
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "set_channels" => {
                let colours = rows(one(args)?, |row| {
                    let colour = row.read("color", colour)?;
                    // The game's table starts with 0, which is no channel.
                    match row.uint("id")? {
                        0 => Ok(None),
                        _ => Ok(Some((row.read("id", channel)?, colour))),
                    }
                })?;
                Ok(Self::Colours(colours.into_iter().flatten().collect()))
            }
            "set_local_player" => Ok(Self::Player(text(one(args)?)?)),
            "add_tab" => tab(&Fields::of(one(args)?)?).map(Self::Open),
            "remove_tab" => place(one(args)?).map(Self::Close),
            "add_chat_message" => Incoming::read(&Fields::of(one(args)?)?).map(Self::Line),
            "focus_tab" => place(one(args)?).map(Self::Show),
            // It gives the keys to the match's chat alone, 0x209B63.
            "focus_chat" => match flag(one(args)?)? {
                false => Ok(Self::KeysTaken),
                true => Err(Fault::Argument),
            },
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

    fn tab(id: u32, says: u32) -> Value {
        object([
            ("id", id.into()),
            ("name", "Tab".into()),
            ("channel_to_send", says.into()),
        ])
    }

    /// `add_new_tab`, 0x209710, which writes more than is read.
    #[test]
    fn a_tab_is_one_of_five_or_a_talk() {
        let parse = |row: &Value| Message::parse("add_tab", std::slice::from_ref(row));
        needs_every_member(&tab(1, 1), parse);
        let whole = with(&tab(1, 1), "closable", Some(false.into()));
        let whole = with(
            &whole,
            "channels",
            Some(Value::List(vec![1u32.into(), 4u32.into(), 2u32.into()])),
        );
        let name = || "Tab".to_owned();
        assert_eq!(parse(&whole), Ok(Message::Open(Kind::General(name()))));
        for (id, says, kind) in [
            (0, 8, Kind::Squad(name())),
            (2, 3, Kind::Clan(name())),
            (5, 9, Kind::ClanTeam(name())),
            (
                37,
                4,
                Kind::Talk {
                    id: TalkId::of(TabId(37)).unwrap(),
                    with: name(),
                },
            ),
        ] {
            assert_eq!(kind.place().tab(), TabId(id));
            assert_eq!(parse(&tab(id, says)), Ok(Message::Open(kind)));
        }
        // The match's two, a number of another tab, and the room's, which
        // is not the game's.
        for (id, says) in [
            (3, 5),
            (4, 6),
            (1, 8),
            (5, 4),
            (1_000_000, 4),
            (1_000_000, 10),
        ] {
            assert_eq!(parse(&tab(id, says)), Err(Fault::Argument), "{id} {says}");
        }
        let place = |name, id: u32| Message::parse(name, &[id.into()]);
        let talk = Place::Talk(TalkId::of(TabId(6)).unwrap());
        assert_eq!(place("remove_tab", 0), Ok(Message::Close(Place::Squad)));
        assert_eq!(place("focus_tab", 6), Ok(Message::Show(talk)));
        for id in [3, 4, 1_000_000] {
            assert_eq!(place("focus_tab", id), Err(Fault::Argument), "{id}");
        }
    }

    fn line(row: &Value) -> Reply<Incoming> {
        match Message::parse("add_chat_message", std::slice::from_ref(row))? {
            Message::Line(line) => Ok(line),
            other => panic!("{other:?}"),
        }
    }

    /// As `add_message`, 0x208AD0, writes it.
    #[test]
    fn a_line_has_its_channel_and_a_private_one_its_talk() {
        let private = object([
            ("type", 4u32.into()),
            ("tab_id", 37u32.into()),
            ("name", "Example".into()),
            ("abbr", "VG".into()),
            ("text", "Кіт".into()),
        ]);
        let read = line(&private).unwrap();
        let talk = TalkId::of(TabId(37)).unwrap();
        assert_eq!(read.channel, Channel::Private(talk));
        assert_eq!((read.said, read.colour), (Said::Now, None));
        let sender = Sender {
            name: Name::new("Example".into()),
            tag: Some(Tag::Vg),
        };
        assert_eq!(read.sender, Some(sender));
        // Without a clan the tag is empty.
        let bare = line(&with(&private, "abbr", Some("".into()))).unwrap();
        assert_eq!(bare.sender.unwrap().tag, None);
        let nobody = line(&with(&private, "name", None)).unwrap();
        assert_eq!(nobody.sender, None);
        for (name, value) in [
            ("tab_id", None),
            ("tab_id", Some(1u32.into())),
            ("type", None),
            ("type", Some(0u32.into())),
            ("type", Some(13u32.into())),
            ("color", Some("Pink".into())),
            ("text", Some(1u32.into())),
        ] {
            let bad = with(&private, name, value);
            assert_eq!(line(&bad), Err(Fault::Argument), "{name}");
        }
    }

    /// `kept_chat_text` of the server.
    #[test]
    fn a_kept_line_is_its_channels_with_its_age() {
        let kept = |channel: u32, text: &str| {
            line(&object([
                ("type", channel.into()),
                ("name", "Bob".into()),
                ("abbr", "".into()),
                ("text", text.into()),
            ]))
        };
        let read = kept(11, "4000 over an hour ago").unwrap();
        assert_eq!(read.channel, Channel::General);
        assert_eq!(read.said, Said::Before(Age::seconds(4000)));
        assert_eq!(read.text, "over an hour ago");
        let read = kept(12, "90 5 in the room").unwrap();
        assert_eq!(read.channel, Channel::Room);
        assert_eq!(read.text, "5 in the room");
        for bad in ["no age", "12", "-5 back", " 7 late", "+7 late"] {
            assert_eq!(kept(11, bad), Err(Fault::Argument), "{bad}");
        }
        // Said now, a number is a part of it.
        assert_eq!(kept(1, "4000 now").unwrap().text, "4000 now");
    }

    #[test]
    fn channels_have_colours_and_the_keys_only_go_back() {
        // The table at 0xA74A28.
        let table = [
            "White", "White", "Red", "White", "White", "White", "White", "White", "Green", "White",
        ];
        let rows = (0u32..)
            .zip(table)
            .map(|(id, colour)| object([("id", id.into()), ("color", colour.into())]))
            .collect();
        let Ok(Message::Colours(colours)) = Message::parse("set_channels", &[Value::List(rows)])
        else {
            panic!()
        };
        assert_eq!(colours.len(), 9);
        assert_eq!(colours[1], (Channel::System, Colour::Red));
        assert_eq!(colours[7], (Channel::Squad, Colour::Green));
        let keys = |given: bool| Message::parse("focus_chat", &[given.into()]);
        assert_eq!(keys(false), Ok(Message::KeysTaken));
        assert_eq!(keys(true), Err(Fault::Argument));
        assert_eq!(
            Message::parse("finish_typing_message", &[]),
            Ok(Message::Send)
        );
    }
}
