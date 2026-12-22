//! The ground as the plays of a player alone ask it.
//!
//! - **The look spots** ([`LookSpots`], [`Seen`]): where it goes to look when it knows of nobody (`prowl.rs`), and when one bot last
//!   saw the ground at each.
//! - **Walks over places joined by ways**: how far each place is from someone ([`walks`]), and whether a place has two ways out
//!   ([`two_ways_out`]). The places are the map's regions (`mapdata::regions`: the floors of an 8 m block that reach each other, a
//!   few thousand on a map), by number under `places`; `ways` gives each place a walk may go on to and its length, metres. A walk's
//!   ways may hang on how long it is by there: so one goes on only where he is before another (`evade.rs`).

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};

use mapdata::Vec3;
use mapdata::grid::LinkKind;
use mapdata::regions::Regions;

use super::goals;
use super::memo::STOREY_GAP_M;
use crate::v026g::bots::know::noticing;
use crate::v026g::bots::leaves::CHEST_M;
use crate::v026g::bots::sense::in_view;
use crate::v026g::bots::smoke::Veil;
use crate::v026g::bots::tactics::Tactics;
use crate::v026g::bots::view::PlaceView;

/// Two look spots of one storey are at least this far apart, metres: a room or a stretch of street each.
const APART_M: f32 = 12.0;
/// A look spot's floor has at least this many walk links out (8: open floor all round): not a crate's top or a ledge.
const OPEN_LINKS: usize = 6;
/// The ground at a spot is seen from this far at most, metres: a man standing there would be made out.
const SEE_M: f32 = 40.0;
/// ... and within this whichever way the bot looks: it stands there.
const AT_M: f32 = 3.0;
/// A spot seen this lately is not looked at again, ms: a ray saved, nothing learnt.
const LOOK_AGAIN_MS: u32 = 1_000;

/// One look spot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LookSpot {
    /// Where the drive walks to for it (`goals::drive_goal`).
    pub(super) at: Vec3,
    /// Its region, for the walk to it ([`walks_from`]).
    pub(super) region: u32,
}

/// The map's look spots, made once a match (`Memo::look_spots`): the regions' middles, thinned out ([`APART_M`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct LookSpots(Vec<LookSpot>);

impl LookSpots {
    /// The floors to look from on `tactics`' map: open, reached by a walk that also leads back, not past zones that are on all match,
    /// not by a spawn point (who waits there kills men as they come to life).
    pub(super) fn of(tactics: &Tactics) -> Self {
        let (grid, regions) = (&tactics.world.grid, tactics.regions());
        let mut spots: Vec<LookSpot> = Vec::new();
        for region in 0..regions.len() as u32 {
            let node = regions.middle(region);
            let open = grid.links(node).filter(|&(_, kind)| kind == LinkKind::Walk).count() >= OPEN_LINKS;
            if !(open && tactics.walkable(node) && grid.returns(node) && grid.can_stand(node) && tactics.past_fixed_zones(node)) {
                continue;
            }
            let Some(at) = goals::drive_goal(grid, grid.position(node)) else {
                continue;
            };
            let near = |s: &LookSpot| (s.at.y - at.y).abs() < STOREY_GAP_M && s.at.distance_xz(at) < APART_M;
            if !tactics.in_spawn_area(at, None) && !spots.iter().any(near) {
                spots.push(LookSpot { at, region });
            }
        }
        Self(spots)
    }

    pub(super) fn all(&self) -> &[LookSpot] {
        &self.0
    }
}

/// When one bot last saw the ground at each look spot, by the spot's place in [`LookSpots::all`]; none: not yet in this match.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Seen(Vec<Option<u32>>);

impl Seen {
    /// What `eyes` see of the ground at `now`.
    pub(super) fn look(&mut self, spots: &LookSpots, eyes: &Eyes<'_>, now: u32) {
        self.0.resize(spots.0.len(), None);
        for (spot, seen) in spots.0.iter().zip(&mut self.0) {
            if seen.is_none_or(|at| at.saturating_add(LOOK_AGAIN_MS) <= now) && eyes.see_ground(spot.at) {
                *seen = Some(now);
            }
        }
    }

    /// When the ground at spot `k` was last seen.
    pub(super) fn last(&self, k: usize) -> Option<u32> {
        self.0.get(k).copied().flatten()
    }
}

