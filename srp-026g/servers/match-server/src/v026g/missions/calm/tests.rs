use mission::shared::Chat;

use super::*;

fn name(word: &str) -> Name {
    Name::new(word).expect("a name")
}

const fn exactly(seconds: f64) -> Span {
    Span { low: seconds, high: seconds }
}

/// A pastime for so many to four men, ten seconds long, a line every four.
fn pastime(word: &str, at_least: f64) -> (Name, Pastime) {
    let pastime = Pastime {
        men: Span { low: at_least, high: 4.0 },
        lasts: exactly(10.0),
        each: None,
        talk: Some(Chat { every: exactly(4.0), gesture: None }),
        acts: Vec::new(),
        line: Some(Bark::Chat),
    };
    (name(word), pastime)
}

/// The fire of a camp with three seats, of the men who are numbered as the looks name them.
fn fire(pastimes: Vec<(Name, Pastime)>) -> Calm {
    Calm {
        gatherings: vec![Gathering {
            name: name("fire"),
            seats: vec![3, 5, 8],
            pastimes,
            draws: Draws::named(7, &["camp", "fire"]),
            state: State::Idle { not_before: Duration::ZERO, last: None },
        }],
    }
}

/// What comes of a look at `s` seconds, with these men at their posts.
fn look(calm: &mut Calm, s: u64, men: &[usize], at_ease: bool) -> Vec<Happens> {
    let is_at_his_post = |man: usize| men.contains(&man);
    let is_at_ease = |_: usize| at_ease;
    let is_alive = |man: usize| man != DEAD;
    calm.look(&Look { at: Duration::from_secs(s), is_at_ease: &is_at_ease, is_at_his_post: &is_at_his_post, is_alive: &is_alive })
}

/// A man of this number is dead, and nobody knows it.
const DEAD: usize = 8;

fn begins(word: &str, men: &[usize]) -> Happens {
    Happens::Begins { gathering: name("fire"), pastime: name(word), men: men.to_vec() }
}

fn ends(word: &str) -> Happens {
    Happens::Ends { gathering: name("fire"), pastime: name(word) }
}

fn says(man: usize) -> Happens {
    Happens::Says { man, line: Bark::Chat }
}

#[test]
fn men_at_a_gathering_do_a_pastime_for_its_time_and_speak_by_turns() {
    let mut calm = fire(vec![pastime("talk", 2.0)]);
    assert_eq!(look(&mut calm, 0, &[3, 5], true), [begins("talk", &[3, 5])]);
    assert_eq!(look(&mut calm, 3, &[3, 5], true), []);
    assert_eq!(look(&mut calm, 4, &[3, 5], true), [says(3)]);
    assert_eq!(look(&mut calm, 8, &[3, 5], true), [says(5)]);
    assert_eq!(look(&mut calm, 10, &[3, 5], true), [ends("talk")]);
    assert_eq!(look(&mut calm, 11, &[3, 5], true), [begins("talk", &[3, 5])]);
}

#[test]
fn one_who_was_killed_unseen_is_counted_and_says_nothing() {
    let mut calm = fire(vec![pastime("talk", 2.0)]);
    assert_eq!(look(&mut calm, 0, &[3, DEAD], true), [begins("talk", &[3, DEAD])]);
    assert_eq!(look(&mut calm, 4, &[3, DEAD], true), [says(3)]);
    assert_eq!(look(&mut calm, 8, &[3, DEAD], true), [], "his turn");
}

#[test]
fn too_few_men_take_nothing_up_and_one_who_leaves_ends_it() {
    let mut calm = fire(vec![pastime("talk", 2.0)]);
    assert_eq!(look(&mut calm, 0, &[3], true), []);
    assert_eq!(look(&mut calm, 1, &[3, 5], true), [begins("talk", &[3, 5])]);
    assert_eq!(look(&mut calm, 2, &[3], true), [ends("talk")]);
    assert_eq!(look(&mut calm, 3, &[3], true), []);
}

#[test]
fn trouble_ends_a_pastime_and_after_it_the_men_wait_before_they_take_one_up() {
    let mut calm = fire(vec![pastime("talk", 2.0)]);
    look(&mut calm, 0, &[3, 5], true);
    assert_eq!(look(&mut calm, 1, &[3, 5], false), [ends("talk")]);
    assert_eq!(look(&mut calm, 60, &[3, 5], false), []);
    assert_eq!(look(&mut calm, 61, &[3, 5], true), [], "at ease again, the pause begins");
    assert_eq!(look(&mut calm, 65, &[3, 5], true), [], "no sooner than five seconds");
    assert_eq!(look(&mut calm, 81, &[3, 5], true), [begins("talk", &[3, 5])]);
}

#[test]
fn the_last_pastime_is_not_taken_up_again_while_another_fits() {
    let mut calm = fire(vec![pastime("talk", 2.0), pastime("guns", 2.0), pastime("cards", 3.0)]);
    let mut taken = Vec::new();
    for s in 0..200 {
        for happens in look(&mut calm, s, &[3, 5], true) {
            if let Happens::Begins { pastime, .. } = happens {
                taken.push(pastime);
            }
        }
    }
    assert!(taken.len() > 10, "{taken:?}");
    assert!(taken.windows(2).all(|pair| pair[0] != pair[1]), "{taken:?}");
    assert!(!taken.contains(&name("cards")), "it needs three");
}
