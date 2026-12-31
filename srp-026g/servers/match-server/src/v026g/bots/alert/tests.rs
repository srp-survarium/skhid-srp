//! The tables of the design as rows, then the laws that hold whatever comes in whatever order.

use mapdata::Vec3;
use mission::words::Alert::{self, Calm, Fighting, Looking, Searching, Suspicious, Wary};

use super::super::rng::Rng;
use super::super::tuning::{AlertTuning, LevelTimes, Positive};
use super::*;

/// The mates a man hears of.
const MATE: usize = 3;
const OTHER_MATE: usize = 4;

/// The times of three levels.
const EASY: LevelTimes = level_times(3.0, 20.0);
pub(super) const NORMAL: LevelTimes = LevelTimes::NORMAL;
const HARD: LevelTimes = level_times(1.2, 45.0);

const fn level_times(startle_s: f32, search_s: f32) -> LevelTimes {
    LevelTimes { startle_s: Positive::of(startle_s), search_s: Positive::of(search_s), ..LevelTimes::NORMAL }
}

pub(super) fn numbers(level: LevelTimes) -> Numbers {
    Numbers::of(&AlertTuning::default(), &level).unwrap()
}

/// A man stepped by hand, from calm at his post at second 0. Times are seconds.
#[derive(Clone)]
pub(super) struct Soldier {
    pub(super) is: Man,
    numbers: Numbers,
}

pub(super) fn seconds(s: f32) -> Time {
    Time::of_clock((s * 1000.0) as u32)
}

pub(super) fn place(x: f32) -> Where {
    Where::At(Vec3::new(x, 0.0, 0.0))
}

pub(super) fn sign(kind: SignKind, s: f32) -> Sign {
    Sign { kind, at: place(s), time: seconds(s) }
}

/// A step at second `s`, `x` metres from the place where the man at [`Soldier::at`] looks.
fn step_at(x: f32, s: f32) -> Event {
    Event::Sign(Sign { at: place(x), ..sign(SignKind::Heard(Noise::Step), s) })
}

pub(super) fn trouble(news: News, at: Where) -> Call {
    Call::Trouble(Trouble { news, at })
}

impl Soldier {
    fn on(level: LevelTimes) -> Self {
        Self { is: Man::at_post(Guard::Calm), numbers: numbers(level) }
    }

    pub(super) fn calm() -> Self {
        Self::on(NORMAL)
    }

    /// Brought to `level` by second 0, with nothing left to tell.
    fn at(level: Alert) -> Self {
        let mut man = Self::calm();
        match level {
            Calm => {}
            Wary => man.is = Man::at_post(Guard::WARY_FOR_GOOD),
            Suspicious => _ = man.gets(0.0, Event::Sign(sign(SignKind::Glimpse, 0.0))),
            Looking => _ = man.gets(0.0, Event::Sent(sign(SignKind::Heard(Noise::Step), 0.0))),
            Searching => _ = man.senses(0.0, SignKind::NearBang),
            Fighting => {
                man.senses(0.0, SignKind::NearBang);
                man.gets(0.0, Event::Enemy(place(0.0)));
            }
        }
        assert_eq!(man.is.level(), level);
        man
    }

    fn awareness(&self) -> &Awareness {
        self.is.awareness()
    }

    /// What he calls out at `event`, which comes at second `s`.
    pub(super) fn gets(&mut self, s: f32, event: Event) -> Vec<Call> {
        let (is, calls) = self.is.clone().step(seconds(s), event, &self.numbers);
        self.is = is;
        calls
    }

    fn senses(&mut self, s: f32, kind: SignKind) -> Vec<Call> {
        self.gets(s, Event::Sign(sign(kind, s)))
    }

    /// His level at second `s` if nothing comes before it.
    fn level_at(&self, s: f32) -> Alert {
        self.is.clone().step(seconds(s), Event::Quiet, &self.numbers).0.level()
    }
}

