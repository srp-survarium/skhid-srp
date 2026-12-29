//! Who sits at each place of a stand-in match ([`Seat`]): two teams, or a room of lone players.

use survarium::v026g::lobby::rooms::RoomSize;
use survarium::v026g::maps::Sides;

use super::super::side::{Crew, Side};
use super::super::tuning::CrewTunings;

/// Whom a place plays for, and the crew whose tuning its bot plays by. The crew is the column of every count the stand-in and the
/// tallies keep two of: the team in a match of two teams; in a room of lone players all are one crew, or two arms (`SRP_BENCH_ARMS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Seat {
    pub(crate) side: Side,
    pub(crate) crew: Crew,
}

impl Seat {
    /// The seats of two teams, from each place's team, 0 or 1.
    pub(crate) fn of_teams(teams: &[u8]) -> Vec<Self> {
        teams.iter().map(|&team| Side::of_byte(team)).map(|side| Self { side, crew: Crew::of(side) }).collect()
    }

    /// The seats of a match of `size` whose crews are `tunings`': two teams, the first team's places first, or a lone player at each
    /// place.
    pub(crate) fn of_room(size: RoomSize, tunings: &CrewTunings) -> Vec<Self> {
        let first_team = size.places() / 2;
        (0..size.places())
            .map(|place| match size.sides() {
                Sides::Teams => Side::of_byte(u8::from(place >= first_team)),
                Sides::Own => Side::Lone(place),
            })
            .map(|side| Self { side, crew: tunings.crew_of(side) })
            .collect()
    }
}

/// How the bench names a room in its lines and files: `8v8`, or `10ffa` for ten lone players.
pub(crate) fn room_label(size: RoomSize) -> String {
    match size {
        RoomSize::ASide(n) => format!("{n}v{n}"),
        RoomSize::InAll(n) => format!("{n}ffa"),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::super::tuning::{FirstHas, Tuning};
    use super::*;

    fn tunings() -> CrewTunings {
        CrewTunings::new(Arc::new(Tuning::default()))
    }

    #[test]
    fn a_room_of_two_teams_seats_the_first_team_first() {
        assert_eq!(Seat::of_room(RoomSize::ASide(2), &tunings()), Seat::of_teams(&[0, 0, 1, 1]));
        assert_eq!(room_label(RoomSize::ASide(8)), "8v8");
    }

    #[test]
    fn a_lone_room_is_one_crew_or_two_arms_by_place() {
        let crews = |tunings: &CrewTunings| -> Vec<usize> {
            let seats = Seat::of_room(RoomSize::InAll(5), tunings);
            assert!(seats.iter().enumerate().all(|(place, seat)| seat.side == Side::Lone(place)));
            seats.iter().map(|seat| seat.crew.index()).collect()
        };
        assert_eq!(crews(&tunings()), [0; 5]);
        let mut arms = tunings();
        arms.split_by_place(FirstHas::Even);
        assert_eq!(crews(&arms), [0, 1, 0, 1, 0]);
        arms.split_by_place(FirstHas::Odd);
        assert_eq!(crews(&arms), [1, 0, 1, 0, 1]);
        assert_eq!(room_label(RoomSize::InAll(10)), "10ffa");
    }
}
