use std::collections::BTreeSet;

use mission::shared::{Chat, SmallAct, SmallNoise};
use mission::words::Noise;

use super::*;
use crate::v026g::missions::posts::{PostTable, Stand};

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
        noises: Vec::new(),
        line: Some(Bark::Chat),
    };
    (name(word), pastime)
}

/// The fire of a camp with three seats, of the men who are numbered as the looks name them.
fn fire(pastimes: Vec<(Name, Pastime)>) -> Calm {
    Calm {
        gatherings: vec![Gathering {
            site: name("camp"),
            name: name("fire"),
            posts: ["east", "north", "west"].map(name).to_vec(),
            sat: BTreeSet::new(),
            drawn: pastimes.len(),
            told: None,
            pastimes,
            draws: Draws::named(7, &["camp", "fire"]),
            state: State::Idle { not_before: Duration::ZERO, last: None },
        }],
    }
}

/// The fire's seats, held by these three.
fn seats() -> Posts {
    let held = [("east", 3), ("north", 5), ("west", 8)].map(|(post, man)| (name(post), Some(man)));
    [(name("camp"), PostTable::filled(held))].into()
}

/// What comes of a look at `s` seconds, with these men at their posts.
fn look(calm: &mut Calm, s: u64, men: &[usize], at_ease: bool) -> Vec<Happens> {
    let troubled: &[usize] = if at_ease { &[] } else { &[3, 5, 8] };
    look_with(calm, s, men, troubled, &[])
}

/// `troubled`: who knows of some trouble. `sent`: whom the story has ordered away.
fn look_with(calm: &mut Calm, s: u64, men: &[usize], troubled: &[usize], sent: &[usize]) -> Vec<Happens> {
    look_at(calm, &seats(), s, men, troubled, sent)
}

fn look_at(calm: &mut Calm, posts: &Posts, s: u64, men: &[usize], troubled: &[usize], sent: &[usize]) -> Vec<Happens> {
    let is_at_his_post = |man: usize| men.contains(&man);
    let is_at_ease = |man: usize| !troubled.contains(&man);
    let is_sent_away = |man: usize| sent.contains(&man);
    let is_alive = |man: usize| man != DEAD || s == 0;
    let at = Duration::from_secs(s);
    calm.look(&Look { at, posts, is_at_ease: &is_at_ease, is_sent_away: &is_sent_away, is_at_his_post: &is_at_his_post, is_alive: &is_alive })
}

/// The man of this number is killed after the first second, and nobody knows it.
const DEAD: usize = 8;

fn begins(word: &str, men: &[usize]) -> Happens {
    Happens::Begins { gathering: name("fire"), pastime: name(word), men: men.to_vec() }
}

fn ends(word: &str, men: &[usize]) -> Happens {
    Happens::Ends { gathering: name("fire"), pastime: name(word), men: men.to_vec() }
}

fn says(man: usize, to: Option<usize>) -> Happens {
    Happens::Says { man, line: Bark::Chat, to, gesture: None }
}

#[test]
fn men_at_a_gathering_do_a_pastime_for_its_time_and_speak_by_turns() {
    let mut calm = fire(vec![pastime("talk", 2.0)]);
    assert_eq!(look(&mut calm, 0, &[3, 5], true), [begins("talk", &[3, 5])]);
    assert_eq!(look(&mut calm, 3, &[3, 5], true), []);
    assert_eq!(look(&mut calm, 4, &[3, 5], true), [says(3, Some(5))]);
    assert_eq!(look(&mut calm, 8, &[3, 5], true), [says(5, Some(3))]);
    assert_eq!(look(&mut calm, 10, &[3, 5], true), [ends("talk", &[3, 5])]);
    assert_eq!(look(&mut calm, 11, &[3, 5], true), [begins("talk", &[3, 5])]);
}

#[test]
fn one_who_was_killed_unseen_is_counted_and_says_nothing() {
    let mut calm = fire(vec![pastime("talk", 2.0)]);
    assert_eq!(look(&mut calm, 0, &[3, DEAD], true), [begins("talk", &[3, DEAD])]);
    assert_eq!(look(&mut calm, 4, &[3, DEAD], true), [says(3, None)], "nobody answers for one who is dead");
    assert_eq!(look(&mut calm, 8, &[3, DEAD], true), [], "his turn");
}

#[test]
fn too_few_men_take_nothing_up_and_one_who_leaves_ends_it() {
    let mut calm = fire(vec![pastime("talk", 2.0)]);
    assert_eq!(look(&mut calm, 0, &[3], true), []);
    assert_eq!(look(&mut calm, 1, &[3, 5], true), [begins("talk", &[3, 5])]);
    assert_eq!(look(&mut calm, 2, &[3], true), [ends("talk", &[3])]);
    assert_eq!(look(&mut calm, 3, &[3], true), []);
}