/// The bot's eyes: where it stands and looks, and what may be in between.
pub(super) struct Eyes<'a> {
    pub(super) me: &'a PlaceView,
    pub(super) view_deg: f32,
    pub(super) tactics: &'a Tactics,
    pub(super) smoke: Veil<'a>,
    /// `SenseTuning::leaves_s`.
    pub(super) leaves_s: f32,
}

impl Eyes<'_> {
    /// Whether they see the ground at `at`: a man standing there would show, and no leaves would hide him.
    pub(super) fn see_ground(&self, at: Vec3) -> bool {
        let Self { me, view_deg, tactics, smoke, leaves_s } = *self;
        let far = me.feet.distance_xz(at);
        if far <= AT_M && (at.y - me.feet.y).abs() < STOREY_GAP_M {
            return true;
        }
        let (eye, chest) = (me.eye(), at + Vec3::new(0.0, CHEST_M, 0.0));
        far <= SEE_M
            && in_view(me.feet, me.yaw, at, view_deg)
            && !smoke.hides(eye, chest)
            && tactics.sees(eye, chest)
            && !noticing::would_hide(&tactics.leaves, leaves_s, eye, at)
    }
}

/// The walk from region `from` to every region along the directed links, in the regions' own metres (coarse: for choosing between
/// places, not for a route); infinite where no way leads. One search a choice: the walks to a hundred spots together, where
/// `Tactics::walk_estimate` makes one search for each goal.
pub(super) fn walks_from(regions: &Regions, from: u32) -> Vec<f32> {
    walks(regions.len(), [from], f32::INFINITY, |region, _| regions.out(region).iter().copied())
}

/// By place, the walk to it from the nearest of `from`, metres; infinite past `far_m` and where no way leads.
pub(super) fn walks<W: Iterator<Item = (u32, f32)>>(
    places: usize,
    from: impl IntoIterator<Item = u32>,
    far_m: f32,
    ways: impl Fn(u32, f32) -> W,
) -> Vec<f32> {
    let mut walk = vec![f32::INFINITY; places];
    let mut next: BinaryHeap<Reverse<(Metres, u32)>> = BinaryHeap::new();
    for place in from {
        walk[place as usize] = 0.0;
        next.push(Reverse((Metres(0.0), place)));
    }
    while let Some(Reverse((Metres(so_far), place))) = next.pop() {
        if so_far > walk[place as usize] {
            continue;
        }
        for (to, step) in ways(place, so_far) {
            let there = so_far + step;
            if there <= far_m && there < walk[to as usize] {
                walk[to as usize] = there;
                next.push(Reverse((Metres(there), to)));
            }
        }
    }
    walk
}

/// A walk's length as an order (`f32::total_cmp`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Metres(f32);

impl Eq for Metres {}