#[test]
fn a_sign_moves_a_man_as_far_as_its_strength_lets_it() {
    let from = [Calm, Wary, Suspicious, Looking, Searching, Fighting];
    for (kind, to) in [
        // The second faint one: he had turned to the first when it came.
        (SignKind::Glimpse, [Suspicious, Suspicious, Looking, Looking, Searching, Fighting]),
        (SignKind::Heard(Noise::Step), [Looking, Looking, Looking, Looking, Searching, Fighting]),
        (SignKind::Body(MATE), [Searching, Searching, Searching, Searching, Searching, Fighting]),
        (SignKind::NearBang, [Searching, Searching, Searching, Searching, Searching, Fighting]),
        (SignKind::FarBang, [Wary, Wary, Suspicious, Looking, Searching, Fighting]),
    ] {
        for (from, to) in from.into_iter().zip(to) {
            let mut man = Soldier::at(from);
            man.senses(2.0, kind);
            assert_eq!(man.is.level(), to, "{kind:?} to a man who is {from:?}");
        }
    }
}

#[test]
fn only_an_enemy_he_is_sure_of_or_a_hit_makes_a_man_fight() {
    for at in [place(7.0), Where::Towards(Bearing(1.0))] {
        for level in [Calm, Wary, Suspicious, Looking, Searching, Fighting] {
            let mut man = Soldier::at(level);
            man.gets(1.0, Event::Enemy(at));
            assert_eq!(man.is.level(), Fighting, "{at:?} to a man who is {level:?}");
        }
    }
}

#[test]
fn steps_heard_while_he_turns_are_one_sign_and_the_next_is_the_second() {
    let mut man = Soldier::calm();
    for s in [0.0, 0.3, 0.6, 0.9] {
        man.senses(s, SignKind::Heard(Noise::CrouchedStep));
        assert_eq!(man.is.level(), Suspicious, "at {s} s");
    }
    man.senses(1.0, SignKind::Heard(Noise::CrouchedStep));
    assert_eq!(man.is.level(), Looking);
}

#[test]
fn a_man_back_at_his_post_remembers_the_first_faint_sign_for_twenty_seconds() {
    for (second, level) in [(19.9, Looking), (20.0, Suspicious)] {
        let mut man = Soldier::at(Suspicious);
        assert_eq!(man.level_at(second), Calm);
        man.senses(second, SignKind::Glimpse);
        assert_eq!(man.is.level(), level, "the second sign at {second} s");
    }
}

#[test]
fn each_level_goes_down_by_its_own_time() {
    // From the level, to the second in which he leaves it, and what he is then.
    for (level, until, then) in [(Suspicious, 5.0, Calm), (Looking, 20.0, Wary), (Fighting, 8.0, Searching), (Searching, 30.0, Wary)] {
        let man = Soldier::at(level);
        assert_eq!((man.level_at(until - 0.001), man.level_at(until)), (level, then), "from {level:?}");
    }
    let mut man = Soldier::at(Looking);
    man.gets(10.0, Event::Arrived);
    assert_eq!((man.level_at(17.9), man.level_at(18.0)), (Looking, Wary));
}

#[test]
fn a_small_scare_is_forgotten_and_an_alarm_is_not() {
    let mut man = Soldier::at(Looking);
    assert_eq!(man.gets(20.0, Event::Quiet), [Call::Nothing(sign(SignKind::Heard(Noise::Step), 0.0))]);
    assert_eq!((man.level_at(109.9), man.level_at(110.0)), (Wary, Calm));
    assert_eq!(Soldier::at(Searching).level_at(100_000.0), Wary);
    // A scare does not make a man less watchful than he was.
    let mut man = Soldier::at(Wary);
    man.senses(1.0, SignKind::Heard(Noise::Step));
    assert_eq!(man.level_at(100_000.0), Wary);
}

#[test]
fn a_man_has_two_seconds_from_the_first_thing_he_has_to_tell() {
    for (times, until) in [(EASY, 3.0), (NORMAL, 2.0), (HARD, 1.2)] {
        for level in [Calm, Wary, Suspicious, Looking] {
            // Who is wary already, or looks into something, is the quicker.
            let expected = if matches!(level, Wary | Looking) { until * 0.65 } else { until };
            let mut man = Soldier { numbers: numbers(times), ..Soldier::at(level) };
            assert_eq!(man.gets(0.0, Event::Enemy(place(7.0))), []);
            assert_eq!(man.gets(expected - 0.01, Event::Quiet), []);
            assert!(matches!(man.awareness(), Awareness::Fighting { tell: Tell::Startled { .. }, .. }));
            assert_eq!(man.gets(expected, Event::Quiet), [trouble(News::Enemy, place(7.0))], "{times:?}, from {level:?}");
        }
    }
}

