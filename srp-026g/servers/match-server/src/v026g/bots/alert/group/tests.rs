use std::collections::VecDeque;

use mission::words::{Alarm, Alert};

use super::super::super::view::Place;
use super::super::tests::{self, NORMAL, Soldier, place, seconds, sign, trouble};
use super::super::{Call, Event, Goes, Group, GroupAlarm, GroupEvent, Guard, Hand, Known, News, Noise, Numbers, Shot, SignKind, Until};

fn numbers() -> Numbers {
    tests::numbers(NORMAL)
}

fn group() -> Group {
    Group::new(0..5, Guard::Calm)
}

fn called(by: Place, news: News) -> GroupEvent {
    GroupEvent::Called { by, call: trouble(news, place(0.0)) }
}

#[test]
fn what_a_group_is_told_moves_its_alarm() {
    let step = sign(SignKind::Heard(Noise::Step), 0.0);
    for (event, is, a_day_later) in [
        (GroupEvent::Quiet, Alarm::Calm, Alarm::Calm),
        (GroupEvent::Called { by: 1, call: Call::Look(step) }, Alarm::Calm, Alarm::Calm),
        (GroupEvent::Called { by: 1, call: Call::BreaksOff }, Alarm::Calm, Alarm::Calm),
        (GroupEvent::Called { by: 1, call: Call::Nothing(step) }, Alarm::Wary, Alarm::Calm),
        (called(1, News::Missed(2)), Alarm::Wary, Alarm::Wary),
        (called(1, News::Body(2)), Alarm::Wary, Alarm::Wary),
        (called(1, News::ShotAt), Alarm::Wary, Alarm::Wary),
        (called(1, News::ManDown(2)), Alarm::Fighting, Alarm::Wary),
        (called(1, News::Enemy), Alarm::Fighting, Alarm::Wary),
        (GroupEvent::CalledFromAfar { by: 1, reach_m: 60.0, call: trouble(News::Enemy, place(0.0)) }, Alarm::Fighting, Alarm::Wary),
        (GroupEvent::EnemyAbout, Alarm::Fighting, Alarm::Wary),
        (GroupEvent::Bang(place(9.0)), Alarm::Fighting, Alarm::Wary),
        (GroupEvent::Bell(place(9.0)), Alarm::Fighting, Alarm::Wary),
        (GroupEvent::Fell { man: 2, to: Shot::Loud }, Alarm::Fighting, Alarm::Wary),
        (GroupEvent::Fell { man: 2, to: Shot::Quiet }, Alarm::Calm, Alarm::Calm),
        (GroupEvent::Radio, Alarm::Wary, Alarm::Wary),
    ] {
        let mut group = group();
        group.step(seconds(0.0), event, &numbers());
        assert_eq!(group.alarm().level(), is, "{event:?}");
        group.step(seconds(86_400.0), GroupEvent::Quiet, &numbers());
        assert_eq!((group.alarm().level(), group.was_alarmed()), (a_day_later, is), "{event:?}, later");
        // Nothing but its clock takes a raised group down.
        group.step(seconds(86_400.0), GroupEvent::EnemyAbout, &numbers());
        group.step(seconds(86_400.0), event, &numbers());
        assert_eq!(group.alarm().level(), Alarm::Fighting, "{event:?} to a raised group");
    }
}

/// Man 1 calls from afar, and the nearest two go to him. When one of them sees the enemy there too, the others still stay.
#[test]
fn a_man_who_went_to_help_does_not_call_the_others_out() {
    let hands = hands(0..5);
    let mut group = group();
    for by in [1, 0] {
        let call = trouble(News::Enemy, place(0.0));
        group.step(seconds(0.0), GroupEvent::CalledFromAfar { by, reach_m: 60.0, call }, &numbers());
        assert_eq!((group.sends(&hands), group.goes()), (vec![1, 0, 2], Goes::ToHimWhoCalled { reach_m: 60.0 }), "{by} calls");
    }
    group.step(seconds(0.0), called(4, News::Enemy), &numbers());
    assert_eq!((group.sends(&hands).len(), group.goes()), (5, Goes::ToTheTrouble), "a man at the camp sees him");
}