impl Ord for Metres {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl PartialOrd for Metres {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Whether two ways that share no place but `from` lead out of it to the ground beyond (a walk of `beyond_m` or more): whoever comes
/// in by one leaves the other. Menger's theorem: one way is found, then a second that may take over a part of the first the other way
/// round (a flow of two over places that each let one way through).
pub(super) fn two_ways_out<W: Iterator<Item = (u32, f32)>>(
    places: usize,
    from: u32,
    beyond_m: f32,
    ways: impl Fn(u32) -> W,
) -> bool {
    // A place past the first ring beyond is never needed: a way ends as it gets beyond.
    let near = walks(places, [from], beyond_m, |place, _| ways(place));
    let beyond = |place: u32| near[place as usize].is_infinite();
    let Some(first) = way_beyond(from, &beyond, &ways) else {
        return false;
    };
    // The first way, by place: the one before it.
    let before: HashMap<u32, u32> = first.windows(2).map(|pair| (pair[1], pair[0])).collect();
    // A second way stands at a place's entry (it may go on through it only where the first does not) or at its exit.
    let mut seen: HashSet<(u32, Door)> = HashSet::from([(from, Door::Exit)]);
    let mut next = VecDeque::from([(from, Door::Exit)]);
    while let Some((place, door)) = next.pop_front() {
        let mut go = |to: (u32, Door)| {
            if seen.insert(to) {
                next.push_back(to);
            }
        };
        match door {
            Door::Entry => match before.get(&place) {
                // On the first way: back along it, which then leaves this stretch to the second.
                Some(&back) => go((back, Door::Exit)),
                None if beyond(place) => return true,
                None => go((place, Door::Exit)),
            },
            Door::Exit => {
                for (to, _) in ways(place) {
                    if to != from && before.get(&to) != Some(&place) {
                        go((to, Door::Entry));
                    }
                }
                if before.contains_key(&place) {
                    go((place, Door::Entry));
                }
            }
        }
    }
    false
}

/// Where in a place the second way of [`two_ways_out`] stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Door {
    Entry,
    Exit,
}

/// The way of the fewest places from `from` to one `beyond`, both ends in it.
fn way_beyond<W: Iterator<Item = (u32, f32)>>(
    from: u32,
    beyond: &impl Fn(u32) -> bool,
    ways: &impl Fn(u32) -> W,
) -> Option<Vec<u32>> {
    let mut before: HashMap<u32, u32> = HashMap::new();
    let mut next = VecDeque::from([from]);
    while let Some(place) = next.pop_front() {
        for (to, _) in ways(place) {
            if to == from || before.contains_key(&to) {
                continue;
            }
            before.insert(to, place);
            if beyond(to) {
                let mut way = vec![to];
                while let Some(&back) = way.last().and_then(|last| before.get(last)) {
                    way.push(back);
                }
                way.reverse();
                return Some(way);
            }
            next.push_back(to);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::geom::yaw_to;
    use crate::v026g::bots::leaves::Leaves;
    use crate::v026g::bots::objective::LoneMode;
    use crate::v026g::bots::view::Mode;

    /// The look spots are spread over the open floor, none at a solo point but some as near one as a team's spawn area is wide; the
    /// ground behind a wall or behind the bot's back is not seen, the ground in front of it is, but in leaves only from near by.
    #[test]
    fn the_look_spots_are_spread_and_a_wall_hides_the_ground_behind_it() {
        use crate::v026g::bots::{match_spawns::LONE_CLEAR_M, tactics::SPAWN_AREA_M};
        let mut s = Scenario::field(Mode::Lone(LoneMode::FreeForAll));
        let spots = LookSpots::of(&s.tactics);
        assert!(spots.all().len() >= 4, "{spots:?}");
        // By the points themselves: the spots were made with the match's own test (`Tactics::in_spawn_area`).
        let to_a_point = |spot: &LookSpot| s.tactics.spawns.points().iter().map(|point| point.position.distance_xz(spot.at)).fold(f32::MAX, f32::min);
        assert!(spots.all().iter().all(|spot| to_a_point(spot) >= LONE_CLEAR_M), "{spots:?}");
        assert!(spots.all().iter().any(|spot| to_a_point(spot) < SPAWN_AREA_M), "{spots:?}");
        for (k, a) in spots.all().iter().enumerate() {
            assert!(spots.all()[..k].iter().all(|b| b.at.distance_xz(a.at) >= APART_M));
        }
        // The wall stands across x = 40 up to z = 25.
        s.bot(0, 0, Vec3::new(36.0, 0.0, 10.0));
        let mut sees = |to: Vec3, look_at: Vec3| {
            let me = &mut s.view.places[0];
            me.yaw = yaw_to(me.feet, look_at);
            Eyes { me, view_deg: 90.0, tactics: &s.tactics, smoke: Veil::Clear, leaves_s: 2.0 }.see_ground(to)
        };
        let (behind_wall, open) = (Vec3::new(50.0, 0.0, 10.0), Vec3::new(20.0, 0.0, 10.0));
        assert!(!sees(behind_wall, behind_wall));
        assert!(sees(open, open));
        assert!(!sees(open, behind_wall), "behind its back");
        assert!(sees(Vec3::new(37.0, 0.0, 10.0), open), "at its feet, whichever way it looks");
        s.tactics.leaves = Leaves::hiding(0.6);
        s.view.places[0].yaw = yaw_to(s.view.places[0].feet, open);
        let sees = |x: f32, leaves_s: f32| {
            let me = &s.view.places[0];
            Eyes { me, view_deg: 90.0, tactics: &s.tactics, smoke: Veil::Clear, leaves_s }.see_ground(Vec3::new(x, 0.0, 10.0))
        };
        assert!(!sees(20.0, 2.0), "a man in the leaves 16 m off would not show");
        assert!(sees(29.0, 2.0), "7 m off he would");
        assert!(sees(20.0, 0.0), "the leaves off");
    }

    /// The walks go round the wall, by the links' own direction, and are finite over the whole field.
    #[test]
    fn the_walks_from_a_region_go_round_a_wall() {
        let s = Scenario::field(Mode::Lone(LoneMode::FreeForAll));
        let (grid, regions) = (&s.tactics.world.grid, s.tactics.regions());
        let region = |x: f32, z: f32| regions.of(grid.locate(Vec3::new(x, 0.0, z), 1.0).expect("a floor"));
        let walks = walks_from(regions, region(36.0, 4.0));
        assert!(walks.iter().all(|walk| walk.is_finite()));
        let (across, along) = (walks[region(44.0, 4.0) as usize], walks[region(28.0, 4.0) as usize]);
        assert!(across > 40.0 && along < 12.0, "across the wall {across}, along it {along}");
    }

    /// Places joined both ways, each way 8 m long.
    fn joined(pairs: &[(u32, u32)]) -> impl Fn(u32) -> std::vec::IntoIter<(u32, f32)> {
        let pairs = pairs.to_vec();
        move |place| {
            let ways = pairs.iter().filter_map(|&(a, b)| match place {
                _ if place == a => Some((b, 8.0)),
                _ if place == b => Some((a, 8.0)),
                _ => None,
            });
            ways.collect::<Vec<_>>().into_iter()
        }
    }

    /// The shortest walk from the nearest of those it starts at, nothing past its longest, and no way back up a way down.
    #[test]
    fn a_walk_is_the_shortest_from_the_nearest() {
        let ring = joined(&[(0, 1), (1, 2), (2, 3), (3, 4), (4, 0), (4, 5)]);
        assert_eq!(walks(7, [0], 100.0, |place, _| ring(place)), [0.0, 8.0, 16.0, 16.0, 8.0, 16.0, f32::INFINITY]);
        assert_eq!(walks(7, [0, 3], 100.0, |place, _| ring(place)), [0.0, 8.0, 8.0, 0.0, 8.0, 16.0, f32::INFINITY]);
        assert_eq!(walks(7, [0], 8.0, |place, _| ring(place))[2..4], [f32::INFINITY; 2]);
        let down = |place: u32, _| (place == 0).then_some((1, 3.0)).into_iter();
        assert_eq!((walks(2, [0], 9.0, down), walks(2, [1], 9.0, down)), (vec![0.0, 3.0], vec![f32::INFINITY, 0.0]));
    }

    /// Ways that hang on the walk so far: one that may be at 2 no later than 8 m comes to 3 round the ring's other side.
    #[test]
    fn a_walk_goes_only_where_it_is_in_time() {
        let ring = joined(&[(0, 1), (1, 2), (2, 3), (3, 4), (4, 0)]);
        let in_time = |place, so_far: f32| ring(place).filter(move |&(to, step)| to != 2 || so_far + step <= 8.0);
        assert_eq!(walks(5, [0], 100.0, in_time), [0.0, 8.0, f32::INFINITY, 16.0, 8.0]);
    }

    /// The end of a corridor and a room of one door have one way out; a corridor open at both ends and a room of two doors have two. A
    /// spot that every way passes makes them one, however many lead to it.
    #[test]
    fn a_dead_end_has_one_way_out() {
        let two = |pairs: &[(u32, u32)], from| two_ways_out(12, from, 16.0, joined(pairs));
        let corridor = [(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6)];
        assert!(!two(&corridor, 0) && !two(&corridor, 1));
        assert!(two(&corridor, 3));
        // A room of 0, 1 and 2 whose door is 3; then a second door, 7, from 2.
        let room = [(0, 1), (0, 2), (1, 3), (2, 3), (3, 4), (4, 5), (3, 6)];
        assert!(!two(&room, 0));
        assert!(two(&[&room[..], &[(2, 7), (7, 8), (8, 9)]].concat(), 0));
    }

    /// The second way takes over a part of the first where the shortest first way crosses both: 0-1-2-3 is found first, and only
    /// 0-1-5-6 with 0-4-2-3 are two.
    #[test]
    fn a_first_way_across_both_is_given_up_in_part() {
        let crossed = [(0, 1), (1, 2), (2, 3), (0, 4), (4, 2), (1, 5), (5, 6)];
        assert!(two_ways_out(7, 0, 16.0, joined(&crossed)));
        assert!(!two_ways_out(7, 0, 16.0, joined(&crossed[..5])));
    }
}
