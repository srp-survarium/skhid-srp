//! Whom a place of the match plays for ([`Side`]): one of two teams, a party, or itself alone. `game/driven.rs` reads the roster's
//! team byte once ([`Side::of`]); nothing behind it sees that byte. And which bots share a tuning and a dial ([`Crew`]).

use std::collections::BTreeMap;
use std::fmt;

use survarium::v026g::maps::Sides;

pub(crate) use srp_validate::Team;

use super::view::Place;

/// The two teams, by their index.
pub(crate) const TEAMS: [Team; 2] = [Team::First, Team::Second];

/// Into what sides the places of a match are split.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchShape {
    /// Two teams.
    Teams,
    /// As many sides as the match names, each with mates and without a base: the guards of a place, and the players who come for them.
    Parties,
    /// Every player alone.
    Alone,
}

/// The shape of a match by the game's own rule.
impl From<Sides> for MatchShape {
    fn from(sides: Sides) -> Self {
        match sides {
            Sides::Teams => Self::Teams,
            Sides::Own => Self::Alone,
        }
    }
}

impl MatchShape {
    /// Whether its bots play by the rules that were made for the matches without teams: how a gun is judged by its sights, and how a body
    /// stuck in a zone gets out. Two teams' bots keep to the older ones until their own bench of them.
    pub(crate) fn by_newer_rules(self) -> bool {
        match self {
            Self::Teams => false,
            Self::Parties | Self::Alone => true,
        }
    }
}

impl fmt::Display for MatchShape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Teams => "two teams",
            Self::Parties => "parties",
            Self::Alone => "every player alone",
        })
    }
}

/// One side of a match of parties: a mission's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Party(mission_rule::Side);

impl Party {
    /// The party whose places have the roster's team byte `team`.
    fn of_team(team: u8) -> Option<Self> {
        mission_rule::Side::of_team(team).map(Self)
    }
}

/// What a side has: each rung with all below it. A play and a stage of the commander say what they need ([`Side::has`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Has {
    /// The bot itself and nobody else.
    Itself,
    /// Mates to share work and word with.
    Mates,
    /// A base too, as one of two teams has: a side of the map, containers, units and points of its own.
    Base,
}

/// Whom a place plays for. The mates of a place are the places of an equal side; who its foes are, the match says ([`Relations`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Team(Team),
    /// Mates, and no base.
    Party(Party),
    /// A match where every place plays for itself: this one's side.
    Lone(Place),
}

impl Side {
    /// The side of `place`, whose roster has the team byte `team`, in a match of `shape`.
    pub(crate) fn of(shape: MatchShape, place: Place, team: u8) -> Result<Self, BadSide> {
        let side = match shape {
            MatchShape::Teams => Team::of(team).map(Self::Team),
            MatchShape::Parties => Party::of_team(team).map(Self::Party),
            MatchShape::Alone => (team == srp_validate::own_side(place)).then_some(Self::Lone(place)),
        };
        side.ok_or(BadSide { shape, place, team })
    }

    /// This side of a mission.
    pub(crate) fn of_party(side: mission_rule::Side) -> Self {
        Self::Party(Party(side))
    }

    /// The shape of the match it is a side of.
    pub(crate) fn shape(self) -> MatchShape {
        match self {
            Self::Team(_) => MatchShape::Teams,
            Self::Party(_) => MatchShape::Parties,
            Self::Lone(_) => MatchShape::Alone,
        }
    }

    /// What it has.
    pub(crate) fn has(self) -> Has {
        match self {
            Self::Team(_) => Has::Base,
            Self::Party(_) => Has::Mates,
            Self::Lone(_) => Has::Itself,
        }
    }

    pub(crate) fn has_mates(self) -> bool {
        self.has() >= Has::Mates
    }

    pub(crate) fn has_base(self) -> bool {
        self.has() >= Has::Base
    }

    /// Its team. A thing only a team has (a container, a unit, points) is found with this.
    pub(crate) fn team(self) -> Option<Team> {
        match self {
            Self::Team(team) => Some(team),
            Self::Party(_) | Self::Lone(_) => None,
        }
    }

    /// The team byte [`Self::of`] reads as this side, for what is written out (json, records), for a seed, and for the `u8`
    /// arguments of `hazards.rs` and `tactics/`, whose text is part of the map keys. Never an index, never compared.
    pub(crate) fn byte(self) -> u8 {
        match self {
            Self::Team(Team::First) => 0,
            Self::Team(Team::Second) => 1,
            Self::Party(Party(side)) => side.team(),
            Self::Lone(place) => srp_validate::own_side(place),
        }
    }
}

