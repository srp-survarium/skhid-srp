//! The game's calls into the replay player, parsed once. The stock game
//! makes six and patch 140 two (`srp_key`, `srp_places`). Nothing else of
//! the old movie is ever called.
use super::roster::{Listed, Seats, Side};
use super::seek::Length;
use crate::Value;
use ui_abi::{Position, REPLAY_SEATS, ReplayPlace};
use ui_model::{Fault, Reply};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Playback {
    Playing,
    Paused,
}

/// A key that patch 140 names as it goes down (docs/notes/replay-keys.md).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Key {
    /// Left and Right: a few seconds back or on.
    Back,
    Forward,
    /// A and D: the same, but the free view flies with them.
    StrafeBack,
    StrafeForward,
    /// The comma and the full stop: a tick of the game back or on.
    TickBack,
    TickForward,
    /// Space.
    Pause,
    /// F1 and F3, the game's own keys to a player. Which one is not said.
    Followed,
    /// F2, the game's own key to the free view.
    FreeView,
    /// F5 and F6, the game's previous and next player.
    Another,
}

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Message {
    /// Once, when the movie is loaded, with a length that stands for none.
    Data(Length),
    Smooth(bool),
    /// Every place of the match, once.
    Players(Vec<Listed>),
    Length(Length),
    /// Every frame, and right after it the playback.
    Position(Position),
    Playback(Playback),
    Key(Key),
    /// The places in the match now, when they change.
    Places(Seats),
}

fn uint(value: &Value) -> Reply<u32> {
    match value {
        Value::Number(n) if *n >= 0. && *n <= f64::from(u32::MAX) && n.fract() == 0. => {
            Ok(*n as u32)
        }
        _ => Err(Fault::Argument),
    }
}

fn flag(value: &Value) -> Reply<bool> {
    match value {
        Value::Bool(flag) => Ok(*flag),
        _ => Err(Fault::Argument),
    }
}

fn length(value: &Value) -> Reply<Length> {
    uint(value).map(Length::from_millis)
}

/// The game's clock less the replay's start, unsigned (0x218C0A). A clock
/// before the start wraps, and is the start: the movie read it as an `int`.
fn position(value: &Value) -> Reply<Position> {
    let ms = uint(value)?;
    let started = i32::try_from(ms).is_ok();
    Ok(Position::from_millis(if started { ms } else { 0 }))
}

impl Listed {
    fn parse(value: &Value) -> Reply<Self> {
        let Value::Object(fields) = value else {
            return Err(Fault::Argument);
        };
        let field = |name| fields.get(name).ok_or(Fault::Argument);
        Ok(Self {
            place: ReplayPlace::new(uint(field("id")?)?).ok_or(Fault::Argument)?,
            side: match uint(field("team")?)? {
                1 => Side::Ally,
                2 => Side::Enemy,
                _ => return Err(Fault::Argument),
            },
            name: match field("name")? {
                Value::String(name) => name.clone(),
                _ => return Err(Fault::Argument),
            },
        })
    }
}

impl Key {
    fn parse(name: &str) -> Reply<Self> {
        Ok(match name {
            "back" => Self::Back,
            "forward" => Self::Forward,
            "strafe_back" => Self::StrafeBack,
            "strafe_forward" => Self::StrafeForward,
            "tick_back" => Self::TickBack,
            "tick_forward" => Self::TickForward,
            "pause" => Self::Pause,
            "followed" => Self::Followed,
            "free_view" => Self::FreeView,
            "another" => Self::Another,
            _ => return Err(Fault::Argument),
        })
    }
}

impl Seats {
    /// A flag a place.
    fn parse(flags: &[Value; REPLAY_SEATS]) -> Reply<Self> {
        (0..)
            .zip(flags)
            .filter_map(|(index, value)| match flag(value) {
                Ok(true) => ReplayPlace::new(index).map(Ok),
                Ok(false) => None,
                Err(fault) => Some(Err(fault)),
            })
            .collect()
    }
}