#[test]
fn a_raised_group_fights_and_searches_from_its_last_contact_and_is_wary_for_good_then() {
    let mut group = group();
    group.step(seconds(0.0), GroupEvent::EnemyAbout, &numbers());
    group.step(seconds(10.0), GroupEvent::EnemyAbout, &numbers());
    // 8 s without the enemy, and then as long as the last of its men may search: 40 s of the level's 30.
    group.step(seconds(57.9), GroupEvent::Quiet, &numbers());
    assert_eq!(group.alarm().level(), Alarm::Fighting);
    assert_eq!(group.guard(), Guard::WARY_FOR_GOOD, "a man out of the shout");
    group.step(seconds(58.0), GroupEvent::Quiet, &numbers());
    assert_eq!(group.alarm(), GroupAlarm::OnGuard(Guard::WARY_FOR_GOOD));
}

#[test]
fn a_group_reckons_with_a_man_until_it_knows_that_he_is_gone() {
    let quiet_fall = GroupEvent::Fell { man: 2, to: Shot::Quiet };
    for (events, known) in [
        (vec![quiet_fall], Known::Present),
        (vec![quiet_fall, called(1, News::Missed(2))], Known::Missed),
        (vec![quiet_fall, called(1, News::Body(2))], Known::Dead),
        (vec![quiet_fall, called(1, News::ManDown(2))], Known::Dead),
        (vec![GroupEvent::Fell { man: 2, to: Shot::Loud }], Known::Dead),
        (vec![GroupEvent::EnemyAbout, quiet_fall], Known::Present),
        (vec![called(1, News::Body(2)), called(3, News::Missed(2))], Known::Dead),
        (vec![called(1, News::Missed(2)), called(2, News::ShotAt)], Known::Present),
    ] {
        let mut group = group();
        for &event in &events {
            group.step(seconds(1.0), event, &numbers());
        }
        assert_eq!(group.known(2), Some(known), "{events:?}");
        assert_eq!(group.known(7), None);
    }
}

#[test]
fn the_story_does_not_hear_of_a_man_inside_his_two_seconds() {
    let (group, mut man) = (group(), Soldier::calm());
    man.gets(0.0, Event::Enemy(place(7.0)));
    assert_eq!(group.alert([&man.is]), Alert::Looking);
    man.gets(2.0, Event::Quiet);
    assert_eq!(group.alert([&man.is, &Soldier::calm().is]), Alert::Fighting);
    assert_eq!(group.alert([&Soldier::calm().is]), Alert::Calm);
}

/// These men, the first of them the nearest.
fn hands(men: std::ops::Range<Place>) -> Vec<Hand> {
    men.map(|man| Hand { man, is_out: false, way_m: Some(10.0 + man as f32), runs_to_alarm: true }).collect()
}

/// Two of them go to a mate who fell; to an enemy all go.
#[test]
fn the_nearest_runs_to_the_bell_who_does_not_go_to_a_trouble_with_one_other() {
    for (news, out, runs) in [(None, vec![], Some(0)), (Some(News::ManDown(4)), vec![0, 1], Some(2)), (Some(News::Enemy), vec![0, 1, 2, 3], Some(0))] {
        let mut group = group();
        if let Some(news) = news {
            group.step(seconds(0.0), called(3, news), &numbers());
        }
        let hands: Vec<Hand> = hands(0..4).into_iter().map(|hand| Hand { is_out: out.contains(&hand.man), ..hand }).collect();
        assert_eq!(group.sends_to_run(&hands), runs, "{news:?}");
        let all_out: Vec<Hand> = hands.into_iter().filter(|hand| hand.is_out).collect();
        assert_eq!(group.sends_to_run(&all_out), runs.filter(|&man| out.contains(&man)), "{news:?}, nobody else");
    }
}

/// Five men within a shout of each other, and their group.
struct Camp {
    men: Vec<Soldier>,
    group: Group,
}

impl Camp {
    fn new() -> Self {
        Self { men: vec![Soldier::calm(); 5], group: group() }
    }

    fn gets(&mut self, man: Place, s: f32, event: Event) {
        let calls = self.men[man].gets(s, event);
        let mut said: VecDeque<(Place, Call)> = calls.into_iter().map(|call| (man, call)).collect();
        while let Some((by, call)) = said.pop_front() {
            self.group.step(seconds(s), GroupEvent::Called { by, call }, &numbers());
            for (hearer, man) in self.men.iter_mut().enumerate().filter(|(hearer, _)| *hearer != by) {
                said.extend(man.gets(s, Event::Heard { by, call }).into_iter().map(|call| (hearer, call)));
            }
        }
    }