#[test]
fn trouble_ends_a_pastime_and_after_it_the_men_wait_before_they_take_one_up() {
    let mut calm = fire(vec![pastime("talk", 2.0)]);
    look(&mut calm, 0, &[3, 5], true);
    assert_eq!(look(&mut calm, 1, &[3, 5], false), [ends("talk", &[3, 5])]);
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

#[test]
fn one_who_was_killed_on_his_way_leaves_his_seat_empty() {
    let mut calm = fire(vec![pastime("talk", 2.0)]);
    assert_eq!(look(&mut calm, 0, &[3], true), []);
    assert_eq!(look(&mut calm, 1, &[3, DEAD], true), []);
}

#[test]
fn who_comes_to_the_fire_later_waits_for_the_next_pastime() {
    let mut calm = fire(vec![pastime("talk", 1.0)]);
    assert_eq!(look(&mut calm, 0, &[3], true), [begins("talk", &[3])]);
    assert_eq!(look(&mut calm, 4, &[3, 5], true), [says(3, None)]);
    assert_eq!(look(&mut calm, 8, &[3, 5], true), [says(3, None)]);
}

#[test]
fn what_a_man_knows_whom_the_story_sent_away_ends_nothing() {
    let mut calm = fire(vec![pastime("talk", 2.0)]);
    look(&mut calm, 0, &[3, 5], true);
    assert_eq!(look_with(&mut calm, 1, &[3, 5], &[8], &[8]), []);
    assert_eq!(look_with(&mut calm, 2, &[3, 5], &[8], &[]), [ends("talk", &[3, 5])], "he has only gone to look");
}

/// Two matches whose ids differ in the last bit alone.
#[test]
fn matches_next_to_each_other_draw_their_own_calm_life() {
    let first = |match_id| Draws::named(match_id, &["camp", "fire"]).below(1 << 20);
    assert_ne!(first(6), first(7));
}

/// The man at the east seat has gone, and another has taken it.
#[test]
fn a_gathering_is_of_those_who_hold_its_posts_now() {
    let mut calm = fire(vec![pastime("talk", 2.0)]);
    let mut posts = seats();
    let camp = posts.get_mut(&name("camp")).expect("the camp");
    assert_eq!(camp.take(&[(7, Stand::At(name("east")))]), [7]);
    assert_eq!(camp.leave(3), [3, 7]);
    assert_eq!(look_at(&mut calm, &posts, 0, &[3, 5, 7], &[], &[]), [begins("talk", &[7, 5])]);
}

fn starts(calm: &mut Calm, word: &str, kept: bool) {
    let (name_of_it, kind) = pastime(word, 2.0);
    calm.start(&name("fire"), &name_of_it, &kind, kept);
}

#[test]
fn what_the_story_starts_takes_the_place_of_the_pastime_at_once() {
    let mut calm = fire(vec![pastime("talk", 2.0)]);
    assert_eq!(look(&mut calm, 0, &[3, 5], true), [begins("talk", &[3, 5])]);
    starts(&mut calm, "song", false);
    assert_eq!(look(&mut calm, 1, &[3, 5], true), [ends("talk", &[3, 5]), begins("song", &[3, 5])]);
    // Once: its time ends it, and the gathering's own are drawn again.
    assert_eq!(look(&mut calm, 11, &[3, 5], true), [ends("song", &[3, 5])]);
    assert_eq!(look(&mut calm, 12, &[3, 5], true), [begins("talk", &[3, 5])]);
}

#[test]
fn a_kept_pastime_goes_on_until_the_gathering_is_freed() {
    let mut calm = fire(vec![pastime("talk", 2.0)]);
    starts(&mut calm, "song", true);
    assert_eq!(look(&mut calm, 0, &[3, 5], true), [begins("song", &[3, 5])]);
    assert!(look(&mut calm, 30, &[3, 5], true).iter().all(|happens| !matches!(happens, Happens::Ends { .. })));
    calm.free(&name("fire"));
    assert_eq!(look(&mut calm, 31, &[3, 5], true), [ends("song", &[3, 5])]);
    assert_eq!(look(&mut calm, 32, &[3, 5], true), [begins("talk", &[3, 5])]);
}

#[test]
fn a_kept_pastime_is_taken_up_again_after_trouble() {
    let mut calm = fire(vec![pastime("talk", 2.0)]);
    starts(&mut calm, "song", true);
    assert_eq!(look(&mut calm, 0, &[3, 5], true), [begins("song", &[3, 5])]);
    assert_eq!(look(&mut calm, 1, &[3, 5], false), [ends("song", &[3, 5])]);
    assert_eq!(look(&mut calm, 2, &[3, 5], true), [], "they wait after the trouble");
    assert_eq!(look(&mut calm, 30, &[3, 5], true), [begins("song", &[3, 5])]);
}

#[test]
fn a_started_pastime_waits_until_enough_men_are_there() {
    let mut calm = fire(vec![pastime("talk", 1.0)]);
    starts(&mut calm, "song", false);
    assert_eq!(look(&mut calm, 0, &[3], true), []);
    assert_eq!(look(&mut calm, 1, &[3, 5], true), [begins("song", &[3, 5])]);
}

/// The acts made at the fire from the first to the last second, each with who made it.
fn acts(calm: &mut Calm, seconds: u64) -> Vec<(u64, usize)> {
    let at = |s| look(calm, s, &[3, 5], true).into_iter().map(move |happens| (s, happens));
    let acts = (0..seconds).flat_map(at).filter_map(|(s, happens)| match happens {
        Happens::Acts { man, .. } => Some((s, man)),
        _ => None,
    });
    acts.collect()
}

#[test]
fn now_and_then_one_of_those_at_a_pastime_makes_its_small_act() {
    let (word, mut warm) = pastime("warm", 2.0);
    warm.lasts = exactly(1000.0);
    warm.talk = None;
    warm.acts = vec![SmallAct { act: name("warm_hands"), every: Span { low: 5.0, high: 9.0 } }];
    let made = acts(&mut fire(vec![(word.clone(), warm.clone())]), 200);
    assert!(made.windows(2).all(|two| (5..=10).contains(&(two[1].0 - two[0].0))), "{made:?}");
    assert!(made.iter().any(|&(_, man)| man == 3) && made.iter().any(|&(_, man)| man == 5), "{made:?}");
    // The draws are the match's: the same again in the same match.
    assert_eq!(acts(&mut fire(vec![(word, warm)]), 200), made);
}

#[test]
fn a_man_holds_himself_as_his_pastime_has_him_while_he_is_at_it() {
    let (word, mut sat) = pastime("sat", 2.0);
    let bearing = Bearing { pose: name("sit"), gun: None, holding: None };
    sat.each = Some(bearing.clone());
    let mut calm = fire(vec![(word, sat)]);
    look(&mut calm, 0, &[3, 5], true);
    assert_eq!((calm.bearing_of(3), calm.bearing_of(8)), (Some(&bearing), None));
    look(&mut calm, 1, &[3, 5], false);
    assert_eq!(calm.bearing_of(3), None, "trouble");
}

#[test]
fn who_holds_a_thing_makes_no_gesture_and_no_small_act() {
    let (word, mut smoke) = pastime("smoke", 2.0);
    smoke.lasts = exactly(1000.0);
    smoke.talk = Some(Chat { every: exactly(4.0), gesture: Some(name("point")) });
    smoke.acts = vec![SmallAct { act: name("look_around"), every: exactly(5.0) }];
    let gestures_and_acts = |holding: Option<&str>| {
        let mut kind = smoke.clone();
        kind.each = Some(Bearing { pose: name("stand"), gun: None, holding: holding.map(name) });
        let mut calm = fire(vec![(word.clone(), kind)]);
        let happens: Vec<Happens> = (0..100).flat_map(|s| look(&mut calm, s, &[3, 5], true)).collect();
        let gestures = happens.iter().filter(|happens| matches!(happens, Happens::Says { gesture: Some(_), .. })).count();
        let acts = happens.iter().filter(|happens| matches!(happens, Happens::Acts { .. })).count();
        let lines = happens.iter().filter(|happens| matches!(happens, Happens::Says { .. })).count();
        (gestures > 0, acts > 0, lines > 0)
    };
    assert_eq!(gestures_and_acts(None), (true, true, true));
    assert_eq!(gestures_and_acts(Some("cigarette")), (false, false, true));
}

#[test]
fn a_noise_is_heard_from_one_of_the_living_so_often_and_not_once_trouble_has_come() {
    let (word, mut kind) = pastime("talk", 2.0);
    kind.line = None;
    kind.lasts = exactly(100.0);
    kind.noises = vec![SmallNoise { noise: Noise::Cough, every: exactly(3.0) }];
    let mut calm = fire(vec![(word, kind)]);
    let heard = |calm: &mut Calm, s: u64| {
        let happens = look(calm, s, &[3, DEAD], true);
        happens.into_iter().filter_map(|one| if let Happens::Heard { man, noise } = one { Some((man, noise)) } else { None }).collect::<Vec<_>>()
    };
    assert_eq!(heard(&mut calm, 0), []);
    assert_eq!(heard(&mut calm, 2), []);
    assert_eq!(heard(&mut calm, 3), [(3, Noise::Cough)], "the dead man coughs no more");
    assert_eq!(heard(&mut calm, 6), [(3, Noise::Cough)]);
    let trouble = look(&mut calm, 9, &[3, DEAD], false);
    assert!(trouble.iter().all(|one| !matches!(one, Happens::Heard { .. })), "{trouble:?}");
}