/// How the sides of a match stand to each other. Teams and players alone are all foes; so are parties, but for those that the match
/// has leave each other alone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Relations {
    /// Each two sides that leave each other alone, and no more.
    at_peace: Vec<[Side; 2]>,
    /// Each two sides that stand together.
    allied: Vec<[Side; 2]>,
    /// The men whom their enemies treat in a way of their own.
    treated: BTreeMap<Place, Treated>,
    /// The fight of the match is over before the match is: no side fights another any more.
    is_fight_over: bool,
}

/// How his enemies treat one man.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Treated {
    /// A man of a group neither sees nor hears him while he is calm, wary or suspicious.
    pub(crate) unnoticed: bool,
    /// They aim at him only if there is nobody else to aim at.
    pub(crate) chosen_last: bool,
}

impl Relations {
    /// Of a match in which these leave each other alone, two by two, and no more.
    pub(crate) fn with_peace_between(pairs: impl IntoIterator<Item = [Side; 2]>) -> Self {
        Self { at_peace: pairs.into_iter().collect(), ..Self::default() }
    }

    /// And these stand together, two by two.
    pub(crate) fn with_allies(self, pairs: impl IntoIterator<Item = [Side; 2]>) -> Self {
        Self { allied: pairs.into_iter().collect(), ..self }
    }

    /// How his enemies treat the man at `place` now. Whoever senses or chooses one asks here.
    pub(crate) fn treated(&self, place: Place) -> Treated {
        self.treated.get(&place).copied().unwrap_or_default()
    }

    pub(crate) fn treat(&mut self, place: Place, treated: Treated) {
        self.treated.insert(place, treated);
    }

    /// The sides stand to each other as in `now`; how men are treated and whether the fight is over stay.
    pub(crate) fn stand_anew(&mut self, now: Relations) {
        (self.at_peace, self.allied) = (now.at_peace, now.allied);
    }

    /// From now on nobody has a foe. Who stands with whom stays.
    pub(crate) fn end_the_fight(&mut self) {
        self.is_fight_over = true;
    }

    /// Whether `one`'s men fight `other`'s. The same both ways round.
    pub(crate) fn foes(&self, one: Side, other: Side) -> bool {
        !self.is_fight_over && !self.are_allies(one, other) && !is_among(&self.at_peace, one, other)
    }

    /// Whether what befalls `one`'s men is `other`'s business: they are the same side, or stand together. The same both ways round.
    pub(crate) fn are_allies(&self, one: Side, other: Side) -> bool {
        one == other || is_among(&self.allied, one, other)
    }
}

fn is_among(pairs: &[[Side; 2]], one: Side, other: Side) -> bool {
    pairs.iter().any(|&pair| pair == [one, other] || pair == [other, one])
}

/// The part of a side that a place stands in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// The side is one: every team, every player alone, and a party that the match does not divide.
    Whole,
    /// One of its groups, by the number the match gives it: the guards of one camp, the pair on one road.
    Group(u8),
}

/// Whose knowledge it is: what one bot of a scope senses all its bots know, and one commander gives them their plays. It is a whole side,
/// or one group of a party. Who is a foe is told by the [`Side`], never by the scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    side: Side,
    part: Part,
}

impl From<Side> for Scope {
    fn from(side: Side) -> Self {
        Self::whole(side)
    }
}

impl Scope {
    /// `team`'s: its players share all they know.
    pub(crate) fn of_team(team: Team) -> Self {
        Self::whole(Side::Team(team))
    }

    /// Of a place in `part` of `side`.
    pub(crate) fn of(side: Side, part: Part) -> Self {
        Self { side, part }
    }

    /// All of `side`.
    pub(crate) fn whole(side: Side) -> Self {
        Self { side, part: Part::Whole }
    }

    /// The side its bots play for.
    pub(crate) fn side(self) -> Side {
        self.side
    }

    pub(crate) fn part(self) -> Part {
        self.part
    }

    /// Whether its bots read the match's screen: the score, who lives, and the kill feed. A mission's men have none, and know what they
    /// see, hear and are told.
    pub(crate) fn reads_the_screen(self) -> bool {
        match self.part {
            Part::Whole => true,
            Part::Group(_) => false,
        }
    }
}

impl fmt::Display for Scope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.part {
            Part::Whole => self.side.fmt(f),
            Part::Group(number) => write!(f, "{}, group {number}", self.side),
        }
    }
}