    /// He goes to look and falls on his way, five seconds later. All of them hear it if it was a loud shot.
    fn loses_one_who_looks(&mut self, to: Shot) {
        let man = self.men.len() - 1;
        self.gets(man, 0.0, Event::Sent(sign(SignKind::Heard(Noise::Step), 0.0)));
        self.men.pop();
        self.group.step(seconds(5.0), GroupEvent::Fell { man, to }, &numbers());
        for mate in 0..self.men.len() {
            if to == Shot::Loud {
                self.gets(mate, 5.0, Event::Sign(sign(SignKind::NearBang, 5.0)));
            }
            if self.group.known(man) == Some(Known::Dead) {
                self.gets(mate, 5.0, Event::Dead(man));
            }
        }
    }

    fn levels_at(&mut self, s: f32) -> Vec<Alert> {
        (0..self.men.len()).for_each(|man| self.gets(man, s, Event::Quiet));
        self.men.iter().map(|man| man.is.level()).collect()
    }

    /// Everybody hears a silenced shot at second `s`; whoever the group sends walks there for 5 s. How many went, and the group's
    /// guard once they have looked.
    fn is_lured(&mut self, s: f32) -> (usize, Guard) {
        let shot = sign(SignKind::Heard(Noise::QuietShot), s);
        for man in 0..self.men.len() {
            self.gets(man, s, Event::Sign(shot));
        }
        let goers = self.group.sends_to_look(0, &hands(0..self.men.len())).len();
        for man in 0..goers {
            self.gets(man, s + 0.5, Event::Sent(shot));
        }
        for man in goers..self.men.len() {
            assert_eq!(self.men[man].is.level(), Alert::Looking, "he stays on overwatch facing the sign");
        }
        for man in 0..goers {
            self.gets(man, s + 5.5, Event::Arrived);
        }
        for man in 0..self.men.len() {
            self.gets(man, s + 13.5, Event::Quiet);
        }
        (goers, self.group.guard())
    }
}

#[test]
fn noises_draw_one_man_then_two_and_the_third_leaves_the_group_wary_for_good() {
    let wary_until = |s| Guard::Wary { until: Until::At(seconds(s)) };
    let mut camp = Camp::new();
    assert_eq!(camp.is_lured(0.0), (1, wary_until(103.5)));
    assert_eq!(camp.is_lured(60.0), (2, wary_until(163.5)));
    assert_eq!(camp.is_lured(120.0), (2, Guard::WARY_FOR_GOOD));

    // Three minutes after the last look the count begins anew.
    let mut camp = Camp::new();
    camp.is_lured(0.0);
    camp.group.step(seconds(193.4), GroupEvent::Quiet, &numbers());
    assert_eq!(camp.group.sends_to_look(0, &hands(0..5)), [0, 1]);
    assert_eq!(camp.group.sends_to_look(1, &hands(0..5)), [0], "one of them looks already");
    camp.group.step(seconds(193.5), GroupEvent::Quiet, &numbers());
    assert_eq!(camp.group.sends_to_look(0, &hands(0..5)), [0]);
}

/// A man of five falls with a cry, and they all search. Two go to him; the group learns that one of these is dead, and another goes. An
/// outing is over when nobody searches any more. An enemy draws every one of them.
#[test]
fn two_men_go_to_a_cry_and_the_others_stand_to_at_their_posts() {
    let mut camp = Camp::new();
    camp.gets(3, 0.0, Event::Sign(sign(SignKind::Heard(Noise::Cry(4)), 0.0)));
    camp.gets(3, 2.0, Event::Quiet);
    assert_eq!(camp.men[..4].iter().map(|man| man.is.level()).collect::<Vec<_>>(), [Alert::Searching; 4]);
    let sends = |group: &mut Group| {
        let counted_on: Vec<Hand> = hands(0..5).into_iter().filter(|hand| group.counts_on(hand.man)).collect();
        group.sends(&counted_on)
    };
    assert_eq!(sends(&mut camp.group), [0, 1]);
    camp.group.step(seconds(4.0), called(2, News::Body(1)), &numbers());
    assert_eq!(sends(&mut camp.group), [0, 2]);
    assert!(camp.group.sends(&[]).is_empty());
    assert_eq!(sends(&mut camp.group), [0, 2, 3], "nobody has told them of anything since");
    camp.group.step(seconds(60.0), called(2, News::Body(1)), &numbers());
    assert_eq!(sends(&mut camp.group), [0, 2]);
    camp.group.step(seconds(61.0), called(2, News::Enemy), &numbers());
    assert_eq!(sends(&mut camp.group), [0, 2, 3]);
}

