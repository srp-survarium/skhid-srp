//! How the ambushes of a mission stand: which are sprung, and what each of their men does.

use std::collections::BTreeMap;
use std::time::Duration;

use mission::Name;
use mission::ambush::Ambush;

/// Once an ambush is sprung each of its men stands up to fight after a time of his own between these, so that no two
/// open fire as one and nobody gets a free hit.
const OPENS_AFTER_MS: (u64, u64) = (500, 1_000);

/// What a man of an ambush does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Stage {
    /// Crouched at his post, silent, with no shot.
    #[default]
    Lies,
    /// He goes at the killing area and fights there.
    Attacks,
    /// A man of a rear post: he goes to close the way that he watched.
    ClosesTheWay,
    FallsBack,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sprung {
    at: Duration,
    /// Those who are left fall back.
    is_over: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Ambushes {
    sprung: BTreeMap<Name, Sprung>,
    /// What each man was last seen to do. Who is not here lies.
    doing: BTreeMap<usize, Stage>,
    /// The health with which each lying man was first looked at.
    health: BTreeMap<usize, f32>,
}

impl Ambushes {
    /// As a restart puts it back: what is sprung stays so, and the health with which the lying were first seen is
    /// forgotten.
    pub(crate) fn as_kept(&self) -> Ambushes {
        Ambushes { health: BTreeMap::new(), ..self.clone() }
    }

    pub(crate) fn is_sprung(&self, name: &Name) -> bool {
        self.sprung.contains_key(name)
    }

    /// Springs it at this time of the story. Says whether that is news: an ambush is sprung once.
    pub(crate) fn spring(&mut self, name: &Name, at: Duration) -> bool {
        let is_news = !self.is_sprung(name);
        self.sprung.entry(name.clone()).or_insert(Sprung { at, is_over: false });
        is_news
    }

    /// Whether this lying man, who has this much health now, has lost some since he was first looked at.
    pub(crate) fn is_hurt(&mut self, man: usize, health: f32) -> bool {
        health < *self.health.entry(man).or_insert(health)
    }

    pub(crate) fn doing(&self, man: usize) -> Stage {
        self.doing.get(&man).copied().unwrap_or_default()
    }

    /// Takes the men of this ambush to this time, `men` as they took its posts and `dead` of them dead. Gives those who
    /// do something else from now on.
    pub(crate) fn look(&mut self, name: &Name, ambush: &Ambush, men: &[usize], dead: usize, match_id: u32, at: Duration) -> Vec<usize> {
        let Some(sprung) = self.sprung.get_mut(name) else {
            return Vec::new();
        };
        if let Some(then) = &ambush.withdraw {
            let is_late = then.after.is_some_and(|after| at >= sprung.at + after.duration());
            let has_lost = then.dead.is_some_and(|most| i64::try_from(dead).unwrap_or(i64::MAX) >= most);
            sprung.is_over |= is_late || has_lost;
        }
        let Sprung { at: since, is_over } = *sprung;
        let mut changed = Vec::new();
        for (rank, &man) in men.iter().enumerate() {
            let is_rear = ambush.posts[rank % ambush.posts.len()].rear;
            let stage = if is_over {
                Stage::FallsBack
            } else if at < since + opens_after(match_id, man) {
                Stage::Lies
            } else if is_rear {
                Stage::ClosesTheWay
            } else {
                Stage::Attacks
            };
            if self.doing(man) != stage {
                self.doing.insert(man, stage);
                changed.push(man);
            }
        }
        changed
    }
}

/// How long after the spring this man stands up: drawn by the match and the man, so that a match that is played again
/// goes the same.
fn opens_after(match_id: u32, man: usize) -> Duration {
    let (least, most) = OPENS_AFTER_MS;
    let seed = u64::from(match_id) << 16 ^ man as u64;
    let mixed = (seed ^ 0x9E37_79B9_7F4A_7C15).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    Duration::from_millis(least + (mixed >> 32) % (most - least + 1))
}

#[cfg(test)]
mod tests {
    use mission::ambush::{Post, Spring, Withdrawal};
    use mission::{Metres, Seconds};

    use std::collections::BTreeSet;

    use super::*;

    const MATCH: u32 = 7;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    /// Two posts, the second a rear one; who is left falls back after 30 s or one dead.
    fn ambush() -> Ambush {
        let post = |rear| Post { at: name("bridge"), face: name("tree"), rear };
        Ambush {
            group: name("waylayers"),
            posts: vec![post(false), post(true)],
            kill: name("bank"),
            spring: Spring { carrier_of: None, near: Metres(6.0) },
            withdraw: Some(Withdrawal { to: name("gully"), after: Some(Seconds(30.0)), dead: Some(1) }),
            tells: vec![name("quiet")],
        }
    }

    fn at(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    #[test]
    fn its_men_stand_up_each_within_a_second_of_the_spring_and_the_rear_man_closes_the_way() {
        let (mut ambushes, ambush, den) = (Ambushes::default(), ambush(), name("den"));
        let men = [4, 9, 11];
        assert_eq!(ambushes.look(&den, &ambush, &men, 0, MATCH, at(1_000)), [0_usize; 0]);
        assert!(ambushes.spring(&den, at(1_000)));
        assert!(!ambushes.spring(&den, at(2_000)), "it is sprung once");
        assert_eq!(ambushes.look(&den, &ambush, &men, 0, MATCH, at(1_499)), [0_usize; 0]);
        assert_eq!(ambushes.look(&den, &ambush, &men, 0, MATCH, at(2_001)), men);
        // The third man has the first post again.
        assert_eq!(men.map(|man| ambushes.doing(man)), [Stage::Attacks, Stage::ClosesTheWay, Stage::Attacks]);
    }

    #[test]
    fn not_all_stand_up_at_one_moment() {
        let drawn: BTreeSet<Duration> = (0..8).map(|man| opens_after(MATCH, man)).collect();
        assert!(drawn.len() > 4, "{drawn:?}");
        assert!(drawn.iter().all(|&after| after >= at(500) && after <= at(1_000)), "{drawn:?}");
    }

    #[test]
    fn those_who_are_left_fall_back_after_so_long_or_so_many_dead() {
        for (dead, later) in [(1, 2_000), (0, 31_000)] {
            let (mut ambushes, ambush, den) = (Ambushes::default(), ambush(), name("den"));
            ambushes.spring(&den, at(1_000));
            ambushes.look(&den, &ambush, &[4, 9], 0, MATCH, at(2_001));
            assert_eq!(ambushes.look(&den, &ambush, &[4, 9], 0, MATCH, at(30_999)), [0_usize; 0]);
            assert_eq!(ambushes.look(&den, &ambush, &[4, 9], dead, MATCH, at(later)), [4, 9]);
            assert_eq!([4, 9].map(|man| ambushes.doing(man)), [Stage::FallsBack; 2]);
        }
    }

    #[test]
    fn a_man_is_hurt_who_has_less_health_than_he_was_first_seen_with() {
        let mut ambushes = Ambushes::default();
        assert_eq!([100.0, 100.0, 64.0].map(|health| ambushes.is_hurt(4, health)), [false, false, true]);
    }
}
