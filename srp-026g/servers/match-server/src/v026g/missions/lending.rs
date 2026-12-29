//! Bodies that go from a dead man of a mission to one who waits for a body.
//!
//! A match has a body for as many men as it has places, and a mission may have more ([`mission::bodies`]). A man who is wanted and has
//! none gets one that is free and that he can have. If there is none, a dead man's is taken away for him, the longest dead first: once
//! it can neither be seen nor missed. Where the story lets the dead fade, one that has lain that long may go although it is seen, after
//! those that nobody sees. Its place leaves the match, and as soon as no game has the dead man any more it is the next one's. With no
//! dead man to take from, one who lives far from every player gives up his body ([`super::far`]).

use std::collections::BTreeMap;
use std::time::Instant;

use mission::Seconds;
use mission::map::Position;

use super::bodies::{News, Stands};
use super::entries::Field;
use super::far::Spare;
use super::story_clock::StoryTime;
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

/// What the match knows of its dead, by their places.
pub struct Fallen<'a> {
    /// Whether a mate of his can still find him or miss him.
    pub is_missed: &'a dyn Fn(usize) -> bool,
    /// When `is_missed` is true and no other body slot is free, distance (m) to the nearest living mate who could still
    /// find him (`S-06`). `None` protects the body from fallback lending.
    pub missed_dist: &'a dyn Fn(usize) -> Option<f64>,
    /// Where he fell. The worlds come seconds apart, and he may have run on since the last that showed him alive.
    pub fell_at: &'a dyn Fn(usize) -> Option<Position>,
    /// So long after his death a dead man may go here even in sight. None: never while he is seen.
    pub fades_after: Option<Seconds>,
}

/// How the games have shown a man last.
#[derive(Clone, Copy, Debug, PartialEq)]
enum LastSeen {
    Nowhere,
    Alive(Position),
    /// He lies near this place.
    Dead { since: StoryTime, at: Position },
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
                (Stands::Dead, LastSeen::Alive(at)) => LastSeen::Dead { since: news.story, at },
                (Stands::Nowhere, _) => LastSeen::Nowhere,
                (Stands::Unread | Stands::Dead, seen) => seen,
            };
        }
    }

    /// The places whose men go now, the dead before the living, so that everybody who waits for a body gets one. `spare`: who
    /// may give up his body while he lives. `waiting`: these men, the first of them
    /// first. `going`: the places that are being left anyway. `field`: the match as the world of the time `now` shows it. `look_on`: where the dead players fell, whose screens still show
    /// what is there.
    #[allow(clippy::too_many_arguments)]
    pub fn takes_away(&self, waiting: &[usize], going: &[usize], men: &MenInPlaces, spare: &mut Spare, fallen: &Fallen, field: &Field, look_on: &[Position], now: StoryTime) -> Vec<usize> {
        // Whether he may go, and if so whether that is before somebody's eyes.
        let may_go = |(since, place, at): (StoryTime, usize, Position)| {
            let has_lain = |time: u32| since.saturating_add(time) <= now;
            if !has_lain(LIES_FOR) || self.vacant.contains_key(&place) || (fallen.is_missed)(place) {
                return None;
            }
            let is_seen = !is_unwatched((fallen.fell_at)(place).unwrap_or(at), field, look_on);
            let has_faded = || fallen.fades_after.is_some_and(|time| has_lain(millis(time)));
            (!is_seen || has_faded()).then_some((is_seen, since, place))
        };
        let may_go_missed = |(since, place, at): (StoryTime, usize, Position)| {
            let has_lain = |time: u32| since.saturating_add(time) <= now;
            if !has_lain(LIES_FOR) || self.vacant.contains_key(&place) || !(fallen.is_missed)(place) {
                return None;
            }
            let dist = (fallen.missed_dist)(place)?;
            let is_seen = !is_unwatched((fallen.fell_at)(place).unwrap_or(at), field, look_on);
            let has_faded = || fallen.fades_after.is_some_and(|time| has_lain(millis(time)));
            (!is_seen || has_faded()).then_some((dist, is_seen, since, place))
        };
        let mut dead: Vec<(bool, StoryTime, usize)> = self.dead(men).filter_map(may_go).collect();
        dead.sort_unstable();
        let mut missed_dead: Vec<(f64, bool, StoryTime, usize)> = self.dead(men).filter_map(may_go_missed).collect();
        missed_dead.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)).then_with(|| a.2.cmp(&b.2)));
        let mut free: Vec<usize> = self.vacant.keys().chain(going).copied().collect();
        let mut goes = Vec::new();
        for &man in waiting {
            let can_have = |place: usize| men.can_have(man, place);
            if let Some(at) = free.iter().position(|&place| can_have(place)) {
                free.swap_remove(at);
            } else if let Some(at) = dead.iter().position(|&(.., place)| can_have(place)) {
                goes.push(dead.remove(at).2);
            } else if let Some(at) = missed_dead.iter().position(|&(.., place)| can_have(place)) {
                goes.push(missed_dead.remove(at).3);
            } else {
                let can_give = |other: usize| men.place_of(other).is_some_and(can_have);
                goes.extend(spare.take(can_give).and_then(|other| men.place_of(other)));
            }
        }
        goes
    }

    /// Those who lie in the match: since when each is dead, his place, and where he lies.
    fn dead<'a>(&'a self, men: &'a MenInPlaces) -> impl Iterator<Item = (StoryTime, usize, Position)> + 'a {
        self.last_seen.iter().enumerate().filter_map(|(man, seen)| match *seen {
            LastSeen::Dead { since, at } => Some((since, men.place_of(man)?, at)),
            LastSeen::Nowhere | LastSeen::Alive(_) => None,
        })
    }

    /// The place was told to leave the match: it is nobody's from then on.
    pub fn leaves(&mut self, place: usize, now: Instant) {
        self.vacant.insert(place, now);
    }

    /// A vacant place for each of these men that there is one for, each place once, and since when it is vacant. Whoever finds
    /// his own body vacant has that one, before anybody borrows it; the others each the first that he can have.
    pub fn offers(&self, waiting: &[usize], men: &MenInPlaces) -> Vec<(usize, usize, Instant)> {
        let mut vacant = self.vacant.clone();
        let own = |&man: &usize| {
            let place = men.own_place(man)?;
            Some((man, place, vacant.remove(&place)?))
        };
        let mut offers: Vec<_> = waiting.iter().filter_map(own).collect();
        let others = waiting.iter().filter(|&&man| offers.iter().all(|&(served, ..)| served != man));
        let others: Vec<usize> = others.copied().collect();
        let borrowed = |man: usize| {
            let place = vacant.keys().copied().find(|&place| men.can_have(man, place))?;
            Some((man, place, vacant.remove(&place)?))
        };
        offers.extend(others.into_iter().filter_map(borrowed));
        offers
    }

    /// The place is a man's again.
    pub fn is_taken(&mut self, place: usize) {
        self.vacant.remove(&place);
    }
}

