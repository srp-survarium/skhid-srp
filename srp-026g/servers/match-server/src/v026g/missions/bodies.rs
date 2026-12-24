//! When and where a mission's people come into the match.
//!
//! Each man has a body of his own from his entry to his death, and nobody else ever gets it. The men are told by their
//! places in the mission's list ([`mission::cast::Cast::men`]).

use std::collections::BTreeSet;
use std::slice;

use mission::{Drawn, Name};

use super::cast::{Begins, Out, begins};
use super::entries::{APART, Field, Ways, distance};

/// A man comes into the match at this point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub man: usize,
    pub at: Name,
}

/// How it stands with one of a mission's people.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    /// The mission began without him, and the story has not asked for him: he is neither alive nor dead.
    Awaited,
    /// The story has asked for him, and he is not in the match yet: he is still to come, and none of the living.
    Coming,
    /// Whoever belongs to the mission from its start lives from then on, with or without a body.
    Alive,
    /// He is dead, or he cannot come in at all.
    Gone,
}

/// The bodies of a mission that is being played, by the men they are for.
pub struct Bodies {
    bodies: Vec<Body>,
    /// Of those without whom the mission began: whom the story has asked for and the match has not had yet.
    called: BTreeSet<usize>,
}

enum Body {
    /// The mission began without him, and the story has not asked for him.
    Out(Out),
    /// He comes at this point when the man before him has gone on by `gap` metres from where he came in.
    Behind { man: usize, stop: Name, gap: f64 },
    /// He came in at this point.
    In { at: Name },
    /// He comes at one of these points, or else by one of these ways: the story has asked for him, or he was let in there
    /// and did not get into the match.
    Wanted { at: Vec<Name>, ways: Ways },
    /// He died, or he cannot come in at all.
    Gone,
}

impl Bodies {
    /// The bodies as the mission begins, and who comes in at once: no player is about yet.
    pub fn begin(mission: &Drawn) -> (Bodies, Vec<Entry>) {
        let mut entries = Vec::new();
        let mut bodies = Vec::new();
        for (man, begins) in begins(mission).into_iter().enumerate() {
            bodies.push(match begins {
                Begins::At(point) => {
                    let at = point.clone();
                    entries.push(Entry {
                        man,
                        at: at.clone(),
                    });
                    Body::In { at }
                }
                Begins::Behind { man, stop, gap } => Body::Behind {
                    man,
                    stop: stop.clone(),
                    gap,
                },
                Begins::Out(why) => Body::Out(why),
            });
        }
        let called = BTreeSet::new();
        (Bodies { bodies, called }, entries)
    }

    /// Who has no body and does not wait for one, and why.
    pub fn out(&self) -> impl Iterator<Item = (usize, Out)> {
        let bodies = self.bodies.iter().enumerate();
        bodies.filter_map(|(man, body)| match body {
            Body::Out(why) => Some((man, *why)),
            Body::Behind { .. } | Body::In { .. } | Body::Wanted { .. } | Body::Gone => None,
        })
    }

    pub fn presence(&self, man: usize) -> Presence {
        match self.bodies[man] {
            Body::Gone => Presence::Gone,
            _ if self.called.contains(&man) => Presence::Coming,
            Body::Out(Out::Awaited | Out::NoPlace) => Presence::Awaited,
            Body::Out(Out::Inside | Out::NoPost)
            | Body::Behind { .. }
            | Body::In { .. }
            | Body::Wanted { .. } => Presence::Alive,
        }
    }

    /// The story has asked for him, and he may come later.
    pub fn call(&mut self, man: usize) {
        if self.presence(man) == Presence::Awaited {
            self.called.insert(man);
        }
    }

    /// The story wants him at one of these points, or else by one of these ways. Gives whether he comes for it: whoever
    /// has a body or waits for one goes on as he does, and nobody gets a second one.
    pub fn bring(&mut self, man: usize, at: Vec<Name>, ways: Ways) -> bool {
        let is_out = matches!(self.bodies[man], Body::Out(_));
        self.call(man);
        if is_out {
            self.bodies[man] = Body::Wanted { at, ways };
        }
        is_out
    }

