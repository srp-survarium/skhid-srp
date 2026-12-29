use super::super::action::Call;
use super::super::ids::AccountId;
use super::super::players::message::Place;
use super::super::rooms::action::Seat;

/// Whose kits are asked. One ask at a time: the answer names nobody.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    Ranked(Place),
    /// A member of a room of the list.
    Member(AccountId),
    /// One of the player's own room.
    RoomMate(Seat),
}

impl Action {
    pub fn call(&self) -> Call {
        // Numbers no player of a report has.
        let (how, who) = match self {
            Self::Ranked(place) => (0xFFFF_FF03u32, place.0.get()),
            Self::Member(account) => (0xFFFF_FF02, account.0),
            Self::RoomMate(seat) => (0xFFFF_FF04, seat.code()),
        };
        Call::new(
            "victory_screen_request_player_data",
            [how.into(), who.into()],
        )
    }
}