/// The notes say a side so, and the decision digest hashes them.
impl fmt::Display for Side {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Team(team) => write!(f, "team {}", team.index()),
            Self::Party(Party(side)) => write!(f, "party {}", side.get()),
            Self::Lone(place) => write!(f, "place {place}"),
        }
    }
}

/// A team byte that is no side in this match: an error of its setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BadSide {
    shape: MatchShape,
    place: Place,
    team: u8,
}

impl fmt::Display for BadSide {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { shape, place, team } = self;
        write!(f, "place {place} has team {team}, which is no side in a match of {shape}")
    }
}

impl std::error::Error for BadSide {}

/// The bots that play by one tuning and share one difficulty dial and one memory of bad ground (`side_states::CrewState`), and
/// that a count for the log sums in one column. In a match of two teams a team's bots are a crew; in any other match all the bots are
/// one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Crew(u8);

impl Crew {
    /// The most crews a match has: the columns of a count kept by crew.
    pub(crate) const MOST: usize = 2;

    /// The crews a match may have, by [`Self::index`].
    pub(super) const ALL: [Self; Self::MOST] = [Self(0), Self(1)];

    /// The crew of `side`'s bots. Only the match's tunings ask (`CrewTunings::crew_of`), so that a match's crews are made in one place
    /// (and [`column`], for the tests' counts, which are their thread's and have no match to ask).
    pub(super) fn of(side: Side) -> Self {
        match side {
            Side::Team(Team::First) => Self(0),
            Side::Team(Team::Second) => Self(1),
            Side::Party(_) | Side::Lone(_) => Self(0),
        }
    }

    /// Its place among the match's crews, below [`Self::MOST`].
    pub(crate) fn index(self) -> usize {
        usize::from(self.0)
    }

    /// What the log and the bench call it in a match of `shape` that has `crews` crews: "team 0"; of parties, "the match"; where every
    /// player is alone, "the room", or "crew 0" where the room has two (the bench's arms).
    pub(super) fn name(self, shape: MatchShape, crews: usize) -> String {
        match (shape, crews) {
            (MatchShape::Teams, _) => format!("team {}", self.0),
            (MatchShape::Parties, _) => "the match".to_owned(),
            (MatchShape::Alone, 1) => "the room".to_owned(),
            (MatchShape::Alone, _) => format!("crew {}", self.0),
        }
    }
}

/// The column of a two-column count that `side` fills: its crew's, in the match this thread made last ([`tell_columns`]); a side
/// that match did not name is [`Crew::of`]'s. The tests' and the bench's counts are their thread's, as a match is played on one, and
/// are counted where nothing but the side is at hand; the server's own logs ask the match (`SideStates::by_crew`).
#[cfg(test)]
pub(crate) fn column(side: Side) -> usize {
    COLUMNS.with_borrow(|crews| crews.iter().find(|&&(of, _)| of == side).map_or(Crew::of(side), |&(_, crew)| crew)).index()
}

/// What the columns of [`column`] are of, by [`Crew::name`]: the crews of the match this thread made last, two teams where it made
/// none.
#[cfg(test)]
pub(crate) fn column_names() -> Vec<String> {
    let (shape, crews) = COLUMNS.with_borrow(|told| match told.first().map(|(side, _)| side.shape()) {
        None | Some(MatchShape::Teams) => (MatchShape::Teams, Crew::MOST),
        Some(shape) => (shape, told.iter().map(|(_, crew)| crew.index() + 1).fold(0, usize::max)),
    });
    Crew::ALL[..crews].iter().map(|crew| crew.name(shape, crews)).collect()
}

/// The crews of the match this thread makes, for its counts' columns: `SideStates::new` tells them.
#[cfg(test)]
pub(super) fn tell_columns(crews: Vec<(Side, Crew)>) {
    COLUMNS.set(crews);
}

