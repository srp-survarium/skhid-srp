//! Who of a group goes to a place, and who stays at his post ([`Outing`], [`who_goes`]).
//!
//! Whoever hears of a trouble believes in an enemy, and so do all who hear him: that says how a man holds himself, not where he is. A
//! camp that hears a shot at its fence bristles and sends two men, and does not run out of its gate.

use super::super::view::Place;
use super::{News, Trouble, Where};

/// Why men of a group leave their posts together, the least grave first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Cause {
    MateMissed,
    Body,
    /// A shot from far away: whoever goes out walks into the next.
    ShotAt,
    /// What a man says over the radio who is out alone: he was shot at, or an enemy is there.
    Report,
    /// The bell of their site.
    Bell,
    /// A gun with no silencer or a blast near them, and nobody seen.
    Bang,
    ManDown,
    Enemy,
}

/// What a group has men go to. It has one such place at a time, the gravest, and of two as grave the later.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Outing {
    cause: Cause,
    pub(super) to: Where,
    report: Option<Report>,
}

/// A man who is out alone calls the others to him over the radio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Report {
    pub(super) by: Place,
    /// So far from his post he was sent, and so far they go to him, however near to theirs they stay else.
    pub(super) reach_m: f32,
}

/// For what a man who believes in an enemy leaves his post.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Goes {
    /// For the trouble of his group, as far as his kind goes.
    ToTheTrouble,
    /// To a man who called from afar over the radio, at least so many metres from his post.
    ToHimWhoCalled { reach_m: f32 },
}

/// A man of a group who can be told to go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hand {
    pub(crate) man: Place,
    /// He goes already.
    pub(crate) is_out: bool,
    /// His way to the place; none if he cannot get there, or must not.
    pub(crate) way_m: Option<f32>,
    /// He comes when his group is raised.
    pub(crate) runs_to_alarm: bool,
}

impl Cause {
    fn of(news: News) -> Self {
        match news {
            News::Missed(_) => Self::MateMissed,
            News::Body(_) => Self::Body,
            News::ShotAt => Self::ShotAt,
            News::ManDown(_) => Self::ManDown,
            News::Enemy => Self::Enemy,
        }
    }

    /// Whether the group is raised by it. Else it is wary.
    fn raises(self) -> bool {
        match self {
            Self::MateMissed | Self::Body | Self::ShotAt => false,
            Self::Report | Self::Bell | Self::Bang | Self::ManDown | Self::Enemy => true,
        }
    }
}

impl Outing {
    pub(super) fn of(trouble: Trouble) -> Self {
        Self::to_one(Cause::of(trouble.news), trouble.at)
    }

    fn to_one(cause: Cause, to: Where) -> Self {
        Self { cause, to, report: None }
    }

    /// Whatever he meets there is no reason for the whole group to leave its posts.
    pub(super) fn to_him_who_reports(trouble: Trouble, report: Report) -> Self {
        let cause = match trouble.news {
            News::Missed(_) | News::Body(_) => Cause::of(trouble.news),
            News::ShotAt | News::ManDown(_) | News::Enemy => Cause::Report,
        };
        Self { cause, to: trouble.at, report: Some(report) }
    }

    pub(super) fn to_a_bang(to: Where) -> Self {
        Self::to_one(Cause::Bang, to)
    }

    pub(super) fn to_the_enemy_of_a_bell(to: Where) -> Self {
        Self::to_one(Cause::Bell, to)
    }

    /// The outing of a group that has this one and learns of `newer`. Whoever called from afar is not left alone for it, but when everybody
    /// goes.
    pub(super) fn then(self, newer: Self) -> Self {
        let gravest = if self.cause > newer.cause { self } else { newer };
        let report = newer.report.or(self.report).filter(|_| !gravest.takes_everybody());
        Self { report, ..gravest }
    }

    pub(super) fn report(self) -> Option<Report> {
        self.report
    }

    /// Whether everybody goes who can. Else those who do not are free for something else.
    pub(super) fn takes_everybody(self) -> bool {
        self.cause == Cause::Enemy
    }

    pub(super) fn goes(self) -> Goes {
        self.report.map_or(Goes::ToTheTrouble, |Report { reach_m, .. }| Goes::ToHimWhoCalled { reach_m })
    }

    /// Whom of `hands` it takes. Those who go to a man are besides him.
    pub(super) fn takes(self, hands: &[Hand]) -> Vec<Place> {
        let is_he = |hand: &&Hand| self.report.is_some_and(|report| report.by == hand.man);
        let count = match self.cause {
            Cause::ShotAt => 0,
            Cause::MateMissed | Cause::Body | Cause::Report | Cause::Bell | Cause::Bang | Cause::ManDown => 2,
            Cause::Enemy => hands.len(),
        };
        let others = hands.iter().filter(|hand| !is_he(hand));
        let come: Vec<Hand> = others.filter(|hand| hand.runs_to_alarm || !self.cause.raises()).copied().collect();
        hands.iter().filter(is_he).map(|he| he.man).chain(who_goes(count, &come)).collect()
    }
}