#[test]
fn behind_touch_keeps_long_startle_and_bullet_hit_flinches_and_breaks_on_second_hit() {
    // Behind-touch forgiveness window (`S-01`): 1.4x startle, floor 1.4 s.
    for (times, min_expected) in [(EASY, 4.19), (NORMAL, 2.79), (HARD, 1.67)] {
        let mut man = Soldier::on(times);
        assert_eq!(man.gets(0.0, Event::EnemyBehind(place(1.5))), []);
        assert_eq!(man.gets(min_expected, Event::Quiet), [], "{times:?} must keep forgiving startle from behind");
        assert!(matches!(man.awareness(), Awareness::Fighting { tell: Tell::Startled { .. }, .. }));
        assert_eq!(man.gets(min_expected + 0.05, Event::Quiet), [trouble(News::Enemy, place(1.5))]);
    }
    // Hit flinch: capped at 0.35 s, and a 2nd hit breaks immediately into Told.
    let mut shot_once = Soldier::calm();
    assert_eq!(shot_once.gets(0.0, Event::EnemyHit(place(10.0))), []);
    assert_eq!(shot_once.gets(0.34, Event::Quiet), []);
    assert_eq!(shot_once.gets(0.35, Event::Quiet), [trouble(News::Enemy, place(10.0))]);

    let mut shot_twice = Soldier::calm();
    assert_eq!(shot_twice.gets(0.0, Event::EnemyHit(place(10.0))), []);
    assert!(!shot_twice.gets(0.05, Event::EnemyHit(place(10.0))).is_empty(), "2nd hit must break Startled immediately");
    assert!(matches!(shot_twice.awareness(), Awareness::Fighting { tell: Tell::Told, .. }));
}

#[test]
fn the_two_seconds_do_not_start_again_and_he_tells_all_he_knows_the_gravest_last() {
    let mut man = Soldier::calm();
    assert_eq!(man.senses(0.0, SignKind::Heard(Noise::Cry(MATE))), []);
    assert_eq!(man.senses(0.5, SignKind::Body(OTHER_MATE)), []);
    assert_eq!(man.gets(1.0, Event::Quiet), []);
    let mut sees_who_did_it = man.clone();
    let of_his_mates = [trouble(News::Body(OTHER_MATE), place(0.5)), trouble(News::ManDown(MATE), place(0.0))];
    assert_eq!(man.gets(2.0, Event::Quiet), of_his_mates);

    assert_eq!(sees_who_did_it.gets(1.5, Event::Enemy(place(7.0))), []);
    assert_eq!(sees_who_did_it.gets(1.9, Event::Enemy(place(8.0))), []);
    assert_eq!(sees_who_did_it.gets(2.0, Event::Quiet), [&of_his_mates[..], &[trouble(News::Enemy, place(8.0))]].concat());
}

#[test]
fn a_man_who_is_sure_of_an_enemy_still_has_it_to_tell_that_a_mate_falls() {
    let mut man = Soldier::calm();
    man.gets(0.0, Event::Enemy(place(7.0)));
    assert_eq!(man.senses(1.0, SignKind::MateFell(MATE)), []);
    assert_eq!(man.gets(2.0, Event::Quiet), [trouble(News::ManDown(MATE), place(1.0)), trouble(News::Enemy, place(7.0))]);
    assert_eq!(man.senses(3.0, SignKind::MateFell(OTHER_MATE)), [trouble(News::ManDown(OTHER_MATE), place(3.0))]);
    assert_eq!(man.senses(3.5, SignKind::ShotAt), [], "they know of the enemy");
}

#[test]
fn of_one_mate_he_tells_the_gravest_alone() {
    let [fell, body, missed] = [SignKind::MateFell(MATE), SignKind::Body(MATE), SignKind::MateMissed(MATE)];
    for kinds in [[fell, body, missed], [missed, body, fell], [body, fell, missed]] {
        let mut man = Soldier::calm();
        for kind in kinds {
            man.gets(1.0, Event::Sign(Sign { at: place(5.0), ..sign(kind, 1.0) }));
        }
        assert_eq!(man.gets(3.0, Event::Quiet), [trouble(News::ManDown(MATE), place(5.0))], "{kinds:?}");
    }
}