    /// The match has him.
    pub fn came(&mut self, man: usize) {
        self.called.remove(&man);
    }

    /// He is dead, or the match has no life for him: nobody waits for him any longer.
    pub fn gone(&mut self, man: usize) {
        self.bodies[man] = Body::Gone;
    }

    /// He was let in, and the match does not have him.
    pub fn lost(&mut self, man: usize) {
        if let Body::In { at } = &self.bodies[man] {
            let at = vec![at.clone()];
            let ways = Ways::Entries;
            self.bodies[man] = Body::Wanted { at, ways };
        }
    }

    /// By which ways he may come who waits to come where the story wants him. None: he does not wait for that.
    pub fn ways(&self, man: usize) -> Option<Ways> {
        match self.bodies[man] {
            Body::Wanted { ways, .. } => Some(ways),
            Body::Out(_) | Body::Behind { .. } | Body::In { .. } | Body::Gone => None,
        }
    }

    /// He has found no entry for too long: he may come by these ways now.
    pub fn open(&mut self, man: usize, new: Ways) {
        if let Body::Wanted { ways, .. } = &mut self.bodies[man] {
            *ways = new;
        }
    }

    /// Who comes in now: only where no player could see it.
    pub fn round(&mut self, field: &Field) -> Vec<Entry> {
        let mut entries = Vec::new();
        for man in 0..self.bodies.len() {
            if let Some(at) = self.comes_in(man, field) {
                self.bodies[man] = Body::In { at: at.clone() };
                entries.push(Entry { man, at });
            }
        }
        entries
    }

    /// Whether somebody waits to come in.
    pub fn is_anybody_waiting(&self) -> bool {
        let mut bodies = self.bodies.iter();
        bodies.any(|body| matches!(body, Body::Behind { .. } | Body::Wanted { .. }))
    }

    fn comes_in(&self, man: usize, field: &Field) -> Option<Name> {
        let (wanted_at, ways) = match &self.bodies[man] {
            Body::Behind { man, stop, gap } if self.has_gone_on(*man, *gap, field) => {
                (slice::from_ref(stop), Ways::Entries)
            }
            Body::Wanted { at, ways } => (at.as_slice(), *ways),
            Body::Out(_) | Body::Behind { .. } | Body::In { .. } | Body::Gone => return None,
        };
        let entry = field.entry_for(wanted_at, ways, &|point| self.is_taken(point, field));
        entry.cloned()
    }

    fn has_gone_on(&self, man: usize, gap: f64, field: &Field) -> bool {
        match &self.bodies[man] {
            Body::Out(_) | Body::Behind { .. } | Body::Wanted { .. } => false,
            Body::In { at } => away(field, man, at).is_some_and(|gone| gone >= gap),
            Body::Gone => true,
        }
    }

    /// Whether somebody stands at the point. One whom no game has shown yet is where he came in.
    fn is_taken(&self, point: &Name, field: &Field) -> bool {
        self.bodies
            .iter()
            .enumerate()
            .any(|(man, body)| match body {
                Body::In { at } => away(field, man, point).map_or(at == point, |away| away < APART),
                Body::Out(_) | Body::Behind { .. } | Body::Wanted { .. } | Body::Gone => false,
            })
    }
}

