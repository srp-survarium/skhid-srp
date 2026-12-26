//! Who lives and who is where, as a mission's conditions ask of it.

use std::collections::{BTreeMap, BTreeSet};

use mission::cast::Man;
use mission::condition::Reading;
use mission::map::Position;
use mission::words::Relation;
use mission::{Company, Mission, Name, Spot, Whereabouts, Who};

use super::bodies::Presence;
use super::cast::belongs_at;

/// How these two sides stand to each other.
pub type Relating<'a> = dyn Fn(&[Name; 2]) -> Relation + 'a;

/// Everybody of a mission's match, as its games have shown them last.
pub struct Crowd<'a> {
    pub mission: &'a Mission,
    /// The mission's people, by their places in its list ([`mission::cast::Cast::men`]).
    pub men: Vec<Somebody>,
    /// The players who are in the match and have not fallen. They are of their own side, and of no group.
    pub players: Vec<Somebody>,
    /// How many of the players lie, hit dead and not yet helped up.
    pub fallen: usize,
    /// Where the things are that are carried: one that somebody has is where he is. One that is nowhere is not in it.
    pub things: BTreeMap<Name, Position>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Somebody {
    /// A player who waits for his next life is dead for so long.
    pub presence: Presence,
    /// None: no game shows a body of his.
    pub feet: Option<Position>,
}