/// He has told how he fell and comes upon him, or missed him and finds him.
#[test]
fn what_a_man_has_said_of_a_mate_is_no_news_to_him() {
    for (told, finds_news) in [(SignKind::MateFell(MATE), false), (SignKind::MateMissed(MATE), true)] {
        let mut man = Soldier::calm();
        man.senses(0.0, told);
        assert_eq!(man.gets(2.0, Event::Quiet).len(), 1, "{told:?}");
        let found = man.senses(2.0, SignKind::Body(MATE));
        assert_eq!(found, Vec::from_iter(finds_news.then_some(trouble(News::Body(MATE), place(2.0)))), "{told:?}");
    }
}

/// The mate of whose death he has told is gone, and the next man at his place dies too.
#[test]
fn the_next_man_at_a_dead_mates_place_is_another_one() {
    let mut man = Soldier::calm();
    man.senses(0.0, SignKind::MateFell(MATE));
    man.gets(2.0, Event::Quiet);
    man.is.knows_no_more_of(MATE);
    assert_eq!(man.senses(3.0, SignKind::Body(MATE)), [trouble(News::Body(MATE), place(3.0))]);
}

#[test]
fn a_man_who_is_hit_knows_the_way_it_came_from_until_he_sees_who_did_it() {
    let from = Where::Towards(Bearing(1.0));
    let mut man = Soldier::calm();
    man.gets(0.0, Event::Enemy(from));
    let mut sees = man.clone();
    assert_eq!(man.gets(2.0, Event::Quiet), [trouble(News::Enemy, from)]);
    sees.gets(1.0, Event::Enemy(place(7.0)));
    sees.gets(1.5, Event::Enemy(from));
    assert_eq!(sees.gets(2.0, Event::Quiet), [trouble(News::Enemy, place(7.0))]);
}

#[test]
fn an_alarm_that_reaches_a_man_ends_his_two_seconds() {
    let alarms = [
        Event::Heard { by: MATE, call: trouble(News::Enemy, place(9.0)) },
        Event::Bell(place(9.0)),
        Event::Sign(sign(SignKind::NearBang, 1.0)),
    ];
    for alarm in alarms {
        for (first, news) in [(Event::Enemy(place(0.0)), News::Enemy), (Event::Sign(sign(SignKind::ShotAt, 0.0)), News::ShotAt)] {
            let mut man = Soldier::calm();
            man.gets(0.0, first);
            assert_eq!(man.gets(1.0, alarm), [trouble(news, place(0.0))], "{alarm:?} after {first:?}");
            assert_eq!(man.gets(3.0, Event::Quiet), []);
        }

        let mut warned = Soldier::calm();
        assert_eq!(warned.gets(1.0, alarm), []);
        assert_eq!(warned.is.level(), Searching, "{alarm:?}");
        assert_eq!(warned.gets(1.5, Event::Enemy(place(7.0))), [trouble(News::Enemy, place(7.0))], "{alarm:?}");
    }
}

#[test]
fn a_man_back_at_his_post_has_two_seconds_again() {
    let mut man = Soldier::at(Fighting);
    assert_eq!(man.gets(38.0, Event::Quiet), []);
    assert_eq!(man.is.level(), Wary);
    assert_eq!(man.gets(39.0, Event::Enemy(place(7.0))), []);
    assert_eq!(man.gets(41.0, Event::Quiet), [trouble(News::Enemy, place(7.0))]);
}

#[test]
fn a_man_goes_to_look_when_his_group_sends_him_and_says_so() {
    let step = sign(SignKind::Heard(Noise::Step), 0.0);
    let mut man = Soldier::calm();
    assert_eq!(man.gets(0.0, Event::Sign(step)), []);
    assert!(matches!(man.awareness(), Awareness::Looking { into, phase: LookPhase::Facing, .. } if *into == step));
    let mut stays = man.clone();
    assert_eq!(man.gets(0.5, Event::Sent(step)), [Call::Look(step)]);
    assert_eq!(man.gets(10.0, Event::Arrived), []);
    assert_eq!(man.gets(18.0, Event::Quiet), [Call::Nothing(step)]);

    // Whom nobody sends stands there no longer than a man who is only suspicious.
    assert_eq!(stays.gets(5.0, Event::Quiet), []);
    assert_eq!(stays.is.level(), Wary);
}