/// How far from this point the man stands, in metres. None: no game has shown him yet.
fn away(field: &Field, man: usize, point: &Name) -> Option<f64> {
    field.men[man].map(|stands| distance(stands, field.map.points[point].position))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use mission::cast::People;
    use mission::map::{Entry as MayEnter, Position};
    use mission_content::kept_mission;

    use super::super::meadow::drawn;
    use super::*;

    const NOBODY: [(usize, String); 0] = [];

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    fn at(man: usize, point: &str) -> (usize, String) {
        (man, point.to_owned())
    }

    fn told(entries: Vec<Entry>) -> Vec<(usize, String)> {
        let entries = entries.into_iter();
        entries
            .map(|entry| (entry.man, entry.at.to_string()))
            .collect()
    }

    /// The kept mission in play, whose one entry is the log, now 35 m from the bridge. Its people are the baker (0), whom
    /// the story brings, three villagers of a patrol that begins at the bridge and whose gap is 3 to 6 m (1 to 3), and the
    /// weaver (4), who stands on the bridge and whom the games show far from it.
    struct Play {
        mission: Arc<Drawn>,
        bodies: Bodies,
        men: Vec<Option<Position>>,
        /// The points that a player sees.
        seen: Vec<&'static str>,
    }

    impl Play {
        fn begin() -> Play {
            let mut mission = kept_mission();
            for (name, point) in &mut mission.map.points {
                let is_log = name.as_str() == "log";
                point.entry = is_log.then_some(MayEnter { min_distance: None });
                if is_log {
                    point.position.x = 40.0;
                }
            }
            let villagers = mission.cast.groups.get_mut(&name("villagers"));
            for people in &mut villagers.expect("villagers").people {
                if let People::Unnamed { count, .. } = people {
                    *count = 3;
                }
            }
            let mission = drawn(mission);
            let (bodies, at_once) = Bodies::begin(&mission);
            assert_eq!(told(at_once), [at(1, "bridge"), at(4, "bridge")]);
            let mut play = Play {
                men: vec![None; mission.cast.men().len()],
                seen: Vec::new(),
                bodies,
                mission,
            };
            play.show(4, 400.0, "bridge");
            play
        }

        fn point(&self, point: &str) -> Position {
            self.mission.map.points[&name(point)].position
        }

        /// The games show the man so many metres from this point.
        fn show(&mut self, man: usize, metres: f64, point: &str) {
            let from = self.point(point);
            let x = from.x - metres;
            self.men[man] = Some(Position { x, ..from });
        }

        /// The men who come in this round, each with his point.
        fn round(&mut self) -> Vec<(usize, String)> {
            let seen: Vec<Position> = self.seen.iter().map(|point| self.point(point)).collect();
            let far_away = Position {
                x: 5000.0,
                y: 0.0,
                z: 0.0,
            };
            told(self.bodies.round(&Field {
                map: &self.mission.map,
                players: vec![far_away],
                sees: &|_, man| seen.contains(&man),
                men: self.men.clone(),
            }))
        }
    }

    #[test]
    fn a_patrols_men_come_in_one_behind_the_other() {
        let mut play = Play::begin();
        assert_eq!(play.round(), NOBODY, "no game has shown the first");
        play.show(1, 4.4, "bridge");
        assert_eq!(play.round(), NOBODY);
        play.show(1, 4.5, "bridge");
        assert_eq!(play.round(), [at(2, "bridge")]);
        assert_eq!(play.round(), NOBODY);
        play.show(2, 4.5, "bridge");
        assert_eq!(play.round(), [at(3, "bridge")]);
        assert!(!play.bodies.is_anybody_waiting());
    }

    /// The second had to take the log, 35 m from the bridge where the patrol begins.
    #[test]
    fn a_man_who_came_in_elsewhere_has_to_go_on_from_there() {
        let mut play = Play::begin();
        play.show(1, 4.5, "bridge");
        play.seen = vec!["bridge"];
        assert_eq!(play.round(), [at(2, "log")]);
        play.show(2, 4.4, "log");
        assert_eq!(play.round(), NOBODY);
        play.show(2, 4.5, "log");
        assert_eq!(play.round(), [at(3, "log")]);
    }

    #[test]
    fn a_dead_man_holds_nobody_back() {
        let mut play = Play::begin();
        play.bodies.gone(1);
        assert_eq!(play.round(), [at(2, "bridge")]);
    }

    #[test]
    fn a_man_who_did_not_get_into_the_match_comes_again_by_the_same_rule() {
        let mut play = Play::begin();
        play.bodies.lost(1);
        assert!(play.bodies.is_anybody_waiting());
        play.seen = vec!["bridge", "log"];
        assert_eq!(
            play.round(),
            NOBODY,
            "the next man of the patrol waits, too"
        );
        play.seen = vec!["bridge"];
        assert_eq!(play.round(), [at(1, "log")]);
        assert_eq!(play.round(), NOBODY);
    }

    #[test]
    fn whom_the_story_wants_comes_by_the_same_rule() {
        let mut play = Play::begin();
        assert!(play.bodies.bring(0, vec![name("log")], Ways::Entries));
        assert!(play.bodies.is_anybody_waiting());
        play.seen = vec!["log"];
        assert_eq!(play.round(), NOBODY, "the bridge is no entry");
        play.seen = Vec::new();
        assert_eq!(play.round(), [at(0, "log")]);
        assert_eq!(play.round(), NOBODY);
    }

    #[test]
    fn whoever_the_story_brings_lives_once_the_match_has_him() {
        let mut play = Play::begin();
        let baker = |play: &Play| play.bodies.presence(0);
        assert_eq!(baker(&play), Presence::Awaited);
        play.bodies.bring(0, vec![name("log")], Ways::Entries);
        assert_eq!(baker(&play), Presence::Coming);
        assert_eq!(play.round(), [at(0, "log")]);
        assert_eq!(baker(&play), Presence::Coming, "he may still get lost");
        play.bodies.lost(0);
        assert_eq!(play.round(), [at(0, "log")]);
        play.bodies.came(0);
        assert_eq!(baker(&play), Presence::Alive);
        play.bodies.gone(0);
        assert_eq!(baker(&play), Presence::Gone);
    }

    /// The second man of the patrol waits for the first one to go on.
    #[test]
    fn whoever_belongs_to_the_mission_from_its_start_lives_without_a_body() {
        let mut play = Play::begin();
        let patrol = |play: &Play| [1, 2].map(|man| play.bodies.presence(man));
        assert_eq!(patrol(&play), [Presence::Alive; 2]);
        play.bodies.lost(1);
        assert_eq!(patrol(&play), [Presence::Alive; 2]);
        play.bodies.gone(1);
        assert_eq!(patrol(&play), [Presence::Gone, Presence::Alive]);
    }

    #[test]
    fn a_man_who_is_inside_lives_while_the_story_brings_him_out() {
        let mut mission = kept_mission();
        let man = mission.cast.groups[&name("villagers")].people[1].clone();
        let herd = mission.cast.groups.get_mut(&name("herd"));
        herd.expect("the herd of the barn").people = vec![man];
        let (mut bodies, _) = Bodies::begin(&drawn(mission));
        assert!(bodies.out().any(|out| out == (4, Out::Inside)));
        assert!(bodies.bring(4, vec![name("log")], Ways::Entries));
        assert_eq!(bodies.presence(4), Presence::Alive);
    }

    #[test]
    fn people_without_a_place_wait_for_the_story() {
        let mut mission = kept_mission();
        let villagers = mission.cast.groups.get_mut(&name("villagers"));
        villagers.expect("villagers").life = None;
        let (bodies, _) = Bodies::begin(&drawn(mission));
        let presence = [0, 1, 2, 3].map(|man| bodies.presence(man));
        let (awaited, alive) = (Presence::Awaited, Presence::Alive);
        assert_eq!(presence, [awaited, awaited, awaited, alive]);
    }

    #[test]
    fn nobody_is_brought_who_has_a_body_waits_for_one_or_is_dead() {
        let mut play = Play::begin();
        play.bodies.gone(0);
        for man in 0..4 {
            assert!(!play.bodies.bring(man, vec![name("log")], Ways::Entries), "man {man}");
        }
        assert_eq!(play.round(), NOBODY);
    }

    #[test]
    fn a_man_waits_for_as_long_as_a_player_could_see_him_come() {
        let mut play = Play::begin();
        play.bodies.gone(1);
        play.seen = vec!["bridge", "log"];
        for _ in 0..1000 {
            assert_eq!(play.round(), NOBODY);
        }
        assert!(play.bodies.is_anybody_waiting());
        play.seen = vec!["bridge"];
        assert_eq!(play.round(), [at(2, "log")]);
    }

    #[test]
    fn nobody_comes_in_where_somebody_stands() {
        let mut play = Play::begin();
        play.bodies.gone(1);
        play.show(4, 1.4, "bridge");
        assert_eq!(play.round(), [at(2, "log")]);
        play.bodies.gone(2);
        play.show(4, 1.5, "bridge");
        assert_eq!(play.round(), [at(3, "bridge")]);
    }
}
