//! Bodies that go from a dead man of a mission to one who waits for a body.
//!
//! A match has a body for as many men as it has places, and a mission may have more ([`mission::bodies`]). A man who is wanted and has
//! none gets one that is free and that he can have. If there is none, a dead man's is taken away for him, the longest dead first: once
//! it can neither be seen nor missed. Its place leaves the match, and as soon as no game has the dead man any more it is the next one's.

use std::collections::BTreeMap;
use std::time::Instant;

use mission::map::Position;

use super::bodies::{News, Stands};
use super::entries::Field;
use super::men_in_places::MenInPlaces;

/// In metres, with the height counted: no player is nearer to a dead man, or to the gun beside him, that goes from the match.
const OUT_OF_THE_WAY: f64 = 15.0;
/// In milliseconds. For so long at the least a dead man lies: his fall, what his killer's screen tells of it and what the games
/// reckon of his last hits are over by then.
const LIES_FOR: u32 = 5_000;

/// The bodies of a match that are nobody's or soon will be.
#[derive(Debug)]
pub struct Lending {
    /// By the mission's list.
    last_seen: Vec<LastSeen>,
    /// The places without a man, each since when it was told to leave.
    vacant: BTreeMap<usize, Instant>,
}

/// How the games have shown a man last.
#[derive(Clone, Copy, Debug, PartialEq)]
enum LastSeen {
    Nowhere,
    Alive(Position),
    /// He lies near this place.
    Dead { since: u32, at: Position },
}

impl Lending {
    pub fn among(men: usize) -> Lending {
        Lending { last_seen: vec![LastSeen::Nowhere; men], vacant: BTreeMap::new() }
    }

    /// Takes what a world shows of the men.
    pub fn hear(&mut self, news: &News) {
        for (seen, &stands) in self.last_seen.iter_mut().zip(&news.men) {
            *seen = match (stands, *seen) {
                (Stands::At(at), _) => LastSeen::Alive(at),
                (Stands::Dead, LastSeen::Alive(at)) => LastSeen::Dead { since: news.time, at },
                (Stands::Nowhere, _) => LastSeen::Nowhere,
                (Stands::Unread | Stands::Dead, seen) => seen,
            };
        }
    }

    /// The places whose dead men go now, so that everybody who waits for a body gets one. `waiting`: these men, the first of them
    /// first. `is_missed`: whether a mate of the dead man at a place can still find him or miss him. `field`: the match as the world of
    /// the time `now` shows it.
    pub fn takes_away(&self, waiting: &[usize], men: &MenInPlaces, is_missed: &dyn Fn(usize) -> bool, field: &Field, now: u32) -> Vec<usize> {
        let can_go = |&(since, place, at): &(u32, usize, Position)| {
            since + LIES_FOR <= now && !self.vacant.contains_key(&place) && !is_missed(place) && field.is_out_of_sight(at, OUT_OF_THE_WAY)
        };
        let mut dead: Vec<(u32, usize)> = self.dead(men).filter(can_go).map(|(since, place, _)| (since, place)).collect();
        dead.sort_unstable();
        let mut free: Vec<usize> = self.vacant.keys().copied().collect();
        let mut goes = Vec::new();
        for &man in waiting {
            let can_have = |place: usize| men.can_have(man, place);
            if let Some(at) = free.iter().position(|&place| can_have(place)) {
                free.swap_remove(at);
            } else if let Some(at) = dead.iter().position(|&(_, place)| can_have(place)) {
                goes.push(dead.remove(at).1);
            }
        }
        goes
    }

    /// Those who lie in the match: since when each is dead, his place, and where he lies.
    fn dead<'a>(&'a self, men: &'a MenInPlaces) -> impl Iterator<Item = (u32, usize, Position)> + 'a {
        self.last_seen.iter().enumerate().filter_map(|(man, seen)| match *seen {
            LastSeen::Dead { since, at } => Some((since, men.place_of(man)?, at)),
            LastSeen::Nowhere | LastSeen::Alive(_) => None,
        })
    }

    /// The place was told to leave the match: it is nobody's from then on.
    pub fn leaves(&mut self, place: usize, now: Instant) {
        self.vacant.insert(place, now);
    }

    /// The first vacant place that each of these men can have, each place once, and since when it is vacant.
    pub fn offers(&self, waiting: &[usize], men: &MenInPlaces) -> Vec<(usize, usize, Instant)> {
        let mut vacant = self.vacant.clone();
        let offer = |&man: &usize| {
            let place = vacant.keys().copied().find(|&place| men.can_have(man, place))?;
            Some((man, place, vacant.remove(&place)?))
        };
        waiting.iter().filter_map(offer).collect()
    }

    /// The place is a man's again.
    pub fn is_taken(&mut self, place: usize) {
        self.vacant.remove(&place);
    }
}

#[cfg(test)]
mod tests {
    use mission::cast::People;
    use mission::{Name, kept_mission};

    use super::*;

    const HERE: Position = Position { x: 0.0, y: 0.0, z: 0.0 };
    const NONE: [usize; 0] = [];
    /// Nobody can miss anybody.
    const ALONE: &dyn Fn(usize) -> bool = &|_| false;

