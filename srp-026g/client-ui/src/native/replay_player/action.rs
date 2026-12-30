//! What the replay player asks of the game is `ui_abi::ReplayAction`. This
//! is each action as the call the old movie made for it, which
//! `game_world_ui::scaleform_callback` (0x233D30) answers.
use crate::Value;
use ui_abi::ReplayAction;

/// The inverse of `replay::parse`.
pub(super) fn call(action: ReplayAction) -> (&'static str, Vec<Value>) {
    match action {
        ReplayAction::Toggle(playing) => ("button_play_clicked", vec![playing.into()]),
        ReplayAction::Seek(position) => ("update_position", vec![position.millis().into()]),
        ReplayAction::Rate(rate) => ("update_play_speed", vec![rate.get().into()]),
        ReplayAction::Smooth(smooth) => ("camera_smooth_changed", vec![smooth.into()]),
        ReplayAction::FreeView => ("select_free_view", vec![]),
        ReplayAction::Follow(place, view) => (
            "select_player",
            vec![place.index().into(), (view as u32).into()],
        ),
        ReplayAction::Sound(sound) => ("sound_play", vec![(sound as u32).into()]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::parse;
    use ui_abi::{ButtonSound, Perspective, PlaybackRate, Position, ReplayPlace};

    #[test]
    fn the_host_reads_each_call_back_as_its_action() {
        let place = ReplayPlace::new(19).unwrap();
        for action in [
            ReplayAction::Toggle(true),
            ReplayAction::Toggle(false),
            ReplayAction::Seek(Position::from_millis(u32::MAX)),
            ReplayAction::Rate(PlaybackRate::new(0.01).unwrap()),
            ReplayAction::Smooth(false),
            ReplayAction::FreeView,
            ReplayAction::Follow(place, Perspective::FirstPerson),
            ReplayAction::Follow(place, Perspective::ThirdPerson),
            ReplayAction::Sound(ButtonSound::Click),
            ReplayAction::Sound(ButtonSound::Hover),
        ] {
            let (name, args) = call(action);
            assert_eq!(parse(name, &args), Some(action), "{name}");
        }
    }
}
