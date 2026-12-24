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
            Self::Bell | Self::Bang | Self::ManDown | Self::Enemy => true,
        }
    }
}

impl Outing {
    pub(super) fn of(trouble: Trouble) -> Self {
        Self { cause: Cause::of(trouble.news), to: trouble.at }
    }

    pub(super) fn to_a_bang(to: Where) -> Self {
        Self { cause: Cause::Bang, to }
    }

    pub(super) fn to_the_enemy_of_a_bell(to: Where) -> Self {
        Self { cause: Cause::Bell, to }
    }

    /// The outing of a group that has this one and learns of `newer`.
    pub(super) fn then(self, newer: Self) -> Self {
        if self.cause > newer.cause { self } else { newer }
    }

    /// Whether everybody goes who can. Else those who do not are free for something else.
    pub(super) fn takes_everybody(self) -> bool {
        self.cause == Cause::Enemy
    }

    /// Whom of `hands` it takes.
    pub(super) fn takes(self, hands: &[Hand]) -> Vec<Place> {
        let count = match self.cause {
            Cause::ShotAt => 0,
            Cause::MateMissed | Cause::Body | Cause::Bell | Cause::Bang | Cause::ManDown => 2,
            Cause::Enemy => hands.len(),
        };
        let come: Vec<Hand> = hands.iter().filter(|hand| hand.runs_to_alarm || !self.cause.raises()).copied().collect();
        who_goes(count, &come)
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
