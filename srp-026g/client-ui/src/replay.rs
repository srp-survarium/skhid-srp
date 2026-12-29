//! The game's replay controls use ActionScript numbers for both floating
//! point playback speed and integer time/seat arguments. Decode them here.
//! The network client and game clock are owned by the game thread.
#![forbid(unsafe_code)]

pub(crate) mod roster;

use crate::Value;
use ui_abi::{ButtonSound, Perspective, PlaybackRate, Position, ReplayAction, ReplayPlace};

pub enum Request {
    Key(String),
    Places([bool; ui_abi::REPLAY_SEATS]),
}

fn integer(n: f64) -> Option<u32> {
    let value = n as u32;
    (n == f64::from(value)).then_some(value)
}

pub(crate) fn parse(name: &str, values: &[Value]) -> Option<ReplayAction> {
    use ReplayAction::*;
    use Value::{Bool, Number};
    Some(match (name, values) {
        ("button_play_clicked", [Bool(playing)]) => Toggle(*playing),
        ("update_position", [Number(time)]) => Seek(Position::from_millis(integer(*time)?)),
        ("update_play_speed", [Number(speed)]) => Rate(PlaybackRate::new(*speed)?),
        ("camera_smooth_changed", [Bool(enabled)]) => Smooth(*enabled),
        ("select_free_view", []) => FreeView,
        ("select_player", [Number(place), Number(view)]) => Follow(
            ReplayPlace::new(integer(*place)?)?,
            match *view {
                0. => Perspective::FirstPerson,
                1. => Perspective::ThirdPerson,
                _ => return None,
            },
        ),
        ("sound_play", [Number(id)]) => Sound(match *id {
            0. => ButtonSound::Click,
            1. => ButtonSound::Hover,
            _ => return None,
        }),
        // scene_setting_checked and scene_setting_updated have no branch
        // in the 0.26g game_world_ui callback either.
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ReplayAction::*;
    use Value::Number;

    #[test]
    fn only_replay_controls_can_reach_the_frame_end() {
        for bad in [-1., 0.5, 4294967296., f64::NAN, f64::INFINITY] {
            assert_eq!(parse("update_position", &[Number(bad)]), None);
        }
        for bad in [-1., 0., 0.001, 10.1, f64::NAN, f64::INFINITY] {
            assert_eq!(parse("update_play_speed", &[Number(bad)]), None);
        }
        for speed in [0.01, 1.25, 10.] {
            assert!(
                matches!(parse("update_play_speed", &[Number(speed)]), Some(Rate(r)) if r.get() == speed)
            );
        }
        assert_eq!(
            parse("update_position", &[Number(5000.)]),
            Some(Seek(Position::from_millis(5000)))
        );
        assert_eq!(
            parse("button_play_clicked", &[true.into()]),
            Some(Toggle(true))
        );
        assert_eq!(
            parse("camera_smooth_changed", &[false.into()]),
            Some(Smooth(false))
        );
        assert_eq!(parse("select_free_view", &[]), Some(FreeView));
        assert_eq!(
            parse("sound_play", &[Number(1.)]),
            Some(Sound(ButtonSound::Hover))
        );
        assert_eq!(
            parse("select_player", &[Number(19.), Number(1.)]),
            Some(Follow(
                ReplayPlace::new(19).unwrap(),
                Perspective::ThirdPerson
            ))
        );
        for (seat, view) in [(0., 2.), (0., -1.), (20., 0.), (2.5, 1.)] {
            assert_eq!(parse("select_player", &[Number(seat), Number(view)]), None);
        }
        for name in [
            "exit_button_clicked",
            "sign_in_button_clicked",
            "profile_changed",
        ] {
            assert_eq!(parse(name, &[]), None);
        }
    }
}