#[test]
fn a_man_goes_on_to_the_next_noise_and_his_way_still_has_its_end() {
    let [second, third] = [20.0, 60.0].map(|s| sign(SignKind::Heard(Noise::Step), s));
    let mut man = Soldier::at(Looking);
    assert_eq!(man.gets(9.0, Event::Sent(third)), []);
    assert_eq!(man.gets(10.0, Event::Sign(second)), []);
    let mut arrives = man.clone();
    assert_eq!(man.gets(20.0, Event::Quiet), [Call::Nothing(second)]);

    // Who has looked round and hears it again says that there was nothing, and sets out once more.
    arrives.gets(14.0, Event::Arrived);
    assert_eq!(arrives.gets(21.9, Event::Sign(third)), [Call::Nothing(second), Call::Look(third)]);
    assert_eq!(arrives.gets(41.9, Event::Quiet), [Call::Nothing(third)]);
}

#[test]
fn steps_round_the_place_he_looks_at_are_the_same_look() {
    let first = sign(SignKind::Heard(Noise::Step), 0.0);
    let mut man = Soldier::at(Looking);
    man.gets(5.0, Event::Arrived);
    for (s, x) in [(6.0, 2.0), (9.0, 9.0), (12.0, -10.0)] {
        assert_eq!(man.gets(s, step_at(x, s)), [], "a step {x} m away");
        assert!(matches!(man.awareness(), Awareness::Looking { phase: LookPhase::There { faces }, .. } if *faces == place(x)));
    }
    let mut drawn_on = man.clone();
    assert!(matches!(drawn_on.gets(12.5, step_at(10.5, 12.5))[..], [Call::Nothing(sign), Call::Look(_)] if sign == first));
    assert_eq!(man.gets(13.0, Event::Quiet), [Call::Nothing(first)], "they do not hold him there");
}

#[test]
fn a_call_moves_its_hearer() {
    let looks = Call::Look(sign(SignKind::Heard(Noise::Step), 0.0));
    let calls = [
        (looks, [Suspicious, Suspicious, Looking, Looking, Searching, Fighting]),
        (trouble(News::Body(OTHER_MATE), place(0.0)), [Searching, Searching, Searching, Searching, Searching, Fighting]),
        (trouble(News::Enemy, place(0.0)), [Searching, Searching, Searching, Searching, Searching, Fighting]),
    ];
    for (call, to) in calls {
        for (from, to) in [Calm, Wary, Suspicious, Looking, Searching, Fighting].into_iter().zip(to) {
            let mut man = Soldier::at(from);
            man.gets(1.0, Event::Heard { by: MATE, call });
            assert_eq!(man.is.level(), to, "{call:?} to a man who is {from:?}");
        }
    }
}

#[test]
fn a_man_watches_the_mate_who_looks_until_that_mate_says_that_there_was_nothing() {
    let step = sign(SignKind::Heard(Noise::Step), 0.0);
    let mut man = Soldier::calm();
    man.gets(0.0, Event::Sign(step));
    man.gets(0.0, Event::Heard { by: MATE, call: Call::Look(step) });
    let mut waits_in_vain = man.clone();
    assert_eq!(man.is.level(), Looking, "overwatch mate stays Looking facing the sign");
    man.gets(9.0, Event::Heard { by: OTHER_MATE, call: Call::Nothing(step) });
    assert_eq!(man.is.level(), Suspicious, "another man's word after face timer expires; still waiting on mate");
    man.gets(10.0, Event::Heard { by: MATE, call: Call::Nothing(step) });
    assert_eq!(man.is.level(), Wary);

    // He is missed 29 s after he set out: the 20 s his way may take and the 9 s to report.
    let mut hears_a_step = waits_in_vain.clone();
    hears_a_step.senses(20.0, SignKind::Heard(Noise::CrouchedStep));
    assert_eq!(hears_a_step.level_at(25.0), Suspicious, "he watches again");
    let mut goes_himself = waits_in_vain.clone();
    goes_himself.gets(20.0, Event::Sent(step));
    let mut at_a_new_post = waits_in_vain.clone();
    at_a_new_post.gets(20.0, Event::Order(Order::Hold));
    for man in [&mut waits_in_vain, &mut hears_a_step, &mut goes_himself, &mut at_a_new_post] {
        assert_eq!((man.level_at(28.9).max(Looking), man.level_at(29.0)), (Looking, Searching));
        assert_eq!(man.gets(31.0, Event::Quiet), [trouble(News::Missed(MATE), place(0.0))]);
    }
}

/// At second 0 a mate goes to look, and nobody hears of him again.
fn whose_mate_is_gone() -> Soldier {
    let mut man = Soldier::calm();
    man.gets(0.0, Event::Heard { by: MATE, call: Call::Look(sign(SignKind::Heard(Noise::Step), 0.0)) });
    man
}

