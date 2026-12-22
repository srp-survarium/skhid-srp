//! Whom a place of the match plays for ([`Side`]): one of two teams, or itself alone. `game/driven.rs` reads the roster's team
//! byte once ([`Side::of`]); nothing behind it sees that byte. And which bots share a tuning and a dial ([`Crew`]).

use std::fmt;

use survarium::v026g::maps::Sides;

pub(crate) use srp_validate::Team;

use super::view::Place;

/// Whom a place plays for. The allies of a place are the places of an equal side, its enemies all the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Team(Team),
    /// A match where every place plays for itself: this one's side.
    Lone(Place),
}

impl Side {
    /// The side of `place`, whose roster has the team byte `team`, in a match of `sides`.
    pub(crate) fn of(sides: Sides, place: Place, team: u8) -> Result<Self, BadSide> {
        let side = match sides {
            Sides::Teams => Team::of(team).map(Self::Team),
            Sides::Own => (team == srp_validate::own_side(place)).then_some(Self::Lone(place)),
        };
        side.ok_or(BadSide { sides, place, team })
    }

    /// Its team. A thing only a team has (a base, a container, a side of the map) is asked for with this.
    pub(crate) fn team(self) -> Option<Team> {
        match self {
            Self::Team(team) => Some(team),
            Self::Lone(_) => None,
        }
    }

    /// The team byte [`Self::of`] reads as this side, for what is written out (json, records), for a seed, and for the `u8`
    /// arguments of `hazards.rs` and `tactics/`, whose text is part of the map keys. Never an index, never compared.
    pub(crate) fn byte(self) -> u8 {
        match self {
            Self::Team(Team::First) => 0,
            Self::Team(Team::Second) => 1,
            Self::Lone(place) => srp_validate::own_side(place),
        }
    }
}

/// The notes say a side so, and the decision digest hashes them.
impl fmt::Display for Side {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Team(team) => write!(f, "team {}", team.index()),
            Self::Lone(place) => write!(f, "place {place}"),
        }
    }
}

/// A team byte that is no side in this match: an error of its setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BadSide {
    sides: Sides,
    place: Place,
    team: u8,
}

impl fmt::Display for BadSide {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { sides, place, team } = self;
        let shape = match sides {
            Sides::Teams => "two teams",
            Sides::Own => "every player alone",
        };
        write!(f, "place {place} has team {team}, which is no side in a match of {shape}")
    }
}

impl std::error::Error for BadSide {}

/// The bots that play by one tuning and share one difficulty dial and one memory of bad ground (`side_states::CrewState`). In a
/// match of two teams a team's bots are a crew; where every player is alone, all the bots are one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Crew(u8);

impl Crew {
    /// The most crews a match has: the columns of a count kept by crew.
    pub(crate) const MOST: usize = 2;

    /// The crews a match may have, by [`Self::index`].
    pub(super) const ALL: [Self; Self::MOST] = [Self(0), Self(1)];

    /// The crew of `side`'s bots. Only the match's tunings ask (`CrewTunings::crew_of`), so that a match's crews are made in one
    /// place.
    pub(super) fn of(side: Side) -> Self {
        match side {
            Side::Team(Team::First) => Self(0),
            Side::Team(Team::Second) => Self(1),
            Side::Lone(_) => Self(0),
        }
    }

    /// Its place among the match's crews, below [`Self::MOST`].
    pub(crate) fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// The bridge to the code that still keeps two of a thing, one a team (`[T; 2]`), or asks for "the other team". PR S5 of the
/// plan for Free for All with bots, which changes the last of that code, deletes it. Until then no match has a lone side: only
/// [`Side::of`] makes one, from a map of a mode the bots do not play (`ModeRules::of` refuses it first). One that came here all
/// the same would be read as some team's, so it stops the match.
pub(super) mod two_teams {
    use super::{Side, Team};

    /// Both sides of a match of two teams, in the order they are asked.
    pub(crate) const SIDES: [Side; 2] = [Side::Team(Team::First), Side::Team(Team::Second)];

    /// The place of `side`'s thing among the two.
    pub(crate) fn index(side: Side) -> usize {
        team(side).index()
    }

    /// The other team's side.
    pub(crate) fn other(side: Side) -> Side {
        Side::Team(team(side).other())
    }