#[test]
fn a_man_led_on_from_noise_to_noise_leaves_the_group_wary_for_good_too() {
    let mut camp = Camp::new();
    camp.gets(0, 0.0, Event::Sent(sign(SignKind::Heard(Noise::QuietShot), 0.0)));
    for s in [5.0, 17.0] {
        camp.gets(0, s, Event::Arrived);
        camp.gets(0, s + 7.0, Event::Sign(sign(SignKind::Heard(Noise::QuietShot), s + 7.0)));
        assert_ne!(camp.group.guard(), Guard::WARY_FOR_GOOD, "the look that ended at {} s", s + 7.0);
    }
    camp.gets(0, 29.0, Event::Arrived);
    camp.gets(0, 37.0, Event::Quiet);
    assert_eq!(camp.group.guard(), Guard::WARY_FOR_GOOD);
}

#[test]
fn of_two_men_who_go_to_look_and_do_not_come_back_both_are_missed() {
    let shot = sign(SignKind::Heard(Noise::QuietShot), 0.0);
    let mut camp = Camp::new();
    camp.gets(3, 0.0, Event::Sent(shot));
    camp.gets(4, 0.0, Event::Sent(shot));
    camp.men.truncate(3);
    let known = |camp: &Camp| [2, 3, 4].map(|man| camp.group.known(man).unwrap());
    camp.gets(2, 29.9, Event::Quiet);
    assert_eq!(known(&camp), [Known::Present; 3]);
    camp.gets(2, 30.0, Event::Quiet);
    assert_eq!(known(&camp), [Known::Present, Known::Missed, Known::Missed]);
}

#[test]
fn a_camp_searches_once_for_a_man_who_falls_to_a_loud_shot_as_he_goes_to_look() {
    let mut camp = Camp::new();
    camp.loses_one_who_looks(Shot::Loud);
    assert_eq!([5.0, 35.0, 65.0, 100.0].map(|s| camp.levels_at(s)), [Alert::Searching, Alert::Wary, Alert::Wary, Alert::Wary].map(|level| vec![level; 4]));
    // Whom nobody hears fall is missed (after capped 28 s wait -> 30 s with startle).
    let mut camp = Camp::new();
    camp.loses_one_who_looks(Shot::Quiet);
    assert_eq!([5.0, 30.0].map(|s| camp.levels_at(s)), [Alert::Suspicious, Alert::Searching].map(|level| vec![level; 4]));
}

#[test]
fn a_camp_learns_who_fell_though_the_man_who_saw_it_is_sure_of_the_enemy_since() {
    let mut camp = Camp::new();
    camp.group.step(seconds(0.0), GroupEvent::Fell { man: 1, to: Shot::Quiet }, &numbers());
    let before_he_tells = camp.group.clone();
    assert_eq!(before_he_tells.known(1), Some(Known::Present));
    camp.gets(2, 0.0, Event::Sign(sign(SignKind::MateFell(1), 0.0)));
    camp.gets(2, 1.0, Event::Enemy(place(7.0)));
    assert_eq!(camp.group, before_he_tells);
    camp.gets(2, 2.0, Event::Quiet);
    assert_eq!((camp.group.known(1), camp.group.was_alarmed()), (Some(Known::Dead), Alarm::Fighting));
}

#[test]
fn a_man_stopped_inside_his_two_seconds_leaves_the_camp_as_it_was() {
    let mut camp = Camp::new();
    camp.gets(0, 1.0, Event::Enemy(place(7.0)));
    camp.gets(0, 2.9, Event::Quiet);
    assert_eq!(camp.group, group());
    assert!(camp.men[1..].iter().all(|man| man.is == Soldier::calm().is));

    camp.gets(0, 3.0, Event::Quiet);
    assert_eq!(camp.group.was_alarmed(), Alarm::Fighting);
    assert!(camp.men[1..].iter().all(|man| man.is.level() == Alert::Searching));
}