impl Crowd<'_> {
    /// Where the feet are of the mission's people who live in the match, by their places in its list.
    pub fn living_men(&self) -> BTreeMap<usize, Position> {
        let living = self.men.iter().enumerate().filter(|(_, man)| man.presence == Presence::Alive);
        living.filter_map(|(man, one)| Some((man, one.feet?))).collect()
    }

    /// What the reading says. None: it asks for something else than who lives and who is where. `relation`: how two sides
    /// stand to each other now.
    pub fn number(&self, reading: &Reading, relation: &Relating) -> Option<f64> {
        let count = match reading {
            Reading::Alive(company) => self.count_of(company, &[Presence::Alive]),
            Reading::Left(company) => self.count_of(company, &[Presence::Alive, Presence::Coming]),
            Reading::Killed(who) => self.count(who, &[Presence::Dead]),
            Reading::Humans => self.players.len() + self.fallen,
            Reading::HumansStanding => self.players.iter().filter(|player| player.presence == Presence::Alive).count(),
            Reading::HumansDown => self.fallen,
            Reading::HumansIn(area) => self.inside(area, self.living_players()),
            Reading::FoesIn(area) => self.inside(area, self.living_foes(relation)),
            Reading::Near(one, other) => return Some(self.apart(one, other)),
            Reading::Counted(_)
            | Reading::Health(_)
            | Reading::Carried(_)
            | Reading::Waiting(_)
            | Reading::HeldBy { .. }
            | Reading::Delivered(_)
            | Reading::Found(_)
            | Reading::Armed(_)
            | Reading::Open(_)
            | Reading::Asked(_)
            | Reading::Radio(_)
            | Reading::Lives(_)
            | Reading::Thrown(_)
            | Reading::There(_)
            | Reading::Stashes
            // Who sees whom is not a matter of who is where.
            | Reading::Sees { .. } => return None,
        };
        Some(count as f64)
    }

    /// The mission's people who are dead, by their places among them.
    pub fn dead_men(&self) -> BTreeSet<usize> {
        let men = self.men.iter().enumerate();
        let dead = men.filter(|(_, man)| man.presence == Presence::Dead);
        dead.map(|(place, _)| place).collect()
    }

    fn count_of(&self, company: &Company, counted: &[Presence]) -> usize {
        self.count(&Who::Company(company.clone()), counted)
    }

    fn count(&self, who: &Who, counted: &[Presence]) -> usize {
        let has_players = self.mission.cast.has_players(who);
        let men = self.mission.cast.of(who).into_iter();
        let men = men.map(|man| &self.men[man]);
        let players = self.players.iter().filter(|_| has_players);
        let others = men
            .chain(players)
            .filter(|one| counted.contains(&one.presence))
            .count();
        // One who lies is not dead.
        let fallen = if has_players && counted.contains(&Presence::Alive) { self.fallen } else { 0 };
        others + fallen
    }

    fn inside(&self, area: &Name, places: Vec<Position>) -> usize {
        let is_inside = |place: &&Position| self.mission.map.is_inside(area, **place);
        places.iter().filter(is_inside).count()
    }

    /// Of those whom a game shows.
    fn living_players(&self) -> Vec<Position> {
        let players = self.players.iter();
        let living = players.filter(|player| player.presence == Presence::Alive);
        living.filter_map(|player| player.feet).collect()
    }

    /// The living foes of the players inside the area for whom `is_seen` holds, by their places in the mission's list.
    pub fn foes_seen(&self, area: &Name, relation: &Relating, is_seen: impl Fn(usize) -> bool) -> usize {
        let foes = self.foes(relation).filter(|&man| self.men[man].presence == Presence::Alive);
        let inside = foes.filter(|&man| self.stands(man).is_some_and(|feet| self.mission.map.is_inside(area, feet)));
        inside.filter(|&man| is_seen(man)).count()
    }

    /// The mission's people of a side that is hostile to the players now, living or not.
    fn foes<'c>(&'c self, relation: &'c Relating) -> impl Iterator<Item = usize> + 'c {
        let cast = &self.mission.cast;
        let is_foe = |man: &Man| {
            let side = cast.groups[man.group].side.clone();
            relation(&[side, cast.players.clone()]) == Relation::Hostile
        };
        let men = cast.men().into_iter().enumerate();
        men.filter(move |(_, man)| is_foe(man)).map(|(place, _)| place)
    }

    fn living_foes(&self, relation: &Relating) -> Vec<Position> {
        self.foes(relation).filter_map(|man| self.stands(man)).collect()
    }

    /// Where a man is who lives. One whom no game shows is where he belongs.
    fn stands(&self, man: usize) -> Option<Position> {
        let Somebody { presence, feet } = self.men[man];
        if presence != Presence::Alive {
            return None;
        }
        feet.or_else(|| {
            let point = belongs_at(self.mission, &self.mission.cast.men()[man])?;
            Some(self.mission.map.points[point].position)
        })
    }

    /// How far these two are from each other, in metres. Whatever is nowhere is endlessly far away.
    fn apart(&self, one: &Whereabouts, other: &Whereabouts) -> f64 {
        let others = self.places(other);
        let ways = self.places(one).into_iter();
        let ways = ways.flat_map(|from| others.iter().map(move |&to| from.distance(to)));
        ways.fold(f64::INFINITY, f64::min)
    }

    /// Every place that may be meant: of all players the nearest is.
    fn places(&self, whereabouts: &Whereabouts) -> Vec<Position> {
        let map = &self.mission.map;
        let point = |name: &Name| vec![map.points[name].position];
        match whereabouts {
            Whereabouts::NearestHuman => self.living_players(),
            Whereabouts::At(Spot::Point(name)) => point(name),
            Whereabouts::At(Spot::Crate(name)) => point(&map.crates[name]),
            Whereabouts::At(Spot::Door(name)) => point(&self.mission.doors[name].at),
            Whereabouts::At(Spot::Character(name)) => {
                let man = self.mission.cast.man(name);
                self.stands(man).into_iter().collect()
            }
            Whereabouts::At(Spot::Thing(name)) => self.things.get(name).copied().into_iter().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use mission::kept_mission;

    use super::*;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    fn side(word: &str) -> Company {
        Company::Side(name(word))
    }

    fn group(word: &str) -> Company {
        Company::Group(name(word))
    }

    fn somebody(presence: Presence, feet: Option<Position>) -> Somebody {
        Somebody { presence, feet }
    }

    /// So many metres east of the kept mission's bridge.
    fn at(metres: f64) -> Option<Position> {
        let bridge = kept_mission().map.points[&name("bridge")].position;
        let x = bridge.x + metres;
        Some(Position { x, ..bridge })
    }

    /// The kept mission with two herdsmen, who live at the barn: its people are the baker (0), two villagers of a patrol
    /// from the bridge (1, 2), the weaver (3) and the herdsmen (4, 5), who are the villagers' foes. Everybody lives, and no
    /// game shows anybody.
    fn with_herdsmen() -> Mission {
        let mut mission = kept_mission();
        let two = mission.cast.groups[&name("villagers")].people[1].clone();
        let herd = mission.cast.groups.get_mut(&name("herd"));
        herd.expect("the herd of the barn").people = vec![two];
        mission
    }

    fn crowd(mission: &Mission) -> Crowd<'_> {
        Crowd {
            mission,
            men: vec![somebody(Presence::Alive, None); 6],
            players: vec![somebody(Presence::Alive, None); 2],
            fallen: 0,
            things: BTreeMap::new(),
        }
    }

    /// The sides as they stand at the mission's start.
    fn number(crowd: &Crowd, reading: Reading) -> f64 {
        let cast = &crowd.mission.cast;
        let relation = |[one, other]: &[Name; 2]| cast.relation(one, other);
        let number = crowd.number(&reading, &relation);
        number.expect("a reading of the people")
    }

    #[test]
    fn a_side_has_its_groups_and_the_players_own_side_has_them_too() {
        let mission = with_herdsmen();
        let crowd = crowd(&mission);
        let alive = |company| number(&crowd, Reading::Alive(company));
        assert_eq!(alive(group("villagers")), 4.0);
        assert_eq!(alive(side("locals")), 6.0);
        assert_eq!(alive(side("millers")), 2.0);
        assert_eq!(number(&crowd, Reading::Humans), 2.0);
    }

    /// One who lies is in the match and not dead, and stands nowhere.
    #[test]
    fn a_fallen_player_is_down_and_neither_standing_nor_dead() {
        let mission = with_herdsmen();
        let mut crowd = crowd(&mission);
        crowd.players = vec![somebody(Presence::Alive, at(0.0)), somebody(Presence::Dead, None)];
        crowd.fallen = 1;
        let players = [Reading::Humans, Reading::HumansStanding, Reading::HumansDown].map(|reading| number(&crowd, reading));
        assert_eq!(players, [3.0, 1.0, 1.0]);
        assert_eq!(number(&crowd, Reading::Alive(side("locals"))), 4.0 + 2.0, "the standing one and the fallen one");
    }

    #[test]
    fn whoever_is_still_to_come_is_left_and_not_alive() {
        let mission = with_herdsmen();
        let mut crowd = crowd(&mission);
        crowd.men[0].presence = Presence::Awaited;
        crowd.men[1].presence = Presence::Coming;
        crowd.men[2].presence = Presence::Dead;
        assert_eq!(number(&crowd, Reading::Alive(group("villagers"))), 1.0);
        assert_eq!(number(&crowd, Reading::Left(group("villagers"))), 2.0);
        assert_eq!(number(&crowd, Reading::Left(side("locals"))), 4.0);
    }

    #[test]
    fn the_dead_are_counted_of_a_character_a_company_and_the_players() {
        let mission = with_herdsmen();
        let mut crowd = crowd(&mission);
        crowd.men[3].presence = Presence::Dead;
        crowd.men[4].presence = Presence::Dead;
        crowd.players[1].presence = Presence::Dead;
        assert_eq!(crowd.dead_men(), [3, 4].into(), "the mission's people alone");
        let killed = |who| number(&crowd, Reading::Killed(who));
        assert_eq!(killed(Who::Character(name("weaver"))), 1.0);
        assert_eq!(killed(Who::Character(name("baker"))), 0.0);
        assert_eq!(killed(Who::Company(group("herd"))), 1.0);
        assert_eq!(killed(Who::Company(side("locals"))), 2.0);
        assert_eq!(killed(Who::Humans), 1.0);
    }

    #[test]
    fn whoever_never_came_was_not_killed_and_nobody_waits_for_him() {
        let mission = with_herdsmen();
        let mut crowd = crowd(&mission);
        crowd.men[4].presence = Presence::Dead;
        crowd.men[5].presence = Presence::NeverCame;
        let herd = || group("herd");
        assert_eq!(number(&crowd, Reading::Killed(Who::Company(herd()))), 1.0);
        assert_eq!(number(&crowd, Reading::Alive(herd())), 0.0);
        assert_eq!(number(&crowd, Reading::Left(herd())), 0.0);
    }

    /// The area is 5 m round the bridge.
    #[test]
    fn only_a_living_player_whose_body_is_shown_is_in_an_area() {
        let mission = with_herdsmen();
        let mut crowd = crowd(&mission);
        let inside = |crowd: &Crowd| number(crowd, Reading::HumansIn(name("bridge_end")));
        assert_eq!(inside(&crowd), 0.0);
        crowd.players[0].feet = at(5.0);
        crowd.players[1].feet = at(5.1);
        assert_eq!(inside(&crowd), 1.0);
        crowd.players[0].presence = Presence::Dead;
        assert_eq!(inside(&crowd), 0.0);
    }

    /// The barn's middle is 1 m from the bridge. The villagers, who are there too, are no foes.
    #[test]
    fn a_foe_whom_no_game_shows_is_where_he_belongs() {
        let mission = with_herdsmen();
        let mut crowd = crowd(&mission);
        let foes = |crowd: &Crowd| number(crowd, Reading::FoesIn(name("bridge_end")));
        assert_eq!(foes(&crowd), 2.0);
        crowd.men[4].feet = at(30.0);
        assert_eq!(foes(&crowd), 1.0);
        for presence in [Presence::Dead, Presence::Coming] {
            crowd.men[5].presence = presence;
            assert_eq!(foes(&crowd), 0.0, "{presence:?}");
        }
    }

    /// The herdsmen are the only foes of the players: one has come to the barn, the other stands far off.
    #[test]
    fn of_the_foes_in_an_area_those_are_counted_who_live_and_are_seen() {
        let mission = with_herdsmen();
        let mut crowd = crowd(&mission);
        crowd.men[1].feet = at(5.0);
        crowd.men[4].feet = at(30.0);
        let seen = |crowd: &Crowd, is_seen: &dyn Fn(usize) -> bool| {
            let cast = &crowd.mission.cast;
            let relation = |[one, other]: &[Name; 2]| cast.relation(one, other);
            crowd.foes_seen(&name("bridge_end"), &relation, is_seen)
        };
        assert_eq!(seen(&crowd, &|_| true), 1, "the friend there and the foe elsewhere are not counted");
        assert_eq!(seen(&crowd, &|man| man == 4), 0, "the one who is seen is not inside");
        assert_eq!(seen(&crowd, &|_| false), 0);
        crowd.men[5].presence = Presence::Dead;
        assert_eq!(seen(&crowd, &|_| true), 0, "he is dead");
    }

    /// The millers began as the villagers' foes; a story can turn one into the other.
    #[test]
    fn who_is_a_foe_is_asked_of_how_the_sides_stand_now() {
        let mut mission = with_herdsmen();
        let millers = |now: Relation| {
            move |[side, _]: &[Name; 2]| {
                if side.as_str() == "millers" {
                    now
                } else {
                    Relation::Allied
                }
            }
        };
        let foes = |mission: &Mission, now: Relation| {
            let reading = Reading::FoesIn(name("bridge_end"));
            let number = crowd(mission).number(&reading, &millers(now));
            number.expect("a reading of the people")
        };
        assert_eq!(foes(&mission, Relation::Neutral), 0.0);
        mission.cast.relations[0].relation = Relation::Neutral;
        assert_eq!(foes(&mission, Relation::Hostile), 2.0);
    }

    /// The baker belongs to the bridge, as his own line says, and the crate stands there.
    #[test]
    fn two_things_are_as_far_apart_as_they_stand() {
        let mission = with_herdsmen();
        let mut crowd = crowd(&mission);
        let baker = || Whereabouts::At(Spot::Character(name("baker")));
        let near = |crowd: &Crowd, one, other| number(crowd, Reading::Near(one, other));
        let the_box = || Whereabouts::At(Spot::Crate(name("box")));
        let room = || Whereabouts::At(Spot::Point(name("room")));
        assert_eq!(near(&crowd, the_box(), room()), 1.0);
        assert_eq!(near(&crowd, baker(), room()), 1.0);
        crowd.men[0].feet = at(8.0);
        assert_eq!(near(&crowd, baker(), the_box()), 8.0);
        crowd.men[0].presence = Presence::Dead;
        assert_eq!(near(&crowd, baker(), the_box()), f64::INFINITY);
    }

    #[test]
    fn of_all_living_players_the_nearest_is_meant() {
        let mission = with_herdsmen();
        let mut crowd = crowd(&mission);
        let the_box = || Whereabouts::At(Spot::Crate(name("box")));
        let near =
            |crowd: &Crowd| number(crowd, Reading::Near(Whereabouts::NearestHuman, the_box()));
        assert_eq!(near(&crowd), f64::INFINITY, "no game shows a player");
        crowd.players[0].feet = at(-3.0);
        crowd.players[1].feet = at(7.0);
        assert_eq!(near(&crowd), 3.0);
        crowd.players[0].presence = Presence::Dead;
        assert_eq!(near(&crowd), 7.0);
    }
}
