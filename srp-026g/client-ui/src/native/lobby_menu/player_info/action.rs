use super::super::action::Call;
use super::super::ids::{AccountId, MatchId};
use super::super::players::message::Place;
use super::super::results::listing::PlayerId;
use super::super::rooms::action::Seat;

/// Whose kits are asked. One ask at a time: the answer names nobody.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    Ranked(Place),
    /// A member of a room of the list.
    Member(AccountId),
    /// One of the player's own room.
    RoomMate(Seat),
    /// A player of a match's report.
    Reported {
        id: MatchId,
        player: PlayerId,
    },
}

impl Action {
    pub fn call(&self) -> Call {
        // The first three are numbers no player of a report has.
        let (how, who) = match self {
            Self::Ranked(place) => (0xFFFF_FF03, place.0.get()),
            Self::Member(account) => (0xFFFF_FF02, account.0),
            Self::RoomMate(seat) => (0xFFFF_FF04, seat.code()),
            Self::Reported { id, player } => (player.0, id.0),
        };
        Call::new(
            "victory_screen_request_player_data",
            [how.into(), who.into()],
        )
    }
}