/// In the story's milliseconds; what is too long for that never passes.
fn millis(time: Seconds) -> u32 {
    u32::try_from(time.duration().as_millis()).unwrap_or(u32::MAX)
}

/// Whether what is at this place of the map can go without being seen to: no player is near or has it in sight, and no
/// dead one of them either, whose screen still shows where he fell.
pub fn is_unwatched(at: Position, field: &Field, look_on: &[Position]) -> bool {
    field.is_out_of_sight(at, OUT_OF_THE_WAY)
        && look_on.iter().all(|&dead| dead.distance(at) >= OUT_OF_THE_WAY && !(field.sees)(dead, at))
}

#[cfg(test)]
mod tests {
    use mission::cast::{Character, People, Start};
    use mission::{Distances, Name, kept_mission};

    use super::super::far::Far;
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
        /// The dead man at this place ran on to there after the last world that showed him alive.
        ran_to: Option<(usize, Position)>,
        /// Where the dead players fell.
        look_on: Vec<Position>,
        /// The story's word of how long the dead lie here even in sight.
        fades_after: Option<Seconds>,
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
            let mut game = Match { men, lending: Lending::among(14), time: 1_000, stands, ran_to: None, look_on: Vec::new(), fades_after: None };
            game.shows();
            game
        }

        fn shows(&mut self) {
            self.lending.hear(&News { time: self.time, story: StoryTime(self.time), settled: None, men: self.stands.clone() });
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
            let fell_at = |place| self.ran_to.filter(|&(who, _)| who == place).map(|(_, at)| at);
            let fallen = Fallen { is_missed, missed_dist: &|_| None, fell_at: &fell_at, fades_after: self.fades_after };
            self.lending.takes_away(&WAITING[..waiting], &[], &self.men, &mut Spare::default(), &fallen, &field, &self.look_on, StoryTime(time))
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

    #[test]
    fn he_lies_where_he_fell_and_not_where_a_world_showed_him_last() {
        let mut game = Match::begin();
        game.kill(5, 10_000);
        game.ran_to = Some((5, at(12.0)));
        assert_eq!(game.goes(1, 60_000, &[11.9 + OUT_OF_THE_WAY], 0.0, ALONE), NONE);
        assert_eq!(game.goes(1, 60_000, &[12.0 + OUT_OF_THE_WAY], 0.0, ALONE), [5]);
    }

    #[test]
    fn nobody_goes_before_the_eyes_of_a_dead_player() {
        let mut game = Match::begin();
        game.kill(5, 10_000);
        game.look_on = vec![at(5.0 + 40.0)];
        assert_eq!(game.goes(1, 60_000, &[], 45.0, ALONE), NONE, "he sees so far");
        assert_eq!(game.goes(1, 60_000, &[], 35.0, ALONE), [5]);
        game.look_on = vec![at(5.0 + 10.0)];
        assert_eq!(game.goes(1, 60_000, &[], 0.0, ALONE), NONE, "beside it");
    }

    #[test]
    fn where_the_dead_fade_one_who_has_lain_that_long_goes_although_he_is_seen_or_near() {
        let mut game = Match::begin();
        game.kill(5, 10_000);
        game.look_on = vec![at(5.0)];
        let goes = |game: &Match, time, is_missed: &dyn Fn(usize) -> bool| game.goes(1, time, &[5.0], 100.0, is_missed);
        assert_eq!(goes(&game, 600_000, ALONE), NONE, "the story has no word: never while he is seen");
        game.fades_after = Some(Seconds(15.0));
        assert_eq!(goes(&game, 24_999, ALONE), NONE, "not yet the time");
        assert_eq!(goes(&game, 25_000, ALONE), [5]);
        assert_eq!(goes(&game, 25_000, &|place| place == 5), NONE, "still to be found");
    }

    #[test]
    fn a_time_to_fade_that_is_shorter_than_every_dead_man_lies_does_not_cut_that_short() {
        let mut game = Match::begin();
        game.kill(5, 10_000);
        game.fades_after = Some(Seconds(1.0));
        assert_eq!(game.goes(1, 9_999 + LIES_FOR, &[5.0], 100.0, ALONE), NONE);
        assert_eq!(game.goes(1, 10_000 + LIES_FOR, &[5.0], 100.0, ALONE), [5]);
    }

    #[test]
    fn whom_nobody_sees_goes_before_a_longer_dead_man_who_is_seen() {
        let mut game = Match::begin();
        game.kill(5, 10_000);
        game.kill(9, 11_000);
        game.fades_after = Some(Seconds(15.0));
        // A player stands far from both and sees only the first.
        assert_eq!(game.goes(1, 60_000, &[-30.0], 37.0, ALONE), [9]);
        assert_eq!(game.goes(2, 60_000, &[-30.0], 37.0, ALONE), [9, 5]);
    }

    #[test]
    fn a_body_that_went_in_sight_is_lent_again() {
        let mut game = Match::begin();
        game.kill(5, 10_000);
        game.fades_after = Some(Seconds(15.0));
        let gone = game.goes(1, 60_000, &[5.0], 100.0, ALONE);
        let now = Instant::now();
        gone.iter().for_each(|&place| game.lending.leaves(place, now));
        assert_eq!(game.lending.offers(&WAITING, &game.men), [(WAITING[0], 5, now)]);
    }

    /// One of the players' side lends his to nobody.
    #[test]
    fn a_dead_friend_stays() {
        let mut game = Match::begin();
        game.kill(1, 10_000);
        game.fades_after = Some(Seconds(15.0));
        assert_eq!(game.goes(4, 60_000, &[], 0.0, ALONE), NONE);
    }

    #[test]
    fn a_living_man_far_away_gives_up_his_body_only_when_no_dead_man_has_one() {
        let mut game = Match::begin();
        game.kill(5, 10_000);
        let mut far = Far::of(Some(Distances { near: None, far: None, floor: Some(0) }), 14);
        let away = game.men.man_at(9).expect("a man");
        far.weighs(StoryTime(0), |man| (man == away).then_some(500.0));
        let group = Name::new("raiders").expect("a name");
        let spare = || far.spare(StoryTime(60_000), |_| Some(&group), |_| true);
        let map = kept_mission().map;
        let field = Field { map: &map, players: Vec::new(), sees: &|_, _| false, men: Vec::new() };
        let fallen = Fallen { is_missed: ALONE, missed_dist: &|_| None, fell_at: &|_| None, fades_after: None };
        let goes = |waiting: usize, spare: &mut Spare| {
            game.lending.takes_away(&WAITING[..waiting], &[], &game.men, spare, &fallen, &field, &[], StoryTime(60_000))
        };
        assert_eq!(goes(1, &mut spare()), [5]);
        let mut both = spare();
        assert_eq!(goes(2, &mut both), [5, 9]);
        assert_eq!(both.taken(), [away]);
    }

    /// The match of [`Match::begin`], and one more raider who has a name and no body until the story brings him.
    fn with_a_miller() -> MenInPlaces {
        let mut cast = kept_mission().cast;
        let raiders = cast.groups.get_mut(&Name::new("raiders").expect("a name")).expect("raiders");
        let mut person = raiders.mix[0].person.clone();
        raiders.people.extend([1, 2].map(|wave| People::Wave { wave, count: 3, person: person.clone() }));
        person.look = Name::new("greatcoat").expect("a name");
        let at = Name::new("log").expect("a name");
        let starts = Some(Start { at, has_body: false, pose: None, gun: None });
        let name = Name::new("miller").expect("a name");
        raiders.people.push(People::Character(Character { name, person, prefers: None, starts, needed: None, face: None }));
        MenInPlaces::with(&cast, 10, (0..11).map(|place| place > 0))
    }

    #[test]
    fn a_man_with_no_body_of_his_own_borrows_one_in_his_own_look() {
        let mut men = with_a_miller();
        let miller = 10;
        assert_eq!((men.own_place(miller), men.place_of(miller)), (None, None));
        let mut lending = Lending::among(11);
        assert_eq!(lending.offers(&[miller], &men), [], "no body is free");
        let now = Instant::now();
        lending.leaves(7, now);
        assert_eq!(lending.offers(&[miller], &men), [(miller, 7, now)]);
        men.lend(7, miller);
        assert_eq!(men.outfit(miller), Some(1), "dressed as himself, not as the body's first man");
    }

    /// As after a restart, when every body is nobody's.
    #[test]
    fn a_man_finds_his_own_body_before_another_borrows_it() {
        let mut men = with_a_miller();
        men.vacate_all();
        let mut lending = Lending::among(11);
        let now = Instant::now();
        men.bodies().for_each(|place| lending.leaves(place, now));
        let offers = lending.offers(&[10, 4, 5, 6, 7, 8, 9], &men);
        let told: Vec<(usize, usize)> = offers.iter().map(|&(man, place, _)| (man, place)).collect();
        assert_eq!(told, [(4, 5), (5, 6), (6, 7), (7, 8), (8, 9), (9, 10)], "the miller, who has none, waits");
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

    #[test]
    fn unspawned_own_place_vacated_at_start_can_be_lent_and_reclaimed_and_actors_come_first() {
        let mut men = with_a_miller();
        let owner = 5;
        let actor = 10;
        let own_place = men.own_place(owner).expect("owner has own place");
        let now = Instant::now();
        let mut lending = Lending::among(11);
        men.vacate(owner);
        lending.leaves(own_place, now);
        assert_eq!(men.place_of(owner), None);
        assert_eq!(men.own_place(owner), Some(own_place));

        // Actor placed ahead of non-scene waiters gets the vacant unspawned body first.
        let offers = lending.offers(&[actor], &men);
        assert_eq!(offers, [(actor, own_place, now)]);
        men.lend(own_place, actor);
        lending.is_taken(own_place);
        assert_eq!(men.place_of(actor), Some(own_place));

        // Once the body is free again, the original owner reclaims his own place before others borrow it.
        men.vacate(actor);
        lending.leaves(own_place, now);
        let offers = lending.offers(&[actor, owner], &men);
        assert_eq!(offers.first().copied(), Some((owner, own_place, now)));
    }

    #[test]
    fn unfound_body_fallback_picks_the_one_farthest_from_living_mates() {
        let mut game = Match::begin();
        game.kill(5, 10_000);
        game.kill(7, 10_500);
        let map = kept_mission().map;
        let field = Field { map: &map, players: Vec::new(), sees: &|_, _| false, men: Vec::new() };
        let fallen = Fallen {
            is_missed: &|place| place == 5 || place == 7,
            missed_dist: &|place| match place {
                5 => Some(6.0),
                7 => Some(42.0),
                _ => None,
            },
            fell_at: &|_| None,
            fades_after: None,
        };
        let goes = game.lending.takes_away(&WAITING[..1], &[], &game.men, &mut Spare::default(), &fallen, &field, &[], StoryTime(60_000));
        assert_eq!(goes, [7], "must lend the unfound body farthest from living groupmates");
    }
}