impl Message {
    /// A call by its name under the root. A name the game never calls is
    /// no method of this screen, and a known one with other arguments is
    /// a fault of the sender.
    pub fn parse(path: &str, args: &[Value]) -> Reply<Self> {
        match path {
            "set_data" => match args {
                [Value::Object(data)] => {
                    let time = data.get("match_time").ok_or(Fault::Argument)?;
                    Ok(Self::Data(length(time)?))
                }
                _ => Err(Fault::Argument),
            },
            "set_camera_smooth" => match args {
                [smooth] => Ok(Self::Smooth(flag(smooth)?)),
                _ => Err(Fault::Argument),
            },
            "set_players_list" => match args {
                [Value::List(rows)] => Ok(Self::Players(
                    rows.iter().map(Listed::parse).collect::<Reply<_>>()?,
                )),
                _ => Err(Fault::Argument),
            },
            "set_match_time" => match args {
                [time] => Ok(Self::Length(length(time)?)),
                _ => Err(Fault::Argument),
            },
            "set_position" => match args {
                [time] => Ok(Self::Position(position(time)?)),
                _ => Err(Fault::Argument),
            },
            // The game's pause word: true is paused.
            "set_play_state" => match args {
                [paused] => Ok(Self::Playback(if flag(paused)? {
                    Playback::Paused
                } else {
                    Playback::Playing
                })),
                _ => Err(Fault::Argument),
            },
            "srp_key" => match args {
                [Value::String(name)] => Ok(Self::Key(Key::parse(name)?)),
                _ => Err(Fault::Argument),
            },
            "srp_places" => {
                let flags: &[Value; REPLAY_SEATS] = args.try_into().map_err(|_| Fault::Argument)?;
                Ok(Self::Places(Seats::parse(flags)?))
            }
            _ => Err(Fault::UnknownMethod),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(fields: &[(&str, Value)]) -> Value {
        Value::Object(
            fields
                .iter()
                .map(|(name, value)| ((*name).to_owned(), value.clone()))
                .collect(),
        )
    }

    fn player(id: u32, team: u32, name: Value) -> Value {
        object(&[("id", id.into()), ("team", team.into()), ("name", name)])
    }

    #[test]
    fn the_games_eight_calls_are_taken_with_their_types() {
        let place = |index| ReplayPlace::new(index).unwrap();
        let mut places = vec![Value::Bool(false); REPLAY_SEATS];
        places[0] = true.into();
        places[19] = true.into();
        for (path, args, expected) in [
            (
                "set_data",
                vec![object(&[("match_time", 1_000_000.0.into())])],
                Message::Data(Length::from_millis(1_000_000)),
            ),
            (
                "set_camera_smooth",
                vec![true.into()],
                Message::Smooth(true),
            ),
            (
                "set_players_list",
                vec![vec![player(0, 1, "a".into()), player(19, 2, "".into())].into()],
                Message::Players(vec![
                    Listed {
                        place: place(0),
                        side: Side::Ally,
                        name: "a".into(),
                    },
                    Listed {
                        place: place(19),
                        side: Side::Enemy,
                        name: String::new(),
                    },
                ]),
            ),
            (
                "set_match_time",
                vec![60_000u32.into()],
                Message::Length(Length::from_millis(60_000)),
            ),
            (
                "set_position",
                vec![5000u32.into()],
                Message::Position(Position::from_millis(5000)),
            ),
            (
                "set_play_state",
                vec![true.into()],
                Message::Playback(Playback::Paused),
            ),
            (
                "set_play_state",
                vec![false.into()],
                Message::Playback(Playback::Playing),
            ),
            (
                "srp_places",
                places,
                Message::Places([place(0), place(19)].into_iter().collect()),
            ),
        ] {
            assert_eq!(Message::parse(path, &args), Ok(expected), "{path}");
        }
        for (name, key) in [
            ("back", Key::Back),
            ("forward", Key::Forward),
            ("strafe_back", Key::StrafeBack),
            ("strafe_forward", Key::StrafeForward),
            ("tick_back", Key::TickBack),
            ("tick_forward", Key::TickForward),
            ("pause", Key::Pause),
            ("followed", Key::Followed),
            ("free_view", Key::FreeView),
            ("another", Key::Another),
        ] {
            let parsed = Message::parse("srp_key", &[name.into()]);
            assert_eq!(parsed, Ok(Message::Key(key)));
        }
    }

    #[test]
    fn a_clock_before_the_start_is_the_start() {
        let parsed = |ms: u32| Message::parse("set_position", &[ms.into()]);
        let at = |ms| Ok(Message::Position(Position::from_millis(ms)));
        assert_eq!(parsed(50u32.wrapping_sub(100)), at(0));
        assert_eq!(parsed(i32::MAX as u32), at(i32::MAX as u32));
    }

    #[test]
    fn what_the_game_never_sends_is_refused() {
        let named = || Value::from("a");
        let mut unflagged = vec![Value::Bool(true); REPLAY_SEATS];
        unflagged[7] = 1u32.into();
        for (path, args) in [
            ("set_data", vec![]),
            ("set_data", vec![1000u32.into()]),
            ("set_data", vec![object(&[])]),
            ("set_data", vec![object(&[("match_time", named())])]),
            ("set_camera_smooth", vec![]),
            ("set_camera_smooth", vec![1u32.into()]),
            ("set_players_list", vec![]),
            ("set_players_list", vec![Value::Null]),
            ("set_players_list", vec![vec![named()].into()]),
            (
                "set_players_list",
                vec![vec![player(20, 1, named())].into()],
            ),
            ("set_players_list", vec![vec![player(0, 0, named())].into()]),
            ("set_players_list", vec![vec![player(0, 3, named())].into()]),
            (
                "set_players_list",
                vec![vec![player(0, 1, Value::Null)].into()],
            ),
            (
                "set_players_list",
                vec![vec![object(&[("id", 0u32.into()), ("team", 1u32.into())])].into()],
            ),
            ("set_match_time", vec![]),
            ("set_match_time", vec![Value::Number(-1.)]),
            ("set_position", vec![Value::Number(0.5)]),
            ("set_position", vec![Value::Number(f64::NAN)]),
            ("set_position", vec![Value::Number(4_294_967_296.)]),
            ("set_position", vec![1u32.into(), 2u32.into()]),
            ("set_play_state", vec![0u32.into()]),
            ("set_play_state", vec![]),
            ("srp_key", vec![]),
            ("srp_key", vec!["Pause".into()]),
            ("srp_key", vec![0u32.into()]),
            ("srp_places", vec![]),
            ("srp_places", vec![Value::Bool(true); REPLAY_SEATS - 1]),
            ("srp_places", vec![Value::Bool(true); REPLAY_SEATS + 1]),
            ("srp_places", unflagged),
        ] {
            assert_eq!(
                Message::parse(path, &args),
                Err(Fault::Argument),
                "{path} {args:?}"
            );
        }
        // `set_viewport` is tried on every movie. The rest are functions of
        // the old one that nothing calls.
        for path in [
            "set_viewport",
            "set_markers_list",
            "set_active_label",
            "show_buttons",
            "show_scene_options",
            "set_scene_settings",
            "setData",
            "setPosition",
            "",
        ] {
            assert_eq!(
                Message::parse(path, &[]),
                Err(Fault::UnknownMethod),
                "{path}"
            );
        }
    }
}
