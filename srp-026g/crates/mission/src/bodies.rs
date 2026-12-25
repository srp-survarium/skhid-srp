//! Which of a mission's people can have which body of its match.
//!
//! A match has places for so many bodies, and a mission may have more people than that: those of a later wave come in the bodies of
//! men who are dead by then. A body is dressed before the match and for good: it has a side, one name over its head and up to [`LOOKS`]
//! looks. The lobby, which dresses the bodies, and the server that plays the match both deal them out here and find the same.

#[cfg(test)]
mod tests;

use std::fmt;

use crate::Name;
use crate::cast::{Cast, Man, Person};

/// So many outfits the games load for a body.
pub const LOOKS: usize = 3;

/// The side of the players themselves ([`Cast::side_number`]): nobody of it is lent a body or lends his.
const PLAYERS: u8 = 0;

/// The bodies of a match, in the order of its places behind the players'.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wardrobe {
    bodies: Vec<Dressed>,
    /// By the places in [`Cast::men`]. None: the man has a body only after another man.
    own: Vec<Option<usize>>,
}

/// How a body is dressed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dressed {
    /// The number of the side that its men are on: the games do not put a body on another.
    pub side: u8,
    pub shown_name: Name,
    /// The first of them is its first man's.
    pub looks: Vec<Name>,
}

/// No body is left for this man, and none that another leaves has his name and room for his look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoBody {
    pub group: Name,
    pub person: Person,
    /// None: he is there from the start, or has a name of his own.
    pub wave: Option<u16>,
}

impl Wardrobe {
    /// Deals up to `count` bodies to the people of a cast. Whoever no wave brings has one that is nobody's before him. The men of
    /// the waves have what is left, the earlier wave first. For each kind of man who gets none, as many bodies as there are of the
    /// kind have room for him, if there are so many.
    pub fn deal(cast: &Cast, count: usize) -> Result<Wardrobe, NoBody> {
        let men = cast.men();
        let mut order: Vec<usize> = (0..men.len()).collect();
        order.sort_by_key(|&man| men[man].wave);
        let (with, without) = order.split_at(count.min(men.len()));
        if let Some(&man) = without.iter().find(|&&man| men[man].wave.is_none()) {
            return Err(NoBody::of(&men[man]));
        }
        let mut with = with.to_vec();
        with.sort_unstable();
        let own = (0..men.len()).map(|man| with.binary_search(&man).ok()).collect();
        let bodies = with.into_iter().map(|man| Dressed::for_the_first(&men[man])).collect();
        let mut wardrobe = Wardrobe { bodies, own };
        for wave in without.chunk_by(|&one, &other| is_alike(&men[one], &men[other])) {
            let man = &men[wave[0]];
            wardrobe.make_room(man, men.iter().filter(|other| is_alike(man, other)).count())?;
        }
        Ok(wardrobe)
    }

    pub fn bodies(&self) -> &[Dressed] {
        &self.bodies
    }

    /// The body that is this man's before it is anybody else's.
    pub fn own(&self, man: usize) -> Option<usize> {
        self.own[man]
    }

    /// Up to `wanted` bodies can be such a man's from now on.
    fn make_room(&mut self, man: &Man, wanted: usize) -> Result<(), NoBody> {
        let mut can_have = self.bodies.iter().filter(|body| body.outfit_of(man).is_some()).count();
        for body in self.bodies.iter_mut().filter(|body| body.may_be(man) && body.looks.len() < LOOKS) {
            if can_have >= wanted {
                break;
            }
            if body.outfit_of(man).is_none() {
                body.looks.push(man.person.look.clone());
                can_have += 1;
            }
        }
        if can_have == 0 { Err(NoBody::of(man)) } else { Ok(()) }
    }
}

impl Dressed {
    fn for_the_first(man: &Man) -> Dressed {
        let Person { shown_name, look, .. } = man.person;
        Dressed { side: man.side, shown_name: shown_name.clone(), looks: vec![look.clone()] }
    }

    /// The number of the outfit in which this man can have the body after another. None: he cannot.
    pub fn outfit_of(&self, man: &Man) -> Option<usize> {
        let outfit = self.looks.iter().position(|look| *look == man.person.look);
        outfit.filter(|_| self.may_be(man))
    }

    /// Whether it goes by his name, is on his side and is lent at all.
    fn may_be(&self, man: &Man) -> bool {
        self.shown_name == man.person.shown_name && self.side == man.side && man.side != PLAYERS
    }
}

/// Whether two men are of one kind of one wave.
fn is_alike(one: &Man, other: &Man) -> bool {
    let kind = |man: &Man| (man.wave, man.side);
    kind(one) == kind(other) && one.person.look == other.person.look && one.person.shown_name == other.person.shown_name
}

impl NoBody {
    fn of(man: &Man) -> NoBody {
        NoBody { group: man.group.clone(), person: man.person.clone(), wave: man.wave }
    }
}

impl std::error::Error for NoBody {}

impl fmt::Display for NoBody {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let NoBody { group, person: Person { shown_name, look, .. }, wave } = self;
        match wave {
            None => write!(f, "a match has too few bodies for the men who are there from its start: none is left for one of '{group}'"),
            Some(wave) => write!(
                f,
                "a man of '{group}' in the wave {wave} never gets a body: all are taken, and no other man's of his side goes by the name '{shown_name}' and has room for the look '{look}'"
            ),
        }
    }
}
