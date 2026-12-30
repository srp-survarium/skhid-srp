use super::super::action::Call;
use super::super::ids::{ItemId, MatchId};

/// A drop card, a voucher the account owns, used on a match.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct CardUse {
    pub id: MatchId,
    pub card: ItemId,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    Close,
    UseCard(CardUse),
}

impl Action {
    pub fn call(&self) -> Call {
        match self {
            Self::Close => Call::bare("close_victory_screen"),
            Self::UseCard(CardUse { id, card }) => {
                Call::new("use_drop_card", [id.0.into(), card.0.get().into()])
            }
        }
    }
}