#[test]
fn a_man_misses_each_mate_who_went() {
    let mut man = whose_mate_is_gone();
    man.gets(1.0, Event::Heard { by: OTHER_MATE, call: Call::Look(sign(SignKind::Heard(Noise::Step), 1.0)) });
    man.gets(10.0, Event::Heard { by: 5, call: Call::Look(sign(SignKind::Heard(Noise::Step), 10.0)) });
    assert_eq!(man.gets(31.0, Event::Quiet), [trouble(News::Missed(MATE), place(0.0)), trouble(News::Missed(OTHER_MATE), place(1.0))]);
    assert_eq!(man.gets(39.0, Event::Quiet), [trouble(News::Missed(5), place(10.0))], "who has told says it at once");
}

/// A mate is told to go where he looks. Once he says that he goes, or that something else calls him, nobody misses him for it.
#[test]
fn a_mate_who_is_told_to_go_and_does_not_set_out_is_missed() {
    let step = sign(SignKind::Heard(Noise::Step), 0.0);
    let sent = Event::MateSent { mate: MATE, stands: place(9.0) };
    let missed = trouble(News::Missed(MATE), place(9.0));
    for (answer, calls) in [(None, vec![missed]), (Some(Call::Look(step)), vec![]), (Some(Call::BreaksOff), vec![])] {
        let mut man = Soldier::calm();
        man.gets(0.0, Event::Sign(step));
        // Told once more, he has no more time for it.
        man.gets(0.5, sent);
        man.gets(1.5, sent);
        if let Some(call) = answer {
            man.gets(2.0, Event::Heard { by: MATE, call });
        }
        assert_eq!(man.gets(7.4, Event::Quiet), [], "{answer:?}");
        assert_eq!(man.gets(7.5, Event::Quiet), calls, "{answer:?}");
    }
}

/// Whoever is after an enemy already answers him who sent him, and goes nowhere. He holds his tongue while his gun comes up.
#[test]
fn a_man_who_cannot_go_says_so() {
    let step = Event::Sent(sign(SignKind::Heard(Noise::Step), 1.0));
    for level in [Searching, Fighting] {
        let mut man = Soldier::at(level);
        assert_eq!((man.gets(1.0, step), man.is.level()), (vec![Call::BreaksOff], level));
    }
    let mut startled = Soldier::calm();
    startled.gets(0.0, Event::Enemy(place(9.0)));
    assert_eq!(startled.gets(1.0, step), []);
}

#[test]
fn a_man_who_searches_or_fights_says_that_a_mate_is_missing_and_goes_on() {
    for (event, level) in [(Event::Enemy(place(50.0)), Fighting), (Event::Bell(place(50.0)), Searching)] {
        let mut man = whose_mate_is_gone();
        man.gets(20.0, event);
        man.gets(28.9, event);
        let before = man.awareness().clone();
        assert_eq!(man.gets(29.0, Event::Quiet), [trouble(News::Missed(MATE), place(0.0))]);
        assert_eq!((man.awareness(), man.is.level()), (&before, level));
        // Nor does it move a mate who hears it.
        man.gets(30.0, Event::Heard { by: OTHER_MATE, call: trouble(News::Missed(MATE), place(0.0)) });
        assert_eq!(man.awareness(), &before);
    }
}

#[test]
fn nobody_waits_for_a_mate_who_is_known_to_be_gone_or_calls_out() {
    let body = SignKind::Body(MATE);
    for event in [
        Event::Sign(sign(body, 9.0)),
        Event::Heard { by: OTHER_MATE, call: trouble(News::Body(MATE), place(9.0)) },
        Event::Heard { by: MATE, call: trouble(News::Enemy, place(9.0)) },
        Event::Dead(MATE),
    ] {
        let mut man = whose_mate_is_gone();
        man.gets(9.0, event);
        man.gets(60.0, Event::Quiet);
        assert_eq!(man.gets(100.0, Event::Quiet), [], "{event:?}");
        assert!(man.is.level() <= Wary, "{event:?}");
    }
}

