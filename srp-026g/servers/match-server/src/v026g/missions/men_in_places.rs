//! Which of a mission's people has which place of the match.

use mission::cast::Cast;

/// Whose a place of the match is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Whose {
    Player,
    /// A body of the server's. None: it is nobody's.
    Body(Option<usize>),
}

/// Who has which place. A man is told by his place in the mission's list ([`Cast::men`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenInPlaces {
    /// By the match's places.
    whose: Vec<Whose>,
    /// By the mission's list.
    of_men: Vec<Option<usize>>,
}

impl MenInPlaces {
    /// As a match begins: the first body is the first man's, and so on. `are_bodies`: of each of the match's places, whether the server
    /// plays it.
    pub(crate) fn of(cast: &Cast, are_bodies: impl IntoIterator<Item = bool>) -> MenInPlaces {
        let mut men = 0..cast.men().len();
        let whose: Vec<Whose> = are_bodies.into_iter().map(|is_body| if is_body { Whose::Body(men.next()) } else { Whose::Player }).collect();
        let of_men = (0..cast.men().len()).map(|man| whose.iter().position(|&whose| whose == Whose::Body(Some(man))));
        MenInPlaces { of_men: of_men.collect(), whose }
    }

    /// The place that is this man's.
    pub fn place_of(&self, man: usize) -> Option<usize> {
        self.of_men.get(man).copied().flatten()
    }

    /// The man whose this place is. None: it is a player's, or nobody's.
    pub fn man_at(&self, place: usize) -> Option<usize> {
        match self.whose.get(place)? {
            Whose::Body(man) => *man,
            Whose::Player => None,
        }
    }

    /// Each man's place, by the mission's list.
    pub fn of_men(&self) -> impl Iterator<Item = Option<usize>> {
        self.of_men.iter().copied()
    }

    /// The places that the players have.
    pub fn players(&self) -> impl Iterator<Item = usize> {
        self.all(|whose| whose == Whose::Player)
    }

    /// The places that are bodies of the server's.
    pub fn bodies(&self) -> impl Iterator<Item = usize> {
        self.all(|whose| whose != Whose::Player)
    }

    fn all(&self, is_meant: impl Fn(Whose) -> bool) -> impl Iterator<Item = usize> {
        self.whose.iter().enumerate().filter(move |&(_, &whose)| is_meant(whose)).map(|(place, _)| place)
    }

    /// Of a match of so many players and a body for every man behind them.
    #[cfg(test)]
    pub(crate) fn behind(players: usize, cast: &Cast) -> MenInPlaces {
        MenInPlaces::of(cast, (0..players + cast.men().len()).map(|place| place >= players))
    }
}

#[cfg(test)]
mod tests {
    use mission::kept_mission;

    use super::*;

    /// The kept mission has four men.
    #[test]
    fn each_man_has_the_next_body_whatever_lies_between() {
        let men = MenInPlaces::of(&kept_mission().cast, [false, true, true, false, true, true, true]);
        assert_eq!(men.of_men().collect::<Vec<_>>(), [Some(1), Some(2), Some(4), Some(5)]);
        assert_eq!([0, 2, 3, 5, 6, 7].map(|place| men.man_at(place)), [None, Some(1), None, Some(3), None, None]);
        assert_eq!((men.place_of(3), men.place_of(4)), (Some(5), None));
        assert_eq!(men.players().collect::<Vec<_>>(), [0, 3]);
        assert_eq!(men.bodies().collect::<Vec<_>>(), [1, 2, 4, 5, 6], "with the one that is nobody's");
    }

    #[test]
    fn a_man_for_whom_no_body_is_left_has_no_place() {
        let men = MenInPlaces::of(&kept_mission().cast, [false, true, true]);
        assert_eq!(men.of_men().collect::<Vec<_>>(), [Some(1), Some(2), None, None]);
    }
}
