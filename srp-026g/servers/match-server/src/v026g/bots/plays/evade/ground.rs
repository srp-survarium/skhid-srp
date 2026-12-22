//! The ground as Evade asks it, as places joined by ways: how far a walk is from someone ([`walks`]) and whether a place has two ways
//! out ([`two_ways_out`]). The places are the map's regions (`mapdata::regions`: the floors of an 8 m block that reach each other, a few
//! thousand on a map), by number under `places`; `ways(place)` gives each place a walk may go on to and its length, metres.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};

/// By place, the walk to it from the nearest of `from`, metres; infinite past `far_m` and where no way leads.
pub(super) fn walks<W: Iterator<Item = (u32, f32)>>(
    places: usize,
    from: impl IntoIterator<Item = u32>,
    far_m: f32,
    ways: impl Fn(u32) -> W,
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
        for (to, step) in ways(place) {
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
    let near = walks(places, [from], beyond_m, &ways);
    let beyond = |place: u32| near[place as usize].is_infinite();
    let Some(first) = way_beyond(from, &beyond, &ways) else {
        return false;
    };
    // The first way, by place: the one before it.
    let before: HashMap<u32, u32> = first.windows(2).map(|pair| (pair[1], pair[0])).collect();
    // A second way stands at a place's entry (it may go on through it only where the first does not) or at its exit.
    let mut seen: HashSet<(u32, Side)> = HashSet::from([(from, Side::Exit)]);
    let mut next = VecDeque::from([(from, Side::Exit)]);
    while let Some((place, side)) = next.pop_front() {
        let mut go = |to: (u32, Side)| {
            if seen.insert(to) {
                next.push_back(to);
            }
        };
        match side {
            Side::Entry => match before.get(&place) {
                // On the first way: back along it, which then leaves this stretch to the second.
                Some(&back) => go((back, Side::Exit)),
                None if beyond(place) => return true,
                None => go((place, Side::Exit)),
            },
            Side::Exit => {
                for (to, _) in ways(place) {
                    if to != from && before.get(&to) != Some(&place) {
                        go((to, Side::Entry));
                    }
                }
                if before.contains_key(&place) {
                    go((place, Side::Entry));
                }
            }
        }
    }
    false
}

/// Where in a place the second way of [`two_ways_out`] stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Side {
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
    use super::*;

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
        assert_eq!(walks(7, [0], 100.0, &ring), [0.0, 8.0, 16.0, 16.0, 8.0, 16.0, f32::INFINITY]);
        assert_eq!(walks(7, [0, 3], 100.0, &ring), [0.0, 8.0, 8.0, 0.0, 8.0, 16.0, f32::INFINITY]);
        assert_eq!(walks(7, [0], 8.0, &ring)[2..4], [f32::INFINITY; 2]);
        let down = |place: u32| (place == 0).then_some((1, 3.0)).into_iter();
        assert_eq!((walks(2, [0], 9.0, down), walks(2, [1], 9.0, down)), (vec![0.0, 3.0], vec![f32::INFINITY, 0.0]));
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