    fn at(x: f64) -> Position {
        Position { x, ..HERE }
    }

    /// The four villagers of the kept mission, who are the players' and lend nobody a body, and ten raiders in two waves of five, who
    /// have six bodies: the places 1 to 10, behind one player. The last four raiders have none.
    struct Match {
        men: MenInPlaces,
        lending: Lending,
        time: u32,
        stands: Vec<Stands>,
    }

    /// The raiders without a body.
    const WAITING: [usize; 4] = [10, 11, 12, 13];

    impl Match {
        fn begin() -> Match {
            let mut cast = kept_mission().cast;
            let raiders = cast.groups.get_mut(&Name::new("raiders").expect("a name")).expect("raiders");
            let person = raiders.mix[0].person.clone();
            raiders.people.extend([1, 2].map(|wave| People::Wave { wave, count: 5, person: person.clone() }));
            let men = MenInPlaces::with(&cast, 10, (0..11).map(|place| place > 0));
            let stands = (0..14).map(|man| men.place_of(man).map_or(Stands::Nowhere, |place| Stands::At(at(place as f64)))).collect();
            let mut game = Match { men, lending: Lending::among(14), time: 1_000, stands };
            game.shows();
            game
        }

        fn shows(&mut self) {
            self.lending.hear(&News { time: self.time, settled: None, men: self.stands.clone() });
        }

        /// The raider at this place dies at this time.
        fn kill(&mut self, place: usize, time: u32) {
            let man = self.men.man_at(place).expect("a man");
            (self.stands[man], self.time) = (Stands::Dead, time);
            self.shows();
        }

        /// Whose bodies go at this time, for so many who wait, while a player stands at each of these places and sees so far.
        fn goes(&self, waiting: usize, time: u32, players: &[f64], sees_m: f64, is_missed: &dyn Fn(usize) -> bool) -> Vec<usize> {
            let map = kept_mission().map;
            let field = Field {
                map: &map,
                players: players.iter().copied().map(at).collect(),
                sees: &|player, man| player.distance(man) <= sees_m,
                men: Vec::new(),
            };
            self.lending.takes_away(&WAITING[..waiting], &self.men, is_missed, &field, time)
        }
    }

    #[test]
    fn the_longest_dead_go_first_and_no_more_of_them_than_men_wait() {
        let mut game = Match::begin();
        assert_eq!(game.goes(4, 60_000, &[], 0.0, ALONE), NONE, "all live");
        for (place, time) in [(7, 10_000), (5, 11_000), (9, 12_000)] {
            game.kill(place, time);
        }
        assert_eq!(game.goes(2, 60_000, &[], 0.0, ALONE), [7, 5]);
        assert_eq!(game.goes(4, 60_000, &[], 0.0, ALONE), [7, 5, 9]);
        assert_eq!(game.goes(4, 11_000 + LIES_FOR, &[], 0.0, ALONE), [7, 5], "the third has just died");
    }

    #[test]
    fn nobody_goes_whom_a_player_sees_or_is_near_or_a_mate_can_find() {
        let mut game = Match::begin();
        game.kill(5, 10_000);
        let goes = |player: f64, sees_m, is_missed: &dyn Fn(usize) -> bool| game.goes(1, 60_000, &[player], sees_m, is_missed);
        assert_eq!(goes(5.0 + OUT_OF_THE_WAY, 0.0, ALONE), [5]);
        assert_eq!(goes(4.9 + OUT_OF_THE_WAY, 0.0, ALONE), NONE, "too near");
        assert_eq!(goes(60.0, 55.0, ALONE), NONE, "in sight");
        assert_eq!(goes(60.0, 0.0, &|place| place == 5), NONE, "still to be found");
    }

    /// One of the players' side lends his to nobody.
    #[test]
    fn a_dead_friend_stays() {
        let mut game = Match::begin();
        game.kill(1, 10_000);
        assert_eq!(game.goes(4, 60_000, &[], 0.0, ALONE), NONE);
    }

    #[test]
    fn a_vacant_place_is_offered_to_the_first_who_waits_and_nobody_else_dies_for_him() {
        let mut game = Match::begin();
        game.kill(5, 10_000);
        game.kill(6, 10_000);
        let now = Instant::now();
        game.lending.leaves(5, now);
        assert_eq!(game.goes(1, 60_000, &[], 0.0, ALONE), NONE);
        assert_eq!(game.goes(2, 60_000, &[], 0.0, ALONE), [6]);
        assert_eq!(game.lending.offers(&WAITING, &game.men), [(WAITING[0], 5, now)]);
        game.men.lend(5, WAITING[0]);
        game.lending.is_taken(5);
        assert_eq!(game.lending.offers(&WAITING[1..], &game.men), []);
        assert_eq!((game.men.man_at(5), game.men.place_of(WAITING[0])), (Some(WAITING[0]), Some(5)));
        assert_eq!(game.men.of_men().filter(|&place| place == Some(5)).count(), 1, "the dead man has it no more");
    }
}
