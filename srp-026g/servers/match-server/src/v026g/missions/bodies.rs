//! When and where a mission's people come into the match.
//!
//! Each man has a body of his own from his entry to his death, and nobody else ever gets it. The men are told by their
//! places in the mission's list ([`mission::cast::Cast::men`]).

use std::time::Duration;

use mission::{Mission, Name};

use super::cast::{Begins, begins};

/// So long a man whom the story brings to a point waits there for a moment when nobody would see him appear.
const LONGEST_WAIT: Duration = Duration::from_secs(5);

/// The match around the bodies, as it is at this moment.
pub trait Field {
    /// Whether a player would see a man appear at this point, or stands too near to it.
    fn is_watched(&self, point: &Name) -> bool;

    /// How far from this point the man stands, in metres. None: no game has shown him yet.
    fn distance(&self, man: usize, point: &Name) -> Option<f64>;
}

/// A man comes into the match at this point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub man: usize,
    pub at: Name,
    /// A player could see him appear: he had waited for as long as he may.
    pub in_view: bool,
}

/// The bodies of a mission that is being played, by the men they are for.
pub struct Bodies(Vec<Body>);

#[derive(Clone, Debug, PartialEq)]
enum Body {
    /// Nobody has asked for him yet.
    Out,
    Comes {
        at: Name,
        when: When,
    },
    In,
    Dead,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum When {
    /// The mission begins, and no player is near.
    AtOnce,
    /// The man before him has gone on from the same point by so many metres.
    Behind { man: usize, gap: f64 },
    /// Nobody watches the point, or he has waited since then for as long as he may.
    Unwatched { since: Duration },
}

impl Bodies {
    /// Everybody who has a body when the mission begins comes with the first rounds.
    pub fn begin(mission: &Mission) -> Bodies {
        let men = mission.cast.men();
        let begins = begins(mission);
        let before_in_line = |man: usize| {
            (0..man).rev().find(|&before| {
                men[before].group == men[man].group
                    && matches!(begins[before], Begins::InLine { .. })
            })
        };
        let bodies = begins
            .iter()
            .enumerate()
            .map(|(man, begins)| match *begins {
                Begins::At(point) => Body::Comes {
                    at: point.clone(),
                    when: When::AtOnce,
                },
                Begins::InLine { stop, gap } => Body::Comes {
                    at: stop.clone(),
                    when: before_in_line(man).map_or(When::AtOnce, |man| When::Behind { man, gap }),
                },
                Begins::Out => Body::Out,
            });
        Bodies(bodies.collect())
    }

    /// The story brings a man to this point. One who has a body, or had one, stays as he is.
    pub fn bring(&mut self, man: usize, point: &Name, now: Duration) {
        if self.0[man] == Body::Out {
            self.0[man] = Body::Comes {
                at: point.clone(),
                when: When::Unwatched { since: now },
            };
        }
    }

    /// The games have shown his death.
    pub fn died(&mut self, man: usize) {
        self.0[man] = Body::Dead;
    }

    /// Who comes in now.
    pub fn round(&mut self, now: Duration, field: &dyn Field) -> Vec<Entry> {
        let mut entries = Vec::new();
        for man in 0..self.0.len() {
            let Body::Comes { at, when } = &self.0[man] else {
                continue;
            };
            let in_view = match *when {
                When::AtOnce => false,
                When::Behind { man, gap } if self.has_gone_on(man, at, gap, field) => false,
                When::Unwatched { .. } if !field.is_watched(at) => false,
                When::Unwatched { since } if now >= since + LONGEST_WAIT => true,
                When::Behind { .. } | When::Unwatched { .. } => continue,
            };
            let at = at.clone();
            self.0[man] = Body::In;
            entries.push(Entry { man, at, in_view });
        }
        entries
    }

    fn has_gone_on(&self, man: usize, point: &Name, gap: f64, field: &dyn Field) -> bool {
        match self.0[man] {
            Body::Out | Body::Comes { .. } => false,
            Body::In => field.distance(man, point).is_some_and(|gone| gone >= gap),
            Body::Dead => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;
    use crate::v026g::missions::kept_mission;

    /// A field in which these points are watched and these men have gone so far from wherever they came in.
    #[derive(Default)]
    struct Told {
        watched: BTreeSet<Name>,
        gone: BTreeMap<usize, f64>,
    }

    impl Field for Told {
        fn is_watched(&self, point: &Name) -> bool {
            self.watched.contains(point)
        }

        fn distance(&self, man: usize, _: &Name) -> Option<f64> {
            self.gone.get(&man).copied()
        }
    }

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    /// The men who come in this round.
    fn come(bodies: &mut Bodies, seconds: u64, field: &Told) -> Vec<usize> {
        let entries = bodies.round(Duration::from_secs(seconds), field);
        entries.into_iter().map(|entry| entry.man).collect()
    }

    /// The kept mission's people: the baker (0), whom the story brings, two villagers of a patrol whose gap is 3 to 6 m
    /// (1 and 2), and the weaver (3), who stands at a point.
    #[test]
    fn a_patrols_men_come_in_one_behind_the_other_and_the_rest_at_once() {
        let mut bodies = Bodies::begin(&kept_mission());
        let mut field = Told::default();
        assert_eq!(come(&mut bodies, 0, &field), [1, 3]);
        assert_eq!(
            come(&mut bodies, 1, &field),
            [],
            "no game has shown the first"
        );
        field.gone.insert(1, 4.4);
        assert!(come(&mut bodies, 2, &field).is_empty());
        field.gone.insert(1, 4.5);
        assert_eq!(come(&mut bodies, 3, &field), [2]);
        assert!(come(&mut bodies, 4, &field).is_empty(), "each comes once");
    }

    #[test]
    fn a_dead_man_holds_nobody_back() {
        let mut bodies = Bodies::begin(&kept_mission());
        let field = Told::default();
        assert_eq!(come(&mut bodies, 0, &field), [1, 3]);
        bodies.died(1);
        assert_eq!(come(&mut bodies, 1, &field), [2]);
    }

    #[test]
    fn a_man_who_is_brought_waits_for_an_unwatched_moment_and_then_comes_all_the_same() {
        let bridge = name("bridge");
        let entry = |in_view| Entry {
            man: 0,
            at: name("bridge"),
            in_view,
        };
        let brought = |field: &Told| {
            let mut bodies = Bodies::begin(&kept_mission());
            bodies.round(Duration::ZERO, field);
            bodies.bring(0, &bridge, Duration::from_secs(10));
            bodies
        };
        let (free, watched) = (
            Told::default(),
            Told {
                watched: [bridge.clone()].into(),
                ..Told::default()
            },
        );
        let at = Duration::from_millis;
        assert_eq!(brought(&free).round(at(10_000), &free), [entry(false)]);
        let mut bodies = brought(&watched);
        assert!(bodies.round(at(14_900), &watched).is_empty());
        assert_eq!(bodies.round(at(15_000), &watched), [entry(true)]);
        let mut bodies = brought(&watched);
        assert_eq!(bodies.round(at(12_000), &free), [entry(false)]);
        bodies.died(0);
        bodies.bring(0, &bridge, at(20_000));
        assert!(
            bodies.round(at(30_000), &free).is_empty(),
            "the dead stay dead"
        );
    }
}
