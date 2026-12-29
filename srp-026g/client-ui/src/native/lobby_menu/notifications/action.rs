use super::super::action::Call;
use super::super::ids::MatchId;
use super::super::ranking::REPLAY;

/// The player's number that asks for the match's replay instead.
const ASK_REPLAY: u32 = 0xFFFF_FF01;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    AskReplay(MatchId),
    /// How far it is, answered by `Message::Replay`.
    PollReplay,
    Download,
}

impl Action {
    pub fn call(&self) -> Call {
        match self {
            Self::AskReplay(id) => Call::new(
                "victory_screen_request_player_data",
                [ASK_REPLAY.into(), id.0.into()],
            ),
            Self::PollReplay => Call::ask(REPLAY),
            Self::Download => Call::bare("video_tutorial_link_clicked"),
        }
    }
}
