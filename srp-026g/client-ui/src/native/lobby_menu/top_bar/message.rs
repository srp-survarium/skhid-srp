//! Calls to the top bar.
use super::super::ids::Faction;
use super::super::wire::{flag, none, nonzero, one, some_text, text, uint};
use crate::Value;
use std::num::NonZeroU32;
use ui_model::{Fault, Reply};

/// What the game's own Play does now. Rooms may keep the button theirs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PlayLabel {
    Play,
    Leave,
    Ready,
    NotReady,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    PlayersOnline(u32),
    GamesOnline(u32),
    /// The maintenance to come, or none planned.
    Maintenance(Option<Maintenance>),
    /// A line of the administrators, or none.
    Notice(Option<Notice>),
    /// The link that opens a replay or the range's host.
    ReplayLink(bool),
    /// Reads of the disk that wait.
    DiskQueue(Option<NonZeroU32>),
    /// The faction whose missions the player does, `None` before one is chosen.
    Faction {
        faction: Option<Faction>,
        name: String,
    },
    Play(PlayLabel),
    PlayEnabled(bool),
    /// The game runs on its own server, for good.
    Offline,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Maintenance {
    pub text: String,
    /// Minutes left as a text of the game, `12m`.
    pub left: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Notice {
    pub label: String,
    pub text: String,
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "set_players_online" => Ok(Self::PlayersOnline(uint(one(args)?)?)),
            "set_games_online" => Ok(Self::GamesOnline(uint(one(args)?)?)),
            "set_warning_text" => match args {
                [warning, left] => {
                    let left = text(left)?;
                    Ok(Self::Maintenance(
                        some_text(warning)?.map(|text| Maintenance { text, left }),
                    ))
                }
                _ => Err(Fault::Argument),
            },
            "set_admin_text" => match args {
                [label, notice] => {
                    let text = text(notice)?;
                    Ok(Self::Notice(
                        some_text(label)?.map(|label| Notice { label, text }),
                    ))
                }
                _ => Err(Fault::Argument),
            },
            "show_video_tutorial_link" => Ok(Self::ReplayLink(flag(one(args)?)?)),
            "set_disk_query" => Ok(Self::DiskQueue(nonzero(one(args)?)?)),
            "set_active_faction" => match args {
                [faction, name] => Ok(Self::Faction {
                    faction: Faction::or_none(faction)?,
                    name: text(name)?,
                }),
                _ => Err(Fault::Argument),
            },
            "set_play_button_state" => Ok(Self::Play(match uint(one(args)?)? {
                0 => PlayLabel::Play,
                1 => PlayLabel::Leave,
                2 => PlayLabel::Ready,
                3 => PlayLabel::NotReady,
                _ => return Err(Fault::Argument),
            })),
            "set_play_button_enabled" => Ok(Self::PlayEnabled(flag(one(args)?)?)),
            "srp_offline" => none(args, Self::Offline),
            _ => Err(Fault::UnknownMethod),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_notice_is_none() {
        let parse =
            |name, first: &str, second: &str| Message::parse(name, &[first.into(), second.into()]);
        assert_eq!(
            parse("set_warning_text", "", ""),
            Ok(Message::Maintenance(None))
        );
        assert_eq!(
            parse("set_warning_text", "Restart in", "12m"),
            Ok(Message::Maintenance(Some(Maintenance {
                text: "Restart in".into(),
                left: "12m".into()
            })))
        );
        assert_eq!(parse("set_admin_text", "", "x"), Ok(Message::Notice(None)));
        assert_eq!(
            Message::parse("set_warning_text", &["".into()]),
            Err(Fault::Argument)
        );
    }

    #[test]
    fn play_has_four_states_and_a_flag() {
        for (code, play) in [
            PlayLabel::Play,
            PlayLabel::Leave,
            PlayLabel::Ready,
            PlayLabel::NotReady,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(
                Message::parse("set_play_button_state", &[(code as u32).into()]),
                Ok(Message::Play(play))
            );
        }
        for (name, bad) in [
            ("set_play_button_state", Value::from(4u32)),
            ("set_play_button_state", true.into()),
            ("set_play_button_enabled", 1u32.into()),
            ("set_players_online", 1.5.into()),
        ] {
            assert_eq!(Message::parse(name, &[bad]), Err(Fault::Argument), "{name}");
        }
        assert_eq!(Message::parse("srp_offline", &[]), Ok(Message::Offline));
    }

    #[test]
    fn no_faction_is_none() {
        let faction =
            |code: u32| Message::parse("set_active_faction", &[code.into(), "Renaissance".into()]);
        let named = |faction| {
            Ok(Message::Faction {
                faction,
                name: "Renaissance".into(),
            })
        };
        assert_eq!(faction(3), named(Some(Faction::Renaissance)));
        assert_eq!(faction(0), named(None));
        assert_eq!(faction(9), Err(Fault::Argument));
        assert_eq!(
            Message::parse("set_disk_query", &[0u32.into()]),
            Ok(Message::DiskQueue(None))
        );
    }
}
