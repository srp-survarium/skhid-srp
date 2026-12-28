//! Which of a mission's people has which place of the match.

use std::collections::BTreeMap;

use mission::bodies::Wardrobe;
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
    /// By the mission's list: the body that is his own ([`Wardrobe::own`]).
    own: Vec<Option<usize>>,
    /// By the mission's list: the places that each man can have, and the number of his outfit there.
    outfits: Vec<BTreeMap<usize, usize>>,
}

impl MenInPlaces {
    /// As a match begins: the first body of the wardrobe has the first place that is a body, and so on, and each is the man's whose own
    /// it is. `are_bodies`: of each of the match's places, whether the server plays it.
    pub(crate) fn of(cast: &Cast, wardrobe: &Wardrobe, are_bodies: impl IntoIterator<Item = bool>) -> MenInPlaces {
        let men = cast.men();
        let mut whose: Vec<Whose> = are_bodies.into_iter().map(|is_body| if is_body { Whose::Body(None) } else { Whose::Player }).collect();
        let places: Vec<usize> = (0..whose.len()).filter(|&place| whose[place] != Whose::Player).collect();
        let of_men: Vec<Option<usize>> = (0..men.len()).map(|man| places.get(wardrobe.own(man)?).copied()).collect();
        for (man, place) in of_men.iter().enumerate() {
            if let Some(place) = *place {
                whose[place] = Whose::Body(Some(man));
            }
        }
        let outfits = men.iter().zip(&of_men).map(|(man, own)| {
            let can_have = places.iter().zip(wardrobe.bodies()).filter_map(|(&place, body)| Some((place, body.outfit_of(man)?)));
            // His own body is dressed for him first, also where it is never lent.
            can_have.chain(own.map(|own| (own, 0))).collect()
        });
        MenInPlaces { outfits: outfits.collect(), own: of_men.clone(), of_men, whose }
    }

    /// The place that is this man's.
    pub fn place_of(&self, man: usize) -> Option<usize> {
        self.of_men.get(man).copied().flatten()
    }

    /// The place of the body that is this man's own, also while another has it or nobody does. None: he borrows one.
    pub fn own_place(&self, man: usize) -> Option<usize> {
        self.own[man]
    }

    /// Whether this man can have this place, his own or another's.
    pub fn can_have(&self, man: usize, place: usize) -> bool {
        self.outfits[man].contains_key(&place)
    }

    /// This place is this man's from now on, and no longer that of the one who had it.
    pub fn lend(&mut self, place: usize, man: usize) {
        if let Some(last) = self.man_at(place) {
            self.of_men[last] = None;
        }
        self.whose[place] = Whose::Body(Some(man));
        self.of_men[man] = Some(place);
    }

    /// His place is nobody's from now on: he has given it up.
    pub fn vacate(&mut self, man: usize) {
        if let Some(place) = self.of_men[man].take() {
            self.whose[place] = Whose::Body(None);
        }
    }

    /// No body is anybody's, as after a restart: whoever comes is lent one.
    pub fn vacate_all(&mut self) {
        for whose in &mut self.whose {
            if let Whose::Body(man) = whose {
                *man = None;
            }
        }
        self.of_men.fill(None);
    }

    /// The number of the outfit in which he is at his place.
    pub fn outfit(&self, man: usize) -> Option<usize> {
        self.outfits.get(man)?.get(&self.place_of(man)?).copied()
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
        MenInPlaces::with(cast, cast.men().len(), (0..players + cast.men().len()).map(|place| place >= players))
    }

    /// Of a match that has so many bodies for these people.
    #[cfg(test)]
    pub(super) fn with(cast: &Cast, bodies: usize, are_bodies: impl IntoIterator<Item = bool>) -> MenInPlaces {
        MenInPlaces::of(cast, &Wardrobe::deal(cast, bodies).expect("a body for everybody"), are_bodies)
    }
}

#[cfg(test)]
mod tests {
    use mission::cast::People;
    use mission::{Name, kept_mission};

    use super::*;

    /// The kept mission has four men.
    #[test]
    fn each_man_has_the_next_body_whatever_lies_between() {
        let men = MenInPlaces::with(&kept_mission().cast, 5, [false, true, true, false, true, true, true]);
        assert_eq!(men.of_men().collect::<Vec<_>>(), [Some(1), Some(2), Some(4), Some(5)]);
        assert_eq!([0, 2, 3, 5, 6, 7].map(|place| men.man_at(place)), [None, Some(1), None, Some(3), None, None]);
        assert_eq!((men.place_of(3), men.place_of(4)), (Some(5), None));
        assert_eq!(men.players().collect::<Vec<_>>(), [0, 3]);
        assert_eq!(men.bodies().collect::<Vec<_>>(), [1, 2, 4, 5, 6], "with the one that is nobody's");
    }

    /// Two men of a wave, and one body beside those of the kept mission's four men.
    #[test]
    fn a_man_for_whom_no_body_is_left_has_no_place_yet() {
        let mut cast = kept_mission().cast;
        let raiders = cast.groups.get_mut(&Name::new("raiders").expect("a name")).expect("raiders");
        let person = raiders.mix[0].person.clone();
        raiders.people.push(People::Wave { wave: 0, count: 2, person });
        let men = MenInPlaces::with(&cast, 5, [false, true, true, true, true, true]);
        assert_eq!(men.of_men().collect::<Vec<_>>(), [Some(1), Some(2), Some(3), Some(4), Some(5), None]);
        assert_eq!([men.outfit(3), men.outfit(4), men.outfit(5)], [Some(0), Some(0), None]);
    }
}
