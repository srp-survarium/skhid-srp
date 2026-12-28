//! Which of a mission's people can have which body of its match.
//!
//! A match has places for so many bodies, and a mission may have more people than that: those of a later wave come in the bodies of
//! men who are dead or gone by then, and so does whoever the story brings by himself (`body=#false`) where there is no body to keep
//! for him. A body's looks, up to [`LOOKS`] of them, are dressed before the match and for good; its side and the name
//! over its head are those of the man who is in it, and are set at each entry. A body of the players' own side is lent to nobody and
//! nobody joins that side. The lobby, which dresses the bodies, and the server that plays the match both deal them out here and find
//! the same.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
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

/// How a body is dressed, and as whom it begins the match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dressed {
    /// The number of its first man's side.
    pub side: u8,
    pub shown_name: Name,
    /// The first of them is its first man's.
    pub looks: Vec<Name>,
    /// Its first man's, when he has a name of his own.
    pub character: Option<Name>,
    /// The face that the mission gives him ([`crate::cast::Character::face`]).
    pub face: Option<u8>,
}

/// Who a place of the match is while a man is in it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Role {
    /// The number of his side.
    pub side: u8,
    pub shown_name: Name,
    /// The number of his outfit in the body.
    pub outfit: usize,
}

/// No body is left for this man, and none that another leaves has room for his look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoBody {
    pub group: Name,
    pub person: Person,
    /// None: he is there from the start, or has a name of his own.
    pub wave: Option<u16>,
    /// He was to borrow one when the story brings him ([`Wardrobe::deal`]).
    pub is_brought: bool,
}

impl Wardrobe {
    /// Deals up to `count` bodies to the people of a cast. Whoever is there from the start has one that is nobody's before him.
    /// The men of the waves have what is left, the earlier wave first, and after them whoever the story brings by himself. For each
    /// kind of man of a wave who gets none, as many bodies as there are of the kind have room for him, if there are so many. Whoever
    /// is brought and gets none has room in every body that is lent, and there is one for each of them at the same time.
    pub fn deal(cast: &Cast, count: usize) -> Result<Wardrobe, NoBody> {
        let men = cast.men();
        let mut order: Vec<usize> = (0..men.len()).collect();
        order.sort_by_key(|&man| (is_brought(&men[man]), men[man].wave));
        let (with, without) = order.split_at(count.min(men.len()));
        if let Some(&man) = without.iter().find(|&&man| men[man].wave.is_none() && !is_brought(&men[man])) {
            return Err(NoBody::of(&men[man]));
        }
        let (waves, brought) = without.split_at(without.partition_point(|&man| !is_brought(&men[man])));
        let mut with = with.to_vec();
        with.sort_unstable();
        let own = (0..men.len()).map(|man| with.binary_search(&man).ok()).collect();
        let bodies = with.into_iter().map(|man| Dressed::for_the_first(&men[man])).collect();
        let mut wardrobe = Wardrobe { bodies, own };
        for wave in waves.chunk_by(|&one, &other| is_alike(&men[one], &men[other])) {
            let man = &men[wave[0]];
            wardrobe.make_room(man, men.iter().filter(|other| is_alike(man, other)).count())?;
        }
        wardrobe.make_room_for_brought(&men, brought)?;
        Ok(wardrobe)
    }

    pub fn bodies(&self) -> &[Dressed] {
        &self.bodies
    }

    /// The body that is this man's before it is anybody else's.
    pub fn own(&self, man: usize) -> Option<usize> {
        self.own[man]
    }