/// `count` of these at the most: first whoever is out already, then who has the shortest way.
pub(super) fn who_goes(count: usize, hands: &[Hand]) -> Vec<Place> {
    let mut can: Vec<(bool, f32, Place)> = hands.iter().filter_map(|hand| Some((!hand.is_out, hand.way_m?, hand.man))).collect();
    can.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
    can.into_iter().take(count).map(|(.., man)| man).collect()
}

#[cfg(test)]
mod tests {
    use super::super::tests::place;
    use super::*;

    /// Five men, those of `out` on their way already. Man 2 cannot get there.
    fn hands(out: &[Place]) -> Vec<Hand> {
        let ways_m = [Some(30.0), Some(12.0), None, Some(8.0), Some(20.0)];
        ways_m.into_iter().enumerate().map(|(man, way_m)| Hand { man, is_out: out.contains(&man), way_m, runs_to_alarm: true }).collect()
    }

    #[test]
    fn the_nearest_with_a_way_go_and_whoever_is_out_already_goes_on() {
        for (count, out, go) in [
            (1, vec![], vec![3]),
            (2, vec![], vec![3, 1]),
            (5, vec![], vec![3, 1, 4, 0]),
            (0, vec![0], vec![]),
            (2, vec![0], vec![0, 3]),
            (1, vec![0, 4], vec![4]),
            (1, vec![2], vec![3]),
        ] {
            assert_eq!(who_goes(count, &hands(&out)), go, "{count} of them, {out:?} out");
        }
        let as_near = [1, 0].map(|man| Hand { man, is_out: false, way_m: Some(5.0), runs_to_alarm: true });
        assert_eq!(who_goes(1, &as_near), [0]);
    }

    #[test]
    fn a_trouble_draws_as_many_men_as_it_is_worth() {
        let of = |news| Outing::of(Trouble { news, at: place(0.0) });
        for (outing, go) in [
            (of(News::Missed(2)), vec![3, 1]),
            (of(News::Body(2)), vec![3, 1]),
            (of(News::ShotAt), vec![]),
            (Outing::to_a_bang(place(0.0)), vec![3, 1]),
            (Outing::to_the_enemy_of_a_bell(place(0.0)), vec![3, 1]),
            (of(News::ManDown(2)), vec![3, 1]),
            (of(News::Enemy), vec![3, 1, 4, 0]),
        ] {
            assert_eq!(outing.takes(&hands(&[])), go, "{outing:?}");
        }
    }

    /// Man 4 is out there. Two go to him, whatever he has met, and an enemy whom a man at the camp sees calls everybody.
    #[test]
    fn two_go_to_a_man_who_reports_from_where_he_is_alone() {
        let report = Report { by: 4, reach_m: 60.0 };
        let reported = |news| Outing::to_him_who_reports(Trouble { news, at: place(0.0) }, report);
        for news in [News::Missed(2), News::Body(2), News::ShotAt, News::ManDown(2), News::Enemy] {
            assert_eq!(reported(news).takes(&hands(&[])), [4, 3, 1], "{news:?}");
        }
        let called = reported(News::Enemy);
        let down = Outing::of(Trouble { news: News::ManDown(2), at: place(9.0) });
        for graver in [Outing::to_the_enemy_of_a_bell(place(9.0)), Outing::to_a_bang(place(9.0)), down] {
            for outing in [called.then(graver), graver.then(called)] {
                let told = (outing.to, outing.goes(), outing.takes(&hands(&[4])));
                assert_eq!(told, (place(9.0), Goes::ToHimWhoCalled { reach_m: 60.0 }, vec![4, 3, 1]), "{graver:?}");
            }
        }
        let seen = Outing::of(Trouble { news: News::Enemy, at: place(9.0) });
        for outing in [called.then(seen), seen.then(called)] {
            assert_eq!((outing.takes(&hands(&[])), outing.goes()), (vec![3, 1, 4, 0], Goes::ToTheTrouble));
        }
    }

    /// The nearest holds his post when the group is raised, and another goes for him.
    #[test]
    fn a_man_who_does_not_run_to_an_alarm_goes_to_what_is_none() {
        let mut hands = hands(&[]);
        hands[3].runs_to_alarm = false;
        for (news, go) in [
            (News::Missed(2), vec![3, 1]),
            (News::Body(2), vec![3, 1]),
            (News::ManDown(2), vec![1, 4]),
            (News::Enemy, vec![1, 4, 0]),
        ] {
            assert_eq!(Outing::of(Trouble { news, at: place(0.0) }).takes(&hands), go, "{news:?}");
        }
        assert_eq!(Outing::to_a_bang(place(0.0)).takes(&hands), [1, 4]);
    }

    #[test]
    fn a_group_goes_to_the_gravest_and_of_two_as_grave_to_the_later() {
        let outing = |news, x| Outing::of(Trouble { news, at: place(x) });
        for (first, then, at) in [
            (News::Body(2), News::ManDown(3), 9.0),
            (News::ManDown(3), News::Body(2), 1.0),
            (News::ManDown(2), News::ManDown(3), 9.0),
            (News::ManDown(3), News::ManDown(2), 9.0),
            (News::Enemy, News::ManDown(2), 1.0),
        ] {
            assert_eq!(outing(first, 1.0).then(outing(then, 9.0)).to, place(at), "{first:?}, then {then:?}");
        }
    }
}