/// It strikes him 3 s later (`S-16`), however little he thought of it until then, unless he learns before what became of his mate.
#[test]
fn a_man_misses_the_mate_beside_him_who_does_not_answer() {
    let silent = Event::Silent { mate: MATE, at: place(9.0) };
    let mut man = Soldier::calm();
    for s in 100..130 {
        assert_eq!(man.gets(s as f32 / 10.0, silent), []);
    }
    assert_eq!((man.level_at(12.9), man.level_at(13.0)), (Calm, Searching));
    assert_eq!((man.gets(14.9, silent), man.gets(15.0, silent)), (vec![], vec![trouble(News::Missed(MATE), place(9.0))]));
    assert_eq!(man.gets(25.0, Event::Quiet), [], "he has said it");
    for learns in [Event::Dead(MATE), Event::Heard { by: OTHER_MATE, call: trouble(News::Missed(MATE), place(50.0)) }] {
        let mut man = Soldier::calm();
        man.gets(10.0, silent);
        man.gets(12.0, learns);
        man.gets(16.0, Event::Quiet);
        assert_eq!(man.gets(20.0, Event::Quiet), [], "{learns:?}");
    }
}

/// He went to look and was struck down beside the man who watched him go.
#[test]
fn a_mate_is_missed_once() {
    let mut man = whose_mate_is_gone();
    man.gets(9.0, Event::Silent { mate: MATE, at: place(2.0) });
    let calls: Vec<Call> = (10..150).flat_map(|s| man.gets(s as f32, Event::Quiet)).collect();
    assert_eq!(calls, [trouble(News::Missed(MATE), place(2.0))]);
}

#[test]
fn a_man_who_is_called_away_from_his_look_says_so_and_nobody_misses_him() {
    let step = sign(SignKind::Heard(Noise::Step), 0.0);
    let calls_away =
        [Event::Order(Order::Hold), Event::Bell(place(9.0)), Event::Heard { by: OTHER_MATE, call: trouble(News::Enemy, place(9.0)) }];
    for event in calls_away {
        for arrived in [false, true] {
            let mut goes = Soldier::at(Looking);
            if arrived {
                goes.gets(5.0, Event::Arrived);
            }
            assert_eq!(goes.gets(10.0, event), [Call::BreaksOff], "{event:?}");
            let mut watches = Soldier::calm();
            watches.gets(0.0, Event::Heard { by: MATE, call: Call::Look(step) });
            watches.gets(10.0, Event::Heard { by: MATE, call: Call::BreaksOff });
            assert_eq!((watches.is.level(), watches.level_at(100.0)), (Calm, Calm));
        }
    }
}

#[test]
fn an_order_sets_the_level_a_man_starts_from_but_takes_nobody_out_of_a_fight() {
    for (order, to) in [(Order::Against(place(9.0)), Searching), (Order::Hold, Wary), (Order::LieInWait, Calm)] {
        for from in [Calm, Wary, Suspicious, Looking, Searching] {
            let mut man = Soldier::at(from);
            man.gets(1.0, Event::Order(order));
            assert_eq!(man.is.level(), to, "{order:?} to a man who is {from:?}");
        }
        let mut man = Soldier::at(Fighting);
        man.gets(1.0, Event::Order(order));
        assert_eq!(man.is.level(), Fighting, "{order:?}");
        // What he has not told yet he tells before he goes.
        let mut man = Soldier::calm();
        man.senses(0.0, SignKind::ShotAt);
        assert_eq!(man.gets(1.0, Event::Order(order)), [trouble(News::ShotAt, place(0.0))]);
    }
}

#[test]
fn a_man_is_never_less_watchful_than_his_group() {
    let wary = Guard::WARY_FOR_GOOD;
    for level in [Calm, Wary, Suspicious, Looking, Searching, Fighting] {
        let mut man = Soldier::at(level);
        man.gets(1.0, Event::Group(wary));
        assert_eq!(man.is.level(), level.max(Wary));
        assert_eq!(man.level_at(100_000.0), Wary, "afterwards, from {level:?}");
        man.gets(1.0, Event::Group(Guard::Calm));
        assert_eq!(man.is.level(), level.max(Wary), "a group that calms down leaves him as he is");
    }
}