    /// Everyone that a place of the match can be at some time, each once.
    pub fn roles(&self, cast: &Cast) -> BTreeSet<Role> {
        let men = cast.men().into_iter().enumerate();
        let roles = men.flat_map(|(number, man)| {
            // His own body is dressed for him first, also where it is never lent.
            let own = self.own(number).map(|_| 0);
            let lent = self.bodies.iter().filter_map(|body| body.outfit_of(&man));
            let role = move |outfit| Role { side: man.side, shown_name: man.person.shown_name.clone(), outfit };
            own.into_iter().chain(lent).map(role).collect::<Vec<_>>()
        });
        roles.collect()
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

    /// Any body that is free when the story brings such a man should do for him: each of them in turn gets room in one body more
    /// until no body has room. Then each must have a body that nobody else of them needs: which of them are there together is
    /// not known before the match.
    fn make_room_for_brought(&mut self, men: &[Man], brought: &[usize]) -> Result<(), NoBody> {
        let mut grew = true;
        while grew {
            grew = false;
            for man in brought.iter().map(|&man| &men[man]) {
                let has_room = |body: &&mut Dressed| body.may_be(man) && body.looks.len() < LOOKS && body.outfit_of(man).is_none();
                if let Some(body) = self.bodies.iter_mut().find(has_room) {
                    body.looks.push(man.person.look.clone());
                    grew = true;
                }
            }
        }
        // The body of one who is brought and keeps his own is not for another to count on.
        let mut kept = vec![false; self.bodies.len()];
        for (man, own) in men.iter().zip(&self.own) {
            if let Some(body) = own.filter(|_| is_brought(man)) {
                kept[body] = true;
            }
        }
        let mut holder = vec![None; self.bodies.len()];
        let without = brought.iter().find(|&&man| !self.seats(men, man, &kept, &mut vec![false; kept.len()], &mut holder));
        without.map_or(Ok(()), |&man| Err(NoBody::of(&men[man])))
    }

    /// Gives this man a body that is not `kept`, and moves whoever `holder` has in it to another if he can go.
    fn seats(&self, men: &[Man], man: usize, kept: &[bool], tried: &mut [bool], holder: &mut [Option<usize>]) -> bool {
        for (number, body) in self.bodies.iter().enumerate() {
            if kept[number] || tried[number] || body.outfit_of(&men[man]).is_none() {
                continue;
            }
            tried[number] = true;
            if holder[number].is_none_or(|other| self.seats(men, other, kept, tried, holder)) {
                holder[number] = Some(man);
                return true;
            }
        }
        false
    }
}

impl Dressed {
    fn for_the_first(man: &Man) -> Dressed {
        let Person { shown_name, look, .. } = man.person;
        let character = man.character.map(|character| character.name.clone());
        let face = man.character.and_then(|character| character.face);
        Dressed { side: man.side, shown_name: shown_name.clone(), looks: vec![look.clone()], character, face }
    }

    /// The number of the outfit in which this man can have the body after another. None: he cannot.
    pub fn outfit_of(&self, man: &Man) -> Option<usize> {
        let outfit = self.looks.iter().position(|look| *look == man.person.look);
        outfit.filter(|_| self.may_be(man))
    }

    /// Whether it is lent at all, and he can be lent one: the players' side neither gives a body nor takes one.
    fn may_be(&self, man: &Man) -> bool {
        self.side != PLAYERS && man.side != PLAYERS
    }
}

/// Whether the story brings him by himself and he can borrow: he has a name of his own and no body as the mission begins. One of
/// the players' side can borrow none, so he has one as whoever is there from the start.
fn is_brought(man: &Man) -> bool {
    man.wave.is_none() && man.side != PLAYERS && !man.is_there_at_the_start()
}

/// Whether two men are of one kind of one wave.
fn is_alike(one: &Man, other: &Man) -> bool {
    let kind = |man: &Man| (man.wave, man.side == PLAYERS);
    kind(one) == kind(other) && one.person.look == other.person.look
}

impl NoBody {
    fn of(man: &Man) -> NoBody {
        NoBody { group: man.group.clone(), person: man.person.clone(), wave: man.wave, is_brought: is_brought(man) }
    }
}

impl std::error::Error for NoBody {}

impl fmt::Display for NoBody {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let NoBody { group, person: Person { shown_name, look, .. }, wave, is_brought } = self;
        if *is_brought {
            return write!(
                f,
                "a match has too few bodies for those whom the story brings: none that is lent is left for the look '{look}' of '{shown_name}' of '{group}'"
            );
        }
        match wave {
            None => write!(f, "a match has too few bodies for the men who are there from its start: none is left for one of '{group}'"),
            Some(wave) => write!(
                f,
                "a man of '{group}' in the wave {wave} never gets a body: all are taken, and none that is lent has room for the look '{look}' of '{shown_name}'"
            ),
        }
    }
}
