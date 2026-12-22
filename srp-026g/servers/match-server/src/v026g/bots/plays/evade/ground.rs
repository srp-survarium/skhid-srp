//! The ground as Evade asks it, by the map's regions (`mapdata::Regions`: the floors of an 8 m block that reach each other, a few
//! thousand on a map): how far a walk is from someone ([`walks`]) and whether a place has two ways out ([`two_ways_out`]). `open`
//! says which regions a walk may enter.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};

use mapdata::regions::Regions;

/// By region, the walk to it from the nearest of `from`, metres; infinite past `far_m` and where no way leads.
pub(super) fn walks(regions: &Regions, from: impl IntoIterator<Item = u32>, far_m: f32, open: impl Fn(u32) -> bool) -> Vec<f32> {
    let mut walk = vec![f32::INFINITY; regions.len()];
    let mut next: BinaryHeap<Reverse<(Metres, u32)>> = BinaryHeap::new();
    for r in from {
        walk[r as usize] = 0.0;
        next.push(Reverse((Metres(0.0), r)));
    }
    while let Some(Reverse((Metres(so_far), r))) = next.pop() {
        if so_far > walk[r as usize] {
            continue;
        }
        for &(to, step) in regions.out(r) {
            let there = so_far + step;
            if there <= far_m && there < walk[to as usize] && open(to) {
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

/// Whether two ways that share no region but `from` lead out of it to the ground beyond (a walk of `beyond_m` or more): whoever
/// comes in by one leaves the other. Menger's theorem: one way is found, then a second that may take over a part of the first the
/// other way round (a flow of two over regions that each let one way through).
pub(super) fn two_ways_out(regions: &Regions, from: u32, beyond_m: f32, open: impl Fn(u32) -> bool) -> bool {
    // A region past the first ring beyond is never needed: a way ends as it gets beyond.
    let near = walks(regions, [from], beyond_m, &open);
    let beyond = |r: u32| near[r as usize].is_infinite();
    let Some(first) = way_beyond(regions, from, &beyond, &open) else {
        return false;
    };
    // The first way, by region: the one before it.
    let before: HashMap<u32, u32> = first.windows(2).map(|pair| (pair[1], pair[0])).collect();
    // A second way stands at a region's entry (it may go on through it only where the first does not) or at its exit.
    let mut seen: HashSet<(u32, Side)> = HashSet::from([(from, Side::Exit)]);
    let mut next = VecDeque::from([(from, Side::Exit)]);
    while let Some((r, side)) = next.pop_front() {
        let mut go = |to: (u32, Side)| {
            if seen.insert(to) {
                next.push_back(to);
            }
        };
        match side {
            Side::Entry => match before.get(&r) {
                // On the first way: back along it, which then leaves this stretch to the second.
                Some(&back) => go((back, Side::Exit)),
                None if beyond(r) => return true,
                None => go((r, Side::Exit)),
            },
            Side::Exit => {
                for &(to, _) in regions.out(r) {
                    if to != from && before.get(&to) != Some(&r) && open(to) {
                        go((to, Side::Entry));
                    }
                }
                if before.contains_key(&r) {
                    go((r, Side::Entry));
                }
            }
        }
    }
    false
}

/// Where in a region the second way of [`two_ways_out`] stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Side {
    Entry,
    Exit,
}

/// The way of the fewest regions from `from` to one `beyond`, both ends in it.
fn way_beyond(regions: &Regions, from: u32, beyond: &impl Fn(u32) -> bool, open: &impl Fn(u32) -> bool) -> Option<Vec<u32>> {
    let mut before: HashMap<u32, u32> = HashMap::new();
    let mut next = VecDeque::from([from]);
    while let Some(r) = next.pop_front() {
        for &(to, _) in regions.out(r) {
            if to == from || before.contains_key(&to) || !open(to) {
                continue;
            }
            before.insert(to, r);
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
