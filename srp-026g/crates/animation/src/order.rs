//! A node can be compared before it has a playback record. Event order also
//! uses the next time, the event flags and a final tie-break for identical nodes.

use core::cmp::Ordering;

use crate::events::Due;
use crate::lexeme::{Interval, Lexeme, Playback};
use crate::tree::ObjectId;

/// Only immutable metadata. Transition builders compare provisional nodes.
pub trait Identity: Copy {
    fn weight_group(self) -> Option<u32>;
    fn group(self) -> Option<u32>;
    fn leads(self) -> bool;
    fn playback(self) -> Playback;
    fn object(self) -> ObjectId;
    fn parts(self) -> u32;
    fn weight_driver(self) -> Option<Self>;
    fn unique_id(self) -> u8;
    fn is_heard(self) -> bool;
    fn moves_object(self) -> bool;
    fn intervals(self) -> u32;
    fn repeats_from(self) -> u32;
    fn clip_id(self, at: u32) -> u32;
    fn interval(self, at: u32) -> Interval;
    fn overrides(self) -> bool;
}

/// Two independent decisions in an animation comparison. Transition
/// comparisons can include a driver and can ignore the override flag.
#[derive(Clone, Copy)]
pub struct Comparison {
    pub include_drivers: bool,
    pub include_overrides: bool,
}

/// An ungrouped node comes after all groups. A node without a pending
/// event comes after all scheduled nodes.
fn by_optional<T: Ord>(a: Option<T>, b: Option<T>) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => a.cmp(&b),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn compare_intervals<N: Identity>(a: N, b: N) -> Ordering {
    let count = a.intervals();
    let mut order = count.cmp(&b.intervals()).then_with(|| a.repeats_from().cmp(&b.repeats_from()));
    for i in 0..count {
        if order != Ordering::Equal {
            break;
        }
        order = a.clip_id(i).cmp(&b.clip_id(i)).then_with(|| {
            let (a, b) = (a.interval(i), b.interval(i));
            // The engine uses two strict comparisons for each float.
            a.start
                .partial_cmp(&b.start)
                .unwrap_or(Ordering::Equal)
                .then_with(|| a.length.partial_cmp(&b.length).unwrap_or(Ordering::Equal))
        });
    }
    order
}

impl Comparison {
    const EVENTS: Self = Self { include_drivers: false, include_overrides: true };

    /// 0x39C5F0. The optional rank function belongs to the player. A
    /// comparator must call it only when the earlier fields tie.
    pub fn compare<N: Identity>(self, a: N, b: N, rank: &impl Fn(ObjectId) -> u32) -> Ordering {
        let groups = by_optional(a.weight_group(), b.weight_group()).then_with(|| by_optional(a.group(), b.group()));
        if groups != Ordering::Equal {
            return groups;
        }
        if self.include_drivers {
            let leaders = b.leads().cmp(&a.leads());
            if leaders != Ordering::Equal {
                return leaders;
            }
        }
        let target = a
            .playback()
            .cmp(&b.playback())
            .then_with(|| rank(a.object()).cmp(&rank(b.object())))
            .then_with(|| a.parts().cmp(&b.parts()));
        if target != Ordering::Equal {
            return target;
        }
        if self.include_drivers {
            let (one, other) = (a.weight_driver(), b.weight_driver());
            if one.is_some() || other.is_some() {
                let parents = self.compare(one.unwrap_or(a), other.unwrap_or(b), rank);
                if parents != Ordering::Equal {
                    return parents;
                }
            }
        }
        a.unique_id()
            .cmp(&b.unique_id())
            .then_with(|| a.is_heard().cmp(&b.is_heard()))
            .then_with(|| a.moves_object().cmp(&b.moves_object()))
            .then_with(|| compare_intervals(a, b))
            .then_with(|| if self.include_overrides { a.overrides().cmp(&b.overrides()) } else { Ordering::Equal })
    }
}

/// A queue borrows the tree until its records are back in order.
pub trait Queue {
    type Node: Lexeme;

    fn count(&self) -> usize;
    fn get(&self, at: usize) -> Self::Node;
    fn put(&mut self, at: usize, node: Self::Node);
    fn rank(&self, object: ObjectId) -> u32;
    fn tie(&self, a: Self::Node, b: Self::Node) -> Ordering;
}

/// 0x3B1880. A notification at an earlier time always goes first.
fn earlier<Q: Queue>(queue: &Q, a: Q::Node, b: Q::Node, due: Option<Due>) -> bool {
    let other = a.due();
    by_optional(other.map(|e| e.time.0), due.map(|e| e.time.0))
        .then_with(|| Comparison::EVENTS.compare(a, b, &|id| queue.rank(id)))
        .then_with(|| other.map(|e| e.what).cmp(&due.map(|e| e.what)))
        .then_with(|| queue.tie(a, b))
        .is_lt()
}

/// Lower bound in a sorted range. No allocation, even on restore and compaction.
fn position<Q: Queue>(queue: &Q, node: Q::Node, mut first: usize, mut end: usize) -> usize {
    let due = node.due();
    while first < end {
        let mid = first + (end - first) / 2;
        if earlier(queue, queue.get(mid), node, due) {
            first = mid + 1;
        } else {
            end = mid;
        }
    }
    first
}

/// Build in place from the nodes in mix order, or sort an existing array.
/// The queue never exposes a moved record before its slot is rewritten.
pub fn sort<Q: Queue>(queue: &mut Q) {
    for end in 1..queue.count() {
        let node = queue.get(end);
        let at = position(queue, node, 0, end);
        if at != end {
            for i in (at..end).rev() {
                queue.put(i + 1, queue.get(i));
            }
            queue.put(at, node);
        }
    }
}

/// Only the first node changed time. Reinsert it after the earlier events.
pub(crate) fn reschedule<Q: Queue>(queue: &mut Q, node: Q::Node) {
    let at = position(queue, node, 1, queue.count());
    if at > 1 {
        for i in 1..at {
            queue.put(i - 1, queue.get(i));
        }
        queue.put(at - 1, node);
    }
}