/// What a man's senses, his group and his legs bring him, one thing every few seconds at the most.
fn made_up_events(seed: u64) -> impl Iterator<Item = (f32, Event)> {
    let mut rng = Rng::new(seed);
    let kinds = [
        SignKind::Glimpse,
        SignKind::Heard(Noise::CrouchedStep),
        SignKind::Heard(Noise::Step),
        SignKind::Heard(Noise::Cry(MATE)),
        SignKind::Body(OTHER_MATE),
        SignKind::ShotAt,
        SignKind::NearBang,
        SignKind::FarBang,
    ];
    let mut s = 0.0;
    std::iter::from_fn(move || {
        s += rng.range(0.0, 12.0);
        let sensed = sign(kinds[rng.below(kinds.len())], s);
        Some((
            s,
            match rng.below(9) {
                0 => Event::Enemy(place(s)),
                1 => Event::Sent(sensed),
                2 => Event::Arrived,
                3 => Event::Silent { mate: OTHER_MATE, at: place(s) },
                _ => Event::Sign(sensed),
            },
        ))
    })
}

const LEVELS: [LevelTimes; 3] = [EASY, NORMAL, HARD];

const THINK_S: f32 = 0.05;

/// The least time from one coming of a level to its next, if a man went down from it in between.
fn hold(level: Alert, times: LevelTimes) -> f32 {
    match level {
        Calm | Wary => 0.0,
        Suspicious | Looking => 5.0,
        Searching => times.search_s.get(),
        Fighting => 8.0,
    }
}

#[test]
fn no_level_is_left_by_the_clock_and_entered_again_inside_its_time() {
    for times in LEVELS {
        for seed in 0..50 {
            let mut man = Soldier::on(times);
            // For each level, when he last came to it and whether he has gone down from it since.
            let mut came = [(0.0, false); 6];
            let mut events = made_up_events(seed).take(200).peekable();
            for tick in 0.. {
                let s = tick as f32 * THINK_S;
                let Some(&(due, event)) = events.peek() else { break };
                let was = man.is.level();
                if due <= s {
                    events.next();
                    man.gets(s, event);
                } else {
                    man.gets(s, Event::Quiet);
                }
                let is = man.is.level();
                if is < was {
                    came[was as usize].1 = true;
                }
                if is != was {
                    let (last, went_down) = came[is as usize];
                    let soon = s - last < hold(is, times) - 2.0 * THINK_S;
                    assert!(!(went_down && soon), "{times:?}, {seed}: {is:?} at {last} s and again at {s} s");
                    came[is as usize] = (s, false);
                }
            }
        }
    }
}

#[test]
fn a_man_left_alone_is_at_his_post_within_a_minute() {
    for times in LEVELS {
        for seed in 0..2_000 {
            let mut man = Soldier::on(times);
            let mut last = 0.0;
            for (s, event) in made_up_events(seed).take(1 + seed as usize % 20) {
                man.gets(s, event);
                last = s;
            }
            let level = man.level_at(last + 60.0);
            assert!(level <= Wary, "{times:?}, {seed}: still {level:?}");
        }
    }
}

/// The caller thinks so often that he is still what he was when he called.
#[test]
fn nobody_who_hears_a_call_gets_above_the_man_who_calls() {
    for seed in 0..500 {
        let (mut caller, mut hearer) = (Soldier::calm(), Soldier::calm());
        let mut events = made_up_events(seed).take(20).peekable();
        for tick in 0.. {
            let s = tick as f32 * THINK_S;
            let Some(&(due, _)) = events.peek() else { break };
            let event = if due <= s { events.next().map_or(Event::Quiet, |(_, event)| event) } else { Event::Quiet };
            for call in caller.gets(s, event) {
                // Who has found nothing says so as he stops looking.
                let from = if matches!(call, Call::Nothing(_)) { Looking } else { caller.is.level() };
                let before = hearer.level_at(s);
                hearer.gets(s, Event::Heard { by: MATE, call });
                assert!(hearer.is.level() <= before.max(from), "{seed}: {call:?} by one who is {from:?}: {:?}", hearer.is.level());
            }
        }
    }
}

#[test]
fn how_often_a_man_thinks_changes_neither_what_he_is_nor_what_he_calls_out() {
    for seed in 0..500 {
        let (mut seldom, mut often) = (Soldier::calm(), Soldier::calm());
        let mut thought = 0.0;
        for (s, event) in made_up_events(seed).take(50) {
            let mut calls = Vec::new();
            while thought + 0.3 < s {
                thought += 0.3;
                calls.extend(often.gets(thought, Event::Quiet));
            }
            calls.extend(often.gets(s, event));
            assert_eq!(seldom.gets(s, event), calls, "{seed}, at {s} s");
            assert_eq!(seldom.is, often.is, "{seed}, at {s} s");
        }
    }
}
