//! When a man whose post is inside comes out. He sleeps there and has no body, so nobody can meet him; once he is needed he
//! comes in at one of his site's entries, as whoever the story brings does ([`super::Bodies::call_out`]).

use std::fmt;

use mission::Mission;
use mission::cast::Routine;

use super::bodies::{Bodies, Presence};

/// Why a man comes out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wakes {
    /// The story has given him something to do.
    Ordered,
    /// His group fights.
    Fight,
    /// His group stays on guard for the rest of the run, and its site has posts for that.
    Guard,
    /// Of his group everybody who was outside is dead. He lives, so somebody has to be able to meet him: a story may wait for the
    /// last of them.
    Alone,
}

/// What the match knows of a man and his group.
pub struct Look<'a> {
    pub is_ordered: &'a dyn Fn(usize) -> bool,
    pub fights: &'a dyn Fn(usize) -> bool,
    pub stays_on_guard: &'a dyn Fn(usize) -> bool,
}

/// Those who sleep inside and are needed outside now, by their numbers in the mission's list ([`mission::cast::Cast::men`]).
pub fn who_wakes(mission: &Mission, bodies: &Bodies, look: &Look) -> Vec<(usize, Wakes)> {
    let why = |man: usize| {
        let reasons = [
            ((look.is_ordered)(man), Wakes::Ordered),
            ((look.fights)(man), Wakes::Fight),
            ((look.stays_on_guard)(man) && has_posts_on_guard(mission, man), Wakes::Guard),
            (is_alone(mission, bodies, man), Wakes::Alone),
        ];
        reasons.into_iter().find_map(|(holds, why)| holds.then_some(why))
    };
    bodies.asleep().filter_map(|man| Some((man, why(man)?))).collect()
}

fn has_posts_on_guard(mission: &Mission, man: usize) -> bool {
    match &mission.cast.groups[mission.cast.men()[man].group].life {
        Some(Routine::Site(site)) => mission.map.sites[site].when_wary.is_some(),
        Some(Routine::Patrol(_)) | None => false,
    }
}

/// Whether some of his group have died and nobody of it is left who has a body or is to get one.
fn is_alone(mission: &Mission, bodies: &Bodies, man: usize) -> bool {
    let men = mission.cast.men();
    let asleep: Vec<usize> = bodies.asleep().collect();
    let others = (0..men.len()).filter(|other| men[*other].group == men[man].group && !asleep.contains(other));
    let others: Vec<Presence> = others.map(|other| bodies.presence(other)).collect();
    others.contains(&Presence::Dead) && !others.iter().any(|other| matches!(other, Presence::Alive | Presence::Coming))
}

impl fmt::Display for Wakes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Wakes::Ordered => "the story has an order for him",
            Wakes::Fight => "his group fights",
            Wakes::Guard => "his group stays on guard",
            Wakes::Alone => "nobody else of his group lives",
        })
    }
}

#[cfg(test)]
mod tests {
    use mission::Name;

    use super::super::bodies::{News, Stands};
    use super::super::cast::posts_at_start;
    use super::super::cast::tests::with_a_herd;
    use mission_run::meadow::drawn;
    use super::super::story_clock::StoryTime;
    use super::*;

    const NEVER: &dyn Fn(usize) -> bool = &|_| false;
    const NOTHING: Look = Look { is_ordered: NEVER, fights: NEVER, stays_on_guard: NEVER };

    /// The herd lives at the lodge: one at its door, one at the fire, and the third, whose number this is, has the bed inside.
    fn asleep_at_the_lodge() -> (Mission, Bodies, usize) {
        let mission = with_a_herd(3);
        let bodies = Bodies::begin(&drawn(mission.clone()), &posts_at_start(&mission));
        let sleeper = mission.cast.men().iter().rposition(|man| man.group.as_str() == "herd").expect("a herdsman");
        assert!(bodies.asleep().any(|man| man == sleeper));
        (mission, bodies, sleeper)
    }

    /// These men come in and die.
    fn kill(bodies: &mut Bodies, men: &[usize], of: usize) {
        bodies.first(&|_| true, 0);
        for (time, stands) in [(1_000, Stands::Unread), (2_000, Stands::Dead)] {
            let men = (0..of).map(|man| if men.contains(&man) { stands } else { Stands::Unread });
            bodies.hear(&News { time, story: StoryTime(time), settled: None, men: men.collect() });
        }
    }

    #[test]
    fn a_man_inside_sleeps_on_until_he_is_needed() {
        let (mut mission, bodies, sleeper) = asleep_at_the_lodge();
        let is_he: &dyn Fn(usize) -> bool = &|man| man == sleeper;
        assert_eq!(who_wakes(&mission, &bodies, &NOTHING), []);
        assert_eq!(who_wakes(&mission, &bodies, &Look { is_ordered: is_he, ..NOTHING }), [(sleeper, Wakes::Ordered)]);
        assert_eq!(who_wakes(&mission, &bodies, &Look { fights: is_he, ..NOTHING }), [(sleeper, Wakes::Fight)]);
        let on_guard = Look { stays_on_guard: is_he, ..NOTHING };
        assert_eq!(who_wakes(&mission, &bodies, &on_guard), [(sleeper, Wakes::Guard)]);
        mission.map.sites.get_mut(&Name::new("lodge").expect("a name")).expect("a lodge").when_wary = None;
        assert_eq!(who_wakes(&mission, &bodies, &on_guard), [], "nobody has another post there");
    }

    #[test]
    fn a_man_inside_comes_out_when_all_who_were_outside_are_dead() {
        let (mission, bodies, sleeper) = asleep_at_the_lodge();
        // With the men of the story's waves, whom a match adds to the cast.
        let all = drawn(mission.clone()).cast.men().len();
        for (dead, wakes) in [(vec![sleeper - 2], vec![]), (vec![sleeper - 2, sleeper - 1], vec![(sleeper, Wakes::Alone)])] {
            let mut bodies = bodies.clone();
            kill(&mut bodies, &dead, all);
            assert_eq!(who_wakes(&mission, &bodies, &NOTHING), wakes, "{dead:?} are dead");
        }
    }

    #[test]
    fn whoever_was_called_out_is_not_called_again() {
        let (mission, mut bodies, sleeper) = asleep_at_the_lodge();
        assert!(bodies.call_out(sleeper, vec![Name::new("room").expect("a name")], StoryTime(0)));
        assert_eq!(who_wakes(&mission, &bodies, &Look { fights: &|_| true, ..NOTHING }), []);
        assert_eq!(bodies.presence(sleeper), Presence::Alive, "with or without a body");
        assert!(!bodies.call_out(sleeper - 1, vec![Name::new("room").expect("a name")], StoryTime(0)), "he is no sleeper");
    }
}