    fn team(side: Side) -> Team {
        side.team().unwrap_or_else(|| panic!("{side} came to code that knows two teams only"))
    }
}

/// The sides the tests name.
#[cfg(test)]
impl Side {
    pub(crate) const FIRST: Self = Self::Team(Team::First);
    pub(crate) const SECOND: Self = Self::Team(Team::Second);

    /// The side of a stand-in's or a loop's team, 0 or 1.
    pub(crate) fn of_byte(team: u8) -> Self {
        Self::of(Sides::Teams, 0, team).expect("a team of a test is 0 or 1")
    }

    /// The sides of a roster by place, from its teams, 0 or 1.
    pub(crate) fn of_bytes(teams: &[u8]) -> Vec<Self> {
        teams.iter().map(|&team| Self::of_byte(team)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_match_of_two_teams_takes_teams_0_and_1_alone() {
        assert_eq!(Side::of(Sides::Teams, 5, 0), Ok(Side::FIRST));
        assert_eq!(Side::of(Sides::Teams, 5, 1), Ok(Side::SECOND));
        for team in 2..=u8::MAX {
            assert_eq!(Side::of(Sides::Teams, 5, team), Err(BadSide { sides: Sides::Teams, place: 5, team }));
        }
        let bad = Side::of(Sides::Teams, 5, 9).unwrap_err();
        assert_eq!(bad.to_string(), "place 5 has team 9, which is no side in a match of two teams");
    }

    /// The server's own bytes (`maps::free_for_all_team`), and no other: a team's, or another place's, is a mistake of the setup.
    #[test]
    fn a_match_of_lone_players_takes_each_places_own_byte_alone() {
        for place in 0..srp_validate::MAX_PLAYERS {
            let own = survarium::v026g::maps::free_for_all_team(place);
            for team in 0..=u8::MAX {
                let side = Side::of(Sides::Own, place, team);
                if team == own {
                    assert_eq!(side, Ok(Side::Lone(place)));
                } else {
                    assert_eq!(side, Err(BadSide { sides: Sides::Own, place, team }));
                }
            }
        }
        let bad = Side::of(Sides::Own, 3, 1).unwrap_err();
        assert_eq!(bad.to_string(), "place 3 has team 1, which is no side in a match of every player alone");
    }

    /// Allies are equal sides: no two lone places are.
    #[test]
    fn a_side_is_its_teams_or_its_places_own() {
        assert_eq!((Side::FIRST.team(), Side::SECOND.team()), (Some(Team::First), Some(Team::Second)));
        assert_eq!(Side::Lone(1).team(), None);
        assert_ne!(Side::Lone(1), Side::Lone(3));
        assert_ne!(Side::Lone(1), Side::SECOND);
    }

    #[test]
    fn the_byte_is_the_one_the_side_was_made_from() {
        for team in 0..2 {
            assert_eq!(Side::of_byte(team).byte(), team);
        }
        for place in 0..srp_validate::MAX_PLAYERS {
            let side = Side::Lone(place);
            assert_eq!(Side::of(Sides::Own, place, side.byte()), Ok(side));
        }
    }

    #[test]
    fn a_side_prints_as_the_notes_say_it() {
        assert_eq!(Side::FIRST.to_string(), "team 0");
        assert_eq!(Side::SECOND.to_string(), "team 1");
        assert_eq!(Side::Lone(7).to_string(), "place 7");
    }

    /// A team's bots are a crew of their own; all the lone sides' bots are one.
    #[test]
    fn a_crew_is_a_teams_or_every_lone_bots() {
        assert_eq!([Side::FIRST, Side::SECOND].map(|side| Crew::of(side).index()), [0, 1]);
        assert!((0..srp_validate::MAX_PLAYERS).all(|place| Crew::of(Side::Lone(place)) == Crew::of(Side::Lone(0))));
        assert!(Crew::of(Side::SECOND).index() < Crew::MOST);
    }

    #[test]
    fn the_bridge_knows_two_teams() {
        assert_eq!(two_teams::SIDES, [Side::FIRST, Side::SECOND]);
        assert_eq!(two_teams::SIDES.map(two_teams::index), [0, 1]);
        assert_eq!(two_teams::SIDES.map(two_teams::other), [Side::SECOND, Side::FIRST]);
    }

    #[test]
    #[should_panic(expected = "place 6 came to code that knows two teams only")]
    fn the_bridge_stops_at_a_lone_side() {
        two_teams::index(Side::Lone(6));
    }
}
