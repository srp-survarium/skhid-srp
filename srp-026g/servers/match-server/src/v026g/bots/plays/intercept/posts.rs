//! Where the bots that go for a carrier stand, by their slots ([`Post`]): ahead of him on his way home, or behind him.
//!
//! A man whose hands are full cannot shoot. Two go for him by one rule, each to the first point of his way that it reaches before him
//! ([`Post::Ahead`]).
//!
//! For one who can shoot as many go as the side's jobs say (`Jobs::for_carrier`), and no two to one place: a person could wait there for
//! them all, or walk round them. What is left of his way is cut in two halves ([`Post::Near`], [`Post::Deep`]), so that the second bot is
//! ahead of him still when he has beaten the first. The third stands on the other way he may turn to ([`Post::OtherWay`]), where the map has
//! one. The fourth follows him ([`Post::Behind`]): most of what people drop is taken by the other side, within seconds.
//!
//! At one who does not come home no post is ahead of him: all who are sent have the one behind him.
//!
//! Every bot works its post out from the same dot and the same ways (`Memo::lanes_home`), so none has to know where a mate goes, and those
//! who come back in one wave and run together part.

use super::super::Vec3;
use crate::v026g::bots::body::Carried;
use crate::v026g::bots::lane_draw::{TwoLanes, WayThrough};

/// A bot's post at a carrier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Post {
    /// The first point of his way home that it reaches before him.
    Ahead,
    /// The same on the nearer half of what is left of his way.
    Near,
    /// The same on the farther half.
    Deep,
    /// The same on the other way home, off the first.
    OtherWay,
    /// Behind him.
    Behind,
}

/// The keys of the two slots at the man who carries `battery`.
pub(super) fn pair(battery: usize) -> [u32; 2] {
    let first = battery as u32 * 2;
    [first, first + 1]
}

/// The posts at a man who carries `item`, each with the key of its slot, in the order they are given out. `sent`: how many go for one who
/// can shoot; `there_is`: whether he has such a post now, else the next one is given out in its place. Where several are sent, a key stands for
/// one post, whichever others there are; who is sent alone has the first key, and his whole way.
pub(super) fn posts_at(item: Carried, sent: usize, there_is: impl Fn(Post) -> bool) -> Vec<(u32, Post)> {
    match item {
        Carried::Nothing => Vec::new(),
        Carried::Battery(battery) => pair(battery).map(|key| (key, Post::Ahead)).to_vec(),
        Carried::Artefact if sent == 1 => vec![(0, Post::Ahead)],
        Carried::Artefact => {
            let posts = (0..).zip([Post::Near, Post::Deep, Post::OtherWay, Post::Behind]);
            posts.filter(|&(_, post)| there_is(post)).take(sent).collect()
        }
    }
}

/// His way home by `way` from where he is: the middles of the regions ahead of him, then his home, each with his metres to it.
pub(super) fn along(way: &WayThrough, him: Vec3, home: Vec3) -> impl Iterator<Item = (f32, Vec3)> {
    // The first is the region he is in.
    way.points.iter().skip(1).copied().chain([home]).scan((0.0, him), |(metres, from), at| {
        *metres += (at - *from).length();
        *from = at;
        Some((*metres, at))
    })
}

impl Post {
    /// The points of the post on his ways home, from him on, each with his metres to it; none behind him. Those of two posts are `apart_m`
    /// and more from each other along his way, and those of the other way so far off the first.
    pub(super) fn points(self, lanes: &TwoLanes, him: Vec3, home: Vec3, apart_m: f32) -> Vec<(f32, Vec3)> {
        let first: Vec<(f32, Vec3)> = along(&lanes.first, him, home).collect();
        let half = first.last().map_or(0.0, |&(metres, _)| metres / 2.0);
        match self {
            Self::Ahead => first,
            Self::Near => first.into_iter().filter(|&(metres, _)| metres <= half - apart_m).collect(),
            Self::Deep => first.into_iter().filter(|&(metres, _)| metres >= half).collect(),
            Self::OtherWay => {
                let off_first = |at: Vec3| first.iter().all(|(_, on)| on.distance_xz(at) >= apart_m);
                lanes.second.iter().flat_map(|way| along(way, him, home)).filter(|&(_, at)| off_first(at)).collect()
            }
            Self::Behind => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: Vec3 = Vec3::new(100.0, 0.0, 0.0);

    /// Two ways from 0 to [`HOME`] by points 10 m apart: one straight, one that comes 30 m off it.
    fn lanes() -> TwoLanes {
        let way = |off: f32| {
            let points = (0..=10).map(|k| Vec3::new(10.0 * k as f32, 0.0, if (3..=7).contains(&k) { off } else { 0.0 })).collect();
            WayThrough { cost: 100.0, points }
        };
        TwoLanes { first: way(0.0), second: Some(way(30.0)) }
    }

    #[test]
    fn a_man_with_full_hands_gets_two_bots_by_one_rule_and_one_who_can_shoot_a_post_for_each() {
        assert_eq!(posts_at(Carried::Battery(3), 4, |_| true), [(6, Post::Ahead), (7, Post::Ahead)]);
        let sent = |sent| posts_at(Carried::Artefact, sent, |_| true);
        assert_eq!(sent(0), []);
        assert_eq!(sent(1), [(0, Post::Ahead)], "one alone has his whole way");
        assert_eq!(sent(2), [(0, Post::Near), (1, Post::Deep)]);
        assert_eq!(sent(4), [(0, Post::Near), (1, Post::Deep), (2, Post::OtherWay), (3, Post::Behind)]);
        let without = |shut: Post| posts_at(Carried::Artefact, 3, |post| post != shut);
        assert_eq!(without(Post::OtherWay), [(0, Post::Near), (1, Post::Deep), (3, Post::Behind)], "the next post in its place");
        assert_eq!(without(Post::Near), [(1, Post::Deep), (2, Post::OtherWay), (3, Post::Behind)]);
    }

    #[test]
    fn no_two_posts_lie_within_ten_metres_of_his_way() {
        let lanes = lanes();
        let him = Vec3::new(2.0, 0.0, 0.0);
        let of = |post: Post| post.points(&lanes, him, HOME, 10.0);
        let xs = |post: Post| of(post).iter().map(|(_, at)| at.x as u32).collect::<Vec<_>>();
        assert_eq!(xs(Post::Ahead), [10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 100], "the way's last point is his home too");
        assert_eq!(xs(Post::Near), [10, 20, 30, 40], "49 m to the middle, the last ten left out");
        assert_eq!(xs(Post::Deep), [60, 70, 80, 90, 100, 100]);
        assert!(of(Post::OtherWay).iter().all(|(_, at)| at.z == 30.0) && xs(Post::OtherWay) == [30, 40, 50, 60, 70]);
        assert_eq!(of(Post::Behind), []);
        assert_eq!(of(Post::Near)[1], (18.0, Vec3::new(20.0, 0.0, 0.0)), "his metres to it");
    }
}