#[cfg(test)]
thread_local! {
    static COLUMNS: std::cell::RefCell<Vec<(Side, Crew)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The crews the tests name.
#[cfg(test)]
impl Crew {
    pub(crate) const FIRST: Self = Self(0);
    pub(crate) const SECOND: Self = Self(1);
}

#[cfg(test)]
impl Party {
    /// The mission's side `number`.
    pub(crate) fn numbered(number: u8) -> Self {
        Self(mission_rule::Side::new(number).expect("a mission has so many sides"))
    }
}

/// A match whose parties of the numbers in each pair leave each other alone.
#[cfg(test)]
impl Relations {
    pub(crate) fn at_peace_for_test(pairs: &[[u8; 2]]) -> Self {
        Self::with_peace_between(pairs.iter().map(|pair| pair.map(Side::party)))
    }
}

/// The scopes the tests name: the two teams'.
#[cfg(test)]
impl Scope {
    pub(crate) const FIRST: Self = Self { side: Side::FIRST, part: Part::Whole };
    pub(crate) const SECOND: Self = Self { side: Side::SECOND, part: Part::Whole };

    /// The group `number` of `party`.
    pub(crate) fn of_group(party: Party, number: u8) -> Self {
        Self::of(Side::Party(party), Part::Group(number))
    }
}

/// The sides the tests name.
#[cfg(test)]
impl Side {
    pub(crate) const FIRST: Self = Self::Team(Team::First);
    pub(crate) const SECOND: Self = Self::Team(Team::Second);

    /// The side of a stand-in's or a loop's team, 0 or 1.
    pub(crate) fn of_byte(team: u8) -> Self {
        Self::of(MatchShape::Teams, 0, team).expect("a team of a test is 0 or 1")
    }

    /// The mission's side `number`.
    pub(crate) fn party(number: u8) -> Self {
        Self::Party(Party::numbered(number))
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
        assert_eq!(Side::of(MatchShape::Teams, 5, 0), Ok(Side::FIRST));
        assert_eq!(Side::of(MatchShape::Teams, 5, 1), Ok(Side::SECOND));
        for team in 2..=u8::MAX {
            assert_eq!(Side::of(MatchShape::Teams, 5, team), Err(BadSide { shape: MatchShape::Teams, place: 5, team }));
        }
        let bad = Side::of(MatchShape::Teams, 5, 9).unwrap_err();
        assert_eq!(bad.to_string(), "place 5 has team 9, which is no side in a match of two teams");
    }

    /// The game's neutral (2) and none (3) are no sides, and a team past a mission's last side is a mistake of the setup.
    #[test]
    fn a_match_of_parties_takes_the_teams_of_a_missions_sides() {
        let taken: Vec<u8> = (0..=u8::MAX).filter(|&team| Side::of(MatchShape::Parties, 5, team).is_ok()).collect();
        assert_eq!(taken, [0, 1, 4, 5, 6, 7, 8, 9]);
        for (number, team) in (0..).zip(taken) {
            assert_eq!(Side::of(MatchShape::Parties, 5, team), Ok(Side::party(number)));
            assert_eq!(Side::party(number).byte(), team);
        }
        assert_ne!(Side::party(0), Side::FIRST);
        let bad = Side::of(MatchShape::Parties, 5, 2).unwrap_err();
        assert_eq!(bad.to_string(), "place 5 has team 2, which is no side in a match of parties");
    }

    /// The server's own bytes (`maps::free_for_all_team`), and no other: a team's, or another place's, is a mistake of the setup.
    #[test]
    fn a_match_of_lone_players_takes_each_places_own_byte_alone() {
        for place in 0..srp_validate::MAX_PLAYERS {
            let own = survarium::v026g::maps::free_for_all_team(place);
            for team in 0..=u8::MAX {
                let side = Side::of(MatchShape::Alone, place, team);
                if team == own {
                    assert_eq!(side, Ok(Side::Lone(place)));
                } else {
                    assert_eq!(side, Err(BadSide { shape: MatchShape::Alone, place, team }));
                }
            }
        }
        let bad = Side::of(MatchShape::Alone, 3, 1).unwrap_err();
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

    /// Every other side is a foe, but for the parties at peace, and that holds both ways round.
    #[test]
    fn every_other_side_is_a_foe_but_for_the_parties_at_peace() {
        let [players, bandits, army, captive] = [0, 1, 4, 5].map(Side::party);
        let relations = Relations::at_peace_for_test(&[[1, 5], [5, 0]]);
        for (one, other, foes) in [
            (bandits, players, true),
            (bandits, army, true),
            (bandits, captive, false),
            (players, captive, false),
            (army, captive, true),
            (bandits, bandits, false),
            (Side::FIRST, Side::SECOND, true),
            (Side::Lone(1), Side::Lone(5), true),
            (Side::Lone(1), Side::Lone(1), false),
        ] {
            assert_eq!([relations.foes(one, other), relations.foes(other, one)], [foes; 2], "{one}, {other}");
        }
        assert!(Relations::default().foes(bandits, captive));
    }

    #[test]
    fn sides_that_stand_together_are_no_foes_and_those_at_peace_no_allies() {
        let [players, bandits, army, captive] = [0, 1, 4, 5].map(Side::party);
        let relations = Relations::with_peace_between([[bandits, captive]]).with_allies([[army, players]]);
        for (one, other, allies, foes) in [
            (players, army, true, false),
            (bandits, bandits, true, false),
            (bandits, captive, false, false),
            (bandits, army, false, true),
        ] {
            for (one, other) in [(one, other), (other, one)] {
                assert_eq!((relations.are_allies(one, other), relations.foes(one, other)), (allies, foes), "{one}, {other}");
            }
        }
    }

    #[test]
    fn after_the_fight_nobody_has_a_foe_and_allies_stay_allies() {
        let [players, bandits, army] = [0, 1, 4].map(Side::party);
        let mut relations = Relations::default().with_allies([[army, players]]);
        assert!(relations.foes(bandits, army));
        relations.end_the_fight();
        for (one, other) in [(bandits, army), (players, bandits)] {
            assert!(!relations.foes(one, other) && !relations.are_allies(one, other), "{one}, {other}");
        }
        assert!(relations.are_allies(army, players));
    }

    /// A rung has all below it: a team has mates and a base, a party mates alone, a lone player neither.
    #[test]
    fn a_team_has_a_base_a_party_its_mates_and_a_lone_player_himself() {
        assert!(Has::Itself < Has::Mates && Has::Mates < Has::Base);
        assert_eq!((Side::FIRST.has_mates(), Side::FIRST.has_base()), (true, true));
        assert_eq!((Side::party(1).has_mates(), Side::party(1).has_base()), (true, false));
        assert_eq!((Side::Lone(1).has_mates(), Side::Lone(1).has_base()), (false, false));
    }

    #[test]
    fn the_byte_is_the_one_the_side_was_made_from() {
        for team in 0..2 {
            assert_eq!(Side::of_byte(team).byte(), team);
        }
        for place in 0..srp_validate::MAX_PLAYERS {
            let side = Side::Lone(place);
            assert_eq!(Side::of(MatchShape::Alone, place, side.byte()), Ok(side));
        }
    }

    #[test]
    fn a_side_prints_as_the_notes_say_it() {
        assert_eq!(Side::FIRST.to_string(), "team 0");
        assert_eq!(Side::SECOND.to_string(), "team 1");
        assert_eq!(Side::party(4).to_string(), "party 4");
        assert_eq!(Side::Lone(7).to_string(), "place 7");
    }

    /// A team's bots are a crew of their own; the bots of all parties are one, and all the lone sides' bots.
    #[test]
    fn a_crew_is_a_teams_or_all_the_bots_of_a_match_without_teams() {
        assert_eq!([Side::FIRST, Side::SECOND].map(|side| Crew::of(side).index()), [0, 1]);
        assert_eq!([0, 1, 4, 7].map(|number| Crew::of(Side::party(number)).index()), [0; 4]);
        assert!((0..srp_validate::MAX_PLAYERS).all(|place| Crew::of(Side::Lone(place)) == Crew::of(Side::Lone(0))));
        assert!(Crew::of(Side::SECOND).index() < Crew::MOST);
    }

    /// A count of the tests' goes to the crew the thread's match gave its side; with no match, to a team's or the lone bots' one. The
    /// columns have the names of that match's crews.
    #[test]
    fn a_tests_count_has_the_columns_of_its_threads_match() {
        tell_columns(Vec::new());
        assert_eq!([Side::FIRST, Side::SECOND, Side::Lone(2), Side::Lone(3)].map(column), [0, 1, 0, 0]);
        assert_eq!(column_names(), ["team 0", "team 1"]);
        tell_columns(vec![(Side::Lone(2), Crew::FIRST), (Side::Lone(3), Crew::SECOND)]);
        assert_eq!([Side::Lone(2), Side::Lone(3), Side::Lone(5)].map(column), [0, 1, 0]);
        assert_eq!(column_names(), ["crew 0", "crew 1"]);
        tell_columns(vec![(Side::Lone(2), Crew::FIRST), (Side::Lone(3), Crew::FIRST)]);
        assert_eq!(column_names(), ["the room"]);
        tell_columns(vec![(Side::party(1), Crew::FIRST), (Side::party(4), Crew::FIRST)]);
        assert_eq!(column_names(), ["the match"]);
        tell_columns(vec![(Side::FIRST, Crew::FIRST), (Side::SECOND, Crew::SECOND)]);
        assert_eq!(column_names(), ["team 0", "team 1"]);
        tell_columns(Vec::new());
    }
}
