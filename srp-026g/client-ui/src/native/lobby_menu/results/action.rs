use super::super::action::Call;
use super::super::ids::{ItemId, MatchId};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    Close,
    /// A drop card, a voucher the account owns.
    UseCard {
        id: MatchId,
        card: ItemId,
    },
    /// The kits of a player of the report, by their number in it.
    AskKits {
        id: MatchId,
        player: u32,
    },
}

impl Action {
    pub fn call(&self) -> Call {
        match self {
            Self::Close => Call::bare("close_victory_screen"),
            Self::UseCard { id, card } => {
                Call::new("use_drop_card", [id.0.into(), card.0.get().into()])
            }
            Self::AskKits { id, player } => Call::new(
                "victory_screen_request_player_data",
                [(*player).into(), id.0.into()],
            ),
        }
    }
}
